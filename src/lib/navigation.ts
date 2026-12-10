import type { LucideIcon } from "lucide-react";
import {
  Activity,
  ArrowRightLeft,
  CalendarClock,
  Contact,
  Inbox,
  LayoutDashboard,
  MessageSquare,
  Radio,
  ScrollText,
  Settings,
  Users,
  Workflow,
} from "lucide-react";

export type ModuleGroupKey = "overview" | "resources" | "automation" | "system";

export interface AppModule {
  key: string;
  path: string;
  label: string;
  icon: LucideIcon;
  group: ModuleGroupKey;
  groupLabel: string;
  summary: string;
  phase: string;
  capabilities: string[];
}

export const navGroups: { key: ModuleGroupKey; label: string }[] = [
  { key: "overview", label: "概览" },
  { key: "resources", label: "资源" },
  { key: "automation", label: "自动化" },
  { key: "system", label: "系统" },
];

export const modules: AppModule[] = [
  {
    key: "dashboard",
    path: "/",
    label: "运行概览",
    icon: LayoutDashboard,
    group: "overview",
    groupLabel: "概览",
    summary: "账号、消息、转发与任务的整体运行状态。",
    phase: "阶段 1",
    capabilities: [
      "系统就绪状态、数据库与数据目录",
      "事件通道连接状态与最近事件",
      "阶段进度与待接入能力",
    ],
  },
  {
    key: "accounts",
    path: "/accounts",
    label: "账号管理",
    icon: Users,
    group: "resources",
    groupLabel: "资源",
    summary: "Telegram 账号的生命周期、授权与连接状态。",
    phase: "阶段 2",
    capabilities: [
      "手机号、验证码与二步验证密码登录",
      "每账号独立 TDLib 客户端与数据目录",
      "账号切换、注销与连接状态监控",
    ],
  },
  {
    key: "chats",
    path: "/chats",
    label: "会话管理",
    icon: MessageSquare,
    group: "resources",
    groupLabel: "资源",
    summary: "私聊、群组、超级群组与频道的统一视图。",
    phase: "阶段 3",
    capabilities: [
      "会话列表、搜索与分类",
      "群组与频道详情、成员与权限",
      "置顶、归档与未读状态",
    ],
  },
  {
    key: "contacts",
    path: "/contacts",
    label: "联系人",
    icon: Contact,
    group: "resources",
    groupLabel: "资源",
    summary: "联系人同步、本地备注与标签。",
    phase: "阶段 3",
    capabilities: [
      "联系人列表与搜索",
      "从 Telegram 同步联系人",
      "本地备注、标签与分类",
    ],
  },
  {
    key: "channels",
    path: "/channels",
    label: "频道管理",
    icon: Radio,
    group: "resources",
    groupLabel: "资源",
    summary: "频道消息的查看、发布与统计。",
    phase: "阶段 3",
    capabilities: [
      "频道列表与详情",
      "频道消息发布与管理",
      "以 Telegram API 实际能力为准的统计信息",
    ],
  },
  {
    key: "messages",
    path: "/messages",
    label: "消息管理",
    icon: Inbox,
    group: "resources",
    groupLabel: "资源",
    summary: "消息监听、发送、搜索与历史读取。",
    phase: "阶段 3",
    capabilities: [
      "文本、媒体、文件等类型识别",
      "消息发送、编辑、删除与搜索",
      "本地索引保留原始账号、会话与消息 ID",
    ],
  },
  {
    key: "forwarding",
    path: "/forwarding",
    label: "消息转发",
    icon: ArrowRightLeft,
    group: "automation",
    groupLabel: "自动化",
    summary: "源群到目标群的映射、过滤与转发记录。",
    phase: "阶段 4",
    capabilities: [
      "一对一、一对多、多对一映射",
      "消息类型、关键词与发送者过滤",
      "去重、失败重试与转发日志",
    ],
  },
  {
    key: "automation",
    path: "/automation",
    label: "自动化规则",
    icon: Workflow,
    group: "automation",
    groupLabel: "自动化",
    summary: "事件触发、条件判断与动作执行的规则引擎。",
    phase: "阶段 5",
    capabilities: [
      "触发器、条件组合与动作",
      "关键词、消息类型、会话与发送者匹配",
      "规则启停与执行记录",
    ],
  },
  {
    key: "scheduler",
    path: "/scheduler",
    label: "任务调度",
    icon: CalendarClock,
    group: "automation",
    groupLabel: "自动化",
    summary: "定时、周期与延迟任务的生命周期管理。",
    phase: "阶段 5",
    capabilities: [
      "定时任务、周期任务与延迟任务",
      "暂停、恢复与失败重试",
      "任务执行记录",
    ],
  },
  {
    key: "monitoring",
    path: "/monitoring",
    label: "事件监控",
    icon: Activity,
    group: "system",
    groupLabel: "系统",
    summary: "统一查看授权、连接、消息与系统事件。",
    phase: "阶段 5",
    capabilities: [
      "账号授权与连接状态变化",
      "消息、转发与自动化事件",
      "系统异常与运行状态",
    ],
  },
  {
    key: "logs",
    path: "/logs",
    label: "日志管理",
    icon: ScrollText,
    group: "system",
    groupLabel: "系统",
    summary: "按级别、时间与关键词检索运行日志。",
    phase: "阶段 5",
    capabilities: [
      "级别、时间范围与关键词过滤",
      "日志导出与轮转",
      "敏感信息脱敏（不记录验证码与密码）",
    ],
  },
  {
    key: "settings",
    path: "/settings",
    label: "系统设置",
    icon: Settings,
    group: "system",
    groupLabel: "系统",
    summary: "配置、目录、代理与安全选项。",
    phase: "阶段 1",
    capabilities: [
      "运行目录与数据库路径",
      "Telegram API 与代理配置",
      "安全存储与启动行为",
    ],
  },
];

export function moduleByPath(pathname: string): AppModule | undefined {
  return modules.find((module) => module.path === pathname);
}
