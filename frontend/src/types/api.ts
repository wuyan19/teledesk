export type AccountStatus =
  | "offline"
  | "connecting"
  | "waiting_for_code"
  | "waiting_for_password"
  | "online"
  | "logging_out"
  | "failed";

export interface Account {
  id: string;
  telegramUserId: number | null;
  phone: string;
  displayName: string;
  username: string | null;
  status: AccountStatus;
  authorized: boolean;
  createdAt: string;
  updatedAt: string;
}

/** 验证码投递信息，来自 TDLib 的 code_info。 */
export interface LoginCodeInfo {
  label: string;
  nextLabel: string | null;
  timeoutSeconds: number;
  length: number | null;
  /** 发送时间（Unix 毫秒），用于计算重发倒计时。 */
  sentAt: number;
}

/** 登录对话框轮询用的登录态快照。 */
export interface LoginState {
  phone: string;
  displayName: string;
  status: AccountStatus;
  authorized: boolean;
  code: LoginCodeInfo | null;
  /** 最近一次登录失败原因。 */
  error: string | null;
  /** 限流解除时间（Unix 毫秒）；仅 Telegram 限流时有值。 */
  retryAt: number | null;
}

export interface SystemStatus {
  version: string;
  ready: boolean;
  accounts: number;
  connectedClients: number;
  eventCapacity: number;
  databasePath: string;
  dataDir: string;
  tdlibVersion: string;
}

export interface AppSettings {
  version: string;
  telegramConfigured: boolean;
  proxy: string | null;
  databasePath: string;
  dataDir: string;
  logDir: string;
  tdlibLibrary: string;
  tdlibVersion: string;
  eventRetentionDays: number;
}

export type ChatKind =
  | "private"
  | "group"
  | "supergroup"
  | "channel"
  | "bot"
  | "unknown";

export interface Chat {
  id: number;
  accountId: string;
  kind: ChatKind;
  rawKind: string;
  title: string;
  username: string | null;
  unreadCount: number;
  pinned: boolean;
  archived: boolean;
  description: string | null;
  memberCount: number | null;
  updatedAt: string;
}

export interface Contact {
  accountId: string;
  userId: number;
  firstName: string;
  lastName: string | null;
  username: string | null;
  phone: string | null;
  note: string | null;
  localTags: string[];
}

export type MessageKind =
  | "text"
  | "photo"
  | "video"
  | "file"
  | "audio"
  | "voice"
  | "video_note"
  | "animation"
  | "sticker"
  | "contact"
  | "location"
  | "poll"
  | "service"
  | "other";

/** 媒体消息的展示元数据。 */
export interface MessageMedia {
  fileId: number | null;
  thumbnailFileId: number | null;
  fileName: string | null;
  mimeType: string | null;
  size: number | null;
  durationSeconds: number | null;
  width: number | null;
  height: number | null;
  title: string | null;
  performer: string | null;
  emoji: string | null;
}

/** 文本实体；偏移为 UTF-16 代码单元。 */
export interface MessageEntity {
  offset: number;
  length: number;
  type: string;
  url?: string;
  user_id?: number;
  custom_emoji_id?: number;
  language?: string | null;
}

export interface Message {
  id: number;
  chatId: number;
  accountId: string;
  senderId: number | null;
  kind: MessageKind;
  text: string | null;
  entities: MessageEntity[];
  media?: MessageMedia | null;
  /** 相册（媒体组）标识；0 表示单条消息。 */
  mediaAlbumId: number;
  sentAt: string;
}

export type ForwardStrategy = "native" | "copy";
export type MappingStatus = "enabled" | "paused";
export type ForwardStatus = "succeeded" | "failed" | "skipped" | "duplicate";

export interface ForwardReplacement {
  /** 被替换的可见文本；空表示不替换可见文本。 */
  from: string;
  to: string;
  /** `from` 是否按正则表达式解释；替换内容支持 $1 捕获组。 */
  useRegex: boolean;
  /** 被替换的链接目标地址；空表示不替换链接。 */
  urlFrom: string;
  urlTo: string;
  /** `urlFrom` 是否按正则表达式解释。 */
  urlUseRegex: boolean;
}

export interface ForwardFilters {
  messageKinds: MessageKind[];
  keywords: string[];
  excludedSenderIds: number[];
  includedSenderIds: number[];
  replacements: ForwardReplacement[];
  /** 替换后删除空白行并修剪首尾空白。 */
  cleanupBlankLines: boolean;
}

export interface ForwardMapping {
  id: string;
  accountId: string;
  sourceChatId: number;
  targetChatIds: number[];
  status: MappingStatus;
  strategy: ForwardStrategy;
  filters: ForwardFilters;
  createdAt: string;
  updatedAt: string;
}

export interface ForwardLog {
  id: string;
  mappingId: string;
  accountId: string;
  sourceChatId: number;
  messageId: number;
  /** 相册标识；0 表示单条消息。 */
  mediaAlbumId: number;
  targetChatId: number;
  status: ForwardStatus;
  attempt: number;
  error: string | null;
  attemptedAt: string;
}

export interface EventEnvelope {
  eventId: string;
  eventType: string;
  version: number;
  timestamp: string;
  accountId: string | null;
  payload: unknown;
}

/** 事件监控查询条件。 */
export interface EventFilter {
  eventTypes: string[];
  accountId: string | null;
  keyword: string | null;
  since: string | null;
  until: string | null;
  limit: number;
}

/** 转发投递统计。 */
export interface ForwardStats {
  succeeded: number;
  failed: number;
  duplicate: number;
  skipped: number;
}

/** 最近 24 小时运行概览。 */
export interface StatsOverview {
  windowHours: number;
  accountsTotal: number;
  accountsOnline: number;
  chatsTotal: number;
  groupsTotal: number;
  channelsTotal: number;
  messagesRecent: number;
  forwardsRecent: ForwardStats;
  forwardSuccessRate: number;
  rulesTotal: number;
  tasksTotal: number;
  tasksEnabled: number;
  errorsRecent: number;
  recentErrors: EventEnvelope[];
}

export type LogLevel = "error" | "warn" | "info" | "debug" | "trace";

/** 日志查询条件。 */
export interface LogQuery {
  level: LogLevel | null;
  keyword: string | null;
  since: string | null;
  until: string | null;
  limit: number;
}

export interface LogEntry {
  timestamp: string;
  level: string;
  target: string | null;
  message: string;
  file: string;
  raw: string;
}

export interface LogExport {
  path: string;
  lines: number;
}

/** 规则触发器；`chatIds` 为空表示任意会话。 */
export type AutomationTrigger =
  | { kind: "message_received"; chatIds: number[] }
  | { kind: "timer"; intervalSeconds: number };

/** 规则条件；全部满足才执行动作。 */
export type AutomationCondition =
  | { kind: "keyword_any"; keywords: string[] }
  | { kind: "keyword_all"; keywords: string[] }
  | { kind: "message_kind_in"; kinds: MessageKind[] }
  | { kind: "chat_in"; chatIds: number[] }
  | { kind: "sender_in"; userIds: number[] }
  | { kind: "not"; condition: AutomationCondition }
  | { kind: "all"; conditions: AutomationCondition[] }
  | { kind: "any"; conditions: AutomationCondition[] };

/** 规则动作。 */
export type AutomationAction =
  | { kind: "forward_to"; chatIds: number[] }
  | { kind: "send_text"; chatId: number; text: string };

/** 自动化规则，归属于单个账号。 */
export interface AutomationRule {
  id: string;
  accountId: string;
  name: string;
  enabled: boolean;
  trigger: AutomationTrigger;
  conditions: AutomationCondition[];
  actions: AutomationAction[];
  createdAt: string;
  updatedAt: string;
}

export type RuleExecutionStatus =
  | "running"
  | "succeeded"
  | "failed"
  | "cancelled";

/** 一次规则执行记录。 */
export interface RuleExecution {
  id: string;
  ruleId: string;
  ruleName: string;
  accountId: string;
  chatId: number;
  messageId: number;
  status: RuleExecutionStatus;
  detail: string;
  error: string | null;
  triggeredAt: string;
}

export type TaskStatus = "enabled" | "paused" | "completed" | "failed";

/** 任务调度方式；`at` 为 RFC 3339 时间。 */
export type TaskSchedule =
  | { kind: "once"; at: string }
  | { kind: "every"; seconds: number };

/** 任务类型；当前执行器只支持自动化规则任务。 */
export type TaskType =
  | { kind: "forward_mapping"; mappingId: string }
  | { kind: "automation_rule"; ruleId: string };

export interface ScheduledTask {
  id: string;
  name: string;
  taskType: TaskType;
  schedule: TaskSchedule;
  status: TaskStatus;
  lastRunAt: string | null;
  nextRunAt: string | null;
  createdAt: string;
  updatedAt: string;
}

/** 调度页任务视图，附带关联账号与托管标记。 */
export interface TaskOverview extends ScheduledTask {
  accountId: string | null;
  ruleName: string | null;
  managed: boolean;
}

export interface TaskExecution {
  id: string;
  taskId: string;
  startedAt: string;
  finishedAt: string | null;
  status: RuleExecutionStatus;
  error: string | null;
}

export interface CommandError {
  code: string;
  message: string;
}
