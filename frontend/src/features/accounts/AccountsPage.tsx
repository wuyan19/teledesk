import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Inbox, LogOut, RefreshCw, Trash2 } from "lucide-react";
import { useState } from "react";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import {
  accountStatusLabels,
  accountStatusTones,
  errorMessage,
  formatDateTime,
} from "../../lib/format";
import { cn } from "../../lib/utils";
import { LoginDialog } from "./LoginDialog";

export function AccountsPage() {
  const [loginOpen, setLoginOpen] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const queryClient = useQueryClient();

  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const settingsQuery = useQuery({
    queryKey: ["app-settings"],
    queryFn: api.appSettings,
  });
  const accounts = accountsQuery.data ?? [];

  const logoutMutation = useMutation({
    mutationFn: (accountId: string) => api.logout(accountId),
    onSuccess: () => {
      setActionError(null);
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    },
    onError: (error) => {
      setActionError(errorMessage(error));
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (accountId: string) => api.deleteAccount(accountId),
    onSuccess: () => {
      setActionError(null);
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    },
    onError: (error) => {
      setActionError(errorMessage(error));
    },
  });

  const telegramConfigured = settingsQuery.data?.telegramConfigured ?? false;

  return (
    <div className="mx-auto max-w-5xl">
      <PageHeader
        eyebrow="Resources"
        title="账号管理"
        description="每个 Telegram 账号使用独立 TDLib 客户端与数据目录，授权信息与业务数据隔离。"
        actions={
          <Button size="sm" onClick={() => setLoginOpen(true)}>
            添加账号
          </Button>
        }
      />

      {settingsQuery.data && !telegramConfigured ? (
        <p className="mt-3 rounded-lg border border-warn/30 bg-warn/5 px-4 py-3 text-[12px] leading-relaxed text-warn">
          未配置 Telegram API ID / API Hash。请先在应用配置文件中填写，再尝试登录。
        </p>
      ) : null}

      {actionError ? (
        <p className="mt-3 rounded-lg border border-err/30 bg-err/5 px-4 py-3 text-[12px] leading-relaxed text-err">
          {actionError}
        </p>
      ) : null}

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
            {errorMessage(accountsQuery.error)}
          </div>
        ) : accounts.length === 0 ? (
          <div className="flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
            <Inbox className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
            <p className="text-[13px] text-muted">尚未添加 Telegram 账号</p>
            <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
              使用手机号与 Telegram 验证码登录；每个账号拥有独立的 TDLib
              数据库与文件目录，敏感凭据不会写入日志。
            </p>
            <Button
              variant="outline"
              size="sm"
              className="mt-2"
              onClick={() => setLoginOpen(true)}
            >
              添加第一个账号
            </Button>
          </div>
        ) : (
          <table className="w-full text-left text-[12px]">
            <thead className="bg-paper/60 font-mono text-[9px] uppercase tracking-[0.16em] text-muted">
              <tr>
                <th className="px-5 py-3 font-normal">账号</th>
                <th className="px-4 py-3 font-normal">状态</th>
                <th className="px-4 py-3 font-normal">授权</th>
                <th className="px-4 py-3 font-normal">手机号</th>
                <th className="px-4 py-3 font-normal">最近更新</th>
                <th className="px-5 py-3 text-right font-normal">操作</th>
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
                  <td className="px-4 py-3 font-mono text-[10px] text-muted">
                    {formatDateTime(account.updatedAt)}
                  </td>
                  <td className="px-5 py-3 text-right">
                    <div className="flex items-center justify-end gap-1">
                      {account.authorized ? (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => logoutMutation.mutate(account.id)}
                          disabled={logoutMutation.isPending}
                        >
                          <LogOut className="h-3.5 w-3.5" />
                          退出登录
                        </Button>
                      ) : null}
                      <Button
                        variant="ghost"
                        size="sm"
                        className="text-err hover:bg-err/5"
                        disabled={deleteMutation.isPending}
                        onClick={() => {
                          const label = account.displayName || account.phone;
                          const confirmed = window.confirm(
                            `删除账号「${label}」？本机保存的该账号 TDLib 数据会一并清除，Telegram 侧会话不受影响。`,
                          );
                          if (confirmed) {
                            deleteMutation.mutate(account.id);
                          }
                        }}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        删除
                      </Button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>

      <LoginDialog
        open={loginOpen}
        telegramConfigured={telegramConfigured}
        onClose={() => {
          setLoginOpen(false);
          void queryClient.invalidateQueries({ queryKey: ["accounts"] });
        }}
      />
    </div>
  );
}
