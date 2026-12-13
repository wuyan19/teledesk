import { useQuery } from "@tanstack/react-query";
import { History, RefreshCw } from "lucide-react";

import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { api } from "../../../lib/api";
import { errorMessage, formatDateTime } from "../../../lib/format";
import type { Chat, RuleExecution, RuleExecutionStatus } from "../../../types/api";

interface RuleExecutionListProps {
  ruleId: string;
  chats: Chat[];
}

const statusMeta: Record<
  RuleExecutionStatus,
  { label: string; tone: "ok" | "err" | "warn" | "neutral" }
> = {
  succeeded: { label: "成功", tone: "ok" },
  failed: { label: "失败", tone: "err" },
  running: { label: "执行中", tone: "warn" },
  cancelled: { label: "已取消", tone: "neutral" },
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

  return (
    <section className="rounded-xl border border-line bg-surface">
      <header className="flex items-center justify-between border-b border-line px-5 py-3">
        <div className="flex items-center gap-2">
          <History className="h-3.5 w-3.5 text-muted" strokeWidth={1.75} />
          <h2 className="text-[13px] font-medium text-ink">执行记录</h2>
          <span className="font-mono text-[10px] text-muted">
            {executions.length}
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => void executionsQuery.refetch()}
          disabled={executionsQuery.isFetching}
        >
          <RefreshCw
            className={
              executionsQuery.isFetching
                ? "h-3.5 w-3.5 animate-spin"
                : "h-3.5 w-3.5"
            }
          />
          刷新
        </Button>
      </header>

      {executionsQuery.isError ? (
        <p className="px-5 py-4 text-[11px] leading-relaxed text-err">
          无法读取执行记录：{errorMessage(executionsQuery.error)}
        </p>
      ) : executions.length === 0 ? (
        <p className="px-5 py-6 text-center text-[11px] text-muted">
          还没有执行记录；启用规则后，命中条件的新消息会出现在这里。
        </p>
      ) : (
        <div className="max-h-72 overflow-y-auto">
          <table className="w-full text-left">
            <thead className="sticky top-0 bg-surface">
              <tr className="border-b border-line font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                <th className="px-5 py-2 font-normal">时间</th>
                <th className="px-3 py-2 font-normal">状态</th>
                <th className="px-3 py-2 font-normal">来源会话</th>
                <th className="px-3 py-2 font-normal">消息</th>
                <th className="px-3 py-2 font-normal">动作</th>
                <th className="px-5 py-2 font-normal">错误</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-line">
              {executions.map((execution: RuleExecution) => {
                const meta = statusMeta[execution.status];
                return (
                  <tr key={execution.id} className="text-[11px]">
                    <td className="px-5 py-2 font-mono text-[10px] text-muted">
                      {formatDateTime(execution.triggeredAt)}
                    </td>
                    <td className="px-3 py-2">
                      <Badge tone={meta.tone}>{meta.label}</Badge>
                    </td>
                    <td className="max-w-[160px] truncate px-3 py-2 text-ink">
                      {chatTitle(chats, execution.chatId)}
                    </td>
                    <td className="px-3 py-2 font-mono text-[10px] text-muted">
                      #{execution.messageId}
                    </td>
                    <td className="max-w-[220px] truncate px-3 py-2 text-muted">
                      {execution.detail || "—"}
                    </td>
                    <td className="max-w-[240px] truncate px-5 py-2 text-muted">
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
