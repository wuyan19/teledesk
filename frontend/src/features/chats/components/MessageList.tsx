import { MessagesSquare } from "lucide-react";
import { useEffect, useRef } from "react";

import { cn } from "../../../lib/utils";
import type { Message } from "../../../types/api";
import { MessageBubble } from "./MessageBubble";

interface MessageListProps {
  messages: Message[];
  accountId: string;
  currentUserId: number | null;
  emptyTitle?: string;
  emptyHint?: string;
  /** 为 true 时在消息变化后滚动到底部（会话视图使用）。 */
  autoScroll?: boolean;
}

export function MessageList({
  messages,
  accountId,
  currentUserId,
  emptyTitle = "暂无消息",
  emptyHint = "该会话可能没有本地历史，或账号尚未在线。",
  autoScroll = true,
}: MessageListProps) {
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (autoScroll) {
      endRef.current?.scrollIntoView({ block: "end" });
    }
  }, [messages.length, autoScroll]);

  if (messages.length === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
        <MessagesSquare className="h-5 w-5 text-muted/50" strokeWidth={1.5} />
        <p className="text-[12px] text-muted">{emptyTitle}</p>
        <p className="text-[10px] leading-relaxed text-muted/70">{emptyHint}</p>
      </div>
    );
  }

  return (
    <div className={cn("flex-1 space-y-2.5 overflow-y-auto px-5 py-4")}>
      {messages.map((message) => {
        const mine =
          currentUserId != null && currentUserId === message.senderId;
        return (
          <MessageBubble
            key={`${message.chatId}-${message.id}`}
            message={message}
            accountId={accountId}
            mine={mine}
          />
        );
      })}
      <div ref={endRef} />
    </div>
  );
}
