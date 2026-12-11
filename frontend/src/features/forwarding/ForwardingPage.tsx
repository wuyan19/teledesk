import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRightLeft, Inbox, Plus, RefreshCw } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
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
    if (selectedId === null && !creating && mappings.length > 0) {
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
      setActionError(null);
      setCreating(false);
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
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!selectedMapping) {
        throw new Error("请先选择映射");
      }
      return api.deleteForwardMapping(selectedMapping.id);
    },
    onSuccess: () => {
      setActionError(null);
      setSelectedId(null);
      refreshMappings();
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
        title="消息转发"
        description="源会话到目标会话的映射、过滤与转发记录；原生转发保留来源，复制转发支持文本替换。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="forward-account-select">
              选择账号
            </label>
            <select
              id="forward-account-select"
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
          <Inbox className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
          <p className="text-[13px] text-muted">尚未登录账号</p>
          <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
            消息转发依赖已登录的 Telegram 账号。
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
                  <h2 className="text-[13px] font-medium text-ink">映射</h2>
                  <span className="font-mono text-[10px] text-muted">
                    {mappings.length}
                  </span>
                </div>
                <Button variant="outline" size="sm" onClick={startCreating}>
                  <Plus className="h-3.5 w-3.5" />
                  新建
                </Button>
              </header>

              {mappingsQuery.isError ? (
                <p className="px-4 py-4 text-[11px] leading-relaxed text-err">
                  无法读取映射：{errorMessage(mappingsQuery.error)}
                </p>
              ) : mappings.length === 0 ? (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                  <ArrowRightLeft
                    className="h-5 w-5 text-muted/50"
                    strokeWidth={1.5}
                  />
                  <p className="text-[12px] text-muted">还没有转发映射</p>
                  <p className="text-[10px] leading-relaxed text-muted/70">
                    创建一个源会话到目标会话的映射后，新消息会按规则自动转发。
                  </p>
                </div>
              ) : (
                <div className="flex-1 divide-y divide-line overflow-y-auto">
                  {mappings.map((mapping) => (
                    <button
                      key={mapping.id}
                      type="button"
                      onClick={() => {
                        setSelectedId(mapping.id);
                        setCreating(false);
                        setActionError(null);
                      }}
                      className={cn(
                        "block w-full px-4 py-3 text-left transition-colors hover:bg-paper/60",
                        selectedId === mapping.id && "bg-paper/80",
                      )}
                    >
                      <span className="flex items-center gap-2">
                        <span className="min-w-0 flex-1 truncate text-[12px] text-ink">
                          {sourceTitle(chats, mapping)}
                        </span>
                        <Badge
                          tone={
                            mapping.status === "enabled" ? "ok" : "neutral"
                          }
                        >
                          {mapping.status === "enabled" ? "启用" : "暂停"}
                        </Badge>
                      </span>
                      <span className="mt-1 flex items-center gap-1.5 truncate font-mono text-[9px] uppercase tracking-[0.12em] text-muted">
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

            <Card className="flex max-h-[680px] min-h-[520px] flex-col overflow-hidden">
              {creating || selectedMapping ? (
                <MappingEditor
                  key={creating ? "new" : (selectedMapping?.id ?? "new")}
                  mapping={creating ? null : selectedMapping}
                  chats={chats}
                  saving={saveMutation.isPending}
                  error={actionError}
                  onSave={(draft) => saveMutation.mutate(draft)}
                  onDelete={() => deleteMutation.mutate()}
                  onToggle={() => toggleMutation.mutate()}
                />
              ) : (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                  <ArrowRightLeft
                    className="h-6 w-6 text-muted/50"
                    strokeWidth={1.5}
                  />
                  <p className="text-[13px] text-muted">选择或新建映射</p>
                  <p className="text-[11px] leading-relaxed text-muted/70">
                    左侧选择已有映射进行编辑，或点击「新建」配置新的转发。
                  </p>
                </div>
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
    </div>
  );
}
