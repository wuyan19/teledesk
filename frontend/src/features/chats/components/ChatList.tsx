import { Pin } from "lucide-react";

import { Badge } from "../../../components/common/Badge";
import { chatKindLabels } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { Chat, ChatKind } from "../../../types/api";

export const kindGlyphs: Record<ChatKind, string> = {
  private: "P",
  group: "G",
  supergroup: "S",
  channel: "C",
  bot: "B",
  unknown: "?",
};

interface ChatListProps {
  chats: Chat[];
  selectedChatId: number | null;
  onSelect: (chatId: number) => void;
}

/** 会话列表：类型标识、标题、置顶与未读数。 */
export function ChatList({ chats, selectedChatId, onSelect }: ChatListProps) {
  return (
    <div className="flex-1 divide-y divide-line overflow-y-auto">
      {chats.map((chat) => (
        <button
          key={chat.id}
          type="button"
          onClick={() => onSelect(chat.id)}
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
              <span className="truncate text-[12px] text-ink">{chat.title}</span>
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
              {chatKindLabels[chat.kind]}
              {chat.memberCount ? ` · ${chat.memberCount} 位成员` : ""} ·{" "}
              {chat.id}
            </span>
          </span>
        </button>
      ))}
    </div>
  );
}
