//! TDLib 客户端：请求/响应关联、更新接收与授权状态解析。
//!
//! 每个账号一个客户端；唯一的接收线程按到达顺序读取 TDLib 输出（架构 5.3），
//! 请求通过 `@extra` 与响应关联，更新通过广播通道交给上层 Dispatcher。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Value, json};
use teledesk_domain::{AccountId, Chat, ChatId, ChatKind, Message, MessageId, MessageKind, UserId};
use time::OffsetDateTime;
use tokio::sync::{broadcast, oneshot};
use tracing::{debug, warn};
use uuid::Uuid;

use crate::tdjson::{TdjsonClient, TdjsonLibrary};
use crate::{AuthorizationState, ConnectionState, TelegramError};

const EVENT_CHANNEL_CAPACITY: usize = 512;
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// TDLib 初始化参数。
#[derive(Debug, Clone)]
pub struct TdlibConfig {
    /// 所属账号。
    pub account_id: AccountId,
    /// Telegram API ID。
    pub api_id: i32,
    /// Telegram API Hash。
    pub api_hash: String,
    /// TDLib 数据库目录（每账号独立）。
    pub database_directory: PathBuf,
    /// TDLib 文件目录。
    pub files_directory: PathBuf,
    /// TDLib 日志级别（0 关闭，1 错误，2 警告…）。
    pub log_verbosity: i32,
}

impl TdlibConfig {
    /// 按账号目录布局构造配置。
    #[must_use]
    pub fn for_account(
        account_id: AccountId,
        api_id: i32,
        api_hash: impl Into<String>,
        root: impl Into<PathBuf>,
    ) -> Self {
        let root = root.into();
        Self {
            account_id,
            api_id,
            api_hash: api_hash.into(),
            database_directory: root.join("db"),
            files_directory: root.join("files"),
            log_verbosity: 1,
        }
    }

    fn parameters(&self) -> Value {
        json!({
            "@type": "setTdlibParameters",
            "use_test_dc": false,
            "database_directory": self.database_directory.to_string_lossy(),
            "files_directory": self.files_directory.to_string_lossy(),
            "database_encryption_key": "",
            "use_file_database": true,
            "use_chat_info_database": true,
            "use_message_database": true,
            "use_secret_chats": false,
            "api_id": self.api_id,
            "api_hash": self.api_hash,
            "system_language_code": "zh-Hans",
            "device_model": "Teledesk Desktop",
            "system_version": std::env::consts::OS,
            "application_version": env!("CARGO_PKG_VERSION"),
        })
    }
}

/// 验证码投递信息，来自 `authorizationStateWaitCode.code_info`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthCodeInfo {
    /// 本次投递方式的标签，例如「短信验证码」「Telegram 私信」。
    pub label: String,
    /// 下一次重发会使用的投递方式标签；`None` 表示服务端未给出后续方式。
    pub next_label: Option<String>,
    /// 距下一次允许重发的秒数。
    pub timeout_seconds: i64,
    /// 验证码位数。
    pub length: Option<i32>,
}

/// 由 TDLib 更新整理出的内部事件。
#[derive(Debug, Clone)]
pub enum TdlibUpdate {
    /// 授权状态变化；`hint` 为二步验证提示等文本，`code` 为验证码投递信息。
    AuthorizationState {
        /// 新状态。
        state: AuthorizationState,
        /// 给用户的提示。
        hint: Option<String>,
        /// 验证码投递信息，仅在 `state` 为等待验证码时有值。
        code: Option<AuthCodeInfo>,
    },
    /// 连接状态变化。
    ConnectionState {
        /// 新状态。
        state: ConnectionState,
    },
    /// 收到新消息。
    NewMessage {
        /// 已映射为领域模型的消息。
        message: Message,
    },
}

/// `getMe` 的返回信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramMe {
    /// Telegram 用户 ID。
    pub id: i64,
    /// 展示名称。
    pub display_name: String,
    /// 主用户名。
    pub username: Option<String>,
}

/// 单个账号的 TDLib 客户端。
pub struct TdlibClient {
    config: TdlibConfig,
    inner: Arc<TdjsonClient>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>,
    updates: broadcast::Sender<TdlibUpdate>,
    receiver: Mutex<Option<JoinHandle<()>>>,
    closed: AtomicBool,
}

impl TdlibClient {
    /// 创建客户端、启动接收线程并完成 TDLib 参数初始化。
    ///
    /// 返回的接收器在初始化请求发出前已订阅，不会漏掉授权状态更新。
    pub async fn open(
        config: TdlibConfig,
    ) -> Result<(Arc<Self>, broadcast::Receiver<TdlibUpdate>), TelegramError> {
        let library = TdjsonLibrary::load_default()?;
        let inner = Arc::new(TdjsonClient::create(library, config.log_verbosity)?);
        let (updates, receiver) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        let client = Arc::new(Self {
            config: config.clone(),
            inner,
            pending: Arc::new(Mutex::new(HashMap::new())),
            updates: updates.clone(),
            receiver: Mutex::new(None),
            closed: AtomicBool::new(false),
        });

        let thread = {
            let client = Arc::clone(&client);
            std::thread::Builder::new()
                .name(format!("tdlib-{}", config.account_id))
                .spawn(move || receive_loop(client))
                .map_err(|error| {
                    TelegramError::NativeLibrary(format!("无法创建 TDLib 接收线程: {error}"))
                })?
        };
        *client.receiver_guard() = Some(thread);

        if let Err(error) = client.set_tdlib_parameters().await {
            client.closed.store(true, Ordering::SeqCst);
            client.stop_receiver().await;
            client.inner.close();
            return Err(error);
        }

        Ok((client, receiver))
    }

    /// 所属账号。
    #[must_use]
    pub fn account_id(&self) -> AccountId {
        self.config.account_id
    }

    /// 客户端是否已停止。
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    async fn set_tdlib_parameters(&self) -> Result<(), TelegramError> {
        self.request(self.config.parameters()).await.map(|_| ())
    }

    /// 提交手机号，触发验证码发送。
    pub async fn set_authentication_phone_number(&self, phone: &str) -> Result<(), TelegramError> {
        self.request(json!({
            "@type": "setAuthenticationPhoneNumber",
            "phone_number": phone,
            "settings": null,
        }))
        .await
        .map(|_| ())
    }

    /// 提交登录验证码。
    pub async fn check_authentication_code(&self, code: &str) -> Result<(), TelegramError> {
        self.request(json!({
            "@type": "checkAuthenticationCode",
            "code": code,
        }))
        .await
        .map(|_| ())
    }

    /// 提交二步验证密码。
    pub async fn check_authentication_password(&self, password: &str) -> Result<(), TelegramError> {
        self.request(json!({
            "@type": "checkAuthenticationPassword",
            "password": password,
        }))
        .await
        .map(|_| ())
    }

    /// 重新发送验证码。
    ///
    /// TDLib 要求等待 `code_info.timeout` 秒之后才能调用，并会按 `next_type`
    /// 指定的方式重发（常见是从 Telegram 私信切到短信）。
    pub async fn resend_authentication_code(&self) -> Result<(), TelegramError> {
        self.request(json!({"@type": "resendAuthenticationCode"}))
            .await
            .map(|_| ())
    }

    /// 退出登录。
    pub async fn log_out(&self) -> Result<(), TelegramError> {
        self.request(json!({"@type": "logOut"})).await.map(|_| ())
    }

    /// 获取当前登录用户信息。
    pub async fn get_me(&self) -> Result<TelegramMe, TelegramError> {
        let response = self.request(json!({"@type": "getMe"})).await?;
        let id = response
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| TelegramError::Protocol("getMe 响应缺少 id".to_owned()))?;
        let first_name = response
            .get("first_name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let last_name = response
            .get("last_name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let username = response
            .get("usernames")
            .and_then(|usernames| usernames.get("active_usernames"))
            .and_then(Value::as_array)
            .and_then(|usernames| usernames.first())
            .and_then(Value::as_str)
            .map(str::to_owned);

        let display_name = [first_name, last_name]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        Ok(TelegramMe {
            id,
            display_name: if display_name.is_empty() {
                format!("用户 {id}")
            } else {
                display_name
            },
            username,
        })
    }

    /// 读取主会话列表及其基本信息。
    pub async fn get_chats(&self, limit: u32) -> Result<Vec<Chat>, TelegramError> {
        let response = self
            .request(json!({
                "@type": "getChats",
                "chat_list": null,
                "limit": i64::from(limit.clamp(1, 200)),
            }))
            .await?;
        let chat_ids = response
            .get("chat_ids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut chats = Vec::with_capacity(chat_ids.len());
        for chat_id in chat_ids {
            let Some(chat_id) = chat_id.as_i64() else {
                continue;
            };
            let chat = self
                .request(json!({"@type": "getChat", "chat_id": chat_id}))
                .await?;
            if let Some(chat) = parse_chat(&chat, self.config.account_id) {
                chats.push(chat);
            }
        }
        Ok(chats)
    }

    /// 读取会话最近的历史消息（TDLib 顺序为从新到旧）。
    pub async fn get_chat_history(
        &self,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, TelegramError> {
        let response = self
            .request(json!({
                "@type": "getChatHistory",
                "chat_id": chat_id.0,
                "from_message_id": 0,
                "offset": 0,
                "limit": i64::from(limit.clamp(1, 100)),
                "only_local": false,
            }))
            .await?;
        let messages = response
            .get("messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(messages
            .iter()
            .filter_map(|message| parse_message(message, self.config.account_id))
            .collect())
    }

    /// 发送文本消息，返回 TDLib 生成的消息对象。
    pub async fn send_text_message(
        &self,
        chat_id: ChatId,
        text: &str,
    ) -> Result<Message, TelegramError> {
        let response = self
            .request(json!({
                "@type": "sendMessage",
                "chat_id": chat_id.0,
                "topic_id": null,
                "reply_to": null,
                "options": null,
                "reply_markup": null,
                "input_message_content": {
                    "@type": "inputMessageText",
                    "text": {
                        "@type": "formattedText",
                        "text": text,
                        "entities": []
                    },
                    "link_preview_options": null,
                    "clear_draft": false
                }
            }))
            .await?;

        parse_message(&response, self.config.account_id)
            .ok_or_else(|| TelegramError::Protocol("sendMessage 响应无法解析为消息".to_owned()))
    }

    /// 关闭客户端：先让 TDLib 落盘，再停止接收线程并销毁句柄。
    pub async fn close(&self) {
        let _ = self
            .request_with_timeout(json!({"@type": "close"}), Duration::from_secs(3))
            .await;
        self.closed.store(true, Ordering::SeqCst);
        self.stop_receiver().await;
        self.inner.close();
    }

    async fn stop_receiver(&self) {
        let handle = self.receiver_guard().take();
        if let Some(handle) = handle {
            let _ = tokio::task::spawn_blocking(move || handle.join()).await;
        }
    }

    async fn request(&self, request: Value) -> Result<Value, TelegramError> {
        self.request_with_timeout(request, DEFAULT_REQUEST_TIMEOUT)
            .await
    }

    async fn request_with_timeout(
        &self,
        mut request: Value,
        timeout: Duration,
    ) -> Result<Value, TelegramError> {
        let extra = Uuid::new_v4().to_string();
        let Value::Object(map) = &mut request else {
            return Err(TelegramError::Protocol("请求必须是 JSON 对象".to_owned()));
        };
        map.insert("@extra".to_owned(), Value::String(extra.clone()));

        let (sender, receiver) = oneshot::channel();
        self.pending_guard().insert(extra.clone(), sender);

        if let Err(error) = self.inner.send(&request.to_string()) {
            self.pending_guard().remove(&extra);
            return Err(error);
        }

        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(value)) => {
                if value.get("@type").and_then(Value::as_str) == Some("error") {
                    let code = value
                        .get("code")
                        .and_then(Value::as_i64)
                        .unwrap_or_default()
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
                    let message = value
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("未知 TDLib 错误");
                    Err(TelegramError::Request {
                        code: code as i32,
                        message: message.to_owned(),
                    })
                } else {
                    Ok(value)
                }
            }
            Ok(Err(_)) => Err(TelegramError::NotConnected("响应通道已关闭".to_owned())),
            Err(_) => {
                self.pending_guard().remove(&extra);
                Err(TelegramError::Timeout)
            }
        }
    }

    fn pending_guard(&self) -> MutexGuard<'_, HashMap<String, oneshot::Sender<Value>>> {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn receiver_guard(&self) -> MutexGuard<'_, Option<JoinHandle<()>>> {
        self.receiver
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn receive_loop(client: Arc<TdlibClient>) {
    while !client.closed.load(Ordering::SeqCst) {
        let Some(raw) = client.inner.receive(0.5) else {
            continue;
        };

        let value: Value = match serde_json::from_str(&raw) {
            Ok(value) => value,
            Err(error) => {
                warn!(%error, "无法解析 TDLib 输出");
                continue;
            }
        };

        if let Some(extra) = value.get("@extra").and_then(Value::as_str)
            && let Some(sender) = client.pending_guard().remove(extra)
        {
            let _ = sender.send(value);
            continue;
        }

        if let Some(update) = parse_update(&value, client.config.account_id) {
            let _ = client.updates.send(update);
        } else if let Some(kind) = value.get("@type").and_then(Value::as_str) {
            debug!(kind, "忽略未处理的 TDLib 更新");
        }
    }
}

fn parse_update(value: &Value, account_id: AccountId) -> Option<TdlibUpdate> {
    match value.get("@type").and_then(Value::as_str)? {
        "updateAuthorizationState" => {
            let state = value.get("authorization_state")?;
            // 定位登录问题时的关键线索：code_info.type 决定验证码走短信、站内信还是电话。
            debug!(state = %state, "收到授权状态更新");
            parse_authorization_state(state).map(|parsed| TdlibUpdate::AuthorizationState {
                state: parsed.state,
                hint: parsed.hint,
                code: parsed.code,
            })
        }
        "updateConnectionState" => {
            let kind = value
                .get("state")
                .and_then(|state| state.get("@type"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            Some(TdlibUpdate::ConnectionState {
                state: parse_connection_state(kind),
            })
        }
        "updateNewMessage" => {
            let message = value.get("message")?;
            parse_message(message, account_id).map(|message| TdlibUpdate::NewMessage { message })
        }
        _ => None,
    }
}

/// 解析后的授权状态：状态枚举 + 用户提示 + 验证码投递信息。
struct ParsedAuthState {
    state: AuthorizationState,
    hint: Option<String>,
    code: Option<AuthCodeInfo>,
}

fn parse_authorization_state(state: &Value) -> Option<ParsedAuthState> {
    let kind = state.get("@type").and_then(Value::as_str)?;
    let code = if kind == "authorizationStateWaitCode" {
        state.get("code_info").and_then(parse_code_info)
    } else {
        None
    };
    let hint = match kind {
        "authorizationStateWaitCode" => code.as_ref().map(|info| info.label.clone()),
        "authorizationStateWaitPassword" => state
            .get("password_hint")
            .and_then(Value::as_str)
            .filter(|hint| !hint.is_empty())
            .map(str::to_owned),
        _ => None,
    };

    let state = match kind {
        "authorizationStateClosed" | "authorizationStateClosing" => AuthorizationState::Closed,
        "authorizationStateLoggingOut" => AuthorizationState::LoggingOut,
        "authorizationStateReady" => AuthorizationState::Ready,
        "authorizationStateWaitTdlibParameters" => AuthorizationState::WaitTdlibParameters,
        "authorizationStateWaitPhoneNumber" => AuthorizationState::WaitPhoneNumber,
        "authorizationStateWaitCode" => AuthorizationState::WaitCode,
        "authorizationStateWaitPassword" => AuthorizationState::WaitPassword,
        _ => AuthorizationState::Unsupported,
    };

    Some(ParsedAuthState { state, hint, code })
}

fn parse_code_info(info: &Value) -> Option<AuthCodeInfo> {
    let code_type = info.get("type")?;
    let kind = code_type.get("@type").and_then(Value::as_str)?;
    let length = code_type
        .get("length")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok());
    let next_label = info
        .get("next_type")
        .and_then(|next| next.get("@type"))
        .and_then(Value::as_str)
        .map(|next| code_delivery_label(next).to_owned());

    Some(AuthCodeInfo {
        label: code_delivery_label(kind).to_owned(),
        next_label,
        timeout_seconds: info
            .get("timeout")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        length,
    })
}

fn parse_connection_state(kind: &str) -> ConnectionState {
    match kind {
        "connectionStateReady" => ConnectionState::Ready,
        "connectionStateConnecting"
        | "connectionStateConnectingToProxy"
        | "connectionStateUpdating" => ConnectionState::Connecting,
        _ => ConnectionState::Disconnected,
    }
}

fn code_delivery_label(code_type: &str) -> &'static str {
    match code_type {
        "authenticationCodeTypeSms"
        | "authenticationCodeTypeSmsWord"
        | "authenticationCodeTypeSmsPhrase" => "短信验证码",
        "authenticationCodeTypeTelegramMessage" => {
            "Telegram 私信（在已登录客户端的「Telegram」服务会话里）"
        }
        "authenticationCodeTypeCall" => "语音电话",
        "authenticationCodeTypeFlashCall" => "闪信电话",
        "authenticationCodeTypeMissedCall" => "未接来电",
        "authenticationCodeTypeEmailAddress" | "authenticationCodeTypeEmailCode" => "邮件验证码",
        _ => "验证码",
    }
}

fn parse_chat(chat: &Value, account_id: AccountId) -> Option<Chat> {
    let id = chat.get("id").and_then(Value::as_i64)?;
    let chat_type = chat.get("type")?;
    let raw_kind = chat_type.get("@type").and_then(Value::as_str)?;

    let kind = match raw_kind {
        "chatTypePrivate" | "chatTypeSecret" => ChatKind::Private,
        "chatTypeBasicGroup" => ChatKind::Group,
        "chatTypeSupergroup" => {
            if chat_type
                .get("is_channel")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                ChatKind::Channel
            } else {
                ChatKind::Supergroup
            }
        }
        _ => ChatKind::Unknown,
    };

    let unread_count = chat
        .get("unread_count")
        .and_then(Value::as_i64)
        .and_then(|count| u32::try_from(count).ok())
        .unwrap_or_default();
    let pinned = chat
        .get("is_pinned")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let archived = chat
        .get("chat_lists")
        .and_then(Value::as_array)
        .map(|lists| {
            lists
                .iter()
                .any(|list| list.get("@type").and_then(Value::as_str) == Some("chatListArchive"))
        })
        .unwrap_or(false);
    let updated_at = chat
        .get("last_message")
        .and_then(|message| message.get("date"))
        .and_then(Value::as_i64)
        .and_then(|date| OffsetDateTime::from_unix_timestamp(date).ok())
        .unwrap_or_else(OffsetDateTime::now_utc);

    Some(Chat {
        id: ChatId(id),
        account_id,
        kind,
        raw_kind: raw_kind.to_owned(),
        title: chat
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("未命名会话")
            .to_owned(),
        username: None,
        unread_count,
        pinned,
        archived,
        updated_at,
    })
}

fn parse_message(message: &Value, account_id: AccountId) -> Option<Message> {
    let id = message.get("id").and_then(Value::as_i64)?;
    let chat_id = message.get("chat_id").and_then(Value::as_i64)?;
    let date = message.get("date").and_then(Value::as_i64)?;
    let sender_id = message
        .get("sender_id")
        .and_then(|sender| sender.get("user_id"))
        .and_then(Value::as_i64)
        .map(UserId);
    let content = message.get("content")?;

    Some(Message::new(
        MessageId(id),
        ChatId(chat_id),
        account_id,
        sender_id,
        message_kind(content),
        message_text(content),
        OffsetDateTime::from_unix_timestamp(date).ok()?,
    ))
}

fn message_kind(content: &Value) -> MessageKind {
    match content.get("@type").and_then(Value::as_str) {
        Some("messageText") => MessageKind::Text,
        Some("messagePhoto") => MessageKind::Photo,
        Some("messageVideo") => MessageKind::Video,
        Some("messageDocument") => MessageKind::File,
        Some("messageAudio") => MessageKind::Audio,
        Some("messageVoiceNote") => MessageKind::Voice,
        Some("messageAnimation") => MessageKind::Animation,
        Some("messageSticker") => MessageKind::Sticker,
        Some("messageContact") => MessageKind::Contact,
        Some("messageLocation" | "messageVenue") => MessageKind::Location,
        Some("messagePoll") => MessageKind::Poll,
        Some(
            "messageBasicGroupChatCreate"
            | "messageChatAddMembers"
            | "messageChatJoinByLink"
            | "messageChatDeleteMember",
        ) => MessageKind::Service,
        _ => MessageKind::Other,
    }
}

fn message_text(content: &Value) -> Option<String> {
    let text = if content.get("@type").and_then(Value::as_str) == Some("messageText") {
        content.get("text")
    } else {
        content.get("caption")
    };
    text?.get("text")?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> AccountId {
        AccountId::new()
    }

    #[test]
    fn parses_wait_code_state_with_delivery_hint() {
        let state = json!({
            "@type": "authorizationStateWaitCode",
            "code_info": {
                "phone_number": "+10000000000",
                "type": { "@type": "authenticationCodeTypeSms" }
            }
        });

        let parsed = parse_authorization_state(&state).expect("状态应可解析");

        assert_eq!(parsed.state, AuthorizationState::WaitCode);
        assert_eq!(parsed.hint.as_deref(), Some("短信验证码"));
    }

    #[test]
    fn parses_wait_code_state_with_telegram_message_hint() {
        let state = json!({
            "@type": "authorizationStateWaitCode",
            "code_info": {
                "phone_number": "+8613800000000",
                "type": { "@type": "authenticationCodeTypeTelegramMessage", "length": 5 },
                "next_type": { "@type": "authenticationCodeTypeSms", "length": 5 },
                "timeout": 60
            }
        });

        let parsed = parse_authorization_state(&state).expect("状态应可解析");

        assert_eq!(parsed.state, AuthorizationState::WaitCode);
        assert_eq!(
            parsed.hint.as_deref(),
            Some("Telegram 私信（在已登录客户端的「Telegram」服务会话里）")
        );
        let code = parsed.code.expect("应解析出验证码投递信息");
        assert_eq!(code.length, Some(5));
        assert_eq!(code.timeout_seconds, 60);
        assert_eq!(code.next_label.as_deref(), Some("短信验证码"));
    }

    #[test]
    fn parses_wait_code_state_without_next_type() {
        let state = json!({
            "@type": "authorizationStateWaitCode",
            "code_info": {
                "phone_number": "+8613800000000",
                "type": { "@type": "authenticationCodeTypeSms", "length": 5 },
                "next_type": null,
                "timeout": 0
            }
        });

        let parsed = parse_authorization_state(&state).expect("状态应可解析");
        let code = parsed.code.expect("应解析出验证码投递信息");

        assert_eq!(code.label, "短信验证码");
        assert!(code.next_label.is_none());
        assert_eq!(code.timeout_seconds, 0);
    }

    #[test]
    fn parses_wait_password_hint() {
        let state = json!({
            "@type": "authorizationStateWaitPassword",
            "password_hint": "生日",
            "has_recovery_email_address": true
        });

        let parsed = parse_authorization_state(&state).expect("状态应可解析");

        assert_eq!(parsed.state, AuthorizationState::WaitPassword);
        assert_eq!(parsed.hint.as_deref(), Some("生日"));
        assert!(parsed.code.is_none());
    }

    #[test]
    fn maps_chat_kinds_and_flags() {
        let channel = json!({
            "id": -1001234567890_i64,
            "type": {
                "@type": "chatTypeSupergroup",
                "supergroup_id": 1234567890_i64,
                "is_channel": true
            },
            "title": "技术频道",
            "unread_count": 5,
            "is_pinned": true,
            "chat_lists": [{ "@type": "chatListArchive" }],
            "last_message": { "date": 1_700_000_000 }
        });
        let chat = parse_chat(&channel, account()).expect("频道应可解析");
        assert_eq!(chat.kind, ChatKind::Channel);
        assert_eq!(chat.raw_kind, "chatTypeSupergroup");
        assert!(chat.archived);
        assert!(chat.pinned);
        assert_eq!(chat.unread_count, 5);

        let private = json!({
            "id": 42,
            "type": { "@type": "chatTypePrivate", "user_id": 99 },
            "title": "好友",
            "chat_lists": [{ "@type": "chatListMain" }]
        });
        let chat = parse_chat(&private, account()).expect("私聊应可解析");
        assert_eq!(chat.kind, ChatKind::Private);
        assert!(!chat.archived);
    }

    #[test]
    fn maps_text_and_media_messages() {
        let text = json!({
            "id": 10,
            "chat_id": -100,
            "date": 1_700_000_000,
            "sender_id": { "@type": "messageSenderUser", "user_id": 42 },
            "content": {
                "@type": "messageText",
                "text": { "text": "你好" }
            }
        });
        let message = parse_message(&text, account()).expect("文本消息应可解析");
        assert_eq!(message.kind, MessageKind::Text);
        assert_eq!(message.text.as_deref(), Some("你好"));
        assert_eq!(message.sender_id, Some(UserId(42)));

        let photo = json!({
            "id": 11,
            "chat_id": -100,
            "date": 1_700_000_001,
            "content": {
                "@type": "messagePhoto",
                "caption": { "text": "照片说明" }
            }
        });
        let message = parse_message(&photo, account()).expect("图片消息应可解析");
        assert_eq!(message.kind, MessageKind::Photo);
        assert_eq!(message.text.as_deref(), Some("照片说明"));
    }

    #[test]
    fn maps_connection_states() {
        assert_eq!(
            parse_connection_state("connectionStateReady"),
            ConnectionState::Ready
        );
        assert_eq!(
            parse_connection_state("connectionStateConnecting"),
            ConnectionState::Connecting
        );
        assert_eq!(
            parse_connection_state("connectionStateWaitingForNetwork"),
            ConnectionState::Disconnected
        );
    }

    #[test]
    fn parses_update_new_message() {
        let update = json!({
            "@type": "updateNewMessage",
            "message": {
                "id": 7,
                "chat_id": -200,
                "date": 1_700_000_000,
                "content": { "@type": "messageText", "text": { "text": "hi" } }
            }
        });

        let parsed = parse_update(&update, account()).expect("更新应可解析");
        assert!(matches!(parsed, TdlibUpdate::NewMessage { .. }));
    }
}
