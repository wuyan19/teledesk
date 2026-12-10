import { useQuery } from "@tanstack/react-query";
import { useLocation } from "react-router-dom";

import { api } from "../../lib/api";
import { modules, moduleByPath } from "../../lib/navigation";
import { cn } from "../../lib/utils";
import { useEventStore } from "../../stores/events";

export function TopBar() {
  const { pathname } = useLocation();
  const current = moduleByPath(pathname) ?? modules[0];
  const connected = useEventStore((state) => state.connected);
  const statusQuery = useQuery({
    queryKey: ["system-status"],
    queryFn: api.systemStatus,
  });

  return (
    <header className="flex h-16 shrink-0 items-center justify-between border-b border-line px-6 lg:px-9">
      <div>
        <p className="font-mono text-[9px] uppercase tracking-[0.22em] text-muted">
          Teledesk / {current.groupLabel}
        </p>
        <p className="mt-0.5 text-[13px] font-medium text-ink">{current.label}</p>
      </div>

      <div className="flex items-center gap-4">
        <div className="flex items-center gap-2 font-mono text-[10px] uppercase tracking-[0.12em] text-muted">
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              connected ? "live-dot bg-ok" : "bg-muted/40",
            )}
          />
          事件通道 {connected ? "已连接" : "待连接"}
        </div>
        <div className="h-7 w-px bg-line" />
        <span className="font-mono text-[11px] text-muted">
          v{statusQuery.data?.version ?? "—"}
        </span>
      </div>
    </header>
  );
}
