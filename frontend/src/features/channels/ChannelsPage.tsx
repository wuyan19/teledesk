import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { History, Inbox, Radio, RefreshCw } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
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
  const [draft, setDraft] = useState("");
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
    if (channels.length > 0 && selectedChatId === null) {
      setSelectedChatId(channels[0].id);
    }
  }, [channels, selectedChatId]);

  useEffect(() => {
    setSelectedChatId(null);
  }, [accountId]);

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

  const sendMutation = useMutation({
    mutationFn: (text: string) => {
      if (!accountId || selectedChatId === null) {
        throw new Error("请先选择账号与频道");
      }
      return api.sendMessage(accountId, selectedChatId, text);
    },
    onSuccess: (message: Message) => {
      setDraft("");
      setSendError(null);
      queryClient.setQueryData<Message[]>(
        ["messages", accountId, selectedChatId],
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
    if (!text || !online || sendMutation.isPending) {
      return;
    }
    sendMutation.mutate(text);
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
    <div className="mx-auto max-w-6xl">
      <PageHeader
        eyebrow="Resources"
        title="频道管理"
        description="频道列表、简介与成员数来自 Telegram；向频道发布消息需要账号具备发布权限。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="channel-account-select">
              选择账号
            </label>
            <select
              id="channel-account-select"
              value={accountId ?? ""}
              onChange={(event) => setAccountId(event.target.value || null)}
              disabled={!accounts?.length}
              className="h-8 rounded-md border border-line bg-surface px-2 font-mono text-[11px] text-ink disabled:opacity-45"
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
            >
              <RefreshCw
                className={
                  chatsQuery.isFetching
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
              />
              刷新
            </Button>
          </div>
        }
      />

      {!accountsQuery.isLoading && !accounts?.length ? (
        <Card className="mt-6 flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
          <Inbox className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
          <p className="text-[13px] text-muted">尚未登录账号</p>
          <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
            频道列表来自已登录的 Telegram 账号。
          </p>
          <Link
            to="/accounts"
            className="mt-2 text-[12px] text-petrol underline-offset-4 hover:underline"
          >
            前往账号管理
          </Link>
        </Card>
      ) : (
        <div className="mt-6 grid gap-4 lg:grid-cols-[minmax(280px,340px)_1fr]">
          <Card className="flex max-h-[660px] flex-col overflow-hidden">
            <header className="flex items-center justify-between border-b border-line px-4 py-3">
              <div className="flex items-center gap-2">
                <h2 className="text-[13px] font-medium text-ink">频道</h2>
                <span className="font-mono text-[10px] text-muted">
                  {channels.length}
                </span>
              </div>
              {chatsQuery.isFetching ? (
                <span className="font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                  同步中
                </span>
              ) : null}
            </header>

            {chatsQuery.isError ? (
              <p className="px-4 py-4 text-[11px] leading-relaxed text-err">
                无法同步会话：{errorMessage(chatsQuery.error)}
              </p>
            ) : channels.length === 0 ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <Radio className="h-5 w-5 text-muted/50" strokeWidth={1.5} />
                <p className="text-[12px] text-muted">没有频道</p>
                <p className="text-[10px] leading-relaxed text-muted/70">
                  当前账号未加入频道，或尚未完成会话同步。
                </p>
              </div>
            ) : (
              <ChatList
                chats={channels}
                selectedChatId={selectedChatId}
                onSelect={setSelectedChatId}
              />
            )}
          </Card>

          <Card className="flex max-h-[660px] min-h-[560px] flex-col overflow-hidden">
            {selectedChannel ? (
              <>
                <header className="flex items-center justify-between border-b border-line px-5 py-3">
                  <div className="min-w-0">
                    <p className="truncate text-[13px] text-ink">
                      {selectedChannel.title}
                    </p>
                    <p className="mt-0.5 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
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
                      <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <History className="h-3.5 w-3.5" />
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
                  <p className="px-5 pt-3 text-[11px] leading-relaxed text-err">
                    加载更早消息失败：{historyError}
                  </p>
                ) : null}

                {messagesQuery.isError ? (
                  <p className="px-5 py-4 text-[11px] leading-relaxed text-err">
                    无法读取频道消息：{errorMessage(messagesQuery.error)}
                  </p>
                ) : (
                  <MessageList
                    messages={messages}
                    accountId={accountId ?? ""}
                    currentUserId={account?.telegramUserId ?? null}
                    emptyTitle="暂无频道消息"
                    emptyHint="频道可能没有本地历史，或账号尚未在线。"
                  />
                )}

                <MessageComposer
                  online={online}
                  draft={draft}
                  onDraftChange={setDraft}
                  onSend={submitDraft}
                  pending={sendMutation.isPending}
                  error={sendError}
                />
              </>
            ) : (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <Radio className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
                <p className="text-[13px] text-muted">选择一个频道</p>
                <p className="text-[11px] leading-relaxed text-muted/70">
                  查看频道简介、成员数与最近消息。
                </p>
              </div>
            )}
          </Card>
        </div>
      )}
    </div>
  );
}
