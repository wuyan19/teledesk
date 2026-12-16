import type {
  Account,
  AppSettings,
  AutomationAction,
  AutomationCondition,
  AutomationRule,
  AutomationTrigger,
  Chat,
  Contact,
  EventEnvelope,
  EventFilter,
  ForwardFilters,
  ForwardLog,
  ForwardMapping,
  ForwardStrategy,
  LoginState,
  LogEntry,
  LogExport,
  LogQuery,
  MappingStatus,
  Message,
  RuleExecution,
  ScheduledTask,
  StatsOverview,
  SystemStatus,
  TaskExecution,
  TaskOverview,
  TaskSchedule,
} from "../types/api";
import { invokeCommand, isTauriRuntime } from "./tauri";

/**
 * 前端业务 API 封装。命名对应架构 7.1 的业务调用（account.list 等），
 * 底层统一走 Tauri Command，便于将来替换传输方式。
 */
export const api = {
  async systemStatus(): Promise<SystemStatus> {
    if (!isTauriRuntime()) {
      return {
        version: "浏览器预览",
        ready: true,
        accounts: 0,
        connectedClients: 0,
        eventCapacity: 1024,
        databasePath: "%LOCALAPPDATA%\\Teledesk\\data\\teledesk.db",
        dataDir: "%LOCALAPPDATA%\\Teledesk\\data",
        tdlibVersion: "1.8.70",
      };
    }
    return invokeCommand<SystemStatus>("system_status");
  },

  async appSettings(): Promise<AppSettings> {
    if (!isTauriRuntime()) {
      return {
        version: "浏览器预览",
        telegramConfigured: false,
        proxy: null,
        databasePath: "%LOCALAPPDATA%\\Teledesk\\teledesk.db",
        dataDir: "%LOCALAPPDATA%\\Teledesk",
        logDir: "%LOCALAPPDATA%\\Teledesk\\logs",
        tdlibLibrary: "tdjson.dll（随应用分发）",
        tdlibVersion: "1.8.70",
        eventRetentionDays: 7,
      };
    }
    return invokeCommand<AppSettings>("app_settings");
  },

  async listAccounts(): Promise<Account[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<Account[]>("list_accounts");
  },

  async getAccount(accountId: string): Promise<Account> {
    return invokeCommand<Account>("get_account", { accountId });
  },

  async startLogin(phone: string): Promise<Account> {
    if (!isTauriRuntime()) {
      throw new Error("账号登录仅在桌面应用中可用");
    }
    return invokeCommand<Account>("account_login_start", { phone });
  },

  async submitLoginCode(accountId: string, code: string): Promise<void> {
    await invokeCommand("account_login_code", { accountId, code });
  },

  async submitLoginPassword(accountId: string, password: string): Promise<void> {
    await invokeCommand("account_login_password", { accountId, password });
  },

  async logout(accountId: string): Promise<void> {
    await invokeCommand("account_logout", { accountId });
  },

  async deleteAccount(accountId: string): Promise<boolean> {
    return invokeCommand<boolean>("account_delete", { accountId });
  },

  async loginState(accountId: string): Promise<LoginState> {
    return invokeCommand<LoginState>("account_login_state", { accountId });
  },

  async resendCode(accountId: string): Promise<void> {
    await invokeCommand("account_resend_code", { accountId });
  },

  async syncChats(accountId: string, limit = 50): Promise<Chat[]> {
    return invokeCommand<Chat[]>("chat_sync", { accountId, limit });
  },

  async listChats(accountId: string): Promise<Chat[]> {
    return invokeCommand<Chat[]>("list_chats", { accountId });
  },

  async syncMessages(
    accountId: string,
    chatId: number,
    limit = 50,
    fromMessageId?: number,
  ): Promise<Message[]> {
    return invokeCommand<Message[]>("message_sync", {
      accountId,
      chatId,
      limit,
      fromMessageId: fromMessageId ?? null,
    });
  },

  async listMessages(
    accountId: string,
    chatId: number,
    limit = 50,
  ): Promise<Message[]> {
    return invokeCommand<Message[]>("list_messages", {
      accountId,
      chatId,
      limit,
    });
  },

  async sendMessage(
    accountId: string,
    chatId: number,
    text: string,
  ): Promise<Message> {
    return invokeCommand<Message>("message_send", {
      accountId,
      chatId,
      text,
    });
  },

  async chatDetail(accountId: string, chatId: number): Promise<Chat> {
    return invokeCommand<Chat>("chat_detail", { accountId, chatId });
  },

  /** 搜索消息；`chatId` 为 null 时跨会话搜索。 */
  async searchMessages(
    accountId: string,
    chatId: number | null,
    query: string,
    limit = 30,
  ): Promise<Message[]> {
    return invokeCommand<Message[]>("message_search", {
      accountId,
      chatId,
      query,
      limit,
    });
  },

  async thumbnail(accountId: string, fileId: number): Promise<string> {
    return invokeCommand<string>("media_thumbnail", { accountId, fileId });
  },

  async listContacts(accountId: string): Promise<Contact[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<Contact[]>("list_contacts", { accountId });
  },

  async syncContacts(accountId: string, limit = 200): Promise<Contact[]> {
    return invokeCommand<Contact[]>("contact_sync", { accountId, limit });
  },

  async searchContacts(accountId: string, keyword: string): Promise<Contact[]> {
    return invokeCommand<Contact[]>("contact_search", {
      accountId,
      keyword,
    });
  },

  async updateContact(
    accountId: string,
    userId: number,
    note: string | null,
    tags: string[],
  ): Promise<Contact> {
    return invokeCommand<Contact>("contact_update", {
      accountId,
      userId,
      note,
      tags,
    });
  },

  async deleteContact(accountId: string, userId: number): Promise<boolean> {
    return invokeCommand<boolean>("contact_delete", { accountId, userId });
  },

  async listForwardMappings(accountId: string): Promise<ForwardMapping[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<ForwardMapping[]>("list_forward_mappings", {
      accountId,
    });
  },

  async createForwardMapping(
    accountId: string,
    sourceChatId: number,
    targetChatIds: number[],
    strategy: ForwardStrategy,
    filters: ForwardFilters,
  ): Promise<ForwardMapping> {
    return invokeCommand<ForwardMapping>("forward_create", {
      accountId,
      sourceChatId,
      targetChatIds,
      strategy,
      filters,
    });
  },

  async updateForwardMapping(
    mappingId: string,
    sourceChatId: number,
    targetChatIds: number[],
    strategy: ForwardStrategy,
    filters: ForwardFilters,
  ): Promise<ForwardMapping> {
    return invokeCommand<ForwardMapping>("forward_update", {
      mappingId,
      sourceChatId,
      targetChatIds,
      strategy,
      filters,
    });
  },

  async setForwardStatus(
    mappingId: string,
    status: MappingStatus,
  ): Promise<ForwardMapping> {
    return invokeCommand<ForwardMapping>("forward_set_status", {
      mappingId,
      status,
    });
  },

  async deleteForwardMapping(mappingId: string): Promise<boolean> {
    return invokeCommand<boolean>("forward_delete", { mappingId });
  },

  async forwardLogs(mappingId: string, limit = 50): Promise<ForwardLog[]> {
    return invokeCommand<ForwardLog[]>("forward_logs", { mappingId, limit });
  },

  async listRules(accountId: string): Promise<AutomationRule[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<AutomationRule[]>("list_rules", { accountId });
  },

  async createRule(
    accountId: string,
    name: string,
    trigger: AutomationTrigger,
    conditions: AutomationCondition[],
    actions: AutomationAction[],
  ): Promise<AutomationRule> {
    return invokeCommand<AutomationRule>("rule_create", {
      accountId,
      name,
      trigger,
      conditions,
      actions,
    });
  },

  async updateRule(
    ruleId: string,
    name: string,
    trigger: AutomationTrigger,
    conditions: AutomationCondition[],
    actions: AutomationAction[],
  ): Promise<AutomationRule> {
    return invokeCommand<AutomationRule>("rule_update", {
      ruleId,
      name,
      trigger,
      conditions,
      actions,
    });
  },

  async setRuleEnabled(
    ruleId: string,
    enabled: boolean,
  ): Promise<AutomationRule> {
    return invokeCommand<AutomationRule>("rule_set_enabled", {
      ruleId,
      enabled,
    });
  },

  async deleteRule(ruleId: string): Promise<boolean> {
    return invokeCommand<boolean>("rule_delete", { ruleId });
  },

  async ruleExecutions(
    ruleId: string,
    limit = 50,
  ): Promise<RuleExecution[]> {
    return invokeCommand<RuleExecution[]>("rule_executions", {
      ruleId,
      limit,
    });
  },

  async statsOverview(): Promise<StatsOverview> {
    if (!isTauriRuntime()) {
      return {
        windowHours: 24,
        accountsTotal: 0,
        accountsOnline: 0,
        chatsTotal: 0,
        groupsTotal: 0,
        channelsTotal: 0,
        messagesRecent: 0,
        forwardsRecent: { succeeded: 0, failed: 0, duplicate: 0, skipped: 0 },
        forwardSuccessRate: 0,
        rulesTotal: 0,
        tasksTotal: 0,
        tasksEnabled: 0,
        errorsRecent: 0,
        recentErrors: [],
      };
    }
    return invokeCommand<StatsOverview>("stats_overview");
  },

  async listEvents(filter: EventFilter): Promise<EventEnvelope[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<EventEnvelope[]>("list_events", { filter });
  },

  async listLogs(query: LogQuery): Promise<LogEntry[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<LogEntry[]>("list_logs", { query });
  },

  async exportLogs(query: LogQuery): Promise<LogExport> {
    if (!isTauriRuntime()) {
      return { path: "", lines: 0 };
    }
    return invokeCommand<LogExport>("export_logs", { query });
  },

  async listTaskOverview(): Promise<TaskOverview[]> {
    if (!isTauriRuntime()) {
      return [];
    }
    return invokeCommand<TaskOverview[]>("list_task_overview");
  },

  async createTask(
    ruleId: string,
    name: string,
    schedule: TaskSchedule,
  ): Promise<ScheduledTask> {
    if (!isTauriRuntime()) {
      throw new Error("定时任务仅在桌面应用中可用");
    }
    return invokeCommand<ScheduledTask>("task_create", {
      ruleId,
      name,
      schedule,
    });
  },

  async updateTask(
    taskId: string,
    name: string,
    schedule: TaskSchedule,
  ): Promise<ScheduledTask> {
    return invokeCommand<ScheduledTask>("task_update", {
      taskId,
      name,
      schedule,
    });
  },

  async setTaskStatus(
    taskId: string,
    status: "enabled" | "paused",
  ): Promise<ScheduledTask> {
    return invokeCommand<ScheduledTask>("task_set_status", {
      taskId,
      status,
    });
  },

  async deleteTask(taskId: string): Promise<boolean> {
    return invokeCommand<boolean>("task_delete", { taskId });
  },

  async runTaskNow(taskId: string): Promise<void> {
    await invokeCommand("task_run_now", { taskId });
  },

  async taskExecutions(
    taskId: string,
    limit = 50,
  ): Promise<TaskExecution[]> {
    return invokeCommand<TaskExecution[]>("task_executions", {
      taskId,
      limit,
    });
  },
};
