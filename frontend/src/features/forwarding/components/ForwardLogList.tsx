import { useQuery } from "@tanstack/react-query";
import { History, RefreshCw } from "lucide-react";

import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Alert } from "../../../components/common/Alert";
import {
  EmptyState,
  LoadingState,
} from "../../../components/common/StateViews";
import { api } from "../../../lib/api";
import { errorMessage, formatDateTime } from "../../../lib/format";
import { useManualRefresh } from "../../../lib/useManualRefresh";
import type { Chat, ForwardLog, ForwardStatus } from "../../../types/api";

interface ForwardLogListProps {
  mappingId: string;
  chats: Chat[];
}

const statusMeta: Record<
  ForwardStatus,
  {
    label: string;
    tone: "success" | "danger" | "warning" | "offline" | "neutral";
  }
> = {
  succeeded: { label: "成功", tone: "success" },
  failed: { label: "失败", tone: "danger" },
  skipped: { label: "跳过", tone: "warning" },
  duplicate: { label: "重复", tone: "offline" },
};

function chatTitle(chats: Chat[], chatId: number): string {
  return chats.find((chat) => chat.id === chatId)?.title ?? `#${chatId}`;
}

/** 映射的最近转发记录。 */
export function ForwardLogList({ mappingId, chats }: ForwardLogListProps) {
  const logsQuery = useQuery({
    queryKey: ["forward-logs", mappingId],
    queryFn: () => api.forwardLogs(mappingId, 50),
    refetchInterval: 5000,
  });

  const logs = logsQuery.data ?? [];
  const { refreshing, refresh } = useManualRefresh();

  return (
    <section className="rounded-panel border border-border bg-surface">
      <header className="flex items-center justify-between border-b border-border px-5 py-3">
        <div className="flex items-center gap-2">
          <History className="h-4 w-4 text-secondary" strokeWidth={1.75} aria-hidden="true" />
          <h2 className="text-[14px] font-medium text-ink">转发记录</h2>
          <span className="font-mono text-[11px] text-secondary">
            {logs.length}
          </span>
          <span className="hidden text-[11px] text-secondary sm:inline">
            · 最近 50 条
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => void refresh(() => logsQuery.refetch())}
          disabled={refreshing}
        >
          <RefreshCw
            className={
              refreshing
                ? "h-3.5 w-3.5 animate-spin"
                : "h-3.5 w-3.5"
            }
          />
          刷新
        </Button>
      </header>

      {logsQuery.isPending ? (
        <LoadingState label="正在读取转发记录…" />
      ) : logsQuery.isError ? (
        <div className="p-3">
          <Alert tone="error" title="无法读取转发记录">
            {errorMessage(logsQuery.error)}
          </Alert>
        </div>
      ) : logs.length === 0 ? (
        <EmptyState
          icon={History}
          title="还没有转发记录"
          description="启用映射后，新消息命中过滤条件时的投递结果会出现在这里。"
          className="py-8"
        />
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full min-w-[820px] text-left">
            <thead className="bg-surface">
              <tr className="border-b border-border micro-label">
                <th scope="col" className="px-5 py-2 font-medium">时间</th>
                <th scope="col" className="px-3 py-2 font-medium">状态</th>
                <th scope="col" className="px-3 py-2 font-medium">尝试</th>
                <th scope="col" className="px-3 py-2 font-medium">目标</th>
                <th scope="col" className="px-3 py-2 font-medium">消息</th>
                <th scope="col" className="px-5 py-2 font-medium">备注 / 错误</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {logs.map((log: ForwardLog) => {
                const meta = statusMeta[log.status];
                return (
                  <tr key={log.id} className="text-[12px]">
                    <td className="px-5 py-2 font-mono text-[11px] text-secondary">
                      {formatDateTime(log.attemptedAt)}
                    </td>
                    <td className="px-3 py-2">
                      <Badge tone={meta.tone}>{meta.label}</Badge>
                    </td>
                    <td className="px-3 py-2 font-mono text-[11px] text-secondary">
                      {log.attempt === 0 ? "—" : log.attempt}
                    </td>
                    <td className="max-w-[160px] truncate px-3 py-2 text-ink">
                      {chatTitle(chats, log.targetChatId)}
                    </td>
                    <td className="px-3 py-2 font-mono text-[11px] text-secondary">
                      {log.mediaAlbumId !== 0
                        ? `相册 #${log.mediaAlbumId}`
                        : `#${log.messageId}`}
                    </td>
                    <td className="max-w-[240px] truncate px-5 py-2 text-secondary">
                      {log.error ?? "—"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
