import type { AccountStatus } from "../types/api";

export const accountStatusLabels: Record<AccountStatus, string> = {
  offline: "离线",
  connecting: "连接中",
  waiting_for_code: "等待验证码",
  waiting_for_password: "等待密码",
  online: "在线",
  logging_out: "退出中",
  failed: "失败",
};

export const accountStatusTones: Record<AccountStatus, string> = {
  offline: "text-muted",
  connecting: "text-warn",
  waiting_for_code: "text-warn",
  waiting_for_password: "text-warn",
  online: "text-ok",
  logging_out: "text-warn",
  failed: "text-err",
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
  "system.error": "系统错误",
  "system.status": "系统状态",
};

export function eventLabel(eventType: string): string {
  return eventLabels[eventType] ?? eventType;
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
