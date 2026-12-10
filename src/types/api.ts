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
  databasePath: string;
  dataDir: string;
  logDir: string;
  tdlibLibrary: string;
  tdlibVersion: string;
}

export interface EventEnvelope {
  eventId: string;
  eventType: string;
  version: number;
  timestamp: string;
  accountId: string | null;
  payload: unknown;
}

export interface CommandError {
  code: string;
  message: string;
}
