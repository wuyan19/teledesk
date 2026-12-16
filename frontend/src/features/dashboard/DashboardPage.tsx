import { useQuery } from "@tanstack/react-query";
import {
  ArrowRightLeft,
  CalendarClock,
  FolderOpen,
  Inbox,
  RefreshCw,
  Users,
} from "lucide-react";
import { useMemo } from "react";
import { Link } from "react-router-dom";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { eventLabel, eventSummary, formatDateTime } from "../../lib/format";
import { useManualRefresh } from "../../lib/useManualRefresh";
import { useEventStore } from "../../stores/events";
import type { EventEnvelope } from "../../types/api";
import { EventFeed } from "./components/EventFeed";
import { MetricTile } from "./components/MetricTile";
import { ScheduledTasksCard } from "./components/ScheduledTasksCard";
import { SignalRail } from "./components/SignalRail";

export function DashboardPage() {
  const statusQuery = useQuery({
    queryKey: ["system-status"],
    queryFn: api.systemStatus,
  });
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const statsQuery = useQuery({
    queryKey: ["stats-overview"],
    queryFn: api.statsOverview,
    refetchInterval: 5000,
  });
  const recentEventsQuery = useQuery({
    queryKey: ["recent-events"],
    queryFn: () =>
      api.listEvents({
        eventTypes: [],
        accountId: null,
        keyword: null,
        since: null,
        until: null,
        limit: 20,
      }),
    refetchInterval: 15_000,
  });
  const events = useEventStore((state) => state.events);
  const connected = useEventStore((state) => state.connected);
  const feedEvents = useMemo(() => {
    const merged = new Map<string, EventEnvelope>();
    for (const event of recentEventsQuery.data ?? []) {
      merged.set(event.eventId, event);
    }
    for (const event of events) {
      merged.set(event.eventId, event);
    }
    return [...merged.values()]
      .sort(
        (left, right) =>
          Date.parse(right.timestamp) - Date.parse(left.timestamp),
      )
      .slice(0, 20);
  }, [events, recentEventsQuery.data]);

  const status = statusQuery.data;
  const stats = statsQuery.data;
  const { refreshing, refresh: refreshAll } = useManualRefresh();

  const refresh = () => {
    void refreshAll(
      () => statusQuery.refetch(),
      () => accountsQuery.refetch(),
      () => statsQuery.refetch(),
    );
  };

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5">
      <PageHeader
        title="运行概览"
        description="账号、消息、转发与任务的整体状态；最近 24 小时统计与错误告警集中展示。"
        actions={
          <>
            <Badge
              tone={
                statusQuery.isError
                  ? "danger"
                  : statusQuery.isPending
                    ? "info"
                    : "success"
              }
            >
              {statusQuery.isError
                ? "后端未连接"
                : statusQuery.isPending
                  ? "正在连接"
                  : "运行中"}
            </Badge>
            <Button
              variant="outline"
              size="sm"
              onClick={refresh}
              disabled={refreshing}
              aria-busy={refreshing}
            >
              <RefreshCw
                className={
                  refreshing
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              刷新状态
            </Button>
          </>
        }
      />

      {statusQuery.isError ? (
        <Alert tone="error" title="无法读取后端状态">
          {statusQuery.error instanceof Error
            ? statusQuery.error.message
            : "未知错误"}
        </Alert>
      ) : null}

      {statsQuery.isError ? (
        <Alert tone="error" title="无法读取运行统计">
          {statsQuery.error instanceof Error
            ? statsQuery.error.message
            : "未知错误"}
        </Alert>
      ) : null}

      {stats && stats.recentErrors.length > 0 ? (
        <Alert
          tone="error"
          title={`最近 24 小时有 ${stats.errorsRecent} 条错误事件`}
          action={
            <Link
              to="/monitoring"
              className="text-[12px] font-medium text-primary underline-offset-4 hover:underline focus-visible:outline-primary"
            >
              查看事件监控
            </Link>
          }
        >
          <ul className="mt-2 space-y-1.5">
            {stats.recentErrors.slice(0, 3).map((event) => (
              <li
                key={event.eventId}
                className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5"
              >
                <span className="font-medium text-danger">
                  {eventLabel(event.eventType)}
                </span>
                <span className="min-w-0 flex-1 truncate">
                  {eventSummary(event)}
                </span>
                <span className="shrink-0 font-mono text-[11px] text-secondary">
                  {formatDateTime(event.timestamp)}
                </span>
              </li>
            ))}
          </ul>
        </Alert>
      ) : null}

      <SignalRail
        accounts={accountsQuery.data ?? []}
        loading={accountsQuery.isPending}
      />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <MetricTile
          icon={Users}
          label="账号"
          value={stats ? `${stats.accountsOnline}/${stats.accountsTotal}` : "—"}
          hint="在线 / 已登记"
        />
        <MetricTile
          icon={Inbox}
          label="最近 24 小时消息"
          value={stats ? String(stats.messagesRecent) : "—"}
          hint="本地索引消息数"
        />
        <MetricTile
          icon={ArrowRightLeft}
          label="转发成功率"
          value={
            stats ? `${Math.round(stats.forwardSuccessRate * 100)}%` : "—"
          }
          hint={
            stats
              ? `成功 ${stats.forwardsRecent.succeeded} · 失败 ${stats.forwardsRecent.failed}`
              : "最近 24 小时投递"
          }
        />
        <MetricTile
          icon={CalendarClock}
          label="定时任务"
          value={stats ? `${stats.tasksEnabled}/${stats.tasksTotal}` : "—"}
          hint={stats ? `规则 ${stats.rulesTotal} 条` : "启用 / 全部"}
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 text-[12px] text-secondary">
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <span className="inline-flex items-center gap-1.5">
            <span
              className="h-1.5 w-1.5 rounded-full bg-primary/60"
              aria-hidden="true"
            />
            最近 {stats?.windowHours ?? 24} 小时
          </span>
          <span>
            会话{" "}
            <span className="font-mono text-secondary">
              {stats?.chatsTotal ?? "—"}
            </span>
          </span>
          <span>
            群组{" "}
            <span className="font-mono text-secondary">
              {stats?.groupsTotal ?? "—"}
            </span>
          </span>
          <span>
            频道{" "}
            <span className="font-mono text-secondary">
              {stats?.channelsTotal ?? "—"}
            </span>
          </span>
        </div>
        <span
          className="flex min-w-0 items-center gap-1.5"
          title={status?.dataDir ? `数据目录：${status.dataDir}` : undefined}
        >
          <FolderOpen
            className="h-3.5 w-3.5 shrink-0 text-muted"
            strokeWidth={1.75}
            aria-hidden="true"
          />
          <span className="min-w-0 truncate font-mono text-[11px]">
            {status?.dataDir ?? "—"}
          </span>
        </span>
      </div>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1.55fr)_minmax(340px,1fr)]">
        <EventFeed
          events={feedEvents}
          connected={connected}
          loading={recentEventsQuery.isPending && events.length === 0}
        />
        <ScheduledTasksCard />
      </div>
    </div>
  );
}
