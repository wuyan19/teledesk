import { ArrowRight, Loader2 } from "lucide-react";
import { Link } from "react-router-dom";

import { accountStatusLabels } from "../../../lib/format";
import type { Account } from "../../../types/api";

interface SignalRailProps {
  accounts: Account[];
  loading?: boolean;
}

/** 线路状态：每个 Telegram 账号一条独立线路，体现多账号隔离模型。 */
export function SignalRail({ accounts, loading = false }: SignalRailProps) {
  return (
    <section className="overflow-hidden rounded-panel border border-border bg-surface text-ink">
      <div className="flex flex-wrap items-center justify-between gap-3 px-6 pt-5">
        <div>
          <p className="text-[11px] font-medium tracking-[0.08em] text-secondary">
            线路状态
          </p>
          <h2 className="mt-1.5 text-[14px] leading-5 text-ink">
            每个账号一条独立线路，客户端与数据目录相互隔离。
          </h2>
        </div>
        <span className="font-mono text-[12px] text-muted">
          {accounts.length} 条线路
        </span>
      </div>

      <div className="px-6 pt-5 pb-6">
        {loading ? (
          <div className="flex items-center gap-2 text-[12px] text-secondary">
            <Loader2 className="h-3.5 w-3.5 animate-spin" strokeWidth={1.75} />
            正在读取账号状态…
          </div>
        ) : accounts.length === 0 ? (
          <div className="flex items-center gap-3">
            <span className="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border border-border-strong">
              <span className="h-1 w-1 rounded-full bg-offline" />
            </span>
            <div className="rail-line h-px flex-1" />
            <Link
              to="/accounts"
              className="flex shrink-0 items-center gap-1.5 text-[12px] text-primary transition-colors hover:text-primary-hover focus-visible:outline-primary"
            >
              添加账号
              <ArrowRight className="h-3.5 w-3.5" strokeWidth={1.75} />
            </Link>
          </div>
        ) : (
          <div className="flex flex-wrap gap-3">
            {accounts.map((account) => (
              <Link
                key={account.id}
                to="/accounts"
                className="group flex min-w-[200px] flex-1 items-center gap-3 rounded-control border border-border bg-surface-secondary px-4 py-3 transition-colors hover:border-border-strong hover:bg-surface-hover focus-visible:outline-primary"
                title={`查看账号 ${account.displayName || account.phone}`}
              >
                <span
                  className={
                    account.status === "online"
                      ? "live-dot h-2 w-2 shrink-0 rounded-full bg-success"
                      : account.status === "connecting"
                        ? "h-2 w-2 shrink-0 rounded-full bg-info"
                        : account.status === "failed"
                          ? "h-2 w-2 shrink-0 rounded-full bg-danger"
                          : account.status === "offline"
                            ? "h-2 w-2 shrink-0 rounded-full bg-offline"
                            : "h-2 w-2 shrink-0 rounded-full bg-warning"
                  }
                  aria-hidden="true"
                />
                <span className="min-w-0">
                  <span className="block truncate text-[13px] text-ink">
                    {account.displayName || account.phone}
                  </span>
                  <span className="mt-0.5 block text-[11px] text-secondary">
                    {accountStatusLabels[account.status]}
                  </span>
                </span>
              </Link>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
