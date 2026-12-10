import { useQuery } from "@tanstack/react-query";
import { Inbox, RefreshCw } from "lucide-react";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import {
  accountStatusLabels,
  accountStatusTones,
  formatDateTime,
} from "../../lib/format";
import { cn } from "../../lib/utils";

export function AccountsPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data ?? [];

  return (
    <div className="mx-auto max-w-5xl">
      <PageHeader
        eyebrow="Resources"
        title="账号管理"
        description="每个 Telegram 账号使用独立 TDLib 客户端与数据目录，授权信息与业务数据隔离。"
        actions={
          <Button size="sm" disabled>
            添加账号 · 阶段 2
          </Button>
        }
      />

      <Card className="mt-6 overflow-hidden">
        <header className="flex items-center justify-between border-b border-line px-5 py-4">
          <div className="flex items-center gap-2">
            <h2 className="text-[13px] font-medium text-ink">已登记账号</h2>
            <span className="font-mono text-[10px] text-muted">
              {accounts.length}
            </span>
          </div>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void accountsQuery.refetch()}
            disabled={accountsQuery.isFetching}
          >
            <RefreshCw
              className={
                accountsQuery.isFetching
                  ? "h-3.5 w-3.5 animate-spin"
                  : "h-3.5 w-3.5"
              }
            />
            刷新
          </Button>
        </header>

        {accountsQuery.isError ? (
          <div className="px-5 py-6 text-[12px] text-err">
            无法读取账号列表：
            {accountsQuery.error instanceof Error
              ? accountsQuery.error.message
              : "未知错误"}
          </div>
        ) : accounts.length === 0 ? (
          <div className="flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
            <Inbox className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
            <p className="text-[13px] text-muted">尚未添加 Telegram 账号</p>
            <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
              账号授权依赖 TDLib 登录流程，将在阶段 2 与 rtdlib 一起接入。TDLib
              原生库已随应用分发。
            </p>
          </div>
        ) : (
          <table className="w-full text-left text-[12px]">
            <thead className="bg-paper/60 font-mono text-[9px] uppercase tracking-[0.16em] text-muted">
              <tr>
                <th className="px-5 py-3 font-normal">账号</th>
                <th className="px-4 py-3 font-normal">状态</th>
                <th className="px-4 py-3 font-normal">授权</th>
                <th className="px-4 py-3 font-normal">手机号</th>
                <th className="px-5 py-3 font-normal">最近更新</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-line">
              {accounts.map((account) => (
                <tr key={account.id} className="hover:bg-paper/40">
                  <td className="px-5 py-3">
                    <p className="text-ink">
                      {account.displayName || account.phone}
                    </p>
                    <p className="mt-0.5 font-mono text-[10px] text-muted">
                      {account.id.slice(0, 8)}
                    </p>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={cn(
                        "font-mono text-[10px] uppercase tracking-[0.1em]",
                        accountStatusTones[account.status],
                      )}
                    >
                      {accountStatusLabels[account.status]}
                    </span>
                  </td>
                  <td className="px-4 py-3">
                    <Badge tone={account.authorized ? "ok" : "neutral"}>
                      {account.authorized ? "已授权" : "未授权"}
                    </Badge>
                  </td>
                  <td className="px-4 py-3 font-mono text-[11px] text-muted">
                    {account.phone}
                  </td>
                  <td className="px-5 py-3 font-mono text-[10px] text-muted">
                    {formatDateTime(account.updatedAt)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
    </div>
  );
}
