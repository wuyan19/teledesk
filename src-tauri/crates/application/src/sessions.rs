//! 账号会话与 TDLib 登录编排。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Chat, ChatId, ChatRepository,
    DomainError, DomainEvent, Message, MessageRepository,
};
use teledesk_event_bus::EventBus;
use teledesk_telegram_adapter::{
    AuthorizationState, ConnectionState, TdlibClient, TdlibConfig, TdlibUpdate, TelegramMe,
};
use time::OffsetDateTime;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

use crate::AppError;

/// Telegram 登录所需的运行参数。
#[derive(Debug, Clone)]
pub struct TelegramSettings {
    /// Telegram API ID。
    pub api_id: i32,
    /// Telegram API Hash。
    pub api_hash: String,
    /// 账号 TDLib 数据根目录。
    pub tdlib_root: PathBuf,
}

impl TelegramSettings {
    /// API 参数是否已配置。
    #[must_use]
    pub fn is_configured(&self) -> bool {
        self.api_id != 0 && !self.api_hash.is_empty()
    }
}

struct ActiveSession {
    client: Arc<TdlibClient>,
    driver: JoinHandle<()>,
}

struct SessionContext {
    accounts: Arc<dyn AccountRepository>,
    messages: Arc<dyn MessageRepository>,
    events: Arc<EventBus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionMode {
    /// 新建登录：等待手机号后继续索要验证码。
    Login,
    /// 启动恢复：会话有效则直接在线，失效则回到离线等待重新登录。
    Restore,
}

/// 账号登录与 TDLib 会话管理。
///
/// 每个账号一个客户端；授权状态与 TDLib 更新在这里转换成账号状态和领域事件，
/// 业务层不直接接触 TDLib 协议。
pub struct LoginManager {
    accounts: Arc<dyn AccountRepository>,
    chats: Arc<dyn ChatRepository>,
    messages: Arc<dyn MessageRepository>,
    events: Arc<EventBus>,
    settings: TelegramSettings,
    sessions: Mutex<HashMap<AccountId, ActiveSession>>,
}

impl LoginManager {
    /// 创建管理器。
    #[must_use]
    pub fn new(
        accounts: Arc<dyn AccountRepository>,
        chats: Arc<dyn ChatRepository>,
        messages: Arc<dyn MessageRepository>,
        events: Arc<EventBus>,
        settings: TelegramSettings,
    ) -> Self {
        Self {
            accounts,
            chats,
            messages,
            events,
            settings,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Telegram API 是否已配置。
    #[must_use]
    pub fn is_configured(&self) -> bool {
        self.settings.is_configured()
    }

    /// 启动时恢复已授权账号的 TDLib 会话；会话失效则回到离线，等待重新登录。
    pub async fn restore_sessions(&self) {
        let accounts = match self.accounts.list().await {
            Ok(accounts) => accounts,
            Err(error) => {
                tracing::warn!(%error, "读取账号列表失败，跳过会话恢复");
                return;
            }
        };

        if !self.settings.is_configured() {
            for account in accounts {
                self.offline_account(account).await;
            }
            return;
        }

        for account in accounts {
            if !account.authorized {
                self.offline_account(account).await;
                continue;
            }

            update_status(
                &self.accounts,
                &self.events,
                account.id,
                AccountStatus::Connecting,
            )
            .await;
            if let Err(error) = self
                .spawn_session(account.clone(), SessionMode::Restore)
                .await
            {
                tracing::warn!(account_id = %account.id, %error, "恢复账号会话失败");
                update_status(
                    &self.accounts,
                    &self.events,
                    account.id,
                    AccountStatus::Offline,
                )
                .await;
            }
        }
    }

    async fn offline_account(&self, mut account: Account) {
        if account.status == AccountStatus::Offline {
            return;
        }
        account.status = AccountStatus::Offline;
        account.updated_at = OffsetDateTime::now_utc();
        if let Err(error) = self.accounts.save(&account).await {
            tracing::warn!(account_id = %account.id, %error, "更新账号离线状态失败");
        }
    }

    /// 开始手机号登录：创建账号记录与 TDLib 客户端。
    pub async fn start(&self, phone: &str) -> Result<Account, AppError> {
        if !self.settings.is_configured() {
            return Err(AppError::TelegramNotConfigured);
        }

        let phone = phone.trim();
        if phone.is_empty() {
            return Err(DomainError::Validation("手机号不能为空".to_owned()).into());
        }

        let now = OffsetDateTime::now_utc();
        let account = Account {
            id: AccountId::new(),
            telegram_user_id: None,
            phone: phone.to_owned(),
            display_name: phone.to_owned(),
            username: None,
            status: AccountStatus::Connecting,
            authorized: false,
            created_at: now,
            updated_at: now,
        };
        self.accounts.save(&account).await?;
        self.publish_status(account.id, AccountStatus::Connecting)?;

        if let Err(error) = self
            .spawn_session(account.clone(), SessionMode::Login)
            .await
        {
            // 登录未建立时删除临时账号记录，避免占用手机号唯一索引。
            let _ = self.accounts.delete(account.id).await;
            return Err(error);
        }

        Ok(account)
    }

    async fn spawn_session(&self, account: Account, mode: SessionMode) -> Result<(), AppError> {
        let config = TdlibConfig::for_account(
            account.id,
            self.settings.api_id,
            self.settings.api_hash.clone(),
            self.settings.tdlib_root.join(account.id.to_string()),
        );
        let (client, updates) = TdlibClient::open(config).await?;

        let driver = tokio::spawn(drive_session(
            account.id,
            account.phone.clone(),
            mode,
            Arc::clone(&client),
            updates,
            SessionContext {
                accounts: Arc::clone(&self.accounts),
                messages: Arc::clone(&self.messages),
                events: Arc::clone(&self.events),
            },
        ));
        self.sessions_guard()
            .insert(account.id, ActiveSession { client, driver });
        Ok(())
    }

    /// 发送文本消息并写入本地索引、广播事件。
    pub async fn send_text(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        text: &str,
    ) -> Result<Message, AppError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(DomainError::Validation("消息内容不能为空".to_owned()).into());
        }

        let message = self
            .client(account_id)?
            .send_text_message(chat_id, text)
            .await?;
        self.messages.append(&message).await?;
        self.events.publish_domain_event(DomainEvent::NewMessage {
            message: message.clone(),
        })?;
        Ok(message)
    }

    /// 从 Telegram 同步会话列表并写入本地缓存。
    pub async fn sync_chats(
        &self,
        account_id: AccountId,
        limit: u32,
    ) -> Result<Vec<Chat>, AppError> {
        let chats = self.client(account_id)?.get_chats(limit).await?;
        for chat in &chats {
            self.chats.upsert(chat).await?;
        }
        Ok(chats)
    }

    /// 从 Telegram 拉取会话历史并写入本地索引。
    pub async fn sync_history(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, AppError> {
        let messages = self
            .client(account_id)?
            .get_chat_history(chat_id, limit)
            .await?;
        for message in &messages {
            self.messages.append(message).await?;
        }
        Ok(messages)
    }

    /// 提交登录验证码。
    pub async fn submit_code(&self, account_id: AccountId, code: &str) -> Result<(), AppError> {
        let code = code.trim();
        if code.is_empty() {
            return Err(DomainError::Validation("验证码不能为空".to_owned()).into());
        }
        self.client(account_id)?
            .check_authentication_code(code)
            .await?;
        Ok(())
    }

    /// 提交二步验证密码。
    pub async fn submit_password(
        &self,
        account_id: AccountId,
        password: &str,
    ) -> Result<(), AppError> {
        if password.is_empty() {
            return Err(DomainError::Validation("密码不能为空".to_owned()).into());
        }
        self.client(account_id)?
            .check_authentication_password(password)
            .await?;
        Ok(())
    }

    /// 退出登录并释放会话。
    pub async fn logout(&self, account_id: AccountId) -> Result<(), AppError> {
        let session = self.sessions_guard().remove(&account_id);
        if let Some(session) = session {
            let _ = session.client.log_out().await;
            tokio::time::sleep(Duration::from_millis(400)).await;
            session.client.close().await;
            session.driver.abort();
        }

        if let Some(mut account) = self.accounts.find(account_id).await? {
            account.status = AccountStatus::Offline;
            account.authorized = false;
            account.updated_at = OffsetDateTime::now_utc();
            self.accounts.save(&account).await?;
            self.publish_status(account_id, AccountStatus::Offline)?;
        }
        Ok(())
    }

    /// 应用关闭时释放全部 TDLib 客户端。
    pub async fn close_all(&self) {
        let sessions: Vec<ActiveSession> = {
            let mut guard = self.sessions_guard();
            guard.drain().map(|(_, session)| session).collect()
        };
        for session in sessions {
            session.client.close().await;
            session.driver.abort();
        }
    }

    fn client(&self, account_id: AccountId) -> Result<Arc<TdlibClient>, AppError> {
        let sessions = self.sessions_guard();
        match sessions.get(&account_id) {
            Some(session) if !session.client.is_closed() => Ok(Arc::clone(&session.client)),
            _ => Err(AppError::SessionNotFound(account_id)),
        }
    }

    fn publish_status(&self, account_id: AccountId, status: AccountStatus) -> Result<(), AppError> {
        self.events
            .publish_domain_event(DomainEvent::AccountAuthorization { account_id, status })?;
        Ok(())
    }

    fn sessions_guard(&self) -> MutexGuard<'_, HashMap<AccountId, ActiveSession>> {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

async fn drive_session(
    account_id: AccountId,
    phone: String,
    mode: SessionMode,
    client: Arc<TdlibClient>,
    mut updates: tokio::sync::broadcast::Receiver<TdlibUpdate>,
    context: SessionContext,
) {
    let SessionContext {
        accounts,
        messages,
        events,
    } = context;
    loop {
        match updates.recv().await {
            Ok(TdlibUpdate::AuthorizationState { state, hint }) => {
                if let Some(hint) = &hint {
                    tracing::info!(%account_id, hint = %hint, "授权流程提示");
                }
                match state {
                    AuthorizationState::WaitTdlibParameters => {}
                    AuthorizationState::WaitPhoneNumber => match mode {
                        SessionMode::Login => {
                            if let Err(error) = client.set_authentication_phone_number(&phone).await
                            {
                                tracing::warn!(%account_id, %error, "提交手机号失败");
                                update_status(
                                    &accounts,
                                    &events,
                                    account_id,
                                    AccountStatus::Failed,
                                )
                                .await;
                                break;
                            }
                            update_status(
                                &accounts,
                                &events,
                                account_id,
                                AccountStatus::Connecting,
                            )
                            .await;
                        }
                        SessionMode::Restore => {
                            tracing::info!(%account_id, "会话已失效，需要重新登录");
                            expire_session(&accounts, &events, account_id).await;
                            let _ = client.close().await;
                            break;
                        }
                    },
                    AuthorizationState::WaitCode => {
                        update_status(
                            &accounts,
                            &events,
                            account_id,
                            AccountStatus::WaitingForCode,
                        )
                        .await;
                    }
                    AuthorizationState::WaitPassword => {
                        update_status(
                            &accounts,
                            &events,
                            account_id,
                            AccountStatus::WaitingForPassword,
                        )
                        .await;
                    }
                    AuthorizationState::Ready => match client.get_me().await {
                        Ok(me) => update_identity(&accounts, &events, account_id, &me).await,
                        Err(error) => {
                            tracing::warn!(%account_id, %error, "读取账号信息失败");
                            update_status(&accounts, &events, account_id, AccountStatus::Online)
                                .await;
                        }
                    },
                    AuthorizationState::LoggingOut => {
                        update_status(&accounts, &events, account_id, AccountStatus::LoggingOut)
                            .await;
                    }
                    AuthorizationState::Closed => {
                        update_status(&accounts, &events, account_id, AccountStatus::Offline).await;
                        break;
                    }
                    AuthorizationState::Unsupported => {
                        tracing::warn!(%account_id, "暂不支持的授权状态，需邮件或注册流程");
                        update_status(&accounts, &events, account_id, AccountStatus::Failed).await;
                    }
                }
            }
            Ok(TdlibUpdate::ConnectionState { state }) => {
                let online = state == ConnectionState::Ready;
                if let Err(error) = events
                    .publish_domain_event(DomainEvent::TelegramConnection { account_id, online })
                {
                    tracing::warn!(%account_id, %error, "发布连接状态失败");
                }
            }
            Ok(TdlibUpdate::NewMessage { message }) => {
                if let Err(error) = messages.append(&message).await {
                    tracing::warn!(%account_id, %error, "消息索引写入失败");
                }
                if let Err(error) = events.publish_domain_event(DomainEvent::NewMessage { message })
                {
                    tracing::warn!(%account_id, %error, "发布新消息事件失败");
                }
            }
            Err(RecvError::Lagged(skipped)) => {
                tracing::warn!(%account_id, skipped, "TDLib 更新积压，部分事件被丢弃");
            }
            Err(RecvError::Closed) => break,
        }
    }

    tracing::info!(%account_id, "TDLib 会话结束");
}

async fn update_identity(
    accounts: &Arc<dyn AccountRepository>,
    events: &Arc<EventBus>,
    account_id: AccountId,
    me: &TelegramMe,
) {
    let Ok(Some(mut account)) = accounts.find(account_id).await else {
        return;
    };
    account.telegram_user_id = Some(me.id);
    account.display_name = me.display_name.clone();
    account.username = me.username.clone();
    account.authorized = true;
    account.status = AccountStatus::Online;
    account.updated_at = OffsetDateTime::now_utc();

    if let Err(error) = accounts.save(&account).await {
        tracing::warn!(%account_id, %error, "保存账号信息失败");
        return;
    }
    if let Err(error) = events.publish_domain_event(DomainEvent::AccountAuthorization {
        account_id,
        status: AccountStatus::Online,
    }) {
        tracing::warn!(%account_id, %error, "发布授权事件失败");
    }
}

async fn expire_session(
    accounts: &Arc<dyn AccountRepository>,
    events: &Arc<EventBus>,
    account_id: AccountId,
) {
    let Ok(Some(mut account)) = accounts.find(account_id).await else {
        return;
    };
    account.authorized = false;
    account.status = AccountStatus::Offline;
    account.updated_at = OffsetDateTime::now_utc();

    if let Err(error) = accounts.save(&account).await {
        tracing::warn!(%account_id, %error, "保存会话失效状态失败");
        return;
    }
    if let Err(error) = events.publish_domain_event(DomainEvent::AccountAuthorization {
        account_id,
        status: AccountStatus::Offline,
    }) {
        tracing::warn!(%account_id, %error, "发布会话失效事件失败");
    }
}

async fn update_status(
    accounts: &Arc<dyn AccountRepository>,
    events: &Arc<EventBus>,
    account_id: AccountId,
    status: AccountStatus,
) {
    let Ok(Some(mut account)) = accounts.find(account_id).await else {
        return;
    };
    if account.status == status {
        return;
    }
    account.status = status;
    account.updated_at = OffsetDateTime::now_utc();

    if let Err(error) = accounts.save(&account).await {
        tracing::warn!(%account_id, %error, "更新账号状态失败");
        return;
    }
    if let Err(error) =
        events.publish_domain_event(DomainEvent::AccountAuthorization { account_id, status })
    {
        tracing::warn!(%account_id, %error, "发布账号状态失败");
    }
}
