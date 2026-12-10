import { ArrowRight } from "lucide-react";

import { accountStatusLabels } from "../../../lib/format";
import type { Account } from "../../../types/api";

interface SignalRailProps {
  accounts: Account[];
}

/** 线路状态：每个 Telegram 账号一条独立线路，体现多账号隔离模型。 */
export function SignalRail({ accounts }: SignalRailProps) {
  return (
    <section className="overflow-hidden rounded-xl bg-ink text-paper">
      <div className="flex flex-wrap items-center justify-between gap-3 px-6 pt-5">
        <div>
          <p className="font-mono text-[9px] uppercase tracking-[0.24em] text-paper/40">
            线路状态
          </p>
          <h2 className="mt-1 text-[13px] text-paper/80">
            每个账号一条独立线路 · TDLib 客户端与数据目录隔离
          </h2>
        </div>
        <span className="font-mono text-[11px] text-paper/50">
          {accounts.length} 条线路
        </span>
      </div>

      <div className="px-6 pb-6 pt-5">
        {accounts.length === 0 ? (
          <div className="flex items-center gap-4">
            <span className="flex h-3 w-3 items-center justify-center rounded-full border border-paper/30">
              <span className="h-1 w-1 rounded-full bg-paper/40" />
            </span>
            <div className="rail-line h-px flex-1" />
            <span className="flex items-center gap-2 font-mono text-[10px] uppercase tracking-[0.14em] text-paper/45">
              等待账号接入
              <ArrowRight className="h-3 w-3" strokeWidth={1.5} />
              阶段 2
            </span>
          </div>
        ) : (
          <div className="flex flex-wrap gap-3">
            {accounts.map((account) => (
              <div
                key={account.id}
                className="flex min-w-[180px] flex-1 items-center gap-3 rounded-lg border border-paper/10 bg-paper/5 px-4 py-3"
              >
                <span
                  className={
                    account.status === "online"
                      ? "live-dot h-2 w-2 shrink-0 rounded-full bg-ok"
                      : "h-2 w-2 shrink-0 rounded-full bg-paper/35"
                  }
                />
                <div className="min-w-0">
                  <p className="truncate text-[13px] text-paper/85">
                    {account.displayName || account.phone}
                  </p>
                  <p className="font-mono text-[10px] uppercase tracking-[0.12em] text-paper/40">
                    {accountStatusLabels[account.status]}
                  </p>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
