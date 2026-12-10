import { NavLink } from "react-router-dom";

import { modules, navGroups } from "../../lib/navigation";
import { cn } from "../../lib/utils";

export function Sidebar() {
  return (
    <aside className="hidden w-60 shrink-0 flex-col bg-ink md:flex">
      <div className="flex items-center gap-3 px-5 py-6">
        <div className="relative flex h-9 w-9 items-center justify-center rounded-md bg-petrol">
          <span className="font-mono text-lg font-medium leading-none text-paper">T</span>
          <span className="absolute -right-1 -top-1 h-2 w-2 rounded-full bg-signal ring-2 ring-ink" />
        </div>
        <div>
          <p className="font-mono text-[12px] font-medium tracking-[0.22em] text-paper">
            TELEDESK
          </p>
          <p className="mt-0.5 text-[11px] text-paper/45">Telegram 管理台</p>
        </div>
      </div>

      <nav className="flex-1 space-y-6 overflow-y-auto px-3 pb-4">
        {navGroups.map((group) => (
          <div key={group.key}>
            <p className="px-2 pb-2 font-mono text-[9px] uppercase tracking-[0.24em] text-paper/30">
              {group.label}
            </p>
            <div className="space-y-0.5">
              {modules
                .filter((module) => module.group === group.key)
                .map((module) => {
                  const Icon = module.icon;
                  return (
                    <NavLink
                      key={module.key}
                      to={module.path}
                      end={module.path === "/"}
                      className={({ isActive }) =>
                        cn(
                          "group relative flex items-center gap-3 rounded-md px-3 py-2 text-[13px] transition-colors",
                          isActive
                            ? "bg-paper/10 text-paper"
                            : "text-paper/55 hover:bg-paper/5 hover:text-paper/85",
                        )
                      }
                    >
                      {({ isActive }) => (
                        <>
                          <span
                            className={cn(
                              "absolute left-0 top-1/2 h-4 w-0.5 -translate-y-1/2 rounded-full bg-signal transition-opacity",
                              isActive ? "opacity-100" : "opacity-0",
                            )}
                          />
                          <Icon className="h-4 w-4 shrink-0" strokeWidth={1.75} />
                          <span className="truncate">{module.label}</span>
                        </>
                      )}
                    </NavLink>
                  );
                })}
            </div>
          </div>
        ))}
      </nav>

      <div className="border-t border-paper/10 px-5 py-4">
        <p className="font-mono text-[9px] uppercase tracking-[0.24em] text-paper/30">
          当前阶段
        </p>
        <p className="mt-1.5 flex items-center gap-2 text-[12px] text-paper/70">
          <span className="h-1.5 w-1.5 rounded-full bg-signal" />
          阶段 2 · Telegram 核心
        </p>
      </div>
    </aside>
  );
}
