import { Users } from "lucide-react";

import { chatKindLabels, errorMessage } from "../../../lib/format";
import type { Chat } from "../../../types/api";

interface ChatDetailPanelProps {
  chat: Chat;
  isLoading: boolean;
  error: unknown;
}

/** 会话详情条：群组/频道简介与成员数。 */
export function ChatDetailPanel({ chat, isLoading, error }: ChatDetailPanelProps) {
  const hasDetail = Boolean(chat.description || chat.memberCount);

  if (!hasDetail && !isLoading && !error) {
    return null;
  }

  return (
    <section className="border-b border-border bg-surface-secondary px-5 py-3">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-secondary">
        <span>{chatKindLabels[chat.kind]}</span>
        {chat.memberCount ? (
          <span className="inline-flex items-center gap-1">
            <Users className="h-3 w-3" strokeWidth={1.75} />
            {chat.memberCount} 位成员
          </span>
        ) : null}
        {chat.username ? <span>@{chat.username}</span> : null}
        <span>#{chat.id}</span>
      </div>

      {isLoading && !chat.description ? (
        <p className="mt-1.5 text-[12px] text-secondary">正在读取会话详情…</p>
      ) : null}

      {chat.description ? (
        <p className="mt-1.5 line-clamp-3 text-[12px] leading-5 whitespace-pre-wrap text-secondary">
          {chat.description}
        </p>
      ) : null}

      {error ? (
        <p className="mt-1.5 text-[12px] leading-relaxed text-danger">
          详情读取失败：{errorMessage(error)}
        </p>
      ) : null}
    </section>
  );
}
