import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Inbox, MessagesSquare, Pin, RefreshCw, Send } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router-dom";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import {
  chatKindLabels,
  errorMessage,
  formatTime,
  messageKindLabels,
} from "../../lib/format";
import { cn } from "../../lib/utils";
import type { Chat, ChatKind, Message } from "../../types/api";

const kindGlyphs: Record<ChatKind, string> = {
  private: "P",
  group: "G",
  supergroup: "S",
  channel: "C",
  bot: "B",
  unknown: "?",
};

function sortMessages<T extends { sentAt: string }>(messages: T[]): T[] {
  return [...messages].sort(
    (left, right) => Date.parse(left.sentAt) - Date.parse(right.sentAt),
  );
}

export function ChatsPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data;
  const [accountId, setAccountId] = useState<string | null>(null);
  const [selectedChatId, setSelectedChatId] = useState<number | null>(null);
  const [draft, setDraft] = useState("");
  const [sendError, setSendError] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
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

  useEffect(() => {
    if (chats.length > 0 && selectedChatId === null) {
      setSelectedChatId(chats[0].id);
    }
  }, [chats, selectedChatId]);

  useEffect(() => {
    setSelectedChatId(null);
  }, [accountId]);

  const selectedChat =
    chats.find((chat) => chat.id === selectedChatId) ?? null;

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
  const online = account?.status === "online";

  const sendMutation = useMutation({
    mutationFn: (text: string) => {
      if (!accountId || selectedChatId === null) {
        throw new Error("请先选择账号与会话");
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
    endRef.current?.scrollIntoView({ block: "end" });
  }, [messages.length, selectedChatId]);

  const submitDraft = () => {
    const text = draft.trim();
    if (!text || !online || sendMutation.isPending) {
      return;
    }
    sendMutation.mutate(text);
  };

  return (
    <div className="mx-auto max-w-6xl">
      <PageHeader
        eyebrow="Resources"
        title="会话管理"
        description="从 Telegram 同步会话与最近消息；本地索引只保存必要元数据，历史仍由 TDLib 管理。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="account-select">
              选择账号
            </label>
            <select
              id="account-select"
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
            登录 Telegram 账号后即可同步会话列表与历史消息。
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
          <Card className="flex max-h-[620px] flex-col overflow-hidden">
            <header className="flex items-center justify-between border-b border-line px-4 py-3">
              <div className="flex items-center gap-2">
                <h2 className="text-[13px] font-medium text-ink">会话</h2>
                <span className="font-mono text-[10px] text-muted">
                  {chats.length}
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
                无法同步会话：
                {errorMessage(chatsQuery.error)}
              </p>
            ) : chats.length === 0 ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <MessagesSquare
                  className="h-5 w-5 text-muted/50"
                  strokeWidth={1.5}
                />
                <p className="text-[12px] text-muted">暂无会话</p>
                <p className="text-[10px] leading-relaxed text-muted/70">
                  需要账号在线并已登录 TDLib。
                </p>
              </div>
            ) : (
              <div className="flex-1 divide-y divide-line overflow-y-auto">
                {chats.map((chat) => (
                  <button
                    key={chat.id}
                    type="button"
                    onClick={() => setSelectedChatId(chat.id)}
                    className={cn(
                      "flex w-full items-start gap-3 px-4 py-3 text-left transition-colors hover:bg-paper/60",
                      selectedChatId === chat.id && "bg-paper/80",
                    )}
                  >
                    <span className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-ink/5 font-mono text-[11px] text-muted">
                      {kindGlyphs[chat.kind]}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-1.5">
                        <span className="truncate text-[12px] text-ink">
                          {chat.title}
                        </span>
                        {chat.pinned ? (
                          <Pin
                            className="h-3 w-3 shrink-0 text-muted"
                            strokeWidth={1.75}
                          />
                        ) : null}
                        {chat.unreadCount > 0 ? (
                          <Badge tone="petrol" className="ml-auto shrink-0">
                            {chat.unreadCount}
                          </Badge>
                        ) : null}
                      </span>
                      <span className="mt-0.5 block truncate font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                        {chatKindLabels[chat.kind]} · {chat.id}
                      </span>
                    </span>
                  </button>
                ))}
              </div>
            )}
          </Card>

          <Card className="flex max-h-[620px] min-h-[520px] flex-col overflow-hidden">
            {selectedChat ? (
              <>
                <header className="flex items-center justify-between border-b border-line px-5 py-3">
                  <div className="min-w-0">
                    <p className="truncate text-[13px] text-ink">
                      {selectedChat.title}
                    </p>
                    <p className="mt-0.5 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                      {chatKindLabels[selectedChat.kind]} · {selectedChat.id}
                    </p>
                  </div>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => void messagesQuery.refetch()}
                    disabled={messagesQuery.isFetching}
                  >
                    <RefreshCw
                      className={
                        messagesQuery.isFetching
                          ? "h-3.5 w-3.5 animate-spin"
                          : "h-3.5 w-3.5"
                      }
                    />
                    消息
                  </Button>
                </header>

                {messagesQuery.isError ? (
                  <p className="px-5 py-4 text-[11px] leading-relaxed text-err">
                    无法读取消息：
                    {errorMessage(messagesQuery.error)}
                  </p>
                ) : messages.length === 0 ? (
                  <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                    <MessagesSquare
                      className="h-5 w-5 text-muted/50"
                      strokeWidth={1.5}
                    />
                    <p className="text-[12px] text-muted">暂无消息</p>
                    <p className="text-[10px] leading-relaxed text-muted/70">
                      该会话可能没有本地历史，或账号尚未在线。
                    </p>
                  </div>
                ) : (
                  <div className="flex-1 space-y-2.5 overflow-y-auto px-5 py-4">
                    {messages.map((message) => {
                      const mine =
                        account?.telegramUserId != null &&
                        account.telegramUserId === message.senderId;
                      return (
                        <div
                          key={`${message.chatId}-${message.id}`}
                          className={cn(
                            "flex",
                            mine ? "justify-end" : "justify-start",
                          )}
                        >
                          <div
                            className={cn(
                              "max-w-[78%] rounded-lg px-3.5 py-2.5",
                              mine
                                ? "bg-petrol text-paper"
                                : "bg-paper text-ink",
                            )}
                          >
                            <div
                              className={cn(
                                "flex items-center gap-2 font-mono text-[9px] uppercase tracking-[0.12em]",
                                mine ? "text-paper/60" : "text-muted",
                              )}
                            >
                              <span>{messageKindLabels[message.kind]}</span>
                              <span>{formatTime(message.sentAt)}</span>
                              {!mine && message.senderId !== null ? (
                                <span className="truncate">
                                  #{message.senderId}
                                </span>
                              ) : null}
                            </div>
                            <p
                              className={cn(
                                "mt-1 whitespace-pre-wrap break-words text-[12px] leading-relaxed",
                                !message.text && "italic opacity-70",
                              )}
                            >
                              {message.text ?? "（无文本内容）"}
                            </p>
                          </div>
                        </div>
                      );
                    })}
                    <div ref={endRef} />
                  </div>
                )}

                <div className="border-t border-line px-4 py-3">
                  {sendError ? (
                    <p className="mb-2 text-[11px] leading-relaxed text-err">
                      {sendError}
                    </p>
                  ) : null}
                  <div className="flex items-end gap-2">
                    <textarea
                      value={draft}
                      onChange={(event) => setDraft(event.target.value)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" && !event.shiftKey) {
                          event.preventDefault();
                          submitDraft();
                        }
                      }}
                      rows={1}
                      placeholder={
                        online
                          ? "输入消息，Enter 发送，Shift+Enter 换行"
                          : "账号离线，无法发送消息"
                      }
                      disabled={!online || sendMutation.isPending}
                      className="max-h-28 min-h-9 flex-1 resize-none rounded-md border border-line bg-paper px-3 py-2 text-[12px] leading-relaxed text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol disabled:cursor-not-allowed disabled:opacity-50"
                    />
                    <Button
                      size="sm"
                      onClick={submitDraft}
                      disabled={!online || !draft.trim() || sendMutation.isPending}
                    >
                      {sendMutation.isPending ? (
                        <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <Send className="h-3.5 w-3.5" />
                      )}
                      发送
                    </Button>
                  </div>
                  {!online ? (
                    <p className="mt-2 text-[10px] leading-relaxed text-muted">
                      账号当前离线；启动恢复会话或重新登录后可发送。
                    </p>
                  ) : null}
                </div>
              </>
            ) : (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <MessagesSquare
                  className="h-6 w-6 text-muted/50"
                  strokeWidth={1.5}
                />
                <p className="text-[13px] text-muted">选择一个会话</p>
                <p className="text-[11px] leading-relaxed text-muted/70">
                  左侧会话列表来自 Telegram；选择后加载最近消息。
                </p>
              </div>
            )}
          </Card>
        </div>
      )}
    </div>
  );
}
