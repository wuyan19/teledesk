import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  ChevronRight,
  RefreshCw,
  Search,
} from "lucide-react";
import { useState, type FormEvent } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { api } from "../../lib/api";
import { useManualRefresh } from "../../lib/useManualRefresh";
import {
  errorMessage,
  eventLabel,
  eventSummary,
  eventTone,
  formatDateTimeSeconds,
} from "../../lib/format";

const eventGroups: { value: string; label: string; types: string[] }[] = [
  { value: "all", label: "全部事件", types: [] },
  { value: "account", label: "账号授权", types: ["account.authorization"] },
  { value: "connection", label: "连接状态", types: ["telegram.connection"] },
  {
    value: "message",
    label: "消息事件",
    types: ["message.new", "message.updated"],
  },
  {
    value: "forward",
    label: "转发事件",
    types: ["forward.started", "forward.completed", "forward.failed"],
  },
  {
    value: "automation",
    label: "自动化事件",
    types: ["automation.triggered", "automation.failed", "task.failed"],
  },
  {
    value: "system",
    label: "系统事件",
    types: ["system.error", "system.status"],
  },
];

const ranges: { value: string; label: string; hours: number | null }[] = [
  { value: "1h", label: "最近 1 小时", hours: 1 },
  { value: "24h", label: "最近 24 小时", hours: 24 },
  { value: "7d", label: "最近 7 天", hours: 24 * 7 },
  { value: "all", label: "全部时间", hours: null },
];

function sinceFor(range: string): string | null {
  const hours = ranges.find((item) => item.value === range)?.hours;
  if (!hours) {
    return null;
  }
  return new Date(Date.now() - hours * 60 * 60 * 1000).toISOString();
}

export function MonitoringPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data ?? [];

  const [eventGroup, setEventGroup] = useState("all");
  const [accountId, setAccountId] = useState("");
  const [range, setRange] = useState("24h");
  const [keywordDraft, setKeywordDraft] = useState("");
  const [keyword, setKeyword] = useState("");

  const types =
    eventGroups.find((item) => item.value === eventGroup)?.types ?? [];
  const eventsQuery = useQuery({
    queryKey: ["events", eventGroup, accountId, range, keyword],
    queryFn: () =>
      api.listEvents({
        eventTypes: types,
        accountId: accountId || null,
        keyword: keyword || null,
        since: sinceFor(range),
        until: null,
        limit: 300,
      }),
    refetchInterval: 3000,
  });
  const events = eventsQuery.data ?? [];
  const { refreshing, refresh } = useManualRefresh();
  const hasFilters =
    eventGroup !== "all" ||
    accountId !== "" ||
    range !== "24h" ||
    Boolean(keyword);

  const submitSearch = (event: FormEvent) => {
    event.preventDefault();
    setKeyword(keywordDraft.trim());
  };

  const clearFilters = () => {
    setEventGroup("all");
    setAccountId("");
    setRange("24h");
    setKeywordDraft("");
    setKeyword("");
  };

  const accountLabel = (id: string | null) => {
    if (!id) {
      return "系统";
    }
    const account = accounts.find((item) => item.id === id);
    return account?.displayName || `#${id.slice(0, 8)}`;
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="事件监控"
        description="授权、连接、消息、转发与自动化事件会落库并在这里按条件查询；服务端保留最近的历史事件。"
        actions={
          <>
            <Badge tone={eventsQuery.isError ? "danger" : "neutral"}>
              {events.length} 条事件
            </Badge>
            <Button
              variant="outline"
              size="sm"
              onClick={() => void refresh(() => eventsQuery.refetch())}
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
              刷新
            </Button>
          </>
        }
      />

      <Card className="mt-6 p-4">
        <div className="grid gap-3 md:grid-cols-[minmax(150px,0.7fr)_1fr_1fr_minmax(200px,1.4fr)]">
          <label className="block" htmlFor="event-group">
            <span className="field-label">事件类型</span>
            <select
              id="event-group"
              value={eventGroup}
              onChange={(event) => setEventGroup(event.target.value)}
              className="field mt-2"
            >
              {eventGroups.map((group) => (
                <option key={group.value} value={group.value}>
                  {group.label}
                </option>
              ))}
            </select>
          </label>

          <label className="block" htmlFor="event-account">
            <span className="field-label">账号</span>
            <select
              id="event-account"
              value={accountId}
              onChange={(event) => setAccountId(event.target.value)}
              disabled={!accounts.length}
              className="field mt-2"
            >
              <option value="">全部账号 / 系统</option>
              {accounts.map((account) => (
                <option key={account.id} value={account.id}>
                  {account.displayName || account.phone}
                </option>
              ))}
            </select>
          </label>

          <label className="block" htmlFor="event-range">
            <span className="field-label">时间范围</span>
            <select
              id="event-range"
              value={range}
              onChange={(event) => setRange(event.target.value)}
              className="field mt-2"
            >
              {ranges.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
          </label>

          <form onSubmit={submitSearch} className="block">
            <label htmlFor="event-keyword" className="field-label">
              关键词
            </label>
            <div className="mt-2 flex gap-2">
              <div className="relative min-w-0 flex-1">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted"
                  strokeWidth={1.75}
                  aria-hidden="true"
                />
                <input
                  id="event-keyword"
                  value={keywordDraft}
                  onChange={(event) => setKeywordDraft(event.target.value)}
                  placeholder="事件类型、错误信息或负载"
                  className="field pr-2 pl-8"
                />
              </div>
              <Button type="submit" variant="outline" size="sm" className="h-9">
                搜索
              </Button>
            </div>
          </form>
        </div>

        <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
          <p className="text-[11px] text-secondary">
            {keyword ? (
              <>
                当前关键词：
                <span className="font-mono text-secondary">{keyword}</span>
              </>
            ) : (
              "筛选条件变化后自动刷新事件；最多显示最近 300 条。"
            )}
          </p>
          {hasFilters ? (
            <Button
              variant="ghost"
              size="sm"
              onClick={clearFilters}
            >
              清除筛选
            </Button>
          ) : null}
        </div>
      </Card>

      <Card className="mt-4 overflow-hidden">
        {eventsQuery.isPending ? (
          <LoadingState label="正在读取事件…" />
        ) : eventsQuery.isError ? (
          <div className="p-4">
            <Alert tone="error" title="无法读取事件">
              {errorMessage(eventsQuery.error)}
            </Alert>
          </div>
        ) : events.length === 0 ? (
          <EmptyState
            icon={Activity}
            title="没有匹配的事件"
            description={
              hasFilters
                ? "当前筛选条件下没有事件，可以扩大时间范围或清除筛选。"
                : "新的授权、连接、消息、转发与自动化事件会持续写入事件监控。"
            }
            action={
              hasFilters ? (
                <Button variant="outline" size="sm" onClick={clearFilters}>
                  清除筛选
                </Button>
              ) : null
            }
            className="py-14"
          />
        ) : (
          <ul className="divide-y divide-border">
            {events.map((event) => {
              const summary = eventSummary(event);
              const hasSummary = summary !== event.eventType;
              return (
                <li key={event.eventId}>
                  <details className="group">
                    <summary className="flex cursor-pointer list-none items-start gap-3 px-5 py-3 transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary [&::-webkit-details-marker]:hidden">
                      <ChevronRight
                        className="mt-0.5 h-4 w-4 shrink-0 text-muted transition-transform group-open:rotate-90"
                        strokeWidth={1.75}
                        aria-hidden="true"
                      />
                      <Badge
                        tone={eventTone(event.eventType)}
                        className="shrink-0"
                      >
                        {eventLabel(event.eventType)}
                      </Badge>
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-[13px] text-ink">
                          {hasSummary ? summary : event.eventType}
                        </p>
                        <p className="mt-1 flex items-center gap-2 font-mono text-[11px] text-secondary">
                          {hasSummary ? (
                            <>
                              <span>{event.eventType}</span>
                              <span>·</span>
                            </>
                          ) : null}
                          <span>{accountLabel(event.accountId)}</span>
                        </p>
                      </div>
                      <span className="shrink-0 font-mono text-[11px] text-secondary">
                        {formatDateTimeSeconds(event.timestamp)}
                      </span>
                    </summary>
                    <div className="border-t border-border bg-surface-secondary px-5 py-3">
                      <p className="micro-label mb-2">
                        负载 · {event.eventId}
                      </p>
                <pre className="max-h-72 overflow-auto rounded-control border border-border bg-surface-secondary p-3 font-mono text-[11px] leading-relaxed text-ink/80 whitespace-pre-wrap break-all">
                        {JSON.stringify(event.payload, null, 2)}
                      </pre>
                    </div>
                  </details>
                </li>
              );
            })}
          </ul>
        )}
      </Card>
    </div>
  );
}
