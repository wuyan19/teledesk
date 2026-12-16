import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Inbox, Loader2, LogOut, RefreshCw, Trash2, UserPlus } from "lucide-react";
import { useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge, type BadgeTone } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { ConfirmDialog } from "../../components/common/ConfirmDialog";
import { PageHeader } from "../../components/common/PageHeader";
import {
  EmptyState,
  LoadingState,
} from "../../components/common/StateViews";
import { api } from "../../lib/api";
import {
  accountStatusLabels,
  errorMessage,
  formatDateTime,
} from "../../lib/format";
import { toast } from "../../stores/toasts";
import type { Account, AccountStatus } from "../../types/api";
import { LoginDialog } from "./LoginDialog";

const statusTone: Record<AccountStatus, BadgeTone> = {
  offline: "offline",
  connecting: "info",
  waiting_for_code: "warning",
  waiting_for_password: "warning",
  online: "success",
  logging_out: "info",
  failed: "danger",
};

export function AccountsPage() {
  const [loginOpen, setLoginOpen] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Account | null>(null);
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
    mutationFn: ({ accountId }: { accountId: string; label: string }) =>
      api.logout(accountId),
    onSuccess: (_result, variables) => {
      setActionError(null);
      toast.success("已退出登录", `「${variables.label}」已与本机断开连接`);
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    },
    onError: (error) => {
      setActionError(errorMessage(error));
    },
  });

  const deleteMutation = useMutation({
    mutationFn: ({ accountId }: { accountId: string; label: string }) =>
      api.deleteAccount(accountId),
    onSuccess: (_result, variables) => {
      setActionError(null);
      toast.success("账号已删除", `「${variables.label}」的本地数据已清除`);
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    },
    onError: (error) => {
      setActionError(errorMessage(error));
    },
  });

  const telegramConfigured = settingsQuery.data?.telegramConfigured ?? false;

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="账号管理"
        description="每个 Telegram 账号使用独立 TDLib 客户端与数据目录，授权信息与业务数据隔离。"
        actions={
          <Button size="sm" onClick={() => setLoginOpen(true)}>
            <UserPlus className="h-3.5 w-3.5" strokeWidth={1.75} />
            添加账号
          </Button>
        }
      />

      {settingsQuery.data && !telegramConfigured ? (
        <Alert tone="warning" className="mt-4" title="Telegram API 尚未配置">
          请先在应用配置文件中填写 Telegram API ID / API Hash，重启应用后再尝试登录。
        </Alert>
      ) : null}

      {actionError ? (
        <Alert
          tone="error"
          className="mt-4"
          title="操作未完成"
          onDismiss={() => setActionError(null)}
        >
          {actionError}
        </Alert>
      ) : null}

      <Card className="mt-6 overflow-hidden">
        <header className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
          <div className="flex items-baseline gap-2">
            <h2 className="text-[14px] font-medium text-ink">已登记账号</h2>
            <span className="font-mono text-[11px] text-secondary">
              {accounts.length}
            </span>
          </div>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void accountsQuery.refetch()}
            disabled={accountsQuery.isFetching}
            aria-busy={accountsQuery.isFetching}
          >
            <RefreshCw
              className={
                accountsQuery.isFetching
                  ? "h-3.5 w-3.5 animate-spin"
                  : "h-3.5 w-3.5"
              }
              strokeWidth={1.75}
            />
            刷新
          </Button>
        </header>

        {accountsQuery.isPending ? (
          <LoadingState label="正在读取账号…" />
        ) : accountsQuery.isError ? (
          <div className="p-4">
            <Alert tone="error" title="无法读取账号列表">
              {errorMessage(accountsQuery.error)}
            </Alert>
          </div>
        ) : accounts.length === 0 ? (
          <EmptyState
            icon={Inbox}
            title="尚未添加 Telegram 账号"
            description="使用手机号与 Telegram 验证码登录；每个账号拥有独立的 TDLib 数据库与文件目录，敏感凭据不会写入日志。"
            action={
              <Button
                variant="outline"
                size="sm"
                onClick={() => setLoginOpen(true)}
              >
                <UserPlus className="h-3.5 w-3.5" strokeWidth={1.75} />
                添加第一个账号
              </Button>
            }
            className="py-16"
          />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[820px] text-left text-[13px]">
              <thead className="bg-surface-secondary">
                <tr className="micro-label border-b border-border">
                  <th scope="col" className="px-5 py-3 font-medium">
                    账号
                  </th>
                  <th scope="col" className="px-4 py-3 font-medium">
                    状态
                  </th>
                  <th scope="col" className="px-4 py-3 font-medium">
                    授权
                  </th>
                  <th scope="col" className="px-4 py-3 font-medium">
                    手机号
                  </th>
                  <th scope="col" className="px-4 py-3 font-medium">
                    最近更新
                  </th>
                  <th scope="col" className="px-5 py-3 text-right font-medium">
                    操作
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {accounts.map((account) => {
                  const label = account.displayName || account.phone;
                  const loggingOut =
                    logoutMutation.isPending &&
                    logoutMutation.variables?.accountId === account.id;
                  return (
                    <tr
                      key={account.id}
                      className="transition-colors hover:bg-surface-hover"
                    >
                      <td className="px-5 py-3.5">
                        <div className="flex items-center gap-3">
                          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-primary-light text-[12px] font-medium text-primary">
                            {label.replace(/\s/g, "").slice(0, 1).toUpperCase() ||
                              "?"}
                          </span>
                          <div className="min-w-0">
                            <p className="truncate font-medium text-ink">
                              {label}
                            </p>
                            <p className="mt-0.5 font-mono text-[11px] text-secondary">
                              {account.id.slice(0, 8)}
                            </p>
                          </div>
                        </div>
                      </td>
                      <td className="px-4 py-3.5">
                        <Badge tone={statusTone[account.status]}>
                          {accountStatusLabels[account.status]}
                        </Badge>
                      </td>
                      <td className="px-4 py-3.5">
                        <Badge tone={account.authorized ? "success" : "neutral"}>
                          {account.authorized ? "已授权" : "未授权"}
                        </Badge>
                      </td>
                      <td className="px-4 py-3.5 font-mono text-[12px] text-secondary">
                        {account.phone}
                      </td>
                      <td className="px-4 py-3.5 font-mono text-[11px] text-secondary">
                        {formatDateTime(account.updatedAt)}
                      </td>
                      <td className="px-5 py-3.5 text-right">
                        <div className="flex items-center justify-end gap-1">
                          {account.authorized ? (
                            <Button
                              variant="ghost"
                              size="sm"
                              onClick={() =>
                                logoutMutation.mutate({
                                  accountId: account.id,
                                  label,
                                })
                              }
                              disabled={loggingOut}
                            >
                              {loggingOut ? (
                                <Loader2
                                  className="h-3.5 w-3.5 animate-spin"
                                  strokeWidth={1.75}
                                />
                              ) : (
                                <LogOut
                                  className="h-3.5 w-3.5"
                                  strokeWidth={1.75}
                                />
                              )}
                              {loggingOut ? "退出中" : "退出登录"}
                            </Button>
                          ) : null}
                          <Button
                            variant="danger-ghost"
                            size="sm"
                            disabled={deleteMutation.isPending}
                            onClick={() => setDeleteTarget(account)}
                          >
                            <Trash2
                              className="h-3.5 w-3.5"
                              strokeWidth={1.75}
                            />
                            删除
                          </Button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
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

      <ConfirmDialog
        open={deleteTarget !== null}
        title="删除账号？"
        description={
          <>
            将删除
            <span className="font-medium text-ink">
              「{deleteTarget?.displayName || deleteTarget?.phone}」
            </span>
            在本机保存的账号记录与 TDLib 数据。Telegram 侧会话不受影响，但本机配置无法恢复。
          </>
        }
        confirmLabel="删除账号"
        pending={deleteMutation.isPending}
        onCancel={() => {
          if (!deleteMutation.isPending) {
            setDeleteTarget(null);
          }
        }}
        onConfirm={() => {
          if (!deleteTarget) {
            return;
          }
          deleteMutation.mutate(
            {
              accountId: deleteTarget.id,
              label: deleteTarget.displayName || deleteTarget.phone,
            },
            { onSettled: () => setDeleteTarget(null) },
          );
        }}
      />
    </div>
  );
}
