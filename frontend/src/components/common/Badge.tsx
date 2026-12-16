import type { HTMLAttributes } from "react";

import { cn } from "../../lib/utils";

export type BadgeTone =
  | "neutral"
  | "primary"
  | "success"
  | "warning"
  | "danger"
  | "info"
  | "offline";

const toneStyles: Record<BadgeTone, string> = {
  neutral: "border-border bg-surface-secondary text-secondary",
  primary: "border-primary/25 bg-primary-soft text-primary",
  success: "border-success/25 bg-success/10 text-success",
  warning: "border-warning/25 bg-warning/10 text-warning",
  danger: "border-danger/25 bg-danger/10 text-danger",
  info: "border-info/25 bg-info/10 text-info",
  offline: "border-offline/25 bg-offline/10 text-offline",
};

interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: BadgeTone;
}

export function Badge({ tone = "neutral", className, ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] leading-4 font-medium",
        toneStyles[tone],
        className,
      )}
      {...props}
    />
  );
}
