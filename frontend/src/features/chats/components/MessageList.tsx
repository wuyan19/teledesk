import { MessagesSquare } from "lucide-react";
import { useLayoutEffect, useRef } from "react";

import { EmptyState } from "../../../components/common/StateViews";
import type { Message } from "../../../types/api";
import { MessageBubble } from "./MessageBubble";

interface MessageListProps {
  messages: Message[];
  accountId: string;
  currentUserId: number | null;
  emptyTitle?: string;
  emptyHint?: string;
  conversationKey: string;
  /** 为 true 时在消息变化后滚动到底部（会话视图使用）。 */
  autoScroll?: boolean;
}

export function MessageList({
  messages,
  accountId,
  currentUserId,
  emptyTitle = "暂无消息",
  emptyHint = "该会话可能没有本地历史，或账号尚未在线。",
  conversationKey,
  autoScroll = true,
}: MessageListProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const previousRef = useRef<{
    conversationKey: string;
    firstId: string;
    lastId: string;
    scrollHeight: number;
    scrollTop: number;
    clientHeight: number;
  } | null>(null);

  useLayoutEffect(() => {
    const container = containerRef.current;
    if (!container || messages.length === 0) {
      previousRef.current = null;
      return;
    }
    const first = messages[0];
    const last = messages[messages.length - 1];
    const firstId = `${first.chatId}-${first.id}`;
    const lastId = `${last.chatId}-${last.id}`;
    const previous = previousRef.current;

    if (autoScroll) {
      const sameConversation = previous?.conversationKey === conversationKey;
      const prepended =
        sameConversation &&
        previous.firstId !== firstId &&
        previous.lastId === lastId;
      const wasNearBottom =
        previous !== null &&
        previous.scrollHeight - previous.scrollTop - previous.clientHeight < 96;

      if (prepended) {
        // 加载更早消息时保持当前阅读位置，只滚动消息容器自身。
        const addedHeight = container.scrollHeight - previous.scrollHeight;
        container.scrollTop = previous.scrollTop + Math.max(0, addedHeight);
      } else if (
        !previous ||
        !sameConversation ||
        (lastId !== previous.lastId && wasNearBottom)
      ) {
        container.scrollTop = container.scrollHeight;
      }
    }

    previousRef.current = {
      conversationKey,
      firstId,
      lastId,
      scrollHeight: container.scrollHeight,
      scrollTop: container.scrollTop,
      clientHeight: container.clientHeight,
    };
  }, [autoScroll, conversationKey, messages]);

  if (messages.length === 0) {
    return (
      <EmptyState
        icon={MessagesSquare}
        title={emptyTitle}
        description={emptyHint}
        className="flex-1"
      />
    );
  }

  return (
    <div
      ref={containerRef}
      onScroll={() => {
        if (containerRef.current && previousRef.current) {
          previousRef.current.scrollTop = containerRef.current.scrollTop;
        }
      }}
      className="flex-1 space-y-2.5 overflow-y-auto px-5 py-4 [overflow-anchor:none]"
    >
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
    </div>
  );
}
