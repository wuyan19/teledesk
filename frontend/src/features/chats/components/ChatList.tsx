import {
  Bot,
  Megaphone,
  MessagesSquare,
  Pin,
  UserRound,
  Users,
  type LucideIcon,
} from "lucide-react";

import { Badge } from "../../../components/common/Badge";
import { chatKindLabels } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { Chat, ChatKind } from "../../../types/api";

const kindIcons: Record<ChatKind, LucideIcon> = {
  private: UserRound,
  group: Users,
  supergroup: Users,
  channel: Megaphone,
  bot: Bot,
  unknown: MessagesSquare,
};

interface ChatListProps {
  chats: Chat[];
  selectedChatId: number | null;
  onSelect: (chatId: number) => void;
}

/** 会话列表：语义化类型图标、标题、置顶与未读数。 */
export function ChatList({ chats, selectedChatId, onSelect }: ChatListProps) {
  return (
    <div className="flex-1 divide-y divide-border overflow-y-auto">
      {chats.map((chat) => {
        const Icon = kindIcons[chat.kind];
        return (
          <button
            key={chat.id}
            type="button"
            aria-pressed={selectedChatId === chat.id}
            onClick={() => onSelect(chat.id)}
            className={cn(
              "flex w-full items-start gap-3 px-4 py-3 text-left transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary",
              selectedChatId === chat.id && "bg-surface-selected",
            )}
          >
            <span className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-primary-light text-primary">
              <Icon className="h-3.5 w-3.5" strokeWidth={1.75} aria-hidden="true" />
            </span>
            <span className="min-w-0 flex-1">
              <span className="flex items-center gap-1.5">
                <span className="truncate text-[13px] font-medium text-ink">
                  {chat.title}
                </span>
                {chat.pinned ? (
                  <Pin
                    className="h-3 w-3 shrink-0 text-muted"
                    strokeWidth={1.75}
                    aria-label="已置顶"
                  />
                ) : null}
                {chat.unreadCount > 0 ? (
                  <Badge tone="primary" className="ml-auto shrink-0">
                    {chat.unreadCount}
                  </Badge>
                ) : null}
              </span>
              <span className="mt-0.5 block truncate text-[11px] text-secondary">
                {chatKindLabels[chat.kind]}
                {chat.memberCount ? ` · ${chat.memberCount} 位成员` : ""} ·{" "}
                {chat.id}
              </span>
            </span>
          </button>
        );
      })}
    </div>
  );
}
