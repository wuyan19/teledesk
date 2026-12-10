import { Activity } from "lucide-react";

import { eventLabel, formatTime } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { EventEnvelope } from "../../../types/api";

interface EventFeedProps {
  events: EventEnvelope[];
  connected: boolean;
}

export function EventFeed({ events, connected }: EventFeedProps) {
  return (
    <section className="flex h-full flex-col rounded-xl border border-line bg-surface">
      <header className="flex items-center justify-between border-b border-line px-5 py-4">
        <div>
          <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
            事件通道
          </p>
          <h2 className="mt-1 text-[13px] font-medium text-ink">最近事件</h2>
        </div>
        <span className="flex items-center gap-2 font-mono text-[10px] uppercase tracking-[0.12em] text-muted">
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              connected ? "live-dot bg-ok" : "bg-muted/40",
            )}
          />
          {connected ? "监听中" : "未连接"}
        </span>
      </header>

      <div className="flex-1">
        {events.length === 0 ? (
          <div className="flex h-full min-h-[200px] flex-col items-center justify-center gap-2 px-6 text-center">
            <Activity className="h-5 w-5 text-muted/50" strokeWidth={1.5} />
            <p className="text-[13px] text-muted">事件通道已就绪，等待第一条事件</p>
            <p className="max-w-xs text-[11px] leading-relaxed text-muted/70">
              阶段 2 接入账号后，授权、连接与消息事件会实时出现在这里。
            </p>
          </div>
        ) : (
          <ul className="divide-y divide-line">
            {events.map((event) => (
              <li key={event.eventId} className="flex items-start gap-3 px-5 py-3">
                <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-petrol/60" />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[12px] text-ink">
                    {eventLabel(event.eventType)}
                  </p>
                  <p className="mt-0.5 font-mono text-[10px] text-muted">
                    {event.eventType}
                  </p>
                </div>
                <span className="font-mono text-[10px] text-muted">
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
