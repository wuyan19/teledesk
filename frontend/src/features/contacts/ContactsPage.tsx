import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Contact as ContactIcon,
  RefreshCw,
  Save,
  Search,
  Trash2,
  UserRound,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { contactName, errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
import type { Contact } from "../../types/api";

function parseTags(value: string): string[] {
  const tags: string[] = [];
  for (const tag of value.split(/[,，]/)) {
    const normalized = tag.trim();
    if (normalized && !tags.includes(normalized)) {
      tags.push(normalized);
    }
  }
  return tags;
}

export function ContactsPage() {
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data;
  const [accountId, setAccountId] = useState<string | null>(null);
  const [selectedUserId, setSelectedUserId] = useState<number | null>(null);
  const [keyword, setKeyword] = useState("");
  const [note, setNote] = useState("");
  const [tags, setTags] = useState("");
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

  const contactsQuery = useQuery({
    queryKey: ["contacts", accountId],
    enabled: Boolean(accountId),
    retry: false,
    queryFn: () => api.listContacts(accountId as string),
  });

  const contacts = contactsQuery.data ?? [];

  const visibleContacts = useMemo(() => {
    const needle = keyword.trim().toLowerCase();
    if (!needle) {
      return contacts;
    }
    return contacts.filter((contact) => {
      const haystack = [
        contact.firstName,
        contact.lastName ?? "",
        contact.username ?? "",
        contact.phone ?? "",
        contact.note ?? "",
        contact.localTags.join(" "),
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(needle);
    });
  }, [contacts, keyword]);

  useEffect(() => {
    if (visibleContacts.length > 0 && selectedUserId === null) {
      setSelectedUserId(visibleContacts[0].userId);
    }
  }, [visibleContacts, selectedUserId]);

  useEffect(() => {
    setSelectedUserId(null);
    setKeyword("");
    setActionError(null);
  }, [accountId]);

  const selected =
    contacts.find((contact) => contact.userId === selectedUserId) ?? null;

  useEffect(() => {
    setNote(selected?.note ?? "");
    setTags(selected?.localTags.join(", ") ?? "");
  }, [selected?.userId, selected?.note, selected?.localTags]);

  const applyContacts = (list: Contact[]) => {
    queryClient.setQueryData(["contacts", accountId], list);
  };

  const syncMutation = useMutation({
    mutationFn: () => api.syncContacts(accountId as string),
    onSuccess: (list) => {
      applyContacts(list);
      setActionError(null);
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const saveMutation = useMutation({
    mutationFn: () =>
      api.updateContact(
        accountId as string,
        selectedUserId as number,
        note.trim() ? note.trim() : null,
        parseTags(tags),
      ),
    onSuccess: (updated) => {
      applyContacts(
        contacts.map((contact) =>
          contact.userId === updated.userId ? updated : contact,
        ),
      );
      setActionError(null);
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: () => api.deleteContact(accountId as string, selectedUserId as number),
    onSuccess: () => {
      applyContacts(contacts.filter((contact) => contact.userId !== selectedUserId));
      setSelectedUserId(null);
      setActionError(null);
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  return (
    <div className="mx-auto max-w-6xl">
      <PageHeader
        eyebrow="Resources"
        title="联系人"
        description="从 Telegram 同步联系人资料；备注与标签只保存在本机，不会写回 Telegram。"
        actions={
          <div className="flex items-center gap-2">
            <label className="sr-only" htmlFor="contact-account-select">
              选择账号
            </label>
            <select
              id="contact-account-select"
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
              onClick={() => syncMutation.mutate()}
              disabled={!accountId || syncMutation.isPending}
            >
              <RefreshCw
                className={
                  syncMutation.isPending
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
              />
              同步联系人
            </Button>
          </div>
        }
      />

      {!accountsQuery.isLoading && !accounts?.length ? (
        <Card className="mt-6 flex flex-col items-center justify-center gap-2 px-6 py-16 text-center">
          <ContactIcon className="h-6 w-6 text-muted/50" strokeWidth={1.5} />
          <p className="text-[13px] text-muted">尚未登录账号</p>
          <p className="max-w-sm text-[11px] leading-relaxed text-muted/70">
            联系人同步依赖已登录的 Telegram 账号。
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
          <Card className="flex max-h-[640px] flex-col overflow-hidden">
            <header className="space-y-2.5 border-b border-line px-4 py-3">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <h2 className="text-[13px] font-medium text-ink">联系人</h2>
                  <span className="font-mono text-[10px] text-muted">
                    {visibleContacts.length}/{contacts.length}
                  </span>
                </div>
                {contactsQuery.isFetching ? (
                  <span className="font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                    加载中
                  </span>
                ) : null}
              </div>
              <div className="relative">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted/60"
                  strokeWidth={1.75}
                />
                <input
                  value={keyword}
                  onChange={(event) => setKeyword(event.target.value)}
                  placeholder="按姓名、用户名、电话或标签过滤"
                  className="h-8 w-full rounded-md border border-line bg-paper pr-2 pl-8 text-[11px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol"
                />
              </div>
            </header>

            {contactsQuery.isError ? (
              <p className="px-4 py-4 text-[11px] leading-relaxed text-err">
                无法读取联系人：{errorMessage(contactsQuery.error)}
              </p>
            ) : visibleContacts.length === 0 ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <UserRound
                  className="h-5 w-5 text-muted/50"
                  strokeWidth={1.5}
                />
                <p className="text-[12px] text-muted">
                  {contacts.length === 0 ? "还没有联系人" : "没有匹配的联系人"}
                </p>
                <p className="text-[10px] leading-relaxed text-muted/70">
                  {contacts.length === 0
                    ? "账号在线时点击「同步联系人」从 Telegram 拉取。"
                    : "调整关键词后重试。"}
                </p>
              </div>
            ) : (
              <div className="flex-1 divide-y divide-line overflow-y-auto">
                {visibleContacts.map((contact) => (
                  <button
                    key={contact.userId}
                    type="button"
                    onClick={() => setSelectedUserId(contact.userId)}
                    className={cn(
                      "flex w-full items-start gap-3 px-4 py-3 text-left transition-colors hover:bg-paper/60",
                      selectedUserId === contact.userId && "bg-paper/80",
                    )}
                  >
                    <span className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-ink/5 font-mono text-[11px] text-muted">
                      {contactName(contact).slice(0, 1).toUpperCase()}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[12px] text-ink">
                        {contactName(contact)}
                      </span>
                      <span className="mt-0.5 block truncate font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                        {contact.username ? `@${contact.username}` : null}
                        {contact.username && contact.phone ? " · " : null}
                        {contact.phone ?? (contact.username ? null : `#${contact.userId}`)}
                      </span>
                      {contact.localTags.length > 0 ? (
                        <span className="mt-1 flex flex-wrap gap-1">
                          {contact.localTags.map((tag) => (
                            <Badge key={tag} tone="neutral">
                              {tag}
                            </Badge>
                          ))}
                        </span>
                      ) : null}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </Card>

          <Card className="flex max-h-[640px] min-h-[420px] flex-col overflow-hidden">
            {selected ? (
              <>
                <header className="border-b border-line px-5 py-4">
                  <div className="flex items-center gap-3">
                    <span className="flex h-10 w-10 items-center justify-center rounded-full bg-petrol/10 font-mono text-[14px] text-petrol">
                      {contactName(selected).slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0">
                      <p className="truncate text-[14px] text-ink">
                        {contactName(selected)}
                      </p>
                      <p className="mt-0.5 font-mono text-[9px] uppercase tracking-[0.14em] text-muted">
                        {selected.username ? `@${selected.username} · ` : ""}
                        #{selected.userId}
                      </p>
                    </div>
                  </div>
                  <dl className="mt-4 grid gap-1.5 text-[11px]">
                    <div className="flex gap-2">
                      <dt className="w-14 shrink-0 text-muted">电话</dt>
                      <dd className="font-mono text-ink">
                        {selected.phone ?? "—"}
                      </dd>
                    </div>
                    <div className="flex gap-2">
                      <dt className="w-14 shrink-0 text-muted">同步来源</dt>
                      <dd className="text-muted">Telegram 通讯录</dd>
                    </div>
                  </dl>
                </header>

                <div className="flex-1 space-y-4 overflow-y-auto px-5 py-4">
                  <label className="block">
                    <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
                      本地备注
                    </span>
                    <textarea
                      value={note}
                      onChange={(event) => setNote(event.target.value)}
                      rows={3}
                      placeholder="只在本机保存，不会写回 Telegram。"
                      className="mt-2 w-full resize-none rounded-md border border-line bg-paper px-3 py-2 text-[12px] leading-relaxed text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol"
                    />
                  </label>

                  <label className="block">
                    <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
                      本地标签
                    </span>
                    <input
                      value={tags}
                      onChange={(event) => setTags(event.target.value)}
                      placeholder="用逗号分隔，例如：客户, 重点"
                      className="mt-2 h-9 w-full rounded-md border border-line bg-paper px-3 text-[12px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol"
                    />
                    <span className="mt-1.5 block text-[10px] leading-relaxed text-muted">
                      保存后可用于筛选，不与 Telegram 账号资料同步。
                    </span>
                  </label>

                  {actionError ? (
                    <p className="text-[11px] leading-relaxed text-err">
                      {actionError}
                    </p>
                  ) : null}
                </div>

                <div className="flex items-center justify-between gap-2 border-t border-line px-5 py-3">
                  <Button
                    variant="ghost"
                    size="sm"
                    className="text-err hover:bg-err/5"
                    disabled={deleteMutation.isPending}
                    onClick={() => {
                      const confirmed = window.confirm(
                        `删除「${contactName(selected)}」的本地记录？Telegram 侧联系人不受影响；重新同步会再次出现。`,
                      );
                      if (confirmed) {
                        deleteMutation.mutate();
                      }
                    }}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    删除本地记录
                  </Button>
                  <Button
                    size="sm"
                    onClick={() => saveMutation.mutate()}
                    disabled={saveMutation.isPending}
                  >
                    {saveMutation.isPending ? (
                      <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    保存备注与标签
                  </Button>
                </div>
              </>
            ) : (
              <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
                <ContactIcon
                  className="h-6 w-6 text-muted/50"
                  strokeWidth={1.5}
                />
                <p className="text-[13px] text-muted">选择一个联系人</p>
                <p className="text-[11px] leading-relaxed text-muted/70">
                  查看资料并维护本地备注与标签。
                </p>
              </div>
            )}
          </Card>
        </div>
      )}
    </div>
  );
}
