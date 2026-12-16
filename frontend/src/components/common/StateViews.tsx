import { Loader2, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "../../lib/utils";

interface EmptyStateProps {
  icon?: LucideIcon;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
  className?: string;
}

/** 带下一步动作的空状态，避免出现只有一句提示的“死胡同”。 */
export function EmptyState({
  icon: Icon,
  title,
  description,
  action,
  className,
}: EmptyStateProps) {
  return (
    <div
      className={cn(
        "flex flex-col items-center justify-center px-6 py-12 text-center",
        className,
      )}
    >
      {Icon ? (
        <span className="flex h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary">
          <Icon className="h-4.5 w-4.5 text-secondary" strokeWidth={1.6} />
        </span>
      ) : null}
      <p className="mt-3 text-[14px] font-medium text-secondary">{title}</p>
      {description ? (
        <p className="mt-1 max-w-sm text-[12px] leading-relaxed text-secondary">
          {description}
        </p>
      ) : null}
      {action ? <div className="mt-3">{action}</div> : null}
    </div>
  );
}

export function LoadingState({
  label = "正在加载…",
  className,
}: {
  label?: string;
  className?: string;
}) {
  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(
        "flex items-center justify-center gap-2 px-5 py-10 text-[12px] text-secondary",
        className,
      )}
    >
      <Loader2 className="h-4 w-4 animate-spin" strokeWidth={1.75} />
      {label}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return (
    <div
      aria-hidden="true"
        className={cn("animate-pulse rounded bg-surface-hover", className)}
    />
  );
}
