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
import type { Chat, RuleExecution, RuleExecutionStatus } from "../../../types/api";

interface RuleExecutionListProps {
  ruleId: string;
  chats: Chat[];
}

const statusMeta: Record<
  RuleExecutionStatus,
  {
    label: string;
    tone: "success" | "danger" | "info" | "offline" | "neutral";
  }
> = {
  succeeded: { label: "成功", tone: "success" },
  failed: { label: "失败", tone: "danger" },
  running: { label: "执行中", tone: "info" },
  cancelled: { label: "已取消", tone: "offline" },
};

function chatTitle(chats: Chat[], chatId: number): string {
  return chats.find((chat) => chat.id === chatId)?.title ?? `#${chatId}`;
}

/** 规则的最近执行记录。 */
export function RuleExecutionList({ ruleId, chats }: RuleExecutionListProps) {
  const executionsQuery = useQuery({
    queryKey: ["rule-executions", ruleId],
    queryFn: () => api.ruleExecutions(ruleId, 50),
    refetchInterval: 5000,
  });

  const executions = executionsQuery.data ?? [];
  const { refreshing, refresh } = useManualRefresh();

  return (
    <section className="rounded-panel border border-border bg-surface">
      <header className="flex items-center justify-between border-b border-border px-5 py-3">
        <div className="flex items-center gap-2">
          <History className="h-4 w-4 text-secondary" strokeWidth={1.75} aria-hidden="true" />
          <h2 className="text-[14px] font-medium text-ink">执行记录</h2>
          <span className="font-mono text-[11px] text-secondary">
            {executions.length}
          </span>
          <span className="hidden text-[11px] text-secondary sm:inline">
            · 最近 50 条
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => void refresh(() => executionsQuery.refetch())}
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

      {executionsQuery.isPending ? (
        <LoadingState label="正在读取执行记录…" />
      ) : executionsQuery.isError ? (
        <div className="p-3">
          <Alert tone="error" title="无法读取执行记录">
            {errorMessage(executionsQuery.error)}
          </Alert>
        </div>
      ) : executions.length === 0 ? (
        <EmptyState
          icon={History}
          title="还没有执行记录"
          description="启用规则后，命中条件的新消息会出现在这里。"
          className="py-8"
        />
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full min-w-[880px] text-left">
            <thead className="bg-surface">
              <tr className="border-b border-border micro-label">
                <th scope="col" className="px-5 py-2 font-medium">时间</th>
                <th scope="col" className="px-3 py-2 font-medium">状态</th>
                <th scope="col" className="px-3 py-2 font-medium">来源会话</th>
                <th scope="col" className="px-3 py-2 font-medium">消息</th>
                <th scope="col" className="px-3 py-2 font-medium">动作</th>
                <th scope="col" className="px-5 py-2 font-medium">错误</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {executions.map((execution: RuleExecution) => {
                const meta = statusMeta[execution.status];
                return (
                  <tr key={execution.id} className="text-[12px]">
                    <td className="px-5 py-2 font-mono text-[11px] text-secondary">
                      {formatDateTime(execution.triggeredAt)}
                    </td>
                    <td className="px-3 py-2">
                      <Badge tone={meta.tone}>{meta.label}</Badge>
                    </td>
                    <td className="max-w-[160px] truncate px-3 py-2 text-ink">
                      {chatTitle(chats, execution.chatId)}
                    </td>
                    <td className="px-3 py-2 font-mono text-[11px] text-secondary">
                      #{execution.messageId}
                    </td>
                    <td className="max-w-[220px] truncate px-3 py-2 text-secondary">
                      {execution.detail || "—"}
                    </td>
                    <td className="max-w-[240px] truncate px-5 py-2 text-secondary">
                      {execution.error ?? "—"}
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
