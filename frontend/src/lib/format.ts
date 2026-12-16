import type {
  AccountStatus,
  ChatKind,
  EventEnvelope,
  MessageKind,
} from "../types/api";

export const accountStatusLabels: Record<AccountStatus, string> = {
  offline: "离线",
  connecting: "连接中",
  waiting_for_code: "等待验证码",
  waiting_for_password: "等待密码",
  online: "在线",
  logging_out: "退出中",
  failed: "失败",
};

export function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === "string") {
    return error;
  }
  if (typeof error === "object" && error !== null) {
    const candidate = error as { message?: unknown };
    if (typeof candidate.message === "string" && candidate.message) {
      return candidate.message;
    }
  }
  return "操作失败，请重试";
}

export const chatKindLabels: Record<ChatKind, string> = {
  private: "私聊",
  group: "群组",
  supergroup: "超级群组",
  channel: "频道",
  bot: "机器人",
  unknown: "未知",
};

export const messageKindLabels: Record<MessageKind, string> = {
  text: "文本",
  photo: "图片",
  video: "视频",
  file: "文件",
  audio: "音频",
  voice: "语音",
  video_note: "视频消息",
  animation: "动画",
  sticker: "贴纸",
  contact: "联系人",
  location: "位置",
  poll: "投票",
  service: "服务消息",
  other: "其他",
};

const eventLabels: Record<string, string> = {
  "account.authorization": "账号授权变化",
  "telegram.connection": "连接状态变化",
  "message.new": "新消息",
  "message.updated": "消息更新",
  "forward.started": "转发开始",
  "forward.completed": "转发完成",
  "forward.failed": "转发失败",
  "automation.triggered": "规则触发",
  "automation.failed": "规则执行失败",
  "task.failed": "任务执行失败",
  "system.error": "系统错误",
  "system.status": "系统状态",
};

export function eventLabel(eventType: string): string {
  return eventLabels[eventType] ?? eventType;
}

/** 从事件负载里提取最适合列表展示的一句话摘要。 */
export function eventSummary(event: EventEnvelope): string {
  const payload = event.payload;
  if (payload && typeof payload === "object") {
    const record = payload as Record<string, unknown>;
    for (const key of ["reason", "message", "detail", "ruleName"]) {
      const value = record[key];
      if (typeof value === "string" && value.trim()) {
        return value;
      }
    }
  }
  return event.eventType;
}

export type EventTone =
  | "success"
  | "warning"
  | "danger"
  | "primary"
  | "info"
  | "neutral";

/** 事件类型对应的展示色调。 */
export function eventTone(eventType: string): EventTone {
  if (eventType === "system.error" || eventType.endsWith(".failed")) {
    return "danger";
  }
  if (eventType.startsWith("forward.") || eventType.startsWith("automation.")) {
    return "primary";
  }
  if (eventType.startsWith("account.") || eventType.startsWith("telegram.")) {
    return "success";
  }
  if (eventType === "message.new") {
    return "info";
  }
  return "neutral";
}

export function formatTime(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleTimeString("zh-CN", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function formatBytes(value: number | null | undefined): string {
  if (value == null || value <= 0) {
    return "";
  }
  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size >= 10 || unit === 0 ? Math.round(size) : size.toFixed(1)} ${units[unit]}`;
}

export function formatDuration(value: number | null | undefined): string {
  if (value == null || value <= 0) {
    return "";
  }
  const minutes = Math.floor(value / 60);
  const seconds = Math.floor(value % 60);
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function contactName(contact: {
  firstName: string;
  lastName: string | null;
}): string {
  return [contact.firstName, contact.lastName].filter(Boolean).join(" ") || "未命名";
}

export function formatDateTime(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleString("zh-CN", {
    hour12: false,
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatDateTimeSeconds(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleString("zh-CN", {
    hour12: false,
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}
