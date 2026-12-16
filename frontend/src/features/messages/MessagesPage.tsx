import { useMutation, useQuery } from "@tanstack/react-query";
import { Inbox, RefreshCw, Search, X } from "lucide-react";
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

  useEffect(() => {
    searchMutation.reset();
    // 账号切换后不保留上一个账号的搜索结果。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [accountId]);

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
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="消息管理"
        description="在全部会话或指定会话内搜索消息；在线时使用 Telegram 服务端搜索，离线时回退本地索引。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="message-account-select">
              选择账号
            </label>
            <select
              id="message-account-select"
              value={accountId ?? ""}
              onChange={(event) => setAccountId(event.target.value || null)}
              disabled={!accounts?.length}
              className="field h-8 w-auto min-w-[160px] pr-2 font-mono text-[12px]"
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
            description="消息搜索依赖已登录的 Telegram 账号。"
            action={
              <LinkButton to="/accounts" variant="outline" size="sm">
                前往账号管理
              </LinkButton>
            }
            className="py-16"
          />
        </Card>
      ) : (
        <Card className="mt-6 overflow-hidden">
          <div className="border-b border-border px-5 py-4">
            <form
              className="flex flex-wrap items-center gap-2"
              onSubmit={(event) => {
                event.preventDefault();
                submit();
              }}
            >
              <div className="relative min-w-[220px] flex-1">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted"
                  strokeWidth={1.75}
                  aria-hidden="true"
                />
                <input
                  value={keyword}
                  onChange={(event) => setKeyword(event.target.value)}
                  placeholder="输入关键词，例如项目名、文件或短语"
                  aria-label="搜索消息关键词"
                  className="field pr-9 pl-8"
                />
                {keyword ? (
                  <IconButton
                    label="清除关键词"
                    size="sm"
                    className="absolute top-1/2 right-1 -translate-y-1/2"
                    onClick={() => setKeyword("")}
                  >
                    <X className="h-3.5 w-3.5" strokeWidth={1.75} />
                  </IconButton>
                ) : null}
              </div>
              <select
                value={chatId ?? ""}
                onChange={(event) =>
                  setChatId(
                    event.target.value ? Number(event.target.value) : null,
                  )
                }
                aria-label="搜索范围"
                className="field w-auto max-w-[240px] pr-2 text-[12px]"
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
                aria-busy={searchMutation.isPending}
              >
                {searchMutation.isPending ? (
                  <RefreshCw
                    className="h-3.5 w-3.5 animate-spin"
                    strokeWidth={1.75}
                  />
                ) : (
                  <Search className="h-3.5 w-3.5" strokeWidth={1.75} />
                )}
                搜索
              </Button>
            </form>

            {searchMutation.isError ? (
              <Alert tone="error" className="mt-3" title="搜索未完成">
                {errorMessage(searchMutation.error)}
              </Alert>
            ) : null}

            <p className="mt-2 text-[12px] leading-5 text-secondary">
              本地索引只包含已同步过的消息；需要更完整的结果时请保持账号在线。
            </p>
          </div>

          {chatsQuery.isError ? (
            <div className="px-5 pt-3">
              <Alert tone="warning">
                会话列表读取失败，仍可在全部会话中搜索。
              </Alert>
            </div>
          ) : null}

          {searchMutation.isPending ? (
            <LoadingState label="正在搜索消息…" className="py-14" />
          ) : searchMutation.data ? (
            results.length === 0 ? (
              <EmptyState
                icon={Search}
                title="没有匹配的消息"
                description="换一个关键词，或在账号在线时重试。"
                action={
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      searchMutation.reset();
                      setKeyword("");
                    }}
                  >
                    清除搜索
                  </Button>
                }
                className="py-14"
              />
            ) : (
              <>
                <p className="micro-label border-b border-border px-5 py-2">
                  找到 {results.length} 条
                </p>
                <ul className="divide-y divide-border">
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
            <EmptyState
              icon={Search}
              title="搜索消息"
              description="输入关键词后回车；可选择限定会话。"
              className="py-14"
            />
          )}
        </Card>
      )}
    </div>
  );
}

function SearchResult({ message, chat }: { message: Message; chat?: Chat }) {
  const mediaSummary = message.media ? describeMedia(message.media) : "";
  return (
    <li className="flex gap-3 px-5 py-3.5 transition-colors hover:bg-surface-hover">
      <span className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-primary-light text-[12px] font-medium text-primary">
        {messageKindLabels[message.kind].slice(0, 1)}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[11px] text-secondary">
          <span className="truncate">
            {chat?.title ?? `会话 #${message.chatId}`}
          </span>
          <span className="ml-auto shrink-0 font-mono">
            {formatDateTime(message.sentAt)}
          </span>
        </div>
        <p className="mt-1 line-clamp-2 text-[13px] leading-6 whitespace-pre-wrap break-words text-ink">
          {message.text ?? `[${messageKindLabels[message.kind]}]`}
        </p>
        {mediaSummary || message.media?.fileName ? (
          <p className="mt-1 truncate font-mono text-[11px] text-secondary">
            {message.media?.fileName ?? messageKindLabels[message.kind]}
            {mediaSummary ? ` · ${mediaSummary}` : ""}
          </p>
        ) : null}
      </div>
    </li>
  );
}
