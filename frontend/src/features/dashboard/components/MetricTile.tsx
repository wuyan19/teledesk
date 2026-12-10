import type { LucideIcon } from "lucide-react";

interface MetricTileProps {
  label: string;
  value: string;
  hint?: string;
  icon: LucideIcon;
}

export function MetricTile({ label, value, hint, icon: Icon }: MetricTileProps) {
  return (
    <div className="rounded-xl border border-line bg-surface p-5">
      <div className="flex items-center justify-between">
        <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
          {label}
        </p>
        <Icon className="h-3.5 w-3.5 text-muted/60" strokeWidth={1.75} />
      </div>
      <p className="mt-3 truncate font-mono text-[24px] leading-none tracking-tight text-ink">
        {value}
      </p>
      {hint ? <p className="mt-2 text-[11px] text-muted">{hint}</p> : null}
    </div>
  );
}
