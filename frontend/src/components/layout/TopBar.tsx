import { useQuery } from "@tanstack/react-query";
import { ChevronRight, Menu, Moon, Sun } from "lucide-react";
import { useEffect } from "react";
import { useLocation } from "react-router-dom";

import { api } from "../../lib/api";
import { modules, moduleByPath } from "../../lib/navigation";
import { cn } from "../../lib/utils";
import { useEventStore } from "../../stores/events";
import { useThemeStore } from "../../stores/theme";
import { IconButton } from "../common/IconButton";

export function TopBar({ onMenu }: { onMenu: () => void }) {
  const { pathname } = useLocation();
  const current = moduleByPath(pathname) ?? modules[0];
  const connected = useEventStore((state) => state.connected);
  const theme = useThemeStore((state) => state.resolved);
  const setThemeMode = useThemeStore((state) => state.setMode);
  const statusQuery = useQuery({
    queryKey: ["system-status"],
    queryFn: api.systemStatus,
  });

  useEffect(() => {
    document.title = `${current.label} · Teledesk`;
  }, [current.label]);

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border bg-background px-4 sm:px-6 lg:px-8">
      <div className="flex min-w-0 items-center gap-2">
        <IconButton
          label="打开导航"
          className="-ml-1 md:hidden"
          onClick={onMenu}
        >
          <Menu className="h-4 w-4" strokeWidth={1.75} />
        </IconButton>
        <nav
          aria-label="面包屑"
          className="flex min-w-0 items-center gap-1 text-[12px]"
        >
          <span className="hidden shrink-0 text-secondary sm:inline">Teledesk</span>
          <ChevronRight
            className="hidden h-3.5 w-3.5 shrink-0 text-muted sm:block"
            strokeWidth={1.75}
            aria-hidden="true"
          />
          <span className="hidden shrink-0 text-secondary sm:inline">
            {current.groupLabel}
          </span>
          <ChevronRight
            className="hidden h-3.5 w-3.5 shrink-0 text-muted sm:block"
            strokeWidth={1.75}
            aria-hidden="true"
          />
          <span className="truncate font-medium text-ink">{current.label}</span>
        </nav>
      </div>

      <div className="flex shrink-0 items-center gap-2 sm:gap-3">
        <IconButton
          label={theme === "dark" ? "切换到浅色模式" : "切换到深色模式"}
          onClick={() => setThemeMode(theme === "dark" ? "light" : "dark")}
        >
          {theme === "dark" ? (
            <Sun className="h-4 w-4" strokeWidth={1.75} />
          ) : (
            <Moon className="h-4 w-4" strokeWidth={1.75} />
          )}
        </IconButton>
        <span
          className="flex items-center gap-2 rounded-full border border-border bg-surface px-2.5 py-1 text-[11px] text-secondary"
          title={
            connected
              ? "正在接收账号、消息、转发与自动化事件"
              : "事件通道尚未建立连接"
          }
        >
          <span
            className={cn(
              "h-1.5 w-1.5 shrink-0 rounded-full",
              connected ? "live-dot bg-success" : "bg-offline",
            )}
            aria-hidden="true"
          />
          <span className="hidden sm:inline">
            事件流{connected ? "已连接" : "未连接"}
          </span>
          <span className="sr-only sm:hidden">
            事件流{connected ? "已连接" : "未连接"}
          </span>
        </span>
        <span
          className="hidden font-mono text-[12px] text-secondary sm:inline"
          title={statusQuery.isError ? "无法读取版本" : undefined}
        >
          v{statusQuery.data?.version ?? "—"}
        </span>
      </div>
    </header>
  );
}
