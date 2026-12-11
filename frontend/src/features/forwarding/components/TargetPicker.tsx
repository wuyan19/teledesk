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
    <div className="rounded-md border border-line">
      <div className="flex items-center gap-2 border-b border-line px-2.5 py-2">
        <Search
          className="h-3.5 w-3.5 shrink-0 text-muted/60"
          strokeWidth={1.75}
        />
        <input
          value={keyword}
          onChange={(event) => setKeyword(event.target.value)}
          placeholder="过滤会话"
          disabled={disabled}
          className="h-6 flex-1 bg-transparent text-[11px] text-ink outline-none placeholder:text-muted/50"
        />
        <span className="shrink-0 font-mono text-[9px] text-muted">
          已选 {selected.length}
        </span>
      </div>
      <div className="max-h-44 overflow-y-auto p-1.5">
        {candidates.length === 0 ? (
          <p className="px-2 py-3 text-[11px] text-muted">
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
                  checked ? "bg-petrol/10" : "hover:bg-paper",
                  disabled && "cursor-not-allowed opacity-50",
                )}
              >
                <input
                  type="checkbox"
                  checked={checked}
                  disabled={disabled}
                  onChange={() => toggle(chat.id)}
                  className="h-3.5 w-3.5 accent-petrol"
                />
                <span className="min-w-0 flex-1 truncate text-[11px] text-ink">
                  {chat.title}
                </span>
                <span className="shrink-0 font-mono text-[9px] text-muted">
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
