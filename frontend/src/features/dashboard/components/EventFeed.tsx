import { Activity, ArrowUpRight } from "lucide-react";
import { Link } from "react-router-dom";

import { eventLabel, formatTime } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { EventEnvelope } from "../../../types/api";
import {
  EmptyState,
  LoadingState,
} from "../../../components/common/StateViews";

interface EventFeedProps {
  events: EventEnvelope[];
  connected: boolean;
  loading?: boolean;
}

export function EventFeed({ events, connected, loading = false }: EventFeedProps) {
  return (
    <section className="flex h-full flex-col rounded-panel border border-border bg-surface">
      <header className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
        <div>
          <p className="micro-label">事件通道</p>
          <h2 className="mt-1 text-[14px] font-medium text-ink">最近事件</h2>
        </div>
        <div className="flex items-center gap-3">
          <span className="flex items-center gap-2 text-[11px] text-secondary">
            <span
              className={cn(
                "h-1.5 w-1.5 rounded-full",
                connected ? "live-dot bg-success" : "bg-offline",
              )}
              aria-hidden="true"
            />
            {connected ? "监听中" : "未连接"}
          </span>
          <Link
            to="/monitoring"
            className="inline-flex items-center gap-1 text-[12px] font-medium text-primary transition-colors hover:text-primary-hover focus-visible:outline-primary"
          >
            全部
            <ArrowUpRight className="h-3.5 w-3.5" strokeWidth={1.75} />
          </Link>
        </div>
      </header>

      <div className="flex-1">
        {loading ? (
          <LoadingState
            label="正在读取最近事件…"
            className="min-h-[220px]"
          />
        ) : events.length === 0 ? (
          <EmptyState
            icon={Activity}
            title="还没有事件"
            description="授权、连接、消息、转发与自动化事件会实时出现在这里。"
            className="min-h-[220px]"
          />
        ) : (
          <ul className="divide-y divide-border">
            {events.map((event) => (
              <li key={event.eventId} className="flex items-start gap-3 px-5 py-3">
                <span
                  className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-primary/60"
                  aria-hidden="true"
                />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] text-ink">
                    {eventLabel(event.eventType)}
                  </p>
                  <p className="mt-0.5 font-mono text-[11px] text-secondary">
                    {event.eventType}
                  </p>
                </div>
                <span className="shrink-0 font-mono text-[11px] text-secondary">
                  {formatTime(event.timestamp)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
