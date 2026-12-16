import type { LucideIcon } from "lucide-react";

interface MetricTileProps {
  label: string;
  value: string;
  hint?: string;
  icon: LucideIcon;
}

export function MetricTile({ label, value, hint, icon: Icon }: MetricTileProps) {
  return (
    <div className="rounded-panel border border-border bg-surface p-5">
      <div className="flex items-center justify-between gap-3">
        <p className="micro-label">{label}</p>
        <Icon
          className="h-4 w-4 shrink-0 text-muted"
          strokeWidth={1.75}
          aria-hidden="true"
        />
      </div>
      <p className="mt-3 truncate font-mono text-[26px] leading-none tracking-tight text-ink tabular-nums">
        {value}
      </p>
      {hint ? (
        <p className="mt-2 text-[12px] leading-5 text-secondary">{hint}</p>
      ) : null}
    </div>
  );
}
