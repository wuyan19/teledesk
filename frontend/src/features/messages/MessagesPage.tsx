import { useMutation, useQuery } from "@tanstack/react-query";
import { Inbox, RefreshCw, Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import {
  errorMessage,
  formatDateTime,
  messageKindLabels,
} from "../../lib/format";
import type { Chat, Message } from "../../types/api";
import { describeMedia } from "../chats/components/MediaContent";

export function MessagesPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data;
  const [accountId, setAccountId] = useState<string | null>(null);
  const [chatId, setChatId] = useState<number | null>(null);
  const [keyword, setKeyword] = useState("");

  useEffect(() => {
    if (!accounts?.length) {
      return;
    }
    if (!accountId || !accounts.some((account) => account.id === accountId)) {
      setAccountId(accounts[0].id);
    }
  }, [accounts, accountId]);

  useEffect(() => {
    setChatId(null);
  }, [accountId]);

  const chatsQuery = useQuery({
    queryKey: ["chats", accountId],
    enabled: Boolean(accountId),
    retry: false,
    queryFn: () => api.listChats(accountId as string),
  });

  const chats = chatsQuery.data ?? [];
  const chatTitles = useMemo(() => {
    const map = new Map<number, Chat>();
    for (const chat of chats) {
      map.set(chat.id, chat);
    }
    return map;
  }, [chats]);

  const searchMutation = useMutation({
    mutationFn: () => api.searchMessages(accountId as string, chatId, keyword),
  });

  const submit = () => {
    if (!accountId) {
      return;
    }
    const trimmed = keyword.trim();
    if (!trimmed) {
      return;
    }
    searchMutation.mutate();
  };

  const results = searchMutation.data ?? [];

  return (
    <div className="mx-auto max-w-5xl">
      <PageHeader
        eyebrow="Resources"
        title="消息管理"
        description="在全部会话或指定会话内搜索消息；在线时使用 Telegram 服务端搜索，离线时回退本地索引。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="message-account-select">
              选择账号
            </label>
            <select
              id="message-account-select"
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
          </div>
        }
      />

      {!accountsQuery.isLoading && !accounts?.length ? (
        <Card className="mt-6 flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
          <Inbox className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
          <p className="text-[13px] text-muted">尚未登录账号</p>
          <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
            消息搜索依赖已登录的 Telegram 账号。
          </p>
          <Link
            to="/accounts"
            className="mt-2 text-[12px] text-petrol underline-offset-4 hover:underline"
          >
            前往账号管理
          </Link>
        </Card>
      ) : (
        <Card className="mt-6 overflow-hidden">
          <div className="border-b border-line px-5 py-4">
            <form
              className="flex flex-wrap items-center gap-2"
              onSubmit={(event) => {
                event.preventDefault();
                submit();
              }}
            >
              <div className="relative min-w-[220px] flex-1">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted/60"
                  strokeWidth={1.75}
                />
                <input
                  value={keyword}
                  onChange={(event) => setKeyword(event.target.value)}
                  placeholder="输入关键词，例如项目名、文件或短语"
                  className="h-9 w-full rounded-md border border-line bg-paper pr-3 pl-8 text-[12px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol"
                />
              </div>
              <select
                value={chatId ?? ""}
                onChange={(event) =>
                  setChatId(event.target.value ? Number(event.target.value) : null)
                }
                className="h-9 max-w-[220px] rounded-md border border-line bg-surface px-2 font-mono text-[10px] text-ink"
              >
                <option value="">全部会话</option>
                {chats.map((chat) => (
                  <option key={chat.id} value={chat.id}>
                    {chat.title}
                  </option>
                ))}
              </select>
              <Button
                type="submit"
                size="md"
                disabled={!keyword.trim() || searchMutation.isPending}
              >
                {searchMutation.isPending ? (
                  <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Search className="h-3.5 w-3.5" />
                )}
                搜索
              </Button>
            </form>

            {searchMutation.isError ? (
              <p className="mt-2 text-[11px] leading-relaxed text-err">
                {errorMessage(searchMutation.error)}
              </p>
            ) : null}

            <p className="mt-2 text-[10px] leading-relaxed text-muted">
              本地索引只包含已同步过的消息；需要更完整的结果时请保持账号在线。
            </p>
          </div>

          {searchMutation.data ? (
            results.length === 0 ? (
              <div className="flex flex-col items-center justify-center gap-2 px-6 py-14 text-center">
                <Search className="h-5 w-5 text-muted/50" strokeWidth={1.5} />
                <p className="text-[12px] text-muted">没有匹配的消息</p>
                <p className="text-[10px] leading-relaxed text-muted/70">
                  换一个关键词，或在账号在线时重试。
                </p>
              </div>
            ) : (
              <>
                <p className="border-b border-line px-5 py-2 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                  找到 {results.length} 条
                </p>
                <ul className="divide-y divide-line">
                  {results.map((message) => (
                    <SearchResult
                      key={`${message.chatId}-${message.id}`}
                      message={message}
                      chat={chatTitles.get(message.chatId)}
                    />
                  ))}
                </ul>
              </>
            )
          ) : (
            <div className="flex flex-col items-center justify-center gap-2 px-6 py-14 text-center">
              <Search className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
              <p className="text-[13px] text-muted">搜索消息</p>
              <p className="text-[11px] leading-relaxed text-muted/70">
                输入关键词后回车；可选择限定会话。
              </p>
            </div>
          )}
        </Card>
      )}
    </div>
  );
}

function SearchResult({ message, chat }: { message: Message; chat?: Chat }) {
  const mediaSummary = message.media ? describeMedia(message.media) : "";
  return (
    <li className="flex gap-3 px-5 py-3">
      <span className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-ink/5 font-mono text-[10px] text-muted">
        {messageKindLabels[message.kind].slice(0, 1)}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 font-mono text-[9px] uppercase tracking-[0.12em] text-muted">
          <span className="truncate">
            {chat?.title ?? `会话 #${message.chatId}`}
          </span>
          <span className="ml-auto shrink-0">
            {formatDateTime(message.sentAt)}
          </span>
        </div>
        <p className="mt-1 line-clamp-2 whitespace-pre-wrap break-words text-[12px] leading-relaxed text-ink">
          {message.text ?? `[${messageKindLabels[message.kind]}]`}
        </p>
        {mediaSummary || message.media?.fileName ? (
          <p className="mt-1 truncate font-mono text-[9px] text-muted">
            {message.media?.fileName ?? messageKindLabels[message.kind]}
            {mediaSummary ? ` · ${mediaSummary}` : ""}
          </p>
        ) : null}
      </div>
    </li>
  );
}
