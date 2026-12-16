import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  History,
  Inbox,
  Loader2,
  MessagesSquare,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { IconButton } from "../../components/common/IconButton";
import { LinkButton } from "../../components/common/LinkButton";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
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
  const [drafts, setDrafts] = useState<Record<string, string>>({});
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

  useEffect(() => {
    setSelectedChatId(null);
    setSearchOpen(false);
    setSearchText("");
    setSendError(null);
  }, [accountId]);

  useEffect(() => {
    if (visibleChats.length === 0) {
      if (selectedChatId !== null) {
        setSelectedChatId(null);
      }
      return;
    }
    if (
      selectedChatId === null ||
      !visibleChats.some((chat) => chat.id === selectedChatId)
    ) {
      setSelectedChatId(visibleChats[0].id);
    }
  }, [visibleChats, selectedChatId]);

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
    setSendError(null);
    setSearchOpen(false);
    setSearchText("");
    searchMutation.reset();
    // 仅响应会话切换；searchMutation 的方法引用稳定。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedChatId]);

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
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="会话管理"
        description="从 Telegram 同步会话与最近消息；本地索引只保存必要元数据，历史仍由 TDLib 管理。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="account-select">
              选择账号
            </label>
            <select
              id="account-select"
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
            description="登录 Telegram 账号后即可同步会话列表与历史消息。"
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
            <header className="space-y-3 border-b border-border px-4 py-3">
              <div className="flex items-center justify-between">
                <div className="flex items-baseline gap-2">
                  <h2 className="text-[14px] font-medium text-ink">会话</h2>
                  <span className="font-mono text-[11px] text-secondary">
                    {visibleChats.length}/{chats.length}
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
              </div>

              <div className="relative">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted"
                  strokeWidth={1.75}
                  aria-hidden="true"
                />
                <input
                  value={chatFilter}
                  onChange={(event) => setChatFilter(event.target.value)}
                  placeholder="按标题、用户名或 ID 过滤"
                  aria-label="过滤会话"
                  className="field h-8 pr-8 pl-8 text-[12px]"
                />
                {chatFilter ? (
                  <IconButton
                    label="清除筛选"
                    size="sm"
                    className="absolute top-1/2 right-1 -translate-y-1/2"
                    onClick={() => setChatFilter("")}
                  >
                    <X className="h-3.5 w-3.5" strokeWidth={1.75} />
                  </IconButton>
                ) : null}
              </div>

              <div className="flex items-center gap-1">
                {filters.map((filter) => (
                  <button
                    key={filter.key}
                    type="button"
                    aria-pressed={kindFilter === filter.key}
                    onClick={() => setKindFilter(filter.key)}
                    className={cn(
                      "rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors focus-visible:outline-primary",
                      kindFilter === filter.key
                        ? "bg-primary text-on-primary"
                          : "text-secondary hover:bg-surface-hover hover:text-ink",
                    )}
                  >
                    {filter.label}
                  </button>
                ))}
              </div>
            </header>

            {chatsQuery.isPending ? (
              <LoadingState label="正在同步会话…" className="flex-1" />
            ) : chatsQuery.isError ? (
              <div className="p-3">
                <Alert tone="error" title="无法同步会话">
                  {errorMessage(chatsQuery.error)}
                </Alert>
              </div>
            ) : visibleChats.length === 0 ? (
              <EmptyState
                icon={MessagesSquare}
                title={chats.length === 0 ? "暂无会话" : "没有匹配的会话"}
                description={
                  chats.length === 0
                    ? "需要账号在线并已登录 TDLib。"
                    : "调整关键词或类型筛选后重试。"
                }
                action={
                  chats.length === 0 ? (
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
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        setChatFilter("");
                        setKindFilter("all");
                      }}
                    >
                      清除筛选
                    </Button>
                  )
                }
                className="flex-1 py-10"
              />
            ) : (
              <ChatList
                chats={visibleChats}
                selectedChatId={selectedChatId}
                onSelect={setSelectedChatId}
              />
            )}
          </Card>

          <Card className="flex h-[620px] max-h-[calc(100dvh-160px)] min-h-[420px] flex-col overflow-hidden lg:h-full lg:max-h-none">
            {selectedChat ? (
              <>
                <header className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-5 py-3">
                  <div className="min-w-0">
                    <p className="truncate text-[14px] font-medium text-ink">
                      {selectedChat.title}
                    </p>
                    <p className="mt-0.5 text-[11px] text-secondary">
                      {messagesQuery.isPending
                        ? "正在读取消息…"
                        : `最近 ${messages.length} 条消息`}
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
                        <RefreshCw
                          className="h-3.5 w-3.5 animate-spin"
                          strokeWidth={1.75}
                        />
                      ) : (
                        <History
                          className="h-3.5 w-3.5"
                          strokeWidth={1.75}
                        />
                      )}
                      更早
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-expanded={searchOpen}
                      onClick={() => {
                        setSearchOpen((open) => !open);
                        searchMutation.reset();
                      }}
                    >
                      <Search
                        className="h-3.5 w-3.5"
                        strokeWidth={1.75}
                      />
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
                        strokeWidth={1.75}
                      />
                      刷新
                    </Button>
                  </div>
                </header>

                <ChatDetailPanel
                  chat={selectedChat}
                  isLoading={detailQuery.isLoading}
                  error={detailQuery.error}
                />

                {searchOpen ? (
                  <div className="border-b border-border bg-surface-secondary px-4 py-3">
                    <div className="flex flex-wrap items-center gap-2">
                      <div className="relative min-w-[200px] flex-1">
                        <Search
                          className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted"
                          strokeWidth={1.75}
                          aria-hidden="true"
                        />
                        <input
                          value={searchText}
                          onChange={(event) => setSearchText(event.target.value)}
                          onKeyDown={(event) => {
                            if (event.key === "Enter") {
                              event.preventDefault();
                              runSearch();
                            }
                            if (event.key === "Escape") {
                              event.stopPropagation();
                              setSearchOpen(false);
                            }
                          }}
                          placeholder="搜索消息关键词"
                          aria-label="搜索消息关键词"
                          className="field h-8 pl-8 text-[12px]"
                        />
                      </div>
                      <select
                        value={searchScope}
                        onChange={(event) =>
                          setSearchScope(event.target.value as "chat" | "all")
                        }
                        aria-label="搜索范围"
                        className="field h-8 w-auto pr-2 text-[12px]"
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
                          <RefreshCw
                            className="h-3.5 w-3.5 animate-spin"
                            strokeWidth={1.75}
                          />
                        ) : (
                          <Search
                            className="h-3.5 w-3.5"
                            strokeWidth={1.75}
                          />
                        )}
                        搜索
                      </Button>
                      <IconButton
                        label="关闭搜索"
                        onClick={() => {
                          setSearchOpen(false);
                          setSearchText("");
                          searchMutation.reset();
                        }}
                      >
                        <X className="h-3.5 w-3.5" strokeWidth={1.75} />
                      </IconButton>
                    </div>

                    {searchMutation.isError ? (
                      <Alert tone="error" className="mt-2">
                        {errorMessage(searchMutation.error)}
                      </Alert>
                    ) : null}

                    {searchMutation.data ? (
                      <div className="mt-2 max-h-52 divide-y divide-border overflow-y-auto rounded-control border border-border bg-surface">
                        <p className="micro-label border-b border-border px-3 py-2">
                          找到 {searchMutation.data.length} 条
                        </p>
                        {searchMutation.data.length === 0 ? (
                          <p className="px-3 py-3 text-[12px] text-secondary">
                            没有匹配的消息。
                          </p>
                        ) : (
                          searchMutation.data.map((message) => (
                            <button
                              key={`${message.chatId}-${message.id}`}
                              type="button"
                              onClick={() => openSearchResult(message)}
                              className="block w-full px-3 py-2 text-left transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary"
                            >
                              <span className="flex items-center gap-2 text-[11px] text-secondary">
                                <span className="truncate">
                                  {chatTitle(message.chatId)}
                                </span>
                                <span className="ml-auto shrink-0 font-mono">
                                  {formatTime(message.sentAt)}
                                </span>
                              </span>
                              <span className="mt-0.5 block truncate text-[12px] text-ink">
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
                  <Alert tone="error" className="mx-4 mt-3">
                    加载更早消息失败：{historyError}
                  </Alert>
                ) : null}

                {messagesQuery.isPending ? (
                  <LoadingState
                    label="正在读取消息…"
                    className="flex-1"
                  />
                ) : messagesQuery.isError ? (
                  <div className="flex-1 p-4">
                    <Alert tone="error" title="无法读取消息">
                      {errorMessage(messagesQuery.error)}
                    </Alert>
                  </div>
                ) : (
                  <MessageList
                    messages={messages}
                    accountId={accountId ?? ""}
                    currentUserId={account?.telegramUserId ?? null}
                    conversationKey={`${accountId ?? ""}:${selectedChatId ?? ""}`}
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
                icon={MessagesSquare}
                title="选择一个会话"
                description="左侧会话列表来自 Telegram；选择后加载最近消息。"
                className="flex-1"
              />
            )}
          </Card>
        </div>
      )}
    </div>
  );
}
