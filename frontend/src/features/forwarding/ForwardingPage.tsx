import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowRightLeft,
  Inbox,
  Plus,
  RefreshCw,
} from "lucide-react";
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
import type { Chat, ForwardMapping } from "../../types/api";
import { ForwardLogList } from "./components/ForwardLogList";
import { MappingEditor, type MappingDraft } from "./components/MappingEditor";

function sourceTitle(chats: Chat[], mapping: ForwardMapping): string {
  return (
    chats.find((chat) => chat.id === mapping.sourceChatId)?.title ??
    `#${mapping.sourceChatId}`
  );
}

function targetSummary(chats: Chat[], mapping: ForwardMapping): string {
  const names = mapping.targetChatIds.map(
    (chatId) => chats.find((chat) => chat.id === chatId)?.title ?? `#${chatId}`,
  );
  if (names.length === 0) {
    return "无目标";
  }
  if (names.length <= 2) {
    return names.join("、");
  }
  return `${names[0]} 等 ${names.length} 个会话`;
}

type PendingEditorNavigation =
  | { type: "select"; mappingId: string }
  | { type: "create" }
  | { type: "account"; accountId: string | null };

export function ForwardingPage() {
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

  const mappingsQuery = useQuery({
    queryKey: ["forward-mappings", accountId],
    enabled: Boolean(accountId),
    queryFn: () => api.listForwardMappings(accountId as string),
  });

  const mappings = useMemo(
    () => mappingsQuery.data ?? [],
    [mappingsQuery.data],
  );

  useEffect(() => {
    if (creating) {
      return;
    }
    if (mappings.length === 0) {
      if (selectedId !== null) {
        setSelectedId(null);
      }
      return;
    }
    if (
      selectedId === null ||
      !mappings.some((mapping) => mapping.id === selectedId)
    ) {
      setSelectedId(mappings[0].id);
    }
  }, [mappings, selectedId, creating]);

  const selectedMapping =
    mappings.find((mapping) => mapping.id === selectedId) ?? null;

  const refreshMappings = () => {
    void queryClient.invalidateQueries({
      queryKey: ["forward-mappings", accountId],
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
    mutationFn: (draft: MappingDraft) => {
      if (!accountId) {
        throw new Error("请先选择账号");
      }
      if (creating || !selectedMapping) {
        return api.createForwardMapping(
          accountId,
          draft.sourceChatId,
          draft.targetChatIds,
          draft.strategy,
          draft.filters,
        );
      }
      return api.updateForwardMapping(
        selectedMapping.id,
        draft.sourceChatId,
        draft.targetChatIds,
        draft.strategy,
        draft.filters,
      );
    },
    onSuccess: (mapping) => {
      const created = creating;
      setActionError(null);
      setCreating(false);
      setEditorDirty(false);
      setSelectedId(mapping.id);
      queryClient.setQueryData<ForwardMapping[]>(
        ["forward-mappings", accountId],
        (current) => {
          const list = current ?? [];
          return list.some((item) => item.id === mapping.id)
            ? list.map((item) => (item.id === mapping.id ? mapping : item))
            : [...list, mapping];
        },
      );
      refreshMappings();
      toast.success(created ? "转发映射已创建" : "转发映射已保存");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const toggleMutation = useMutation({
    mutationFn: () => {
      if (!selectedMapping) {
        throw new Error("请先选择映射");
      }
      return api.setForwardStatus(
        selectedMapping.id,
        selectedMapping.status === "enabled" ? "paused" : "enabled",
      );
    },
    onSuccess: (mapping) => {
      setActionError(null);
      queryClient.setQueryData<ForwardMapping[]>(
        ["forward-mappings", accountId],
        (current) =>
          current?.map((item) => (item.id === mapping.id ? mapping : item)),
      );
      toast.success(
        mapping.status === "enabled" ? "转发映射已启用" : "转发映射已暂停",
      );
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: (mappingId: string) => api.deleteForwardMapping(mappingId),
    onSuccess: (_result, mappingId) => {
      setActionError(null);
      setSelectedId(null);
      setEditorDirty(false);
      queryClient.setQueryData<ForwardMapping[]>(
        ["forward-mappings", accountId],
        (current) => current?.filter((item) => item.id !== mappingId),
      );
      refreshMappings();
      toast.success("转发映射已删除");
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

  const selectMapping = (mappingId: string) => {
    if (!creating && selectedId === mappingId) {
      return;
    }
    if (editorDirty) {
      setPendingEditorNavigation({ type: "select", mappingId });
      return;
    }
    setSelectedId(mappingId);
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
      setSelectedId(pending.mappingId);
      setCreating(false);
      setActionError(null);
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="消息转发"
        description="源会话到目标会话的映射、过滤与转发记录；原生转发保留来源，复制转发支持文本替换。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="forward-account-select">
              选择账号
            </label>
            <select
              id="forward-account-select"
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

      {actionError && !creating && !selectedMapping ? (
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
            icon={Inbox}
            title="尚未登录账号"
            description="消息转发依赖已登录的 Telegram 账号。"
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
                  <h2 className="text-[14px] font-medium text-ink">映射</h2>
                  <span className="font-mono text-[11px] text-secondary">
                    {mappings.length}
                  </span>
                </div>
                <Button variant="outline" size="sm" onClick={requestCreate}>
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.75} />
                  新建
                </Button>
              </header>

              {mappingsQuery.isPending ? (
                <LoadingState label="正在读取映射…" className="flex-1" />
              ) : mappingsQuery.isError ? (
                <div className="p-3">
                  <Alert tone="error" title="无法读取映射">
                    {errorMessage(mappingsQuery.error)}
                  </Alert>
                </div>
              ) : mappings.length === 0 ? (
                <EmptyState
                  icon={ArrowRightLeft}
                  title="还没有转发映射"
                  description="创建源会话到目标会话的映射后，新消息会按规则自动转发。"
                  action={
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={requestCreate}
                    >
                      <Plus className="h-3.5 w-3.5" strokeWidth={1.75} />
                      新建映射
                    </Button>
                  }
                  className="flex-1 py-10"
                />
              ) : (
                <div className="divide-y divide-border">
                  {mappings.map((mapping) => (
                    <button
                      key={mapping.id}
                      type="button"
                      aria-pressed={selectedId === mapping.id && !creating}
                      onClick={() => selectMapping(mapping.id)}
                      className={cn(
                        "block w-full px-4 py-3 text-left transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary",
                        selectedId === mapping.id && !creating && "bg-surface-selected",
                      )}
                    >
                      <span className="flex items-center gap-2">
                        <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">
                          {sourceTitle(chats, mapping)}
                        </span>
                        <Badge
                          tone={mapping.status === "enabled" ? "success" : "neutral"}
                        >
                          {mapping.status === "enabled" ? "启用" : "暂停"}
                        </Badge>
                      </span>
                      <span className="mt-1 flex items-center gap-2 truncate text-[11px] text-secondary">
                        <span className="truncate">
                          {targetSummary(chats, mapping)}
                        </span>
                        <span className="ml-auto shrink-0">
                          {mapping.strategy === "native" ? "原生" : "复制"}
                        </span>
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </Card>

            <Card className="flex flex-col overflow-hidden">
              {creating || selectedMapping ? (
                <MappingEditor
                  key={creating ? "new" : (selectedMapping?.id ?? "new")}
                  mapping={creating ? null : selectedMapping}
                  chats={chats}
                  saving={saveMutation.isPending}
                  deleting={deleteMutation.isPending}
                  dirty={editorDirty}
                  error={actionError}
                  onSave={(draft) => saveMutation.mutate(draft)}
                  onDelete={() => {
                    if (selectedMapping) {
                      deleteMutation.mutate(selectedMapping.id);
                    }
                  }}
                  onToggle={() => toggleMutation.mutate()}
                  onDirtyChange={setEditorDirty}
                />
              ) : (
                <EmptyState
                  icon={ArrowRightLeft}
                  title="选择或新建映射"
                  description="左侧选择已有映射进行编辑，或点击「新建」配置新的转发。"
                  className="flex-1"
                />
              )}
            </Card>
          </div>

          {selectedMapping && !creating ? (
            <div className="mt-4">
              <ForwardLogList mappingId={selectedMapping.id} chats={chats} />
            </div>
          ) : null}
        </>
      )}

      <ConfirmDialog
        open={pendingEditorNavigation !== null}
        title="放弃未保存的修改？"
        description={
          pendingEditorNavigation?.type === "account"
            ? "切换账号会丢失当前尚未保存的转发配置。"
            : "切换或新建映射会丢失当前尚未保存的修改。"
        }
        confirmLabel="放弃并继续"
        cancelLabel="继续编辑"
        onCancel={() => setPendingEditorNavigation(null)}
        onConfirm={confirmEditorNavigation}
      />
      <UnsavedChangesGuard
        dirty={editorDirty}
        description="切换页面会丢失当前尚未保存的转发配置。"
      />
    </div>
  );
}
