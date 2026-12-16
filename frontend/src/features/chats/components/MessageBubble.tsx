import { cn } from "../../../lib/utils";
import { formatTime, messageKindLabels } from "../../../lib/format";
import type { Message } from "../../../types/api";
import { MediaContent } from "./MediaContent";

interface MessageBubbleProps {
  message: Message;
  accountId: string;
  mine: boolean;
}

/** 单条消息气泡：类型、时间、媒体与文本。 */
export function MessageBubble({ message, accountId, mine }: MessageBubbleProps) {
  return (
    <div className={cn("flex", mine ? "justify-end" : "justify-start")}>
      <div
        className={cn(
          "max-w-[78%] rounded-[12px] px-3.5 py-2.5",
          mine
            ? "bg-primary text-on-primary"
            : "border border-border bg-surface-secondary text-ink",
        )}
      >
        <div
          className={cn(
            "flex items-center gap-2 text-[11px]",
            mine ? "text-on-primary" : "text-secondary",
          )}
        >
          <span>{messageKindLabels[message.kind]}</span>
          <span>{formatTime(message.sentAt)}</span>
          {!mine && message.senderId !== null ? (
            <span className="truncate font-mono">#{message.senderId}</span>
          ) : null}
        </div>

        {message.media ? (
          <MediaContent
            accountId={accountId}
            kind={message.kind}
            media={message.media}
            mine={mine}
          />
        ) : null}

        <p
          className={cn(
            "mt-1 text-[13px] leading-6 whitespace-pre-wrap break-words",
            !message.text && !message.media && "italic opacity-70",
          )}
        >
          {message.text ?? (message.media ? null : "（无文本内容）")}
        </p>
      </div>
    </div>
  );
}
