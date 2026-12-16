import { useQuery } from "@tanstack/react-query";
import { CalendarClock, RefreshCw } from "lucide-react";
import { useMemo } from "react";

import { Alert } from "../../../components/common/Alert";
import { Badge, type BadgeTone } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { LinkButton } from "../../../components/common/LinkButton";
import {
  EmptyState,
  LoadingState,
} from "../../../components/common/StateViews";
import { api } from "../../../lib/api";
import { errorMessage, formatDateTime } from "../../../lib/format";
import type { TaskOverview, TaskStatus } from "../../../types/api";

const statusMeta: Record<
  TaskStatus,
  { label: string; tone: BadgeTone }
> = {
  enabled: { label: "启用", tone: "info" },
  paused: { label: "暂停", tone: "warning" },
  completed: { label: "已完成", tone: "success" },
  failed: { label: "失败", tone: "danger" },
};

function scheduleLabel(task: TaskOverview): string {
  return task.schedule.kind === "every"
    ? `每 ${task.schedule.seconds} 秒`
    : `一次性 · ${formatDateTime(task.schedule.at)}`;
}

function taskTimeLabel(task: TaskOverview): string {
  if (task.status === "enabled" && task.nextRunAt) {
    return `下次 ${formatDateTime(task.nextRunAt)}`;
  }
  if (task.lastRunAt) {
    return `最近 ${formatDateTime(task.lastRunAt)}`;
  }
  return "尚未执行";
}

/** 概览页的业务信息：展示最近的定时任务及其状态。 */
export function ScheduledTasksCard() {
  const tasksQuery = useQuery({
    queryKey: ["tasks"],
    queryFn: api.listTaskOverview,
    refetchInterval: 15_000,
  });

  const tasks = useMemo(() => {
    const sorted = [...(tasksQuery.data ?? [])].sort((left, right) => {
      const leftEnabled = left.status === "enabled" ? 0 : 1;
      const rightEnabled = right.status === "enabled" ? 0 : 1;
      if (leftEnabled !== rightEnabled) {
        return leftEnabled - rightEnabled;
      }
      const leftNext = left.nextRunAt
        ? Date.parse(left.nextRunAt)
        : Number.MAX_SAFE_INTEGER;
      const rightNext = right.nextRunAt
        ? Date.parse(right.nextRunAt)
        : Number.MAX_SAFE_INTEGER;
      return leftNext - rightNext;
    });
    return sorted.slice(0, 5);
  }, [tasksQuery.data]);

  return (
    <section className="flex h-full flex-col rounded-panel border border-border bg-surface">
      <header className="flex items-start justify-between gap-3 border-b border-border px-5 py-4">
        <div>
          <p className="micro-label">调度</p>
          <h2 className="mt-1 text-[14px] font-medium text-ink">定时任务</h2>
        </div>
        <LinkButton to="/scheduler" variant="ghost" size="sm">
          全部
        </LinkButton>
      </header>

      {tasksQuery.isPending ? (
        <LoadingState label="正在读取任务…" className="flex-1" />
      ) : tasksQuery.isError ? (
        <div className="flex flex-1 flex-col items-start gap-3 p-4">
          <Alert tone="error" title="无法读取定时任务">
            {errorMessage(tasksQuery.error)}
          </Alert>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void tasksQuery.refetch()}
            disabled={tasksQuery.isFetching}
          >
            <RefreshCw
              className={
                tasksQuery.isFetching
                  ? "h-3.5 w-3.5 animate-spin"
                  : "h-3.5 w-3.5"
              }
              strokeWidth={1.75}
            />
            重试
          </Button>
        </div>
      ) : tasks.length === 0 ? (
        <EmptyState
          icon={CalendarClock}
          title="还没有定时任务"
          description="为只包含发送文本动作的规则创建周期任务后，这里会显示最近的调度状态。"
          action={
            <LinkButton to="/scheduler" variant="outline" size="sm">
              前往任务调度
            </LinkButton>
          }
          className="flex-1 py-8"
        />
      ) : (
        <ul className="flex-1 divide-y divide-border">
          {tasks.map((task) => {
            const meta = statusMeta[task.status];
            return (
              <li key={task.id} className="px-5 py-3">
                <div className="flex items-center gap-2">
                  <p className="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">
                    {task.name}
                  </p>
                  <Badge tone={meta.tone} className="shrink-0">
                    {meta.label}
                  </Badge>
                </div>
                <div className="mt-1 flex items-center justify-between gap-3 text-[11px] text-secondary">
                  <span className="truncate">{scheduleLabel(task)}</span>
                  <span className="shrink-0 font-mono">
                    {taskTimeLabel(task)}
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
