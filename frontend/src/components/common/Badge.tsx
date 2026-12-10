import type { HTMLAttributes } from "react";

import { cn } from "../../lib/utils";

type BadgeTone = "neutral" | "petrol" | "signal" | "ok" | "warn" | "err";

const toneStyles: Record<BadgeTone, string> = {
  neutral: "border-line bg-paper text-muted",
  petrol: "border-petrol/25 bg-petrol/10 text-petrol",
  signal: "border-signal/30 bg-signal/10 text-signal",
  ok: "border-ok/25 bg-ok/10 text-ok",
  warn: "border-warn/25 bg-warn/10 text-warn",
  err: "border-err/25 bg-err/10 text-err",
};

interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: BadgeTone;
}

export function Badge({ tone = "neutral", className, ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.14em]",
        toneStyles[tone],
        className,
      )}
      {...props}
    />
  );
}
