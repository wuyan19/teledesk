import { useQuery } from "@tanstack/react-query";
import { History, RefreshCw } from "lucide-react";

import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { api } from "../../../lib/api";
import { errorMessage, formatDateTime } from "../../../lib/format";
import type { Chat, ForwardLog, ForwardStatus } from "../../../types/api";

interface ForwardLogListProps {
  mappingId: string;
  chats: Chat[];
}

const statusMeta: Record<
  ForwardStatus,
  { label: string; tone: "ok" | "err" | "warn" | "neutral" }
> = {
  succeeded: { label: "成功", tone: "ok" },
  failed: { label: "失败", tone: "err" },
  skipped: { label: "跳过", tone: "warn" },
  duplicate: { label: "重复", tone: "neutral" },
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

  return (
    <section className="rounded-xl border border-line bg-surface">
      <header className="flex items-center justify-between border-b border-line px-5 py-3">
        <div className="flex items-center gap-2">
          <History className="h-3.5 w-3.5 text-muted" strokeWidth={1.75} />
          <h2 className="text-[13px] font-medium text-ink">转发记录</h2>
          <span className="font-mono text-[10px] text-muted">
            {logs.length}
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => void logsQuery.refetch()}
          disabled={logsQuery.isFetching}
        >
          <RefreshCw
            className={
              logsQuery.isFetching
                ? "h-3.5 w-3.5 animate-spin"
                : "h-3.5 w-3.5"
            }
          />
          刷新
        </Button>
      </header>

      {logsQuery.isError ? (
        <p className="px-5 py-4 text-[11px] leading-relaxed text-err">
          无法读取转发记录：{errorMessage(logsQuery.error)}
        </p>
      ) : logs.length === 0 ? (
        <p className="px-5 py-6 text-center text-[11px] text-muted">
          还没有转发记录；启用映射后，新消息命中过滤条件时会出现在这里。
        </p>
      ) : (
        <div className="max-h-72 overflow-y-auto">
          <table className="w-full text-left">
            <thead className="sticky top-0 bg-surface">
              <tr className="border-b border-line font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                <th className="px-5 py-2 font-normal">时间</th>
                <th className="px-3 py-2 font-normal">状态</th>
                <th className="px-3 py-2 font-normal">尝试</th>
                <th className="px-3 py-2 font-normal">目标</th>
                <th className="px-3 py-2 font-normal">消息</th>
                <th className="px-5 py-2 font-normal">备注 / 错误</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-line">
              {logs.map((log: ForwardLog) => {
                const meta = statusMeta[log.status];
                return (
                  <tr key={log.id} className="text-[11px]">
                    <td className="px-5 py-2 font-mono text-[10px] text-muted">
                      {formatDateTime(log.attemptedAt)}
                    </td>
                    <td className="px-3 py-2">
                      <Badge tone={meta.tone}>{meta.label}</Badge>
                    </td>
                    <td className="px-3 py-2 font-mono text-[10px] text-muted">
                      {log.attempt === 0 ? "—" : log.attempt}
                    </td>
                    <td className="max-w-[160px] truncate px-3 py-2 text-ink">
                      {chatTitle(chats, log.targetChatId)}
                    </td>
                    <td className="px-3 py-2 font-mono text-[10px] text-muted">
                      {log.mediaAlbumId !== 0
                        ? `相册 #${log.mediaAlbumId}`
                        : `#${log.messageId}`}
                    </td>
                    <td className="max-w-[240px] truncate px-5 py-2 text-muted">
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
