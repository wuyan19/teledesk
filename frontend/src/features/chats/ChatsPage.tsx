import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  History,
  Inbox,
  MessagesSquare,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import {
  errorMessage,
  formatTime,
  messageKindLabels,
} from "../../lib/format";
import { cn } from "../../lib/utils";
import type { Chat, ChatKind, Message } from "../../types/api";
import { ChatDetailPanel } from "./components/ChatDetailPanel";
import { ChatList } from "./components/ChatList";
import { MessageComposer } from "./components/MessageComposer";
import { MessageList } from "./components/MessageList";

type ChatFilter = "all" | "private" | "group" | "channel";

const filters: { key: ChatFilter; label: string }[] = [
  { key: "all", label: "全部" },
  { key: "private", label: "私聊" },
  { key: "group", label: "群组" },
  { key: "channel", label: "频道" },
];

function matchesFilter(kind: ChatKind, filter: ChatFilter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "private":
      return kind === "private" || kind === "bot";
    case "group":
      return kind === "group" || kind === "supergroup";
    case "channel":
      return kind === "channel";
  }
}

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
  const [chatFilter, setChatFilter] = useState("");
  const [kindFilter, setKindFilter] = useState<ChatFilter>("all");
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [searchScope, setSearchScope] = useState<"chat" | "all">("all");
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

  const chats = chatsQuery.data ?? [];

  const visibleChats = useMemo(() => {
    const keyword = chatFilter.trim().toLowerCase();
    return chats.filter((chat) => {
      if (!matchesFilter(chat.kind, kindFilter)) {
        return false;
      }
      if (!keyword) {
        return true;
      }
      return (
        chat.title.toLowerCase().includes(keyword) ||
        (chat.username ?? "").toLowerCase().includes(keyword) ||
        String(chat.id).includes(keyword)
      );
    });
  }, [chats, chatFilter, kindFilter]);

  useEffect(() => {
    if (visibleChats.length > 0 && selectedChatId === null) {
      setSelectedChatId(visibleChats[0].id);
    }
  }, [visibleChats, selectedChatId]);

  useEffect(() => {
    setSelectedChatId(null);
    setSearchOpen(false);
    setSearchText("");
  }, [accountId]);

  const detailQuery = useQuery({
    queryKey: ["chat-detail", accountId, selectedChatId],
    enabled: Boolean(accountId && selectedChatId !== null && online),
    retry: false,
    staleTime: 60_000,
    queryFn: async () => {
      const detail = await api.chatDetail(
        accountId as string,
        selectedChatId as number,
      );
      queryClient.setQueryData<Chat[]>(["chats", accountId], (current) =>
        current?.map((chat) => (chat.id === detail.id ? detail : chat)),
      );
      return detail;
    },
  });

  const selectedChat =
    detailQuery.data ??
    chats.find((chat) => chat.id === selectedChatId) ??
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

  const searchMutation = useMutation({
    mutationFn: (variables: { keyword: string; scope: "chat" | "all" }) => {
      if (!accountId) {
        throw new Error("请先选择账号");
      }
      if (variables.scope === "chat" && selectedChatId === null) {
        throw new Error("请先选择一个会话");
      }
      return api.searchMessages(
        accountId,
        variables.scope === "chat" ? selectedChatId : null,
        variables.keyword,
      );
    },
  });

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

  const submitDraft = () => {
    const text = draft.trim();
    if (!text || !online || sendMutation.isPending) {
      return;
    }
    sendMutation.mutate(text);
  };

  /** 以当前最早一条消息为锚点，向前加载更早的历史。 */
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

  useEffect(() => {
    setHistoryError(null);
  }, [selectedChatId]);

  useEffect(() => {
    searchMutation.reset();
    setSearchOpen(false);
  }, [accountId]);

  const runSearch = () => {
    const keyword = searchText.trim();
    if (!keyword) {
      return;
    }
    searchMutation.mutate({ keyword, scope: searchScope });
  };

  const openSearchResult = (message: Message) => {
    setSelectedChatId(message.chatId);
    setSearchOpen(false);
    searchMutation.reset();
  };

  const chatTitle = (chatId: number) =>
    chats.find((chat) => chat.id === chatId)?.title ?? `#${chatId}`;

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
          <Card className="flex max-h-[660px] flex-col overflow-hidden">
            <header className="space-y-2.5 border-b border-line px-4 py-3">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <h2 className="text-[13px] font-medium text-ink">会话</h2>
                  <span className="font-mono text-[10px] text-muted">
                    {visibleChats.length}/{chats.length}
                  </span>
                </div>
                {chatsQuery.isFetching ? (
                  <span className="font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                    同步中
                  </span>
                ) : null}
              </div>

              <div className="relative">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted/60"
                  strokeWidth={1.75}
                />
                <input
                  value={chatFilter}
                  onChange={(event) => setChatFilter(event.target.value)}
                  placeholder="按标题、用户名或 ID 过滤"
                  className="h-8 w-full rounded-md border border-line bg-paper pr-2 pl-8 text-[11px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol"
                />
              </div>

              <div className="flex items-center gap-1">
                {filters.map((filter) => (
                  <button
                    key={filter.key}
                    type="button"
                    onClick={() => setKindFilter(filter.key)}
                    className={cn(
                      "rounded-full px-2.5 py-0.5 font-mono text-[9px] uppercase tracking-[0.12em] transition-colors",
                      kindFilter === filter.key
                        ? "bg-petrol/10 text-petrol"
                        : "text-muted hover:text-ink",
                    )}
                  >
                    {filter.label}
                  </button>
                ))}
              </div>
            </header>

            {chatsQuery.isError ? (
              <p className="px-4 py-4 text-[11px] leading-relaxed text-err">
                无法同步会话：{errorMessage(chatsQuery.error)}
              </p>
            ) : visibleChats.length === 0 ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <MessagesSquare
                  className="h-5 w-5 text-muted/50"
                  strokeWidth={1.5}
                />
                <p className="text-[12px] text-muted">
                  {chats.length === 0 ? "暂无会话" : "没有匹配的会话"}
                </p>
                <p className="text-[10px] leading-relaxed text-muted/70">
                  {chats.length === 0
                    ? "需要账号在线并已登录 TDLib。"
                    : "调整关键词或类型筛选后重试。"}
                </p>
              </div>
            ) : (
              <ChatList
                chats={visibleChats}
                selectedChatId={selectedChatId}
                onSelect={setSelectedChatId}
              />
            )}
          </Card>

          <Card className="flex max-h-[660px] min-h-[560px] flex-col overflow-hidden">
            {selectedChat ? (
              <>
                <header className="flex items-center justify-between border-b border-line px-5 py-3">
                  <div className="min-w-0">
                    <p className="truncate text-[13px] text-ink">
                      {selectedChat.title}
                    </p>
                    <p className="mt-0.5 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                      最近 {messages.length} 条消息
                    </p>
                  </div>
                  <div className="flex items-center gap-1">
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
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => {
                        setSearchOpen((open) => !open);
                        searchMutation.reset();
                      }}
                    >
                      <Search className="h-3.5 w-3.5" />
                      搜索
                    </Button>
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
                  </div>
                </header>

                <ChatDetailPanel
                  chat={selectedChat}
                  isLoading={detailQuery.isLoading}
                  error={detailQuery.error}
                />

                {searchOpen ? (
                  <div className="border-b border-line bg-paper/30 px-4 py-2.5">
                    <div className="flex items-center gap-2">
                      <input
                        value={searchText}
                        onChange={(event) => setSearchText(event.target.value)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") {
                            event.preventDefault();
                            runSearch();
                          }
                          if (event.key === "Escape") {
                            setSearchOpen(false);
                          }
                        }}
                        placeholder="搜索消息关键词"
                        className="h-8 flex-1 rounded-md border border-line bg-surface px-2.5 text-[11px] text-ink outline-none focus:border-petrol"
                      />
                      <select
                        value={searchScope}
                        onChange={(event) =>
                          setSearchScope(event.target.value as "chat" | "all")
                        }
                        className="h-8 rounded-md border border-line bg-surface px-2 font-mono text-[10px] text-ink"
                      >
                        <option value="all">全部会话</option>
                        <option value="chat">当前会话</option>
                      </select>
                      <Button
                        size="sm"
                        onClick={runSearch}
                        disabled={
                          !searchText.trim() || searchMutation.isPending
                        }
                      >
                        {searchMutation.isPending ? (
                          <RefreshCw className="h-3 w-3 animate-spin" />
                        ) : (
                          <Search className="h-3 w-3" />
                        )}
                        搜索
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                          setSearchOpen(false);
                          searchMutation.reset();
                        }}
                      >
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </div>

                    {searchMutation.isError ? (
                      <p className="mt-2 text-[11px] text-err">
                        {errorMessage(searchMutation.error)}
                      </p>
                    ) : null}

                    {searchMutation.data ? (
                      <div className="mt-2 max-h-52 divide-y divide-line overflow-y-auto rounded-md border border-line bg-surface">
                        <p className="px-3 py-1.5 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                          找到 {searchMutation.data.length} 条
                        </p>
                        {searchMutation.data.length === 0 ? (
                          <p className="px-3 py-2 text-[11px] text-muted">
                            没有匹配的消息。
                          </p>
                        ) : (
                          searchMutation.data.map((message) => (
                            <button
                              key={`${message.chatId}-${message.id}`}
                              type="button"
                              onClick={() => openSearchResult(message)}
                              className="block w-full px-3 py-2 text-left transition-colors hover:bg-paper/70"
                            >
                              <span className="flex items-center gap-2 font-mono text-[9px] uppercase tracking-[0.12em] text-muted">
                                <span className="truncate">
                                  {chatTitle(message.chatId)}
                                </span>
                                <span className="ml-auto shrink-0">
                                  {formatTime(message.sentAt)}
                                </span>
                              </span>
                              <span className="mt-0.5 block truncate text-[11px] text-ink">
                                {message.text ??
                                  `[${messageKindLabels[message.kind]}]`}
                              </span>
                            </button>
                          ))
                        )}
                      </div>
                    ) : null}
                  </div>
                ) : null}

                {historyError ? (
                  <p className="px-5 pt-3 text-[11px] leading-relaxed text-err">
                    加载更早消息失败：{historyError}
                  </p>
                ) : null}

                {messagesQuery.isError ? (
                  <p className="px-5 py-4 text-[11px] leading-relaxed text-err">
                    无法读取消息：{errorMessage(messagesQuery.error)}
                  </p>
                ) : (
                  <MessageList
                    messages={messages}
                    accountId={accountId ?? ""}
                    currentUserId={account?.telegramUserId ?? null}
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
