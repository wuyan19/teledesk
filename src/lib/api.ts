import type { Account, AppSettings, SystemStatus } from "../types/api";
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
};
