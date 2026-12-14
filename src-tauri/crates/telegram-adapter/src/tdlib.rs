//! TDLib 客户端：请求/响应关联、更新接收与授权状态解析。
//!
//! 每个账号一个客户端；唯一的接收线程按到达顺序读取 TDLib 输出（架构 5.3），
//! 请求通过 `@extra` 与响应关联，更新通过广播通道交给上层 Dispatcher。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use teledesk_domain::{
    AccountId, Chat, ChatId, ChatKind, Contact, Message, MessageEntity, MessageEntityKind,
    MessageId, MessageKind, MessageMedia, UserId,
};
use time::OffsetDateTime;
use tokio::sync::{broadcast, oneshot};
use tracing::{debug, warn};
use uuid::Uuid;

use crate::tdjson::{TdjsonClient, TdjsonLibrary};
use crate::{AuthorizationState, ConnectionState, TelegramError};

const EVENT_CHANNEL_CAPACITY: usize = 512;
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// 认证类请求（提交手机号 / 验证码 / 密码）的超时：跨境网络下 30 秒偏紧。
const AUTH_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// 代理类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TdlibProxyKind {
    /// HTTP 代理（支持 CONNECT 隧道）。
    Http,
    /// SOCKS5 代理。
    Socks5,
}

/// TDLib 代理设置，通过 `addProxy` 交给 TDLib。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TdlibProxy {
    /// 代理类型。
    pub kind: TdlibProxyKind,
    /// 代理服务器地址。
    pub server: String,
    /// 代理端口。
    pub port: u16,
    /// 用户名。
    pub username: String,
    /// 密码。
    pub password: String,
}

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
    /// 代理；`None` 表示直连。
    pub proxy: Option<TdlibProxy>,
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
            proxy: None,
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

/// 构造 TDLib 的 `ProxyType` JSON。
fn proxy_type_value(proxy: &TdlibProxy) -> Value {
    match proxy.kind {
        TdlibProxyKind::Socks5 => json!({
            "@type": "proxyTypeSocks5",
            "username": proxy.username,
            "password": proxy.password,
        }),
        TdlibProxyKind::Http => json!({
            "@type": "proxyTypeHttp",
            "username": proxy.username,
            "password": proxy.password,
            "http_only": false,
        }),
    }
}

/// 构造 `addProxy` 请求。
///
/// TDLib 1.8.70 起使用对象式参数（`proxy` + `enable` + `comment`）；
/// 旧版的扁平 `server` / `port` / `type` 会被当作空代理拒绝。
fn add_proxy_request(proxy: &TdlibProxy) -> Value {
    json!({
        "@type": "addProxy",
        "proxy": {
            "@type": "proxy",
            "server": proxy.server,
            "port": proxy.port,
            "type": proxy_type_value(proxy),
        },
        "enable": true,
        "comment": "",
    })
}

/// 一次转发操作返回的目标消息引用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardedMessage {
    /// 目标消息标识。消息仍在发送中时这是 TDLib 的本地 ID。
    pub message_id: MessageId,
    /// 是否仍在发送中；真正发送成功后 ID 会变化。
    pub pending: bool,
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
        /// 已映射为领域模型的消息；装箱以缩小更新枚举的体积。
        message: Box<Message>,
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
    /// 发送成功后的本地消息 ID → 服务端消息 ID 映射。
    sent_ids: Arc<Mutex<HashMap<(i64, i64), i64>>>,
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
            sent_ids: Arc::new(Mutex::new(HashMap::new())),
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
        if let Some(proxy) = &client.config.proxy
            && let Err(error) = client.apply_proxy(proxy).await
        {
            // 代理不可用时保留直连机会，不阻断登录流程。
            tracing::warn!(proxy = %proxy.server, port = proxy.port, %error, "设置 TDLib 代理失败");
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

    /// 通过 `addProxy` 启用代理；TDLib 会立即按新代理重连。
    async fn apply_proxy(&self, proxy: &TdlibProxy) -> Result<(), TelegramError> {
        self.request(add_proxy_request(proxy)).await?;
        tracing::info!(server = %proxy.server, port = proxy.port, "已启用 TDLib 代理");
        Ok(())
    }

    /// 提交手机号，触发验证码发送。
    pub async fn set_authentication_phone_number(&self, phone: &str) -> Result<(), TelegramError> {
        self.request_with_timeout(
            json!({
                "@type": "setAuthenticationPhoneNumber",
                "phone_number": phone,
                "settings": null,
            }),
            AUTH_REQUEST_TIMEOUT,
        )
        .await
        .map(|_| ())
    }

    /// 提交登录验证码。
    pub async fn check_authentication_code(&self, code: &str) -> Result<(), TelegramError> {
        self.request_with_timeout(
            json!({
                "@type": "checkAuthenticationCode",
                "code": code,
            }),
            AUTH_REQUEST_TIMEOUT,
        )
        .await
        .map(|_| ())
    }

    /// 提交二步验证密码。
    pub async fn check_authentication_password(&self, password: &str) -> Result<(), TelegramError> {
        self.request_with_timeout(
            json!({
                "@type": "checkAuthenticationPassword",
                "password": password,
            }),
            AUTH_REQUEST_TIMEOUT,
        )
        .await
        .map(|_| ())
    }

    /// 重新发送验证码。
    ///
    /// TDLib 要求等待 `code_info.timeout` 秒之后才能调用，并会按 `next_type`
    /// 指定的方式重发（常见是从 Telegram 私信切到短信）。
    pub async fn resend_authentication_code(&self) -> Result<(), TelegramError> {
        self.request_with_timeout(
            json!({"@type": "resendAuthenticationCode"}),
            AUTH_REQUEST_TIMEOUT,
        )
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

    /// 读取会话历史消息（TDLib 顺序为从新到旧）。
    ///
    /// `from_message_id` 为 0 时取最近消息；否则从该消息往前取，用于翻页。
    pub async fn get_chat_history(
        &self,
        chat_id: ChatId,
        limit: u32,
        from_message_id: i64,
    ) -> Result<Vec<Message>, TelegramError> {
        let response = self
            .request(json!({
                "@type": "getChatHistory",
                "chat_id": chat_id.0,
                "from_message_id": from_message_id,
                "offset": if from_message_id == 0 { 0 } else { -1 },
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

    /// 读取会话详情：`getChat` 不含简介与成员数，群组/频道再补一次 full info。
    pub async fn get_chat_detail(&self, chat_id: ChatId) -> Result<Chat, TelegramError> {
        let chat = self
            .request(json!({"@type": "getChat", "chat_id": chat_id.0}))
            .await?;
        let mut detail = parse_chat(&chat, self.config.account_id)
            .ok_or_else(|| TelegramError::Protocol("getChat 响应无法解析为会话".to_owned()))?;

        match chat
            .get("type")
            .and_then(|kind| kind.get("@type"))
            .and_then(Value::as_str)
        {
            Some("chatTypeSupergroup") => {
                if let Some(supergroup_id) =
                    nested(&chat, &["type", "supergroup_id"]).and_then(Value::as_i64)
                {
                    match self
                        .request(json!({
                            "@type": "getSupergroupFullInfo",
                            "supergroup_id": supergroup_id,
                        }))
                        .await
                    {
                        Ok(full) => {
                            detail.description = full
                                .get("description")
                                .and_then(Value::as_str)
                                .filter(|text| !text.is_empty())
                                .map(str::to_owned);
                            detail.member_count = full
                                .get("member_count")
                                .and_then(Value::as_i64)
                                .and_then(|count| u32::try_from(count).ok());
                        }
                        // 部分受限群组不允许读取 full info，详情仍可展示基础字段。
                        Err(error) => debug!(chat_id = chat_id.0, %error, "读取超级群组详情失败"),
                    }
                }
            }
            Some("chatTypeBasicGroup") => {
                if let Some(basic_group_id) =
                    nested(&chat, &["type", "basic_group_id"]).and_then(Value::as_i64)
                {
                    match self
                        .request(json!({
                            "@type": "getBasicGroupFullInfo",
                            "basic_group_id": basic_group_id,
                        }))
                        .await
                    {
                        Ok(full) => {
                            detail.description = full
                                .get("description")
                                .and_then(Value::as_str)
                                .filter(|text| !text.is_empty())
                                .map(str::to_owned);
                            detail.member_count = full
                                .get("members")
                                .and_then(Value::as_array)
                                .map(|members| members.len() as u32);
                        }
                        Err(error) => debug!(chat_id = chat_id.0, %error, "读取群组详情失败"),
                    }
                }
            }
            _ => {}
        }

        Ok(detail)
    }

    /// 读取联系人列表。TDLib 只返回用户 ID，需逐个取用户资料。
    pub async fn get_contacts(&self, limit: u32) -> Result<Vec<Contact>, TelegramError> {
        let response = self.request(json!({"@type": "getContacts"})).await?;
        let user_ids = response
            .get("user_ids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut contacts = Vec::new();
        for user_id in user_ids
            .iter()
            .filter_map(Value::as_i64)
            .take(limit.clamp(1, 500) as usize)
        {
            let user = self
                .request(json!({"@type": "getUser", "user_id": user_id}))
                .await?;
            if let Some(contact) = parse_contact(&user, self.config.account_id) {
                contacts.push(contact);
            }
        }
        Ok(contacts)
    }

    /// 在会话内按关键词搜索消息（服务端全量搜索，不局限于本地索引）。
    pub async fn search_chat_messages(
        &self,
        chat_id: ChatId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Message>, TelegramError> {
        let response = self
            .request(json!({
                "@type": "searchChatMessages",
                "chat_id": chat_id.0,
                "query": query,
                "sender_id": null,
                "from_message_id": 0,
                "offset": 0,
                "limit": i64::from(limit.clamp(1, 100)),
                "filter": null,
                "topic_id": null,
            }))
            .await?;
        Ok(response
            .get("messages")
            .and_then(Value::as_array)
            .map(|messages| {
                messages
                    .iter()
                    .filter_map(|message| parse_message(message, self.config.account_id))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// 在全部会话中搜索消息（服务端搜索）。
    pub async fn search_messages(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Message>, TelegramError> {
        let response = self
            .request(json!({
                "@type": "searchMessages",
                "chat_list": null,
                "query": query,
                "offset": 0,
                "limit": i64::from(limit.clamp(1, 100)),
                "filter": null,
                "min_date": 0,
                "max_date": 0,
            }))
            .await?;
        Ok(response
            .get("messages")
            .and_then(Value::as_array)
            .map(|messages| {
                messages
                    .iter()
                    .filter_map(|message| parse_message(message, self.config.account_id))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// 同步下载文件并返回本地路径；用于缩略图预览。
    pub async fn download_file(&self, file_id: i64) -> Result<String, TelegramError> {
        let file = self
            .request_with_timeout(
                json!({
                    "@type": "downloadFile",
                    "file_id": file_id,
                    "priority": 32,
                    "offset": 0,
                    "limit": 0,
                    "synchronous": true,
                }),
                Duration::from_secs(120),
            )
            .await?;
        let path = nested(&file, &["local", "path"])
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .ok_or_else(|| TelegramError::Protocol("文件下载完成但本地路径为空".to_owned()))?;
        Ok(path.to_owned())
    }

    /// 转发一组消息到目标会话。
    ///
    /// 相册必须把同组的多个消息 ID 放在同一次 `forwardMessages` 请求中，
    /// 否则 Telegram 会把它们拆成多条独立消息。
    ///
    /// `send_copy` 为 true 时按「复制内容后重新发送」处理：不保留转发来源，
    /// 但媒体仍由 Telegram 复制，不会重新上传。`false` 为原生转发。
    pub async fn forward_messages(
        &self,
        target_chat_id: ChatId,
        source_chat_id: ChatId,
        message_ids: &[MessageId],
        send_copy: bool,
    ) -> Result<Vec<Option<ForwardedMessage>>, TelegramError> {
        if message_ids.is_empty() {
            return Ok(Vec::new());
        }
        let response = self
            .request(json!({
                "@type": "forwardMessages",
                "chat_id": target_chat_id.0,
                "from_chat_id": source_chat_id.0,
                "message_ids": message_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
                "options": null,
                "send_copy": send_copy,
                "remove_caption": false,
            }))
            .await?;

        // TDLib 按 message_ids 的顺序返回；无法转发的项为 null，保留占位以便
        // 调用方把源消息与目标消息一一对应。新消息可能仍处于 pending 状态，
        // 此时的 message_id 是本地 ID，等服务端确认后才能编辑。
        Ok(response
            .get("messages")
            .and_then(Value::as_array)
            .map(|messages| {
                messages
                    .iter()
                    .map(|message| {
                        if message.is_null() {
                            return None;
                        }
                        let message_id = message.get("id").and_then(json_i64)?;
                        let pending = message
                            .get("sending_state")
                            .is_some_and(|state| !state.is_null());
                        Some(ForwardedMessage {
                            message_id: MessageId(message_id),
                            pending,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// 等待 TDLib 把本地消息 ID 映射为服务端消息 ID。
    ///
    /// 转发/发送请求返回时消息可能仍是 pending；服务端确认后会发
    /// `updateMessageSendSucceeded`，其中包含本地旧 ID 与真实新 ID。
    pub async fn resolve_message_id(
        &self,
        chat_id: ChatId,
        local_id: MessageId,
        timeout: Duration,
    ) -> MessageId {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(real_id) = self
                .sent_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&(chat_id.0, local_id.0))
            {
                return MessageId(real_id);
            }
            if Instant::now() >= deadline || self.is_closed() {
                return local_id;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// 记录 `updateMessageSendSucceeded` 的 ID 映射。
    fn record_sent_message(&self, update: &Value) {
        let Some(message) = update.get("message") else {
            return;
        };
        let Some(old_id) = update.get("old_message_id").and_then(json_i64) else {
            return;
        };
        let Some(chat_id) = message.get("chat_id").and_then(json_i64) else {
            return;
        };
        let Some(new_id) = message.get("id").and_then(json_i64) else {
            return;
        };
        let mut map = self
            .sent_ids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if map.len() >= 1024 {
            map.clear();
        }
        map.insert((chat_id, old_id), new_id);
    }

    /// 编辑文本消息的内容。
    pub async fn edit_message_text(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        text: &str,
        entities: &[MessageEntity],
    ) -> Result<(), TelegramError> {
        self.request(json!({
            "@type": "editMessageText",
            "chat_id": chat_id.0,
            "message_id": message_id.0,
            "reply_markup": null,
            "input_message_content": {
                "@type": "inputMessageText",
                "text": {
                    "@type": "formattedText",
                    "text": text,
                    "entities": format_entities(entities),
                },
                "link_preview_options": null,
                "clear_draft": false,
            },
        }))
        .await?;
        Ok(())
    }

    /// 编辑媒体消息的说明文字（相册中的一项）。
    pub async fn edit_message_caption(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        caption: &str,
        entities: &[MessageEntity],
    ) -> Result<(), TelegramError> {
        let caption_value = if caption.is_empty() && entities.is_empty() {
            // TDLib 约定：caption 传 null 表示移除说明文字。
            Value::Null
        } else {
            json!({
                "@type": "formattedText",
                "text": caption,
                "entities": format_entities(entities),
            })
        };
        self.request(json!({
            "@type": "editMessageCaption",
            "chat_id": chat_id.0,
            "message_id": message_id.0,
            "reply_markup": null,
            "caption": caption_value,
            "show_caption_above_media": false,
        }))
        .await?;
        Ok(())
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

        if value.get("@type").and_then(Value::as_str) == Some("updateMessageSendSucceeded") {
            client.record_sent_message(&value);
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
            parse_message(message, account_id).map(|message| TdlibUpdate::NewMessage {
                message: Box::new(message),
            })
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
        description: None,
        member_count: None,
        updated_at,
    })
}

fn parse_contact(user: &Value, account_id: AccountId) -> Option<Contact> {
    let user_id = user.get("id").and_then(Value::as_i64)?;
    if user
        .get("type")
        .and_then(|kind| kind.get("@type"))
        .and_then(Value::as_str)
        == Some("userTypeDeleted")
    {
        return None;
    }

    let usernames = user.get("usernames");
    let username = usernames
        .and_then(|names| names.get("editable_username"))
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            usernames
                .and_then(|names| names.get("active_usernames"))
                .and_then(Value::as_array)
                .and_then(|names| names.first())
                .and_then(Value::as_str)
        })
        .or_else(|| user.get("username").and_then(Value::as_str))
        .map(str::to_owned);

    Some(Contact {
        account_id,
        user_id: UserId(user_id),
        first_name: user
            .get("first_name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        last_name: user
            .get("last_name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        username,
        phone: user
            .get("phone_number")
            .and_then(Value::as_str)
            .filter(|phone| !phone.is_empty())
            .map(str::to_owned),
        note: None,
        local_tags: Vec::new(),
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
    let formatted = message_formatted(content);

    let mut parsed = Message::new(
        MessageId(id),
        ChatId(chat_id),
        account_id,
        sender_id,
        message_kind(content),
        formatted.and_then(formatted_text_value),
        OffsetDateTime::from_unix_timestamp(date).ok()?,
    );
    parsed.entities = formatted.map(parse_entities).unwrap_or_default();
    parsed.media = parse_media(content);
    // TDLib 会把超出 JavaScript 安全整数范围的 int64 序列化成字符串，
    // 相册 ID 正是这种随机 64 位值，必须同时接受数字与字符串。
    parsed.media_album_id = message
        .get("media_album_id")
        .and_then(json_i64)
        .unwrap_or_default();
    Some(parsed)
}

/// 媒体消息的展示元数据；非媒体消息返回 `None`。
fn parse_media(content: &Value) -> Option<MessageMedia> {
    let mut media = MessageMedia::default();

    match content.get("@type").and_then(Value::as_str)? {
        "messagePhoto" => {
            let sizes = nested(content, &["photo", "sizes"]).and_then(Value::as_array)?;
            let width = |size: &&Value| size.get("width").and_then(Value::as_i64).unwrap_or(0);
            if let Some(largest) = sizes.iter().max_by_key(width) {
                media.file_id = nested(largest, &["photo", "id"]).and_then(Value::as_i64);
                media.width = largest
                    .get("width")
                    .and_then(Value::as_i64)
                    .and_then(|value| u32::try_from(value).ok());
                media.height = largest
                    .get("height")
                    .and_then(Value::as_i64)
                    .and_then(|value| u32::try_from(value).ok());
            }
            // 预览取不小于 320px 的最小尺寸，避免直接加载原图。
            let preview = sizes
                .iter()
                .filter(|size| width(size) >= 320)
                .min_by_key(|size| width(size))
                .or_else(|| sizes.iter().min_by_key(|size| width(size)));
            media.thumbnail_file_id =
                preview.and_then(|size| nested(size, &["photo", "id"]).and_then(Value::as_i64));
        }
        "messageVideo" => {
            let video = content.get("video")?;
            media.file_id = nested(video, &["video", "id"]).and_then(Value::as_i64);
            media.thumbnail_file_id =
                nested(video, &["thumbnail", "file", "id"]).and_then(Value::as_i64);
            media.file_name = content_text(video, "file_name");
            media.mime_type = content_text(video, "mime_type");
            media.duration_seconds = duration_seconds(video.get("duration"));
            media.width = dimension(video.get("width"));
            media.height = dimension(video.get("height"));
        }
        "messageVideoNote" => {
            let note = content.get("video_note")?;
            media.file_id = nested(note, &["video", "id"]).and_then(Value::as_i64);
            media.thumbnail_file_id =
                nested(note, &["thumbnail", "file", "id"]).and_then(Value::as_i64);
            media.duration_seconds = duration_seconds(note.get("duration"));
            // videoNote 使用 `length` 表示正方形边长。
            media.width = dimension(note.get("length"));
            media.height = media.width;
        }
        "messageDocument" => {
            let document = content.get("document")?;
            media.file_id = nested(document, &["document", "id"]).and_then(Value::as_i64);
            media.size = nested(document, &["document", "size"])
                .and_then(Value::as_u64)
                .filter(|size| *size > 0);
            media.thumbnail_file_id =
                nested(document, &["thumbnail", "file", "id"]).and_then(Value::as_i64);
            media.file_name = content_text(document, "file_name");
            media.mime_type = content_text(document, "mime_type");
        }
        "messageAudio" => {
            let audio = content.get("audio")?;
            media.file_id = nested(audio, &["audio", "id"]).and_then(Value::as_i64);
            media.size = nested(audio, &["audio", "size"])
                .and_then(Value::as_u64)
                .filter(|size| *size > 0);
            media.file_name = content_text(audio, "file_name");
            media.mime_type = content_text(audio, "mime_type");
            media.title = content_text(audio, "title");
            media.performer = content_text(audio, "performer");
            media.duration_seconds = duration_seconds(audio.get("duration"));
        }
        "messageVoiceNote" => {
            let voice = content.get("voice_note")?;
            media.file_id = nested(voice, &["voice", "id"]).and_then(Value::as_i64);
            media.size = nested(voice, &["voice", "size"])
                .and_then(Value::as_u64)
                .filter(|size| *size > 0);
            media.mime_type = content_text(voice, "mime_type");
            media.duration_seconds = duration_seconds(voice.get("duration"));
        }
        "messageAnimation" => {
            let animation = content.get("animation")?;
            media.file_id = nested(animation, &["animation", "id"]).and_then(Value::as_i64);
            media.thumbnail_file_id =
                nested(animation, &["thumbnail", "file", "id"]).and_then(Value::as_i64);
            media.file_name = content_text(animation, "file_name");
            media.mime_type = content_text(animation, "mime_type");
            media.duration_seconds = duration_seconds(animation.get("duration"));
            media.width = dimension(animation.get("width"));
            media.height = dimension(animation.get("height"));
        }
        "messageSticker" => {
            let sticker = content.get("sticker")?;
            media.file_id = nested(sticker, &["sticker", "id"]).and_then(Value::as_i64);
            media.thumbnail_file_id =
                nested(sticker, &["thumbnail", "file", "id"]).and_then(Value::as_i64);
            media.size = nested(sticker, &["sticker", "size"])
                .and_then(Value::as_u64)
                .filter(|size| *size > 0);
            media.emoji = content_text(sticker, "emoji");
            media.width = dimension(sticker.get("width"));
            media.height = dimension(sticker.get("height"));
        }
        _ => return None,
    }

    Some(media)
}

/// 读取 int64；兼容 TDLib 对超出 JS 安全范围的值使用字符串的写法。
fn json_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

/// 读取嵌套 JSON 字段。
fn nested<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter()
        .try_fold(value, |current, key| current.get(*key))
}

/// 读取非空文本字段。
fn content_text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn dimension(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_i64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
}

fn duration_seconds(value: Option<&Value>) -> Option<u32> {
    dimension(value)
}

fn message_kind(content: &Value) -> MessageKind {
    match content.get("@type").and_then(Value::as_str) {
        Some("messageText") => MessageKind::Text,
        Some("messagePhoto") => MessageKind::Photo,
        Some("messageVideo") => MessageKind::Video,
        Some("messageDocument") => MessageKind::File,
        Some("messageAudio") => MessageKind::Audio,
        Some("messageVoiceNote") => MessageKind::Voice,
        Some("messageVideoNote") => MessageKind::VideoNote,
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

/// 取出文本或媒体说明的 `formattedText` 对象。
fn message_formatted(content: &Value) -> Option<&Value> {
    if content.get("@type").and_then(Value::as_str) == Some("messageText") {
        content.get("text")
    } else {
        content.get("caption")
    }
}

fn formatted_text_value(formatted: &Value) -> Option<String> {
    formatted.get("text")?.as_str().map(str::to_owned)
}

/// 解析 `formattedText.entities`；偏移保持 TDLib 的 UTF-16 代码单元。
fn parse_entities(formatted: &Value) -> Vec<MessageEntity> {
    formatted
        .get("entities")
        .and_then(Value::as_array)
        .map(|entities| {
            entities
                .iter()
                .filter_map(|entity| {
                    let offset = entity
                        .get("offset")
                        .and_then(json_i64)
                        .and_then(|value| u32::try_from(value).ok())?;
                    let length = entity
                        .get("length")
                        .and_then(json_i64)
                        .and_then(|value| u32::try_from(value).ok())?;
                    let kind = parse_entity_kind(entity.get("type")?)?;
                    Some(MessageEntity {
                        offset,
                        length,
                        kind,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_entity_kind(entity_type: &Value) -> Option<MessageEntityKind> {
    let kind = entity_type.get("@type").and_then(Value::as_str)?;
    let parsed = match kind {
        "textEntityTypeUrl" => MessageEntityKind::Url,
        "textEntityTypeTextUrl" => MessageEntityKind::TextUrl {
            url: entity_type
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        },
        "textEntityTypePhoneNumber" => MessageEntityKind::PhoneNumber,
        "textEntityTypeMention" => MessageEntityKind::Mention,
        "textEntityTypeHashtag" | "textEntityTypeCashtag" => MessageEntityKind::Hashtag,
        "textEntityTypeBotCommand" => MessageEntityKind::BotCommand,
        "textEntityTypeBold" => MessageEntityKind::Bold,
        "textEntityTypeItalic" => MessageEntityKind::Italic,
        "textEntityTypeUnderline" => MessageEntityKind::Underline,
        "textEntityTypeStrikethrough" => MessageEntityKind::Strikethrough,
        "textEntityTypeSpoiler" => MessageEntityKind::Spoiler,
        "textEntityTypeCode" => MessageEntityKind::Code,
        "textEntityTypePre" | "textEntityTypePreCode" => MessageEntityKind::Pre {
            language: entity_type
                .get("language")
                .and_then(Value::as_str)
                .filter(|language| !language.is_empty())
                .map(str::to_owned),
        },
        "textEntityTypeBlockquote" => MessageEntityKind::Blockquote,
        "textEntityTypeTextMention" => MessageEntityKind::TextMention {
            user_id: entity_type.get("user_id").and_then(json_i64)?,
        },
        "textEntityTypeCustomEmoji" => MessageEntityKind::CustomEmoji {
            custom_emoji_id: entity_type
                .get("custom_emoji_id")
                .and_then(json_i64)
                .unwrap_or_default(),
        },
        _ => MessageEntityKind::Unknown,
    };
    Some(parsed)
}

/// 把领域实体转换成 TDLib `formattedText.entities`。
fn format_entities(entities: &[MessageEntity]) -> Vec<Value> {
    entities
        .iter()
        .filter_map(|entity| {
            let kind = match &entity.kind {
                MessageEntityKind::Url => json!({"@type": "textEntityTypeUrl"}),
                MessageEntityKind::TextUrl { url } => {
                    json!({"@type": "textEntityTypeTextUrl", "url": url})
                }
                MessageEntityKind::PhoneNumber => {
                    json!({"@type": "textEntityTypePhoneNumber"})
                }
                MessageEntityKind::Mention => json!({"@type": "textEntityTypeMention"}),
                MessageEntityKind::Hashtag => json!({"@type": "textEntityTypeHashtag"}),
                MessageEntityKind::BotCommand => {
                    json!({"@type": "textEntityTypeBotCommand"})
                }
                MessageEntityKind::Bold => json!({"@type": "textEntityTypeBold"}),
                MessageEntityKind::Italic => json!({"@type": "textEntityTypeItalic"}),
                MessageEntityKind::Underline => json!({"@type": "textEntityTypeUnderline"}),
                MessageEntityKind::Strikethrough => {
                    json!({"@type": "textEntityTypeStrikethrough"})
                }
                MessageEntityKind::Spoiler => json!({"@type": "textEntityTypeSpoiler"}),
                MessageEntityKind::Code => json!({"@type": "textEntityTypeCode"}),
                MessageEntityKind::Pre { language } => json!({
                    "@type": "textEntityTypePre",
                    "language": language.clone().unwrap_or_default(),
                }),
                MessageEntityKind::Blockquote => {
                    json!({"@type": "textEntityTypeBlockquote"})
                }
                MessageEntityKind::TextMention { user_id } => json!({
                    "@type": "textEntityTypeTextMention",
                    "user_id": user_id,
                }),
                MessageEntityKind::CustomEmoji { custom_emoji_id } => json!({
                    "@type": "textEntityTypeCustomEmoji",
                    "custom_emoji_id": custom_emoji_id,
                }),
                // 未识别的实体在编辑时无法安全重建，直接丢弃。
                MessageEntityKind::Unknown => return None,
            };
            Some(json!({
                "@type": "textEntity",
                "offset": entity.offset,
                "length": entity.length,
                "type": kind,
            }))
        })
        .collect()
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
            "media_album_id": "-3999940459684477184",
            "content": {
                "@type": "messageText",
                "text": { "text": "你好" }
            }
        });
        let message = parse_message(&text, account()).expect("文本消息应可解析");
        assert_eq!(message.kind, MessageKind::Text);
        assert_eq!(message.text.as_deref(), Some("你好"));
        assert_eq!(message.sender_id, Some(UserId(42)));
        assert_eq!(
            message.media_album_id, -3_999_940_459_684_477_184,
            "TDLib 的相册 ID 可能是字符串"
        );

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
    fn parses_photo_media_with_preview() {
        let photo = json!({
            "@type": "messagePhoto",
            "photo": {
                "sizes": [
                    { "type": "s", "width": 90, "height": 90, "photo": { "id": 1 } },
                    { "type": "m", "width": 320, "height": 320, "photo": { "id": 2 } },
                    { "type": "x", "width": 800, "height": 800, "photo": { "id": 3 } }
                ]
            }
        });

        let media = parse_media(&photo).expect("图片应解析出媒体元数据");

        assert_eq!(media.file_id, Some(3));
        assert_eq!(media.thumbnail_file_id, Some(2));
        assert_eq!(media.width, Some(800));
        assert_eq!(media.height, Some(800));
    }

    #[test]
    fn parses_document_media_metadata() {
        let document = json!({
            "@type": "messageDocument",
            "document": {
                "file_name": "报告.pdf",
                "mime_type": "application/pdf",
                "document": { "id": 77, "size": 2048 },
                "thumbnail": { "file": { "id": 78 } }
            }
        });

        let media = parse_media(&document).expect("文件应解析出媒体元数据");

        assert_eq!(media.file_id, Some(77));
        assert_eq!(media.thumbnail_file_id, Some(78));
        assert_eq!(media.file_name.as_deref(), Some("报告.pdf"));
        assert_eq!(media.mime_type.as_deref(), Some("application/pdf"));
        assert_eq!(media.size, Some(2048));
    }

    #[test]
    fn parses_contact_profile() {
        let user = json!({
            "id": 42,
            "first_name": "Ada",
            "last_name": "Lovelace",
            "usernames": {
                "editable_username": "ada",
                "active_usernames": ["ada", "ada_l"]
            },
            "phone_number": "+15550109999",
            "type": { "@type": "userTypeRegular" }
        });

        let contact = parse_contact(&user, account()).expect("联系人应可解析");

        assert_eq!(contact.user_id, UserId(42));
        assert_eq!(contact.first_name, "Ada");
        assert_eq!(contact.last_name.as_deref(), Some("Lovelace"));
        assert_eq!(contact.username.as_deref(), Some("ada"));
        assert_eq!(contact.phone.as_deref(), Some("+15550109999"));
        assert!(contact.local_tags.is_empty());
    }

    #[test]
    fn parses_and_serializes_text_entities() {
        let message = json!({
            "id": 12,
            "chat_id": -100,
            "date": 1_700_000_002,
            "content": {
                "@type": "messageText",
                "text": {
                    "text": "点击领取",
                    "entities": [{
                        "offset": 0,
                        "length": 4,
                        "type": {
                            "@type": "textEntityTypeTextUrl",
                            "url": "https://t.me/example?start=A000001"
                        }
                    }]
                }
            }
        });

        let parsed = parse_message(&message, account()).expect("消息应可解析");
        assert_eq!(parsed.entities.len(), 1);
        assert_eq!(
            parsed.entities[0].kind,
            MessageEntityKind::TextUrl {
                url: "https://t.me/example?start=A000001".to_owned()
            }
        );

        let formatted = format_entities(&parsed.entities);
        assert_eq!(formatted.len(), 1);
        assert_eq!(
            formatted[0]["type"]["@type"].as_str(),
            Some("textEntityTypeTextUrl")
        );
        assert_eq!(formatted[0]["offset"].as_u64(), Some(0));
        assert_eq!(formatted[0]["length"].as_u64(), Some(4));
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

#[cfg(test)]
mod proxy_tests {
    use super::{TdlibProxy, TdlibProxyKind, add_proxy_request, proxy_type_value};

    #[test]
    fn builds_socks5_proxy_type() {
        let value = proxy_type_value(&TdlibProxy {
            kind: TdlibProxyKind::Socks5,
            server: "127.0.0.1".to_owned(),
            port: 7891,
            username: "user".to_owned(),
            password: "pass".to_owned(),
        });
        assert_eq!(value["@type"], "proxyTypeSocks5");
        assert_eq!(value["username"], "user");
        assert_eq!(value["password"], "pass");
    }

    #[test]
    fn builds_http_proxy_type_with_connect_support() {
        let value = proxy_type_value(&TdlibProxy {
            kind: TdlibProxyKind::Http,
            server: "127.0.0.1".to_owned(),
            port: 7890,
            username: String::new(),
            password: String::new(),
        });
        assert_eq!(value["@type"], "proxyTypeHttp");
        assert_eq!(value["http_only"], false);
    }

    #[test]
    fn builds_object_style_add_proxy_request() {
        let request = add_proxy_request(&TdlibProxy {
            kind: TdlibProxyKind::Http,
            server: "127.0.0.1".to_owned(),
            port: 7897,
            username: String::new(),
            password: String::new(),
        });
        assert_eq!(request["@type"], "addProxy");
        assert_eq!(request["proxy"]["@type"], "proxy");
        assert_eq!(request["proxy"]["server"], "127.0.0.1");
        assert_eq!(request["proxy"]["port"], 7897);
        assert_eq!(request["proxy"]["type"]["@type"], "proxyTypeHttp");
        assert_eq!(request["enable"], true);
    }
}
