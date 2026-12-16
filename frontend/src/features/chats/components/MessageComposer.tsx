import { Loader2, Send } from "lucide-react";

import { Alert } from "../../../components/common/Alert";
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
    <div className="border-t border-border px-4 py-3">
      {error ? (
        <Alert tone="error" className="mb-2">
          {error}
        </Alert>
      ) : null}
      <div className="flex items-end gap-2">
        <textarea
          value={draft}
          onChange={(event) => onDraftChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              if (event.nativeEvent.isComposing) {
                return;
              }
              event.preventDefault();
              onSend();
            }
          }}
          rows={1}
          placeholder={
            online ? "输入消息，Enter 发送，Shift+Enter 换行" : "账号离线，无法发送消息"
          }
          disabled={!online || pending}
          aria-label="消息内容"
          className="max-h-28 min-h-9 flex-1 resize-none rounded-control border border-border bg-surface-secondary px-3 py-2 text-[13px] leading-relaxed text-ink transition-colors placeholder:text-muted focus:border-primary disabled:cursor-not-allowed disabled:opacity-50"
        />
        <Button
          size="sm"
          onClick={onSend}
          disabled={!online || !draft.trim() || pending}
        >
          {pending ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Send className="h-3.5 w-3.5" />
          )}
          发送
        </Button>
      </div>
      {!online ? (
        <p className="mt-2 text-[11px] leading-relaxed text-secondary">
          账号当前离线；启动恢复会话或重新登录后可发送。
        </p>
      ) : null}
    </div>
  );
}
