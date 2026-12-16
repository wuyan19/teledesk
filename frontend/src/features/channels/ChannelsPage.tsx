import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  History,
  Inbox,
  Loader2,
  Radio,
  RefreshCw,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { LinkButton } from "../../components/common/LinkButton";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { api } from "../../lib/api";
import { chatKindLabels, errorMessage } from "../../lib/format";
import type { Chat, Message } from "../../types/api";
import { ChatDetailPanel } from "../chats/components/ChatDetailPanel";
import { ChatList } from "../chats/components/ChatList";
import { MessageComposer } from "../chats/components/MessageComposer";
import { MessageList } from "../chats/components/MessageList";

function sortMessages<T extends { sentAt: string }>(messages: T[]): T[] {
  return [...messages].sort(
    (left, right) => Date.parse(left.sentAt) - Date.parse(right.sentAt),
  );
}

export function ChannelsPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data;
  const [accountId, setAccountId] = useState<string | null>(null);
  const [selectedChatId, setSelectedChatId] = useState<number | null>(null);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [sendError, setSendError] = useState<string | null>(null);
  const [historyPending, setHistoryPending] = useState(false);
  const [historyError, setHistoryError] = useState<string | null>(null);
  const queryClient = useQueryClient();

  useEffect(() => {
    if (!accounts?.length) {
      return;
    }
    if (!accountId || !accounts.some((account) => account.id === accountId)) {
      setAccountId(accounts[0].id);
    }
  }, [accounts, accountId]);

  const account = useMemo(
    () => accounts?.find((item) => item.id === accountId) ?? null,
    [accounts, accountId],
  );
  const online = account?.status === "online";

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

  const channels = useMemo(
    () => (chatsQuery.data ?? []).filter((chat) => chat.kind === "channel"),
    [chatsQuery.data],
  );

  useEffect(() => {
    setSelectedChatId(null);
    setSendError(null);
    setHistoryError(null);
  }, [accountId]);

  useEffect(() => {
    if (channels.length === 0) {
      if (selectedChatId !== null) {
        setSelectedChatId(null);
      }
      return;
    }
    if (
      selectedChatId === null ||
      !channels.some((chat) => chat.id === selectedChatId)
    ) {
      setSelectedChatId(channels[0].id);
    }
  }, [channels, selectedChatId]);

  const detailQuery = useQuery({
    queryKey: ["chat-detail", accountId, selectedChatId],
    enabled: Boolean(accountId && selectedChatId !== null && online),
    retry: false,
    staleTime: 60_000,
    queryFn: () => api.chatDetail(accountId as string, selectedChatId as number),
  });

  const selectedChannel =
    detailQuery.data ??
    channels.find((chat) => chat.id === selectedChatId) ??
    null;

  const messagesQuery = useQuery({
    queryKey: ["messages", accountId, selectedChatId],
    enabled: Boolean(accountId && selectedChatId !== null),
    retry: false,
    queryFn: async () => {
      if (!accountId || selectedChatId === null) {
        return [];
      }
      try {
        return await api.syncMessages(accountId, selectedChatId);
      } catch (error) {
        try {
          return await api.listMessages(accountId, selectedChatId);
        } catch {
          throw error;
        }
      }
    },
  });

  const messages = sortMessages(messagesQuery.data ?? []);
  const draftKey =
    accountId && selectedChatId !== null
      ? `${accountId}:${selectedChatId}`
      : null;
  const draft = draftKey ? (drafts[draftKey] ?? "") : "";

  const updateDraft = (value: string) => {
    if (!draftKey) {
      return;
    }
    setDrafts((current) => ({ ...current, [draftKey]: value }));
  };

  const sendMutation = useMutation({
    mutationFn: (variables: {
      text: string;
      accountId: string;
      chatId: number;
      draftKey: string;
    }) =>
      api.sendMessage(variables.accountId, variables.chatId, variables.text),
    onSuccess: (message: Message, variables) => {
      setDrafts((current) => {
        if (!(variables.draftKey in current)) {
          return current;
        }
        const next = { ...current };
        delete next[variables.draftKey];
        return next;
      });
      setSendError(null);
      queryClient.setQueryData<Message[]>(
        ["messages", variables.accountId, variables.chatId],
        (current) => [...(current ?? []), message],
      );
    },
    onError: (error) => setSendError(errorMessage(error)),
  });

  useEffect(() => {
    setHistoryError(null);
  }, [selectedChatId]);

  const submitDraft = () => {
    const text = draft.trim();
    if (
      !text ||
      !online ||
      sendMutation.isPending ||
      !accountId ||
      selectedChatId === null ||
      !draftKey
    ) {
      return;
    }
    sendMutation.mutate({
      text,
      accountId,
      chatId: selectedChatId,
      draftKey,
    });
  };

  const loadOlder = async () => {
    if (!accountId || selectedChatId === null || messages.length === 0) {
      return;
    }
    setHistoryPending(true);
    setHistoryError(null);
    try {
      const older = await api.syncMessages(
        accountId,
        selectedChatId,
        50,
        messages[0].id,
      );
      queryClient.setQueryData<Message[]>(
        ["messages", accountId, selectedChatId],
        (current) => sortMessages([...(older ?? []), ...(current ?? [])]),
      );
    } catch (error) {
      setHistoryError(errorMessage(error));
    } finally {
      setHistoryPending(false);
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="频道管理"
        description="频道列表、简介与成员数来自 Telegram；向频道发布消息需要账号具备发布权限。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="channel-account-select">
              选择账号
            </label>
            <select
              id="channel-account-select"
              value={accountId ?? ""}
              onChange={(event) => setAccountId(event.target.value || null)}
              disabled={!accounts?.length}
              className="field h-8 w-auto min-w-[160px] pr-2 font-mono text-[12px]"
            >
              {(accounts ?? []).map((item) => (
                <option key={item.id} value={item.id}>
                  {item.displayName || item.phone}
                </option>
              ))}
            </select>
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                void chatsQuery.refetch();
                if (selectedChatId !== null) {
                  void messagesQuery.refetch();
                  void detailQuery.refetch();
                }
              }}
              disabled={!accountId || chatsQuery.isFetching}
              aria-busy={chatsQuery.isFetching}
            >
              <RefreshCw
                className={
                  chatsQuery.isFetching
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              刷新
            </Button>
          </div>
        }
      />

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
            description="频道列表来自已登录的 Telegram 账号。"
            action={
              <LinkButton to="/accounts" variant="outline" size="sm">
                前往账号管理
              </LinkButton>
            }
            className="py-16"
          />
        </Card>
      ) : (
        <div className="mt-6 grid gap-4 lg:h-[calc(100dvh-250px)] lg:min-h-[560px] lg:grid-cols-[minmax(280px,330px)_minmax(0,1fr)]">
          <Card className="flex max-h-[380px] flex-col overflow-hidden lg:h-full lg:max-h-none">
            <header className="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
              <div className="flex items-baseline gap-2">
                <h2 className="text-[14px] font-medium text-ink">频道</h2>
                <span className="font-mono text-[11px] text-secondary">
                  {channels.length}
                </span>
              </div>
              {chatsQuery.isFetching ? (
                <span className="flex items-center gap-1.5 text-[11px] text-secondary">
                  <Loader2
                    className="h-3.5 w-3.5 animate-spin"
                    strokeWidth={1.75}
                  />
                  同步中
                </span>
              ) : null}
            </header>

            {chatsQuery.isPending ? (
              <LoadingState label="正在同步频道…" className="flex-1" />
            ) : chatsQuery.isError ? (
              <div className="p-3">
                <Alert tone="error" title="无法同步会话">
                  {errorMessage(chatsQuery.error)}
                </Alert>
              </div>
            ) : channels.length === 0 ? (
              <EmptyState
                icon={Radio}
                title="没有频道"
                description="当前账号未加入频道，或尚未完成会话同步。"
                action={
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void chatsQuery.refetch()}
                    disabled={chatsQuery.isFetching}
                  >
                    <RefreshCw
                      className={
                        chatsQuery.isFetching
                          ? "h-3.5 w-3.5 animate-spin"
                          : "h-3.5 w-3.5"
                      }
                      strokeWidth={1.75}
                    />
                    重新同步
                  </Button>
                }
                className="flex-1 py-10"
              />
            ) : (
              <ChatList
                chats={channels}
                selectedChatId={selectedChatId}
                onSelect={setSelectedChatId}
              />
            )}
          </Card>

          <Card className="flex h-[620px] max-h-[calc(100dvh-160px)] min-h-[420px] flex-col overflow-hidden lg:h-full lg:max-h-none">
            {selectedChannel ? (
              <>
                <header className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-5 py-3">
                  <div className="min-w-0">
                    <p className="truncate text-[14px] font-medium text-ink">
                      {selectedChannel.title}
                    </p>
                    <p className="mt-0.5 text-[11px] text-secondary">
                      {chatKindLabels[selectedChannel.kind]} ·{" "}
                      {selectedChannel.id}
                    </p>
                  </div>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => void loadOlder()}
                    disabled={!online || historyPending || messages.length === 0}
                  >
                    {historyPending ? (
                      <RefreshCw
                        className="h-3.5 w-3.5 animate-spin"
                        strokeWidth={1.75}
                      />
                    ) : (
                      <History className="h-3.5 w-3.5" strokeWidth={1.75} />
                    )}
                    更早
                  </Button>
                </header>

                <ChatDetailPanel
                  chat={selectedChannel}
                  isLoading={detailQuery.isLoading}
                  error={detailQuery.error}
                />

                {historyError ? (
                  <Alert tone="error" className="mx-4 mt-3">
                    加载更早消息失败：{historyError}
                  </Alert>
                ) : null}

                {messagesQuery.isPending ? (
                  <LoadingState
                    label="正在读取频道消息…"
                    className="flex-1"
                  />
                ) : messagesQuery.isError ? (
                  <div className="flex-1 p-4">
                    <Alert tone="error" title="无法读取频道消息">
                      {errorMessage(messagesQuery.error)}
                    </Alert>
                  </div>
                ) : (
                  <MessageList
                    messages={messages}
                    accountId={accountId ?? ""}
                    currentUserId={account?.telegramUserId ?? null}
                    conversationKey={`${accountId ?? ""}:${selectedChatId ?? ""}`}
                    emptyTitle="暂无频道消息"
                    emptyHint="频道可能没有本地历史，或账号尚未在线。"
                  />
                )}

                <MessageComposer
                  online={online}
                  draft={draft}
                  onDraftChange={updateDraft}
                  onSend={submitDraft}
                  pending={sendMutation.isPending}
                  error={sendError}
                />
              </>
            ) : (
              <EmptyState
                icon={Radio}
                title="选择一个频道"
                description="查看频道简介、成员数与最近消息。"
                className="flex-1"
              />
            )}
          </Card>
        </div>
      )}
    </div>
  );
}
