import { Badge } from "../../../components/common/Badge";

type PhaseState = "done" | "active" | "next" | "later";

const phases: {
  name: string;
  state: PhaseState;
  note: string;
}[] = [
  {
    name: "阶段 1 · 基础框架",
    state: "done",
    note: "工作区、数据库、日志、配置、桌面壳、IPC",
  },
  {
    name: "阶段 2 · Telegram 核心",
    state: "done",
    note: "TDLib 动态加载、手机号登录、消息监听",
  },
  {
    name: "阶段 3 · 通用管理",
    state: "done",
    note: "联系人、群组 / 频道详情、消息搜索与媒体预览",
  },
  {
    name: "阶段 4 · 消息转发",
    state: "done",
    note: "映射、过滤、去重、重试与日志",
  },
  {
    name: "阶段 5 · 自动化与监控",
    state: "active",
    note: "规则执行与执行记录已接入；调度、事件监控、日志与统计待接入",
  },
  {
    name: "阶段 6 · 产品化",
    state: "later",
    note: "安装包、自动更新、托盘、备份恢复与多语言",
  },
];

const stateMeta: Record<
  PhaseState,
  { label: string; tone: "ok" | "petrol" | "signal" | "neutral" }
> = {
  done: { label: "已完成", tone: "ok" },
  active: { label: "进行中", tone: "petrol" },
  next: { label: "下一步", tone: "signal" },
  later: { label: "待开始", tone: "neutral" },
};

export function PhaseCard() {
  return (
    <section className="flex h-full flex-col rounded-xl border border-line bg-surface">
      <header className="border-b border-line px-5 py-4">
        <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
          路线图
        </p>
        <h2 className="mt-1 text-[13px] font-medium text-ink">阶段进度</h2>
      </header>

      <ul className="flex-1 divide-y divide-line">
        {phases.map((phase) => {
          const meta = stateMeta[phase.state];
          return (
            <li key={phase.name} className="px-5 py-3.5">
              <div className="flex items-center justify-between gap-3">
                <p className="text-[12px] text-ink">{phase.name}</p>
                <Badge tone={meta.tone}>{meta.label}</Badge>
              </div>
              <p className="mt-1 text-[11px] leading-relaxed text-muted">
                {phase.note}
              </p>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
