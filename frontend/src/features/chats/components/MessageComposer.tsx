import { RefreshCw, Send } from "lucide-react";

import { Button } from "../../../components/common/Button";

interface MessageComposerProps {
  online: boolean;
  draft: string;
  onDraftChange: (value: string) => void;
  onSend: () => void;
  pending: boolean;
  error: string | null;
}

/** 会话底部发送栏；Enter 发送，Shift+Enter 换行。 */
export function MessageComposer({
  online,
  draft,
  onDraftChange,
  onSend,
  pending,
  error,
}: MessageComposerProps) {
  return (
    <div className="border-t border-line px-4 py-3">
      {error ? (
        <p className="mb-2 text-[11px] leading-relaxed text-err">{error}</p>
      ) : null}
      <div className="flex items-end gap-2">
        <textarea
          value={draft}
          onChange={(event) => onDraftChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              onSend();
            }
          }}
          rows={1}
          placeholder={
            online ? "输入消息，Enter 发送，Shift+Enter 换行" : "账号离线，无法发送消息"
          }
          disabled={!online || pending}
          className="max-h-28 min-h-9 flex-1 resize-none rounded-md border border-line bg-paper px-3 py-2 text-[12px] leading-relaxed text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol disabled:cursor-not-allowed disabled:opacity-50"
        />
        <Button
          size="sm"
          onClick={onSend}
          disabled={!online || !draft.trim() || pending}
        >
          {pending ? (
            <RefreshCw className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Send className="h-3.5 w-3.5" />
          )}
          发送
        </Button>
      </div>
      {!online ? (
        <p className="mt-2 text-[10px] leading-relaxed text-muted">
          账号当前离线；启动恢复会话或重新登录后可发送。
        </p>
      ) : null}
    </div>
  );
}
