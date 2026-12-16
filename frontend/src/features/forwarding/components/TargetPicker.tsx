import { Search } from "lucide-react";
import { useMemo, useState } from "react";

import { chatKindLabels } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { Chat } from "../../../types/api";

interface TargetPickerProps {
  chats: Chat[];
  selected: number[];
  /** 源会话不参与目标选择。 */
  sourceChatId: number | null;
  onChange: (chatIds: number[]) => void;
  disabled?: boolean;
}

/** 目标会话多选列表。 */
export function TargetPicker({
  chats,
  selected,
  sourceChatId,
  onChange,
  disabled = false,
}: TargetPickerProps) {
  const [keyword, setKeyword] = useState("");
  const candidates = useMemo(() => {
    const needle = keyword.trim().toLowerCase();
    return chats.filter((chat) => {
      if (chat.id === sourceChatId) {
        return false;
      }
      if (!needle) {
        return true;
      }
      return (
        chat.title.toLowerCase().includes(needle) ||
        String(chat.id).includes(needle)
      );
    });
  }, [chats, keyword, sourceChatId]);

  const toggle = (chatId: number) => {
    if (disabled) {
      return;
    }
    onChange(
      selected.includes(chatId)
        ? selected.filter((id) => id !== chatId)
        : [...selected, chatId],
    );
  };

  return (
    <div className="rounded-control border border-border bg-surface-secondary">
      <div className="flex items-center gap-2 border-b border-border px-2.5 py-2">
        <Search
          className="h-3.5 w-3.5 shrink-0 text-muted"
          strokeWidth={1.75}
          aria-hidden="true"
        />
        <input
          value={keyword}
          onChange={(event) => setKeyword(event.target.value)}
          placeholder="过滤会话"
          aria-label="过滤目标会话"
          disabled={disabled}
          className="h-6 flex-1 bg-transparent text-[12px] text-ink placeholder:text-muted"
        />
        <span className="shrink-0 rounded-full bg-surface px-2 py-0.5 font-mono text-[11px] text-secondary">
          已选 {selected.length}
        </span>
      </div>
      <div className="p-1.5">
        {candidates.length === 0 ? (
          <p className="px-2 py-3 text-[12px] text-secondary">
            没有可选的会话；先到会话管理同步会话列表。
          </p>
        ) : (
          candidates.map((chat) => {
            const checked = selected.includes(chat.id);
            return (
              <label
                key={chat.id}
                className={cn(
                  "flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 transition-colors",
                  checked ? "bg-surface-selected" : "hover:bg-surface-hover",
                  "focus-within:outline focus-within:outline-2 focus-within:outline-offset-1 focus-within:outline-primary",
                  disabled && "cursor-not-allowed opacity-50",
                )}
              >
                <input
                  type="checkbox"
                  checked={checked}
                  disabled={disabled}
                  onChange={() => toggle(chat.id)}
                  className="h-3.5 w-3.5 accent-primary"
                />
                <span className="min-w-0 flex-1 truncate text-[12px] text-ink">
                  {chat.title}
                </span>
                <span className="shrink-0 font-mono text-[11px] text-secondary">
                  {chatKindLabels[chat.kind]}
                </span>
              </label>
            );
          })
        )}
      </div>
    </div>
  );
}
