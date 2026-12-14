//! 账号会话与 TDLib 登录编排。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Chat, ChatId, ChatRepository,
    DomainError, DomainEvent, Message, MessageId, MessageRepository, normalize_phone,
};
use teledesk_event_bus::EventBus;
use teledesk_telegram_adapter::{
    AuthorizationState, ConnectionState, TdlibClient, TdlibConfig, TdlibProxy, TdlibUpdate,
    TelegramClientRegistry, TelegramMe,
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
    /// 连接 Telegram 使用的代理；`None` 表示直连。
    pub proxy: Option<TdlibProxy>,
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
    /// 当前待填验证码的投递信息，供前端提示与重发倒计时使用。
    code: Arc<Mutex<Option<LoginCode>>>,
}

/// 一次待填验证码的投递信息。
#[derive(Debug, Clone)]
pub struct LoginCode {
    /// 本次投递方式，例如「短信验证码」「Telegram 私信」。
    pub label: String,
    /// 重发时会改用的投递方式。
    pub next_label: Option<String>,
    /// 距下一次允许重发的秒数。
    pub timeout_seconds: i64,
    /// 验证码位数。
    pub length: Option<i32>,
    /// 服务端确认发送的时间，用于前端算重发倒计时。
    pub sent_at: OffsetDateTime,
}

/// 登录态快照，供前端轮询。
#[derive(Debug, Clone)]
pub struct LoginState {
    /// 规范化后的手机号。
    pub phone: String,
    /// 展示名称。
    pub display_name: String,
    /// 账号状态。
    pub status: AccountStatus,
    /// 是否已授权。
    pub authorized: bool,
    /// 验证码投递信息，仅在等待验证码时有值。
    pub code: Option<LoginCode>,
    /// 最近一次登录失败原因；登录推进后清空。
    pub error: Option<String>,
    /// 限流（HTTP 429 / FloodWait）解除时间；仅限流时有值。
    pub retry_at: Option<OffsetDateTime>,
}

/// 一次登录失败记录。
#[derive(Debug, Clone)]
struct LoginFailure {
    /// 可直接展示给用户的错误文本。
    message: String,
    /// 限流解除时间。
    retry_at: Option<OffsetDateTime>,
}

/// 从 TDLib 错误文本里解析 FloodWait 秒数，例如「retry after 154」。
fn flood_wait_seconds(message: &str) -> Option<i64> {
    let lower = message.to_ascii_lowercase();
    let marker = "retry after ";
    let start = lower.find(marker)? + marker.len();
    let digits: String = message[start..]
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    digits.parse::<i64>().ok().filter(|seconds| *seconds > 0)
}

fn record_failure(
    failures: &Mutex<HashMap<AccountId, LoginFailure>>,
    account_id: AccountId,
    error: impl std::fmt::Display,
) {
    let message = error.to_string();
    let retry_at = flood_wait_seconds(&message)
        .map(|seconds| OffsetDateTime::now_utc() + time::Duration::seconds(seconds));
    failures
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(account_id, LoginFailure { message, retry_at });
}

fn clear_failure(failures: &Mutex<HashMap<AccountId, LoginFailure>>, account_id: AccountId) {
    failures
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&account_id);
}

struct SessionContext {
    accounts: Arc<dyn AccountRepository>,
    messages: Arc<dyn MessageRepository>,
    clients: Arc<TelegramClientRegistry>,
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
    clients: Arc<TelegramClientRegistry>,
    events: Arc<EventBus>,
    settings: TelegramSettings,
    failures: Arc<Mutex<HashMap<AccountId, LoginFailure>>>,
    sessions: Mutex<HashMap<AccountId, ActiveSession>>,
}

impl LoginManager {
    /// 创建管理器。
    #[must_use]
    pub fn new(
        accounts: Arc<dyn AccountRepository>,
        chats: Arc<dyn ChatRepository>,
        messages: Arc<dyn MessageRepository>,
        clients: Arc<TelegramClientRegistry>,
        events: Arc<EventBus>,
        settings: TelegramSettings,
    ) -> Self {
        Self {
            accounts,
            chats,
            messages,
            clients,
            events,
            settings,
            failures: Arc::new(Mutex::new(HashMap::new())),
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

        // 统一成 E.164：同一号码的 +86 / 86 / 带空格写法会共用一条账号记录。
        let phone = normalize_phone(phone)?;

        // 同一号码此前可能残留未授权的登录记录（登录中断、验证码未提交等）。
        // 这些记录既占着手机号唯一索引、又关联着半成品 TDLib 目录，必须整体清掉，
        // 否则再次登录会在写库时撞唯一索引而无法重新授权。
        if let Some(existing) = self
            .accounts
            .list()
            .await?
            .into_iter()
            .find(|account| account.phone == phone)
        {
            if existing.authorized {
                return Err(AppError::AccountAlreadyAuthorized(existing.id));
            }
            tracing::info!(account_id = %existing.id, "清理未授权账号残留后重新登录");
            self.forget(existing.id).await?;
        }

        let now = OffsetDateTime::now_utc();
        let account = Account {
            id: AccountId::new(),
            telegram_user_id: None,
            phone: phone.clone(),
            display_name: phone,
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
        let mut config = TdlibConfig::for_account(
            account.id,
            self.settings.api_id,
            self.settings.api_hash.clone(),
            self.settings.tdlib_root.join(account.id.to_string()),
        );
        config.proxy = self.settings.proxy.clone();
        let (client, updates) = TdlibClient::open(config).await?;

        let code = Arc::new(Mutex::new(None));
        let driver = tokio::spawn(drive_session(SessionTask {
            account_id: account.id,
            phone: account.phone.clone(),
            mode,
            client: Arc::clone(&client),
            updates,
            code_state: Arc::clone(&code),
            failures: Arc::clone(&self.failures),
            context: SessionContext {
                accounts: Arc::clone(&self.accounts),
                messages: Arc::clone(&self.messages),
                clients: Arc::clone(&self.clients),
                events: Arc::clone(&self.events),
            },
        }));
        self.clients.register(account.id, Arc::clone(&client));
        self.sessions_guard().insert(
            account.id,
            ActiveSession {
                client,
                driver,
                code,
            },
        );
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
    ///
    /// `from_message_id` 为 `None` 时取最近消息，否则从该消息往前翻页。
    pub async fn sync_history(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        limit: u32,
        from_message_id: Option<MessageId>,
    ) -> Result<Vec<Message>, AppError> {
        let messages = self
            .client(account_id)?
            .get_chat_history(chat_id, limit, from_message_id.map_or(0, |id| id.0))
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
        let result = self
            .client(account_id)?
            .check_authentication_code(code)
            .await;
        match result {
            Ok(()) => {
                self.clear_failure(account_id);
                Ok(())
            }
            Err(error) => {
                self.record_failure(account_id, &error);
                Err(error.into())
            }
        }
    }

    /// 读取登录态快照：状态 + 验证码投递方式与重发倒计时。
    pub async fn login_state(&self, account_id: AccountId) -> Result<LoginState, AppError> {
        let account = self
            .accounts
            .find(account_id)
            .await?
            .ok_or(AppError::AccountNotFound(account_id))?;

        let code = {
            let sessions = self.sessions_guard();
            sessions.get(&account_id).and_then(|session| {
                session
                    .code
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            })
        };

        let failure = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&account_id)
            .cloned();

        Ok(LoginState {
            phone: account.phone,
            display_name: account.display_name,
            status: account.status,
            authorized: account.authorized,
            code: if account.status == AccountStatus::WaitingForCode {
                code
            } else {
                None
            },
            error: failure.as_ref().map(|failure| failure.message.clone()),
            retry_at: failure.and_then(|failure| failure.retry_at),
        })
    }

    /// 重新发送登录验证码；TDLib 会按 `next_type` 的方式投递（常见为改走短信）。
    pub async fn resend_code(&self, account_id: AccountId) -> Result<(), AppError> {
        let result = self.client(account_id)?.resend_authentication_code().await;
        match result {
            Ok(()) => {
                self.clear_failure(account_id);
                Ok(())
            }
            Err(error) => {
                self.record_failure(account_id, &error);
                Err(error.into())
            }
        }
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
        let result = self
            .client(account_id)?
            .check_authentication_password(password)
            .await;
        match result {
            Ok(()) => {
                self.clear_failure(account_id);
                Ok(())
            }
            Err(error) => {
                self.record_failure(account_id, &error);
                Err(error.into())
            }
        }
    }

    /// 退出登录并释放会话。
    pub async fn logout(&self, account_id: AccountId) -> Result<(), AppError> {
        self.clients.remove(account_id);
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

    /// 删除账号：终止会话、清除本地 TDLib 数据目录并移除账号记录。
    ///
    /// 与 [`Self::logout`] 不同，这里不保留账号记录，用于清理登录失败留下的
    /// 未授权账号，或彻底移除一个不再使用的账号。
    pub async fn forget(&self, account_id: AccountId) -> Result<bool, AppError> {
        self.clients.remove(account_id);
        let session = self.sessions_guard().remove(&account_id);
        if let Some(session) = session {
            session.driver.abort();
            session.client.close().await;
        }

        let deleted = self.accounts.delete(account_id).await?;
        self.remove_tdlib_data(account_id).await;
        Ok(deleted)
    }

    /// 尽力清理账号的 TDLib 数据目录；失败只记录日志，不影响账号记录已删除的事实。
    async fn remove_tdlib_data(&self, account_id: AccountId) {
        let root = self.settings.tdlib_root.join(account_id.to_string());
        if !root.exists() {
            return;
        }

        let path = root.clone();
        match tokio::task::spawn_blocking(move || std::fs::remove_dir_all(&path)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(
                %account_id,
                path = %root.display(),
                %error,
                "清理 TDLib 数据目录失败，可退出应用后手动删除"
            ),
            Err(error) => tracing::warn!(%account_id, %error, "清理 TDLib 数据目录任务失败"),
        }
    }

    /// 应用关闭时释放全部 TDLib 客户端。
    pub async fn close_all(&self) {
        for account_id in self.clients.account_ids() {
            self.clients.remove(account_id);
        }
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

    fn record_failure(&self, account_id: AccountId, error: &dyn std::fmt::Display) {
        record_failure(&self.failures, account_id, error);
    }

    fn clear_failure(&self, account_id: AccountId) {
        clear_failure(&self.failures, account_id);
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

/// 一次登录会话任务的输入。
struct SessionTask {
    account_id: AccountId,
    phone: String,
    mode: SessionMode,
    client: Arc<TdlibClient>,
    updates: tokio::sync::broadcast::Receiver<TdlibUpdate>,
    code_state: Arc<Mutex<Option<LoginCode>>>,
    failures: Arc<Mutex<HashMap<AccountId, LoginFailure>>>,
    context: SessionContext,
}

async fn drive_session(task: SessionTask) {
    let SessionTask {
        account_id,
        phone,
        mode,
        client,
        mut updates,
        code_state,
        failures,
        context,
    } = task;
    let SessionContext {
        accounts,
        messages,
        clients,
        events,
    } = context;
    loop {
        match updates.recv().await {
            Ok(TdlibUpdate::AuthorizationState { state, hint, code }) => {
                if let Some(hint) = &hint {
                    tracing::info!(%account_id, hint = %hint, "授权流程提示");
                }
                if state != AuthorizationState::WaitCode {
                    *code_state
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                }
                match state {
                    AuthorizationState::WaitTdlibParameters => {}
                    AuthorizationState::WaitPhoneNumber => match mode {
                        SessionMode::Login => {
                            if let Err(error) = client.set_authentication_phone_number(&phone).await
                            {
                                tracing::warn!(%account_id, %error, "提交手机号失败");
                                record_failure(&failures, account_id, &error);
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
                        clear_failure(&failures, account_id);
                        if let Some(info) = code {
                            tracing::info!(
                                %account_id,
                                label = %info.label,
                                next = ?info.next_label,
                                timeout = info.timeout_seconds,
                                "验证码已发送"
                            );
                            *code_state
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                                Some(LoginCode {
                                    label: info.label,
                                    next_label: info.next_label,
                                    timeout_seconds: info.timeout_seconds,
                                    length: info.length,
                                    sent_at: OffsetDateTime::now_utc(),
                                });
                        }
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
                    AuthorizationState::Ready => {
                        clear_failure(&failures, account_id);
                        match client.get_me().await {
                            Ok(me) => update_identity(&accounts, &events, account_id, &me).await,
                            Err(error) => {
                                tracing::warn!(%account_id, %error, "读取账号信息失败");
                                update_status(
                                    &accounts,
                                    &events,
                                    account_id,
                                    AccountStatus::Online,
                                )
                                .await;
                            }
                        }
                    }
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
                if let Err(error) =
                    events.publish_domain_event(DomainEvent::NewMessage { message: *message })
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

    // 会话结束后不再对业务服务暴露该客户端。
    clients.remove(account_id);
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

#[cfg(test)]
mod tests {
    use super::flood_wait_seconds;

    #[test]
    fn parses_flood_wait_seconds_from_message() {
        assert_eq!(
            flood_wait_seconds("Telegram 请求失败（429）: Too Many Requests: retry after 154"),
            Some(154)
        );
    }

    #[test]
    fn ignores_non_flood_errors() {
        assert_eq!(
            flood_wait_seconds("Telegram 请求失败（400）: PHONE_NUMBER_INVALID"),
            None
        );
        assert_eq!(flood_wait_seconds("retry after 0"), None);
    }
}
