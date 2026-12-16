import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, RefreshCw, Workflow } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { ConfirmDialog } from "../../components/common/ConfirmDialog";
import { LinkButton } from "../../components/common/LinkButton";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { UnsavedChangesGuard } from "../../components/common/UnsavedChangesGuard";
import { api } from "../../lib/api";
import { errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
import { toast } from "../../stores/toasts";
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

type PendingEditorNavigation =
  | { type: "select"; ruleId: string }
  | { type: "create" }
  | { type: "account"; accountId: string | null };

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
  const [editorDirty, setEditorDirty] = useState(false);
  const [pendingEditorNavigation, setPendingEditorNavigation] =
    useState<PendingEditorNavigation | null>(null);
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
    setEditorDirty(false);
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
    if (creating) {
      return;
    }
    if (rules.length === 0) {
      if (selectedId !== null) {
        setSelectedId(null);
      }
      return;
    }
    if (
      selectedId === null ||
      !rules.some((rule) => rule.id === selectedId)
    ) {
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
      toast.success("会话已同步", `共读取 ${list.length} 个会话`);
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
      const created = creating;
      setActionError(null);
      setCreating(false);
      setEditorDirty(false);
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
      toast.success(created ? "自动化规则已创建" : "自动化规则已保存");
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
      toast.success(rule.enabled ? "规则已启用" : "规则已停用");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: (ruleId: string) => api.deleteRule(ruleId),
    onSuccess: (_result, ruleId) => {
      setActionError(null);
      setSelectedId(null);
      setEditorDirty(false);
      queryClient.setQueryData<AutomationRule[]>(
        ["automation-rules", accountId],
        (current) => current?.filter((item) => item.id !== ruleId),
      );
      refreshRules();
      toast.success("自动化规则已删除");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const startCreating = () => {
    setCreating(true);
    setSelectedId(null);
    setActionError(null);
    setEditorDirty(false);
  };

  const requestCreate = () => {
    if (editorDirty) {
      setPendingEditorNavigation({ type: "create" });
      return;
    }
    startCreating();
  };

  const selectRule = (ruleId: string) => {
    if (!creating && selectedId === ruleId) {
      return;
    }
    if (editorDirty) {
      setPendingEditorNavigation({ type: "select", ruleId });
      return;
    }
    setSelectedId(ruleId);
    setCreating(false);
    setActionError(null);
  };

  const requestAccountChange = (nextAccountId: string | null) => {
    if (nextAccountId === accountId) {
      return;
    }
    if (editorDirty) {
      setPendingEditorNavigation({
        type: "account",
        accountId: nextAccountId,
      });
      return;
    }
    setAccountId(nextAccountId);
  };

  const confirmEditorNavigation = () => {
    const pending = pendingEditorNavigation;
    if (!pending) {
      return;
    }
    setPendingEditorNavigation(null);
    setEditorDirty(false);
    if (pending.type === "account") {
      setAccountId(pending.accountId);
    } else if (pending.type === "create") {
      startCreating();
    } else {
      setSelectedId(pending.ruleId);
      setCreating(false);
      setActionError(null);
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="自动化规则"
        description="收到消息时按条件求值，命中后转发或发送文本；规则归属账号，执行记录可追溯。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="rule-account-select">
              选择账号
            </label>
            <select
              id="rule-account-select"
              value={accountId ?? ""}
              onChange={(event) =>
                requestAccountChange(event.target.value || null)
              }
              disabled={!accounts?.length}
              className="field h-8 w-auto min-w-[160px] pr-2 font-mono text-[12px]"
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
              aria-busy={syncChatsMutation.isPending}
            >
              <RefreshCw
                className={
                  syncChatsMutation.isPending
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              同步会话
            </Button>
          </div>
        }
      />

      {actionError && !creating && !selectedRule ? (
        <Alert
          tone="error"
          className="mt-4"
          title="操作未完成"
          onDismiss={() => setActionError(null)}
        >
          {actionError}
        </Alert>
      ) : null}

      {accountsQuery.isPending ? (
        <Card className="mt-6">
          <LoadingState label="正在读取账号…" />
        </Card>
      ) : accountsQuery.isError ? (
        <Alert tone="error" className="mt-6" title="无法读取账号">
          {errorMessage(accountsQuery.error)}
        </Alert>
      ) : !accounts?.length ? (
        <Card className="mt-6">
          <EmptyState
            icon={Workflow}
            title="尚未登录账号"
            description="自动化规则依赖已登录的 Telegram 账号：规则只在所属账号收到的消息上求值。"
            action={
              <LinkButton to="/accounts" variant="outline" size="sm">
                前往账号管理
              </LinkButton>
            }
            className="py-16"
          />
        </Card>
      ) : (
        <>
          <div className="mt-6 grid items-start gap-4 lg:grid-cols-[minmax(300px,340px)_minmax(0,1fr)]">
            <Card className="flex flex-col overflow-hidden">
              <header className="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
                <div className="flex items-baseline gap-2">
                  <h2 className="text-[14px] font-medium text-ink">规则</h2>
                  <span className="font-mono text-[11px] text-secondary">
                    {rules.length}
                  </span>
                </div>
                <Button variant="outline" size="sm" onClick={requestCreate}>
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.75} />
                  新建
                </Button>
              </header>

              {rulesQuery.isPending ? (
                <LoadingState label="正在读取规则…" className="flex-1" />
              ) : rulesQuery.isError ? (
                <div className="p-3">
                  <Alert tone="error" title="无法读取规则">
                    {errorMessage(rulesQuery.error)}
                  </Alert>
                </div>
              ) : rules.length === 0 ? (
                <EmptyState
                  icon={Workflow}
                  title="还没有自动化规则"
                  description="创建规则后，账号收到的新消息会按条件求值并执行动作。"
                  action={
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={requestCreate}
                    >
                      <Plus className="h-3.5 w-3.5" strokeWidth={1.75} />
                      新建规则
                    </Button>
                  }
                  className="flex-1 py-10"
                />
              ) : (
                <div className="divide-y divide-border">
                  {rules.map((rule) => (
                    <button
                      key={rule.id}
                      type="button"
                      aria-pressed={selectedId === rule.id && !creating}
                      onClick={() => selectRule(rule.id)}
                      className={cn(
                        "block w-full px-4 py-3 text-left transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary",
                        selectedId === rule.id && !creating && "bg-surface-selected",
                      )}
                    >
                      <span className="flex items-center gap-2">
                        <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">
                          {rule.name}
                        </span>
                        <Badge tone={rule.enabled ? "success" : "neutral"}>
                          {rule.enabled ? "启用" : "停用"}
                        </Badge>
                      </span>
                      <span className="mt-1 flex items-center gap-2 truncate text-[11px] text-secondary">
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

            <Card className="flex flex-col overflow-hidden">
              {creating || selectedRule ? (
                <RuleEditor
                  key={creating ? "new" : (selectedRule?.id ?? "new")}
                  rule={creating ? null : selectedRule}
                  chats={chats}
                  saving={saveMutation.isPending}
                  deleting={deleteMutation.isPending}
                  dirty={editorDirty}
                  error={actionError}
                  onSave={(draft) => saveMutation.mutate(draft)}
                  onDelete={() => {
                    if (selectedRule) {
                      deleteMutation.mutate(selectedRule.id);
                    }
                  }}
                  onToggle={() => toggleMutation.mutate()}
                  onDirtyChange={setEditorDirty}
                />
              ) : (
                <EmptyState
                  icon={Workflow}
                  title="选择或新建规则"
                  description="左侧选择已有规则进行编辑，或点击「新建」配置触发条件与动作。"
                  className="flex-1"
                />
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

      <ConfirmDialog
        open={pendingEditorNavigation !== null}
        title="放弃未保存的修改？"
        description={
          pendingEditorNavigation?.type === "account"
            ? "切换账号会丢失当前尚未保存的规则配置。"
            : "切换或新建规则会丢失当前尚未保存的修改。"
        }
        confirmLabel="放弃并继续"
        cancelLabel="继续编辑"
        onCancel={() => setPendingEditorNavigation(null)}
        onConfirm={confirmEditorNavigation}
      />
      <UnsavedChangesGuard
        dirty={editorDirty}
        description="切换页面会丢失当前尚未保存的规则配置。"
      />
    </div>
  );
}
