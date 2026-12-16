import { Loader2, Pause, Play, Plus, Save, Trash2, X } from "lucide-react";
import { useMemo, useRef, useState } from "react";

import { Alert } from "../../../components/common/Alert";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { ConfirmDialog } from "../../../components/common/ConfirmDialog";
import { messageKindLabels } from "../../../lib/format";
import type {
  AutomationAction,
  AutomationCondition,
  AutomationRule,
  AutomationTrigger,
  Chat,
  MessageKind,
} from "../../../types/api";
import { TargetPicker } from "../../forwarding/components/TargetPicker";

/** 编辑器提交的规则草稿。 */
export interface RuleDraft {
  name: string;
  trigger: AutomationTrigger;
  conditions: AutomationCondition[];
  actions: AutomationAction[];
}

interface RuleEditorProps {
  rule: AutomationRule | null;
  chats: Chat[];
  saving: boolean;
  deleting?: boolean;
  dirty?: boolean;
  error: string | null;
  onSave: (draft: RuleDraft) => void;
  onDelete?: () => void;
  onToggle?: () => void;
  onDirtyChange?: (dirty: boolean) => void;
}

const kindOptions: MessageKind[] = [
  "text",
  "photo",
  "video",
  "file",
  "audio",
  "voice",
  "video_note",
  "animation",
  "sticker",
  "contact",
  "location",
  "poll",
  "service",
  "other",
];

type EditableCondition =
  | { key: string; kind: "keyword_any"; text: string }
  | { key: string; kind: "keyword_all"; text: string }
  | { key: string; kind: "message_kind_in"; kinds: MessageKind[] }
  | { key: string; kind: "chat_in"; chatIds: number[] }
  | { key: string; kind: "sender_in"; text: string }
  | { key: string; kind: "raw"; condition: AutomationCondition };

type EditableAction =
  | { key: string; kind: "forward_to"; chatIds: number[] }
  | { key: string; kind: "send_text"; chatId: number | ""; text: string };

const conditionLabels: Record<
  Exclude<EditableCondition["kind"], "raw">,
  string
> = {
  keyword_any: "关键词（任一）",
  keyword_all: "关键词（全部）",
  message_kind_in: "消息类型",
  chat_in: "会话",
  sender_in: "发送者",
};

const addableConditions: {
  kind: Exclude<EditableCondition["kind"], "raw">;
  label: string;
}[] = [
  { kind: "keyword_any", label: "关键词（任一）" },
  { kind: "keyword_all", label: "关键词（全部）" },
  { kind: "message_kind_in", label: "消息类型" },
  { kind: "sender_in", label: "发送者" },
  { kind: "chat_in", label: "会话" },
];

function splitList(value: string): string[] {
  const seen: string[] = [];
  for (const item of value.split(/[,，]/)) {
    const normalized = item.trim();
    if (normalized && !seen.includes(normalized)) {
      seen.push(normalized);
    }
  }
  return seen;
}

function splitIds(value: string): number[] {
  const ids: number[] = [];
  for (const item of value.split(/[,，\s]+/)) {
    const normalized = item.trim();
    if (!normalized) {
      continue;
    }
    const parsed = Number(normalized);
    if (Number.isSafeInteger(parsed) && !ids.includes(parsed)) {
      ids.push(parsed);
    }
  }
  return ids;
}

function toEditable(condition: AutomationCondition): EditableCondition {
  switch (condition.kind) {
    case "keyword_any":
    case "keyword_all":
      return {
        key: crypto.randomUUID(),
        kind: condition.kind,
        text: condition.keywords.join(", "),
      };
    case "message_kind_in":
      return {
        key: crypto.randomUUID(),
        kind: "message_kind_in",
        kinds: [...condition.kinds],
      };
    case "chat_in":
      return {
        key: crypto.randomUUID(),
        kind: "chat_in",
        chatIds: [...condition.chatIds],
      };
    case "sender_in":
      return {
        key: crypto.randomUUID(),
        kind: "sender_in",
        text: condition.userIds.join(", "),
      };
    default:
      return { key: crypto.randomUUID(), kind: "raw", condition };
  }
}

function toEditableAction(action: AutomationAction): EditableAction {
  return action.kind === "forward_to"
    ? { key: crypto.randomUUID(), kind: "forward_to", chatIds: [...action.chatIds] }
    : {
        key: crypto.randomUUID(),
        kind: "send_text",
        chatId: action.chatId,
        text: action.text,
      };
}

/** 新建或编辑自动化规则。 */
export function RuleEditor({
  rule,
  chats,
  saving,
  deleting = false,
  dirty = false,
  error,
  onSave,
  onDelete,
  onToggle,
  onDirtyChange,
}: RuleEditorProps) {
  const nextKey = useRef(0);
  const keyFor = (prefix: string) => {
    nextKey.current += 1;
    return `${prefix}-${nextKey.current}`;
  };

  const [name, setName] = useState(rule?.name ?? "");
  const [triggerKind, setTriggerKind] = useState<"message_received" | "timer">(
    rule?.trigger.kind === "timer" ? "timer" : "message_received",
  );
  const [timerSeconds, setTimerSeconds] = useState(
    rule?.trigger.kind === "timer"
      ? String(rule.trigger.intervalSeconds)
      : "60",
  );
  const [triggerChats, setTriggerChats] = useState<number[]>(
    rule?.trigger.kind === "message_received" ? rule.trigger.chatIds : [],
  );
  const [conditions, setConditions] = useState<EditableCondition[]>(
    () => rule?.conditions.map(toEditable) ?? [],
  );
  const [actions, setActions] = useState<EditableAction[]>(
    () => rule?.actions.map(toEditableAction) ?? [],
  );
  const [localError, setLocalError] = useState<string | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const markDirty = () => onDirtyChange?.(true);

  const isTimer = triggerKind === "timer";

  const addCondition = (kind: Exclude<EditableCondition["kind"], "raw">) => {
    markDirty();
    setConditions((current) => [
      ...current,
      kind === "keyword_any" || kind === "keyword_all"
        ? { key: keyFor(kind), kind, text: "" }
        : kind === "sender_in"
          ? { key: keyFor(kind), kind, text: "" }
          : kind === "message_kind_in"
            ? { key: keyFor(kind), kind, kinds: [] }
            : { key: keyFor(kind), kind, chatIds: [] },
    ]);
  };

  const updateCondition = (key: string, patch: Partial<EditableCondition>) => {
    markDirty();
    setConditions((current) =>
      current.map((item) =>
        item.key === key ? ({ ...item, ...patch } as EditableCondition) : item,
      ),
    );
  };

  const toggleKind = (key: string, kind: MessageKind) => {
    markDirty();
    setConditions((current) =>
      current.map((item) => {
        if (item.key !== key || item.kind !== "message_kind_in") {
          return item;
        }
        return {
          ...item,
          kinds: item.kinds.includes(kind)
            ? item.kinds.filter((value) => value !== kind)
            : [...item.kinds, kind],
        };
      }),
    );
  };

  const addAction = (kind: EditableAction["kind"]) => {
    markDirty();
    setActions((current) => [
      ...current,
      kind === "forward_to"
        ? { key: keyFor("forward"), kind, chatIds: [] }
        : { key: keyFor("text"), kind, chatId: "", text: "" },
    ]);
  };

  const updateAction = (key: string, patch: Partial<EditableAction>) => {
    markDirty();
    setActions((current) =>
      current.map((item) =>
        item.key === key ? ({ ...item, ...patch } as EditableAction) : item,
      ),
    );
  };

  const draftConditions = useMemo((): AutomationCondition[] | null => {
    const result: AutomationCondition[] = [];
    for (const item of conditions) {
      switch (item.kind) {
        case "keyword_any":
        case "keyword_all": {
          const keywords = splitList(item.text);
          if (keywords.length === 0) {
            return null;
          }
          result.push({ kind: item.kind, keywords });
          break;
        }
        case "message_kind_in":
          if (item.kinds.length === 0) {
            return null;
          }
          result.push({ kind: "message_kind_in", kinds: item.kinds });
          break;
        case "chat_in":
          if (item.chatIds.length === 0) {
            return null;
          }
          result.push({ kind: "chat_in", chatIds: item.chatIds });
          break;
        case "sender_in": {
          const userIds = splitIds(item.text);
          if (userIds.length === 0) {
            return null;
          }
          result.push({ kind: "sender_in", userIds });
          break;
        }
        case "raw":
          result.push(item.condition);
          break;
      }
    }
    return result;
  }, [conditions]);

  const draftActions = useMemo((): AutomationAction[] | null => {
    const result: AutomationAction[] = [];
    for (const item of actions) {
      if (item.kind === "forward_to") {
        if (item.chatIds.length === 0) {
          return null;
        }
        result.push({ kind: "forward_to", chatIds: item.chatIds });
      } else {
        if (item.chatId === "" || !item.text.trim()) {
          return null;
        }
        result.push({
          kind: "send_text",
          chatId: item.chatId,
          text: item.text.trim(),
        });
      }
    }
    return result;
  }, [actions]);

  const submit = () => {
    if (!name.trim()) {
      setLocalError("请填写规则名称");
      return;
    }
    if (draftActions === null || draftActions.length === 0) {
      setLocalError("至少需要一个动作，且转发目标与文本内容不能为空");
      return;
    }
    let seconds = 0;
    if (isTimer) {
      seconds = Number(timerSeconds);
      if (!Number.isInteger(seconds) || seconds <= 0) {
        setLocalError("定时触发间隔必须是大于 0 的整数秒");
        return;
      }
      if (draftActions.some((action) => action.kind !== "send_text")) {
        setLocalError("定时触发只能执行发送文本动作，请先删除转发动作");
        return;
      }
    } else if (draftConditions === null) {
      setLocalError("条件不完整：关键词、消息类型、发送者与会话都不能为空");
      return;
    }
    setLocalError(null);
    onSave({
      name: name.trim(),
      trigger: isTimer
        ? { kind: "timer", intervalSeconds: seconds }
        : { kind: "message_received", chatIds: triggerChats },
      conditions: isTimer ? [] : (draftConditions ?? []),
      actions: draftActions,
    });
  };

  return (
    <div className="flex flex-col">
      <div className="space-y-4 px-5 py-4">
        <label className="block">
          <span className="micro-label">
            规则名称
          </span>
          <input
            value={name}
            onChange={(event) => {
              markDirty();
              setName(event.target.value);
            }}
            placeholder="例如：公告自动转发"
            className="mt-2 h-9 w-full rounded-md border border-border bg-surface-secondary px-2.5 text-[13px] text-ink placeholder:text-muted focus:border-primary"
          />
        </label>

        <div>
          <span className="micro-label">
            触发
          </span>
          <select
            aria-label="触发方式"
            value={triggerKind}
            onChange={(event) => {
              markDirty();
              setTriggerKind(
                event.target.value === "timer" ? "timer" : "message_received",
              );
            }}
            className="mt-2 h-9 w-full rounded-md border border-border bg-surface-secondary px-2 text-[13px] text-ink focus:border-primary"
          >
            <option value="message_received">收到新消息</option>
            <option value="timer">定时触发</option>
          </select>
          {isTimer ? (
            <>
              <label className="mt-2 block">
                <span className="text-[12px] text-secondary">间隔秒数</span>
                <input
                  type="number"
                  min={1}
                  value={timerSeconds}
                  onChange={(event) => {
                    markDirty();
                    setTimerSeconds(event.target.value);
                  }}
                  className="mt-1.5 h-9 w-full rounded-md border border-border bg-surface-secondary px-2.5 font-mono text-[13px] text-ink focus:border-primary"
                />
              </label>
              <p className="mt-2 rounded-md border border-border bg-surface-secondary px-3 py-2 text-[12px] leading-relaxed text-secondary">
                每 {timerSeconds || "0"} 秒触发；由任务调度器自动托管，执行记录见任务调度页。
              </p>
            </>
          ) : (
            <>
              <p className="mt-2 text-[12px] text-secondary">
                收到他人发来的新消息时求值；自己发出的消息（包括本应用发送和其他设备的同账号消息）不会触发。不选会话表示任意会话。
              </p>
              <div className="mt-2">
                <TargetPicker
                  chats={chats}
                  selected={triggerChats}
                  sourceChatId={null}
                  onChange={(chatIds) => {
                    markDirty();
                    setTriggerChats(chatIds);
                  }}
                  disabled={saving || deleting}
                />
              </div>
            </>
          )}
        </div>

        {isTimer ? (
          <p className="text-[12px] leading-relaxed text-secondary">
            定时触发没有消息上下文，不支持消息条件；只有「发送文本」动作会按间隔执行。
          </p>
        ) : (
        <div>
          <div className="flex items-center justify-between">
            <span className="micro-label">
              条件（全部满足）
            </span>
            <span className="font-mono text-[11px] text-secondary">
              {conditions.length}
            </span>
          </div>
          {conditions.length === 0 ? (
            <p className="mt-2 text-[12px] text-secondary">
              没有条件：账号收到的每条消息都会命中这条规则。
            </p>
          ) : (
            <div className="mt-2 space-y-2">
              {conditions.map((item) => (
                <div
                  key={item.key}
                  className="rounded-md border border-border bg-surface-secondary p-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] text-secondary">
                      {item.kind === "raw"
                        ? "组合条件（只读）"
                        : conditionLabels[item.kind]}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-label="删除条件"
                      onClick={() => {
                        markDirty();
                        setConditions((current) =>
                          current.filter((value) => value.key !== item.key),
                        );
                      }}
                    >
                      <X className="h-3.5 w-3.5" />
                    </Button>
                  </div>

                  {item.kind === "keyword_any" || item.kind === "keyword_all" ? (
                    <input
                      aria-label="关键词，逗号分隔"
                      value={item.text}
                      onChange={(event) =>
                        updateCondition(item.key, { text: event.target.value })
                      }
                      placeholder="关键词，逗号分隔"
                      className="mt-1.5 h-8 w-full rounded-md border border-border bg-surface-secondary px-2 text-[12px] text-ink placeholder:text-muted focus:border-primary"
                    />
                  ) : item.kind === "sender_in" ? (
                    <input
                      aria-label="发送者用户 ID，逗号分隔"
                      value={item.text}
                      onChange={(event) =>
                        updateCondition(item.key, { text: event.target.value })
                      }
                      placeholder="用户 ID，逗号分隔"
                      className="mt-1.5 h-8 w-full rounded-md border border-border bg-surface-secondary px-2 font-mono text-[12px] text-ink placeholder:text-muted focus:border-primary"
                    />
                  ) : item.kind === "message_kind_in" ? (
                    <div className="mt-1.5 grid grid-cols-3 gap-1.5">
                      {kindOptions.map((kind) => (
                        <label
                          key={kind}
                          className="flex cursor-pointer items-center gap-1.5 text-[12px] text-ink"
                        >
                          <input
                            type="checkbox"
                            checked={item.kinds.includes(kind)}
                            onChange={() => toggleKind(item.key, kind)}
                            className="h-3.5 w-3.5 accent-primary"
                          />
                          {messageKindLabels[kind]}
                        </label>
                      ))}
                    </div>
                  ) : item.kind === "chat_in" ? (
                    <div className="mt-1.5">
                      <TargetPicker
                        chats={chats}
                        selected={item.chatIds}
                        sourceChatId={null}
                        onChange={(chatIds) =>
                          updateCondition(item.key, { chatIds })
                        }
                        disabled={saving || deleting}
                      />
                    </div>
                  ) : (
                    <p className="mt-1.5 break-all font-mono text-[11px] text-secondary">
                      {JSON.stringify(item.condition)}
                    </p>
                  )}
                </div>
              ))}
            </div>
          )}
          <div className="mt-2 flex flex-wrap gap-1">
            {addableConditions.map((option) => (
              <Button
                key={option.kind}
                variant="ghost"
                size="sm"
                onClick={() => addCondition(option.kind)}
              >
                <Plus className="h-3 w-3" />
                {option.label}
              </Button>
            ))}
          </div>
        </div>
        )}

        <div>
          <div className="flex items-center justify-between">
            <span className="micro-label">
              动作（按顺序执行）
            </span>
            <span className="font-mono text-[11px] text-secondary">
              {actions.length}
            </span>
          </div>
          {actions.length === 0 ? (
            <p className="mt-2 text-[12px] text-secondary">
              还没有动作；命中规则后不会做任何事。
            </p>
          ) : (
            <div className="mt-2 space-y-2">
              {actions.map((item) => (
                <div
                  key={item.key}
                  className="rounded-md border border-border bg-surface-secondary p-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] text-secondary">
                      {item.kind === "forward_to" ? "转发到会话" : "发送文本"}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-label="删除动作"
                      onClick={() => {
                        markDirty();
                        setActions((current) =>
                          current.filter((value) => value.key !== item.key),
                        );
                      }}
                    >
                      <X className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                  {item.kind === "forward_to" ? (
                    <div className="mt-1.5">
                      <TargetPicker
                        chats={chats}
                        selected={item.chatIds}
                        sourceChatId={null}
                        onChange={(chatIds) =>
                          updateAction(item.key, { chatIds })
                        }
                        disabled={saving || deleting}
                      />
                    </div>
                  ) : (
                    <div className="mt-1.5 space-y-1.5">
                      <select
                        aria-label="发送文本的目标会话"
                        value={item.chatId === "" ? "" : String(item.chatId)}
                        onChange={(event) =>
                          updateAction(item.key, {
                            chatId: event.target.value
                              ? Number(event.target.value)
                              : "",
                          })
                        }
                        className="h-8 w-full rounded-md border border-border bg-surface-secondary px-2 text-[12px] text-ink focus:border-primary"
                      >
                        <option value="">选择目标会话</option>
                        {chats.map((chat) => (
                          <option key={chat.id} value={chat.id}>
                            {chat.title}
                          </option>
                        ))}
                      </select>
                      <textarea
                        aria-label="要发送的固定文本"
                        value={item.text}
                        onChange={(event) =>
                          updateAction(item.key, { text: event.target.value })
                        }
                        rows={3}
                        placeholder="要发送的文本"
                        className="w-full resize-y rounded-md border border-border bg-surface-secondary px-2 py-1.5 text-[12px] leading-relaxed text-ink placeholder:text-muted focus:border-primary"
                      />
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
          <div className="mt-2 flex flex-wrap gap-1">
            {isTimer ? null : (
              <Button
                variant="ghost"
                size="sm"
                onClick={() => addAction("forward_to")}
              >
                <Plus className="h-3 w-3" />
                转发到会话
              </Button>
            )}
            <Button
              variant="ghost"
              size="sm"
              onClick={() => addAction("send_text")}
            >
              <Plus className="h-3 w-3" />
              发送文本
            </Button>
          </div>
        </div>

        <p className="text-[11px] leading-relaxed text-secondary">
          收到消息触发的规则只对所属账号收到的消息求值；自己发出的消息（包括本应用发送的）不会
          触发规则，因此规则动作产生的新消息不会再次触发同一条规则。定时触发的规则只执行发送文本动作。
        </p>

        {localError ?? error ? (
          <Alert tone="error" title="保存未完成">
            {localError ?? error}
          </Alert>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-5 py-3">
        <div className="flex flex-wrap items-center gap-1">
          {dirty ? <Badge tone="warning">未保存</Badge> : null}
          {rule ? (
            <>
              <Button
                variant="danger-ghost"
                size="sm"
                disabled={saving || deleting}
                onClick={() => setDeleteOpen(true)}
              >
                {deleting ? (
                  <Loader2
                    className="h-3.5 w-3.5 animate-spin"
                    strokeWidth={1.75}
                  />
                ) : (
                  <Trash2 className="h-3.5 w-3.5" strokeWidth={1.75} />
                )}
                {deleting ? "删除中…" : "删除"}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                disabled={saving || deleting}
                onClick={onToggle}
              >
                {rule.enabled ? (
                  <>
                    <Pause className="h-3.5 w-3.5" />
                    停用
                  </>
                ) : (
                  <>
                    <Play className="h-3.5 w-3.5" />
                    启用
                  </>
                )}
              </Button>
            </>
          ) : null}
        </div>
        <Button
          size="sm"
          onClick={submit}
          disabled={saving || deleting}
          aria-busy={saving}
        >
          {saving ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" strokeWidth={1.75} />
          ) : (
            <Save className="h-3.5 w-3.5" strokeWidth={1.75} />
          )}
          {rule ? "保存修改" : "创建规则"}
        </Button>
      </div>
      <ConfirmDialog
        open={deleteOpen}
        title="删除自动化规则？"
        description="规则删除后不会再执行；已有执行记录会保留。"
        confirmLabel="删除规则"
        pending={deleting}
        onCancel={() => {
          if (!deleting) {
            setDeleteOpen(false);
          }
        }}
        onConfirm={() => {
          setDeleteOpen(false);
          onDelete?.();
        }}
      />
    </div>
  );
}
