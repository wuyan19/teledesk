import type {
  Account,
  AppSettings,
  Chat,
  LoginState,
  Message,
  SystemStatus,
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
        databasePath: "%LOCALAPPDATA%\\Teledesk\\data\\teledesk.db",
        dataDir: "%LOCALAPPDATA%\\Teledesk\\data",
        logDir: "%LOCALAPPDATA%\\Teledesk\\data\\logs",
        tdlibLibrary: "tdjson.dll（随应用分发）",
        tdlibVersion: "1.8.70",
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
  ): Promise<Message[]> {
    return invokeCommand<Message[]>("message_sync", {
      accountId,
      chatId,
      limit,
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
};
