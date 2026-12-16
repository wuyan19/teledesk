import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Contact as ContactIcon,
  Loader2,
  RefreshCw,
  Save,
  Search,
  Trash2,
  UserRound,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { ConfirmDialog } from "../../components/common/ConfirmDialog";
import { IconButton } from "../../components/common/IconButton";
import { LinkButton } from "../../components/common/LinkButton";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { UnsavedChangesGuard } from "../../components/common/UnsavedChangesGuard";
import { api } from "../../lib/api";
import { contactName, errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
import { toast } from "../../stores/toasts";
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

type PendingChange =
  | { type: "account"; accountId: string | null }
  | { type: "contact"; userId: number };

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
  const [pendingChange, setPendingChange] = useState<PendingChange | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Contact | null>(null);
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
    setSelectedUserId(null);
    setKeyword("");
    setActionError(null);
  }, [accountId]);

  useEffect(() => {
    if (visibleContacts.length > 0 && selectedUserId === null) {
      setSelectedUserId(visibleContacts[0].userId);
    }
  }, [visibleContacts, selectedUserId]);

  useEffect(() => {
    if (
      selectedUserId !== null &&
      !contacts.some((contact) => contact.userId === selectedUserId)
    ) {
      setSelectedUserId(visibleContacts[0]?.userId ?? null);
    }
  }, [contacts, selectedUserId, visibleContacts]);

  const selected =
    contacts.find((contact) => contact.userId === selectedUserId) ?? null;

  useEffect(() => {
    setNote(selected?.note ?? "");
    setTags(selected?.localTags.join(", ") ?? "");
  }, [selected?.userId, selected?.note, selected?.localTags]);

  const dirty =
    selected !== null &&
    (note !== (selected.note ?? "") ||
      tags !== selected.localTags.join(", "));

  const applyContacts = (list: Contact[]) => {
    queryClient.setQueryData(["contacts", accountId], list);
  };

  const syncMutation = useMutation({
    mutationFn: () => api.syncContacts(accountId as string),
    onSuccess: (list) => {
      applyContacts(list);
      setActionError(null);
      toast.success("联系人已同步", `已从 Telegram 同步 ${list.length} 位联系人`);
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
      toast.success("备注与标签已保存");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: (userId: number) =>
      api.deleteContact(accountId as string, userId),
    onSuccess: (_result, userId) => {
      applyContacts(contacts.filter((contact) => contact.userId !== userId));
      setSelectedUserId(null);
      setActionError(null);
      toast.success("本地记录已删除");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const requestAccountChange = (nextAccountId: string | null) => {
    if (nextAccountId === accountId) {
      return;
    }
    if (dirty) {
      setPendingChange({ type: "account", accountId: nextAccountId });
    } else {
      setAccountId(nextAccountId);
    }
  };

  const requestContactChange = (userId: number) => {
    if (userId === selectedUserId) {
      return;
    }
    if (dirty) {
      setPendingChange({ type: "contact", userId });
    } else {
      setSelectedUserId(userId);
    }
  };

  const confirmPendingChange = () => {
    if (!pendingChange) {
      return;
    }
    if (pendingChange.type === "account") {
      setAccountId(pendingChange.accountId);
    } else {
      setSelectedUserId(pendingChange.userId);
    }
    setPendingChange(null);
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="联系人"
        description="从 Telegram 同步联系人资料；备注与标签只保存在本机，不会写回 Telegram。"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="contact-account-select">
              选择账号
            </label>
            <select
              id="contact-account-select"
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
              onClick={() => syncMutation.mutate()}
              disabled={!accountId || syncMutation.isPending}
              aria-busy={syncMutation.isPending}
            >
              <RefreshCw
                className={
                  syncMutation.isPending
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              同步联系人
            </Button>
          </div>
        }
      />

      {actionError ? (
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
            icon={ContactIcon}
            title="尚未登录账号"
            description="联系人同步依赖已登录的 Telegram 账号。"
            action={
              <LinkButton to="/accounts" variant="outline" size="sm">
                前往账号管理
              </LinkButton>
            }
            className="py-16"
          />
        </Card>
      ) : (
        <div className="mt-6 grid gap-4 lg:h-[calc(100dvh-250px)] lg:min-h-[560px] lg:grid-cols-[minmax(280px,320px)_minmax(0,1fr)]">
          <Card className="flex max-h-[380px] flex-col overflow-hidden lg:max-h-none lg:h-full">
            <header className="space-y-3 border-b border-border px-4 py-3">
              <div className="flex items-center justify-between">
                <div className="flex items-baseline gap-2">
                  <h2 className="text-[14px] font-medium text-ink">联系人</h2>
                  <span className="font-mono text-[11px] text-secondary">
                    {visibleContacts.length}/{contacts.length}
                  </span>
                </div>
                {contactsQuery.isFetching ? (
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
                  value={keyword}
                  onChange={(event) => setKeyword(event.target.value)}
                  placeholder="按姓名、用户名、电话或标签过滤"
                  aria-label="过滤联系人"
                  className="field h-8 pr-8 pl-8 text-[12px]"
                />
                {keyword ? (
                  <IconButton
                    label="清除筛选"
                    size="sm"
                    className="absolute top-1/2 right-1 -translate-y-1/2"
                    onClick={() => setKeyword("")}
                  >
                    <X className="h-3.5 w-3.5" strokeWidth={1.75} />
                  </IconButton>
                ) : null}
              </div>
            </header>

            {contactsQuery.isPending ? (
              <LoadingState label="正在读取联系人…" className="flex-1" />
            ) : contactsQuery.isError ? (
              <div className="p-3">
                <Alert tone="error" title="无法读取联系人">
                  {errorMessage(contactsQuery.error)}
                </Alert>
              </div>
            ) : visibleContacts.length === 0 ? (
              <EmptyState
                icon={UserRound}
                title={
                  contacts.length === 0 ? "还没有联系人" : "没有匹配的联系人"
                }
                description={
                  contacts.length === 0
                    ? "账号在线时点击「同步联系人」从 Telegram 拉取。"
                    : "调整关键词，或清除筛选后重试。"
                }
                action={
                  contacts.length === 0 ? (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => syncMutation.mutate()}
                      disabled={syncMutation.isPending}
                    >
                      <RefreshCw
                        className={
                          syncMutation.isPending
                            ? "h-3.5 w-3.5 animate-spin"
                            : "h-3.5 w-3.5"
                        }
                        strokeWidth={1.75}
                      />
                      同步联系人
                    </Button>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => setKeyword("")}
                    >
                      清除筛选
                    </Button>
                  )
                }
                className="flex-1 py-10"
              />
            ) : (
              <div className="flex-1 divide-y divide-border overflow-y-auto">
                {visibleContacts.map((contact) => (
                  <button
                    key={contact.userId}
                    type="button"
                    aria-pressed={selectedUserId === contact.userId}
                    onClick={() => requestContactChange(contact.userId)}
                    className={cn(
                      "flex w-full items-start gap-3 px-4 py-3 text-left transition-colors hover:bg-surface-hover focus-visible:outline-primary focus-visible:-outline-offset-2",
                      selectedUserId === contact.userId && "bg-surface-selected",
                    )}
                  >
                    <span className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-primary-light text-[12px] font-medium text-primary">
                      {contactName(contact).slice(0, 1).toUpperCase()}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[13px] font-medium text-ink">
                        {contactName(contact)}
                      </span>
                      <span className="mt-0.5 block truncate text-[11px] text-secondary">
                        {contact.username ? `@${contact.username}` : null}
                        {contact.username && contact.phone ? " · " : null}
                        {contact.phone ??
                          (contact.username ? null : `#${contact.userId}`)}
                      </span>
                      {contact.localTags.length > 0 ? (
                        <span className="mt-1.5 flex flex-wrap gap-1">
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

          <Card className="flex h-[560px] max-h-[calc(100dvh-160px)] min-h-[420px] flex-col overflow-hidden lg:h-full lg:max-h-none">
            {selected ? (
              <>
                <header className="border-b border-border px-5 py-4">
                  <div className="flex items-center gap-3">
                    <span className="flex h-11 w-11 items-center justify-center rounded-full bg-primary-light font-mono text-[15px] text-primary">
                      {contactName(selected).slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0">
                      <p className="truncate text-[15px] font-medium text-ink">
                        {contactName(selected)}
                      </p>
                      <p className="mt-0.5 text-[12px] text-secondary">
                        {selected.username ? `@${selected.username} · ` : ""}
                        #{selected.userId}
                      </p>
                    </div>
                  </div>
                  <dl className="mt-4 grid gap-1.5 text-[12px]">
                    <div className="flex gap-2">
                      <dt className="w-16 shrink-0 text-secondary">电话</dt>
                      <dd className="font-mono text-ink">
                        {selected.phone ?? "—"}
                      </dd>
                    </div>
                    <div className="flex gap-2">
                      <dt className="w-16 shrink-0 text-secondary">同步来源</dt>
                      <dd className="text-secondary">Telegram 通讯录</dd>
                    </div>
                  </dl>
                </header>

                <div className="flex-1 space-y-4 overflow-y-auto px-5 py-4">
                  <label className="block" htmlFor="contact-note">
                    <span className="field-label">本地备注</span>
                    <textarea
                      id="contact-note"
                      value={note}
                      onChange={(event) => setNote(event.target.value)}
                      rows={3}
                      placeholder="只在本机保存，不会写回 Telegram。"
                      className="field mt-2 h-auto min-h-[88px] resize-none py-2 leading-relaxed"
                    />
                  </label>

                  <label className="block" htmlFor="contact-tags">
                    <span className="field-label">本地标签</span>
                    <input
                      id="contact-tags"
                      value={tags}
                      onChange={(event) => setTags(event.target.value)}
                      placeholder="用逗号分隔，例如：客户, 重点"
                      className="field mt-2"
                    />
                    <span className="field-hint mt-1.5 block">
                      保存后可用于筛选，不与 Telegram 账号资料同步。
                    </span>
                  </label>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2 border-t border-border px-5 py-3">
                  <Button
                    variant="danger-ghost"
                    size="sm"
                    disabled={deleteMutation.isPending || saveMutation.isPending}
                    onClick={() => setDeleteTarget(selected)}
                  >
                    <Trash2 className="h-3.5 w-3.5" strokeWidth={1.75} />
                    删除本地记录
                  </Button>
                  <div className="flex items-center gap-2">
                    {dirty ? <Badge tone="warning">未保存</Badge> : null}
                    {dirty ? (
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                          setNote(selected.note ?? "");
                          setTags(selected.localTags.join(", "));
                        }}
                        disabled={saveMutation.isPending}
                      >
                        还原
                      </Button>
                    ) : null}
                    <Button
                      size="sm"
                      onClick={() => saveMutation.mutate()}
                      disabled={!dirty || saveMutation.isPending}
                      aria-busy={saveMutation.isPending}
                    >
                      {saveMutation.isPending ? (
                        <Loader2
                          className="h-3.5 w-3.5 animate-spin"
                          strokeWidth={1.75}
                        />
                      ) : (
                        <Save className="h-3.5 w-3.5" strokeWidth={1.75} />
                      )}
                      保存修改
                    </Button>
                  </div>
                </div>
              </>
            ) : (
              <EmptyState
                icon={ContactIcon}
                title="选择一个联系人"
                description="查看资料并维护本地备注与标签。"
                className="flex-1"
              />
            )}
          </Card>
        </div>
      )}

      <ConfirmDialog
        open={pendingChange !== null}
        title="放弃未保存的修改？"
        description={
          pendingChange?.type === "account"
            ? "切换账号会丢失当前联系人尚未保存的备注与标签修改。"
            : "切换联系人会丢失当前尚未保存的备注与标签修改。"
        }
        confirmLabel="放弃并切换"
        cancelLabel="继续编辑"
        onCancel={() => setPendingChange(null)}
        onConfirm={confirmPendingChange}
      />

      <ConfirmDialog
        open={deleteTarget !== null}
        title="删除本地记录？"
        description={
          deleteTarget ? (
            <>
              将删除
              <span className="font-medium text-ink">
                「{contactName(deleteTarget)}」
              </span>
              的本地备注与标签。Telegram 侧联系人不受影响，重新同步后会再次出现。
            </>
          ) : null
        }
        confirmLabel="删除本地记录"
        pending={deleteMutation.isPending}
        onCancel={() => {
          if (!deleteMutation.isPending) {
            setDeleteTarget(null);
          }
        }}
        onConfirm={() => {
          if (deleteTarget) {
            deleteMutation.mutate(deleteTarget.userId, {
              onSettled: () => setDeleteTarget(null),
            });
          }
        }}
      />
      <UnsavedChangesGuard
        dirty={dirty}
        description="切换页面会丢失当前联系人尚未保存的备注与标签修改。"
      />
    </div>
  );
}
