import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, RefreshCw, Workflow } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
import type { AutomationRule, Chat } from "../../types/api";
import { RuleEditor, type RuleDraft } from "./components/RuleEditor";
import { RuleExecutionList } from "./components/RuleExecutionList";

function chatTitles(chats: Chat[], chatIds: number[]): string {
  const names = chatIds.map(
    (chatId) => chats.find((chat) => chat.id === chatId)?.title ?? `#${chatId}`,
  );
  if (names.length === 0) {
    return "任意会话";
  }
  if (names.length <= 2) {
    return names.join("、");
  }
  return `${names[0]} 等 ${names.length} 个会话`;
}

function triggerSummary(chats: Chat[], rule: AutomationRule): string {
  return rule.trigger.kind === "timer"
    ? `每 ${rule.trigger.intervalSeconds} 秒`
    : chatTitles(chats, rule.trigger.chatIds);
}

export function AutomationPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data;
  const [accountId, setAccountId] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const queryClient = useQueryClient();

  useEffect(() => {
    if (!accounts?.length) {
      return;
    }
    if (!accountId || !accounts.some((account) => account.id === accountId)) {
      setAccountId(accounts[0].id);
    }
  }, [accounts, accountId]);

  useEffect(() => {
    setSelectedId(null);
    setCreating(false);
    setActionError(null);
  }, [accountId]);

  const chatsQuery = useQuery({
    queryKey: ["chats", accountId],
    enabled: Boolean(accountId),
    retry: false,
    queryFn: async (): Promise<Chat[]> => {
      if (!accountId) {
        return [];
      }
      try {
        return await api.syncChats(accountId);
      } catch (error) {
        const cached = await api.listChats(accountId).catch(() => []);
        if (cached.length > 0) {
          return cached;
        }
        throw error;
      }
    },
  });

  const chats = chatsQuery.data ?? [];

  const rulesQuery = useQuery({
    queryKey: ["automation-rules", accountId],
    enabled: Boolean(accountId),
    queryFn: () => api.listRules(accountId as string),
  });

  const rules = useMemo(() => rulesQuery.data ?? [], [rulesQuery.data]);

  useEffect(() => {
    if (selectedId === null && !creating && rules.length > 0) {
      setSelectedId(rules[0].id);
    }
  }, [rules, selectedId, creating]);

  const selectedRule = rules.find((rule) => rule.id === selectedId) ?? null;

  const refreshRules = () => {
    void queryClient.invalidateQueries({
      queryKey: ["automation-rules", accountId],
    });
  };

  const syncChatsMutation = useMutation({
    mutationFn: () => api.syncChats(accountId as string),
    onSuccess: (list) => {
      queryClient.setQueryData(["chats", accountId], list);
      setActionError(null);
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const saveMutation = useMutation({
    mutationFn: (draft: RuleDraft) => {
      if (!accountId) {
        throw new Error("请先选择账号");
      }
      if (creating || !selectedRule) {
        return api.createRule(
          accountId,
          draft.name,
          draft.trigger,
          draft.conditions,
          draft.actions,
        );
      }
      return api.updateRule(
        selectedRule.id,
        draft.name,
        draft.trigger,
        draft.conditions,
        draft.actions,
      );
    },
    onSuccess: (rule) => {
      setActionError(null);
      setCreating(false);
      setSelectedId(rule.id);
      queryClient.setQueryData<AutomationRule[]>(
        ["automation-rules", accountId],
        (current) => {
          const list = current ?? [];
          return list.some((item) => item.id === rule.id)
            ? list.map((item) => (item.id === rule.id ? rule : item))
            : [...list, rule];
        },
      );
      refreshRules();
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const toggleMutation = useMutation({
    mutationFn: () => {
      if (!selectedRule) {
        throw new Error("请先选择规则");
      }
      return api.setRuleEnabled(selectedRule.id, !selectedRule.enabled);
    },
    onSuccess: (rule) => {
      setActionError(null);
      queryClient.setQueryData<AutomationRule[]>(
        ["automation-rules", accountId],
        (current) =>
          current?.map((item) => (item.id === rule.id ? rule : item)),
      );
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!selectedRule) {
        throw new Error("请先选择规则");
      }
      return api.deleteRule(selectedRule.id);
    },
    onSuccess: () => {
      setActionError(null);
      setSelectedId(null);
      refreshRules();
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const startCreating = () => {
    setCreating(true);
    setSelectedId(null);
    setActionError(null);
  };

  return (
    <div className="mx-auto max-w-6xl">
      <PageHeader
        eyebrow="Automation"
        title="自动化规则"
        description="收到消息时按条件求值，命中后转发或发送文本；规则归属账号，执行记录可追溯。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="rule-account-select">
              选择账号
            </label>
            <select
              id="rule-account-select"
              value={accountId ?? ""}
              onChange={(event) => setAccountId(event.target.value || null)}
              disabled={!accounts?.length}
              className="h-8 rounded-md border border-line bg-surface px-2 font-mono text-[11px] text-ink disabled:opacity-45"
            >
              {(accounts ?? []).map((account) => (
                <option key={account.id} value={account.id}>
                  {account.displayName || account.phone}
                </option>
              ))}
            </select>
            <Button
              variant="outline"
              size="sm"
              onClick={() => syncChatsMutation.mutate()}
              disabled={!accountId || syncChatsMutation.isPending}
            >
              <RefreshCw
                className={
                  syncChatsMutation.isPending
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
              />
              同步会话
            </Button>
          </div>
        }
      />

      {!accountsQuery.isLoading && !accounts?.length ? (
        <Card className="mt-6 flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
          <Workflow className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
          <p className="text-[13px] text-muted">尚未登录账号</p>
          <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
            自动化规则依赖已登录的 Telegram 账号：规则只在所属账号收到的消息上求值。
          </p>
          <Link
            to="/accounts"
            className="mt-2 text-[12px] text-petrol underline-offset-4 hover:underline"
          >
            前往账号管理
          </Link>
        </Card>
      ) : (
        <>
          <div className="mt-6 grid gap-4 lg:grid-cols-[minmax(300px,360px)_1fr]">
            <Card className="flex max-h-[680px] flex-col overflow-hidden">
              <header className="flex items-center justify-between border-b border-line px-4 py-3">
                <div className="flex items-center gap-2">
                  <h2 className="text-[13px] font-medium text-ink">规则</h2>
                  <span className="font-mono text-[10px] text-muted">
                    {rules.length}
                  </span>
                </div>
                <Button variant="outline" size="sm" onClick={startCreating}>
                  <Plus className="h-3.5 w-3.5" />
                  新建
                </Button>
              </header>

              {rulesQuery.isError ? (
                <p className="px-4 py-4 text-[11px] leading-relaxed text-err">
                  无法读取规则：{errorMessage(rulesQuery.error)}
                </p>
              ) : rules.length === 0 ? (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                  <Workflow
                    className="h-5 w-5 text-muted/50"
                    strokeWidth={1.5}
                  />
                  <p className="text-[12px] text-muted">还没有自动化规则</p>
                  <p className="text-[10px] leading-relaxed text-muted/70">
                    创建规则后，账号收到的新消息会按条件求值并执行动作。
                  </p>
                </div>
              ) : (
                <div className="flex-1 divide-y divide-line overflow-y-auto">
                  {rules.map((rule) => (
                    <button
                      key={rule.id}
                      type="button"
                      onClick={() => {
                        setSelectedId(rule.id);
                        setCreating(false);
                        setActionError(null);
                      }}
                      className={cn(
                        "block w-full px-4 py-3 text-left transition-colors hover:bg-paper/60",
                        selectedId === rule.id && "bg-paper/80",
                      )}
                    >
                      <span className="flex items-center gap-2">
                        <span className="min-w-0 flex-1 truncate text-[12px] text-ink">
                          {rule.name}
                        </span>
                        <Badge tone={rule.enabled ? "ok" : "neutral"}>
                          {rule.enabled ? "启用" : "停用"}
                        </Badge>
                      </span>
                      <span className="mt-1 flex items-center gap-1.5 truncate font-mono text-[9px] uppercase tracking-[0.12em] text-muted">
                        <span className="truncate">
                          {triggerSummary(chats, rule)}
                        </span>
                        <span className="ml-auto shrink-0">
                          {rule.conditions.length} 条件 ·{" "}
                          {rule.actions.length} 动作
                        </span>
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </Card>

            <Card className="flex max-h-[680px] min-h-[520px] flex-col overflow-hidden">
              {creating || selectedRule ? (
                <RuleEditor
                  key={creating ? "new" : (selectedRule?.id ?? "new")}
                  rule={creating ? null : selectedRule}
                  chats={chats}
                  saving={saveMutation.isPending}
                  error={actionError}
                  onSave={(draft) => saveMutation.mutate(draft)}
                  onDelete={() => deleteMutation.mutate()}
                  onToggle={() => toggleMutation.mutate()}
                />
              ) : (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                  <Workflow
                    className="h-6 w-6 text-muted/50"
                    strokeWidth={1.5}
                  />
                  <p className="text-[13px] text-muted">选择或新建规则</p>
                  <p className="text-[11px] leading-relaxed text-muted/70">
                    左侧选择已有规则进行编辑，或点击「新建」配置触发条件与动作。
                  </p>
                </div>
              )}
            </Card>
          </div>

          {selectedRule && !creating ? (
            <div className="mt-4">
              <RuleExecutionList ruleId={selectedRule.id} chats={chats} />
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}
