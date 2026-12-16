import { ShieldCheck, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Link, NavLink } from "react-router-dom";

import { modules, navGroups } from "../../lib/navigation";
import { cn } from "../../lib/utils";
import { BrandMark } from "../common/BrandMark";

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  return (
    <>
      <div className="flex items-start justify-between gap-3 px-5 pt-5 pb-6">
        <Link
          to="/"
          onClick={onNavigate}
          aria-label="Teledesk 运行概览"
          className="flex min-w-0 items-center gap-3 rounded-control focus-visible:outline-primary"
        >
          <BrandMark className="h-10 w-10 shrink-0" />
          <span className="min-w-0">
            <span className="block font-mono text-[12px] font-medium tracking-[0.2em] text-ink">
              TELEDESK
            </span>
            <span className="mt-1 block text-[11px] text-secondary">
              Telegram 管理台
            </span>
          </span>
        </Link>
        {onNavigate ? (
          <button
            type="button"
            data-autofocus
            onClick={onNavigate}
            aria-label="关闭导航"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-control text-secondary transition-colors hover:bg-surface-hover hover:text-ink focus-visible:outline-primary"
          >
            <X className="h-4 w-4" strokeWidth={1.75} />
          </button>
        ) : null}
      </div>

      <nav
        aria-label="主导航"
        className="flex-1 space-y-5 overflow-y-auto px-3 pb-4"
      >
        {navGroups.map((group) => (
          <div key={group.key}>
            <p className="px-3 pb-2 text-[11px] font-medium tracking-[0.06em] text-secondary">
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
                      onClick={onNavigate}
                      className={({ isActive }) =>
                        cn(
                          "group relative flex items-center gap-3 rounded-control px-3 py-2 text-[13px] transition-colors duration-150 focus-visible:outline-primary",
                          isActive
                            ? "bg-surface-selected font-medium text-ink"
                            : "text-secondary hover:bg-surface-hover hover:text-ink",
                        )
                      }
                    >
                      {({ isActive }) => (
                        <>
                          <Icon
                            className={cn(
                              "h-4 w-4 shrink-0",
                              isActive && "text-primary",
                            )}
                            strokeWidth={1.75}
                            aria-hidden="true"
                          />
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

      <div className="border-t border-border px-5 py-4">
        <p className="flex items-center gap-2 text-[12px] text-secondary">
          <ShieldCheck
            className="h-3.5 w-3.5 shrink-0 text-muted"
            strokeWidth={1.75}
            aria-hidden="true"
          />
          本地数据
        </p>
        <p className="mt-1 pl-5.5 text-[11px] leading-4 text-muted">
          账号与凭据只保存在本机
        </p>
      </div>
    </>
  );
}

export function Sidebar() {
  return (
    <aside className="hidden w-60 shrink-0 flex-col border-r border-border bg-sidebar md:flex">
      <SidebarContent />
    </aside>
  );
}

/** 窄屏下的模态导航抽屉。 */
export function MobileSidebar({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLElement>(null);
  const onCloseRef = useRef(onClose);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    if (!open) {
      return;
    }
    const previousFocus =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onCloseRef.current();
        return;
      }
      if (event.key !== "Tab" || !panelRef.current) {
        return;
      }
      const focusable = Array.from(
        panelRef.current.querySelectorAll<HTMLElement>(
          "a[href], button:not([disabled])",
        ),
      ).filter((element) => element.offsetParent !== null);
      if (focusable.length === 0) {
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    const timer = window.setTimeout(() => {
      panelRef.current?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    }, 0);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("keydown", handleKeyDown);
      previousFocus?.focus?.();
    };
  }, [open]);

  if (!open) {
    return null;
  }

  return createPortal(
    <div
      className="fixed inset-0 z-40 md:hidden"
      role="dialog"
      aria-modal="true"
      aria-label="主导航"
    >
      <button
        type="button"
        aria-label="关闭导航"
        className="animate-overlay-in absolute inset-0 bg-scrim/60"
        onClick={onClose}
      />
      <aside
        ref={panelRef}
        className="animate-drawer-in relative flex h-full w-[280px] max-w-[86vw] flex-col border-r border-border bg-sidebar shadow-overlay"
      >
        <SidebarContent onNavigate={onClose} />
      </aside>
    </div>,
    document.body,
  );
}
