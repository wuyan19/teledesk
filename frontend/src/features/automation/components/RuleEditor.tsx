import { Pause, Play, Plus, Save, Trash2, X } from "lucide-react";
import { useMemo, useRef, useState } from "react";

import { Button } from "../../../components/common/Button";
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
  error: string | null;
  onSave: (draft: RuleDraft) => void;
  onDelete?: () => void;
  onToggle?: () => void;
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
  error,
  onSave,
  onDelete,
  onToggle,
}: RuleEditorProps) {
  const nextKey = useRef(0);
  const keyFor = (prefix: string) => {
    nextKey.current += 1;
    return `${prefix}-${nextKey.current}`;
  };

  const [name, setName] = useState(rule?.name ?? "");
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

  const timerTrigger = rule?.trigger.kind === "timer" ? rule.trigger : null;

  const addCondition = (kind: Exclude<EditableCondition["kind"], "raw">) => {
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
    setConditions((current) =>
      current.map((item) =>
        item.key === key ? ({ ...item, ...patch } as EditableCondition) : item,
      ),
    );
  };

  const toggleKind = (key: string, kind: MessageKind) => {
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
    setActions((current) => [
      ...current,
      kind === "forward_to"
        ? { key: keyFor("forward"), kind, chatIds: [] }
        : { key: keyFor("text"), kind, chatId: "", text: "" },
    ]);
  };

  const updateAction = (key: string, patch: Partial<EditableAction>) => {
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
    if (draftConditions === null) {
      setLocalError("条件不完整：关键词、消息类型、发送者与会话都不能为空");
      return;
    }
    setLocalError(null);
    onSave({
      name: name.trim(),
      trigger: timerTrigger ?? {
        kind: "message_received",
        chatIds: triggerChats,
      },
      conditions: draftConditions,
      actions: draftActions,
    });
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex-1 space-y-4 overflow-y-auto px-5 py-4">
        <label className="block">
          <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
            规则名称
          </span>
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="例如：公告自动转发"
            className="mt-2 h-9 w-full rounded-md border border-line bg-paper px-2.5 text-[12px] text-ink outline-none placeholder:text-muted/50 focus:border-petrol"
          />
        </label>

        <div>
          <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
            触发
          </span>
          {timerTrigger ? (
            <p className="mt-2 rounded-md border border-line bg-paper/40 px-3 py-2 text-[11px] text-muted">
              每 {timerTrigger.intervalSeconds} 秒触发（由任务调度器驱动，调度器接入后生效）
            </p>
          ) : (
            <>
              <p className="mt-2 text-[11px] text-muted">
                收到新消息时求值；不选会话表示任意会话。
              </p>
              <div className="mt-2">
                <TargetPicker
                  chats={chats}
                  selected={triggerChats}
                  sourceChatId={null}
                  onChange={setTriggerChats}
                  disabled={saving}
                />
              </div>
            </>
          )}
        </div>

        <div>
          <div className="flex items-center justify-between">
            <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
              条件（全部满足）
            </span>
            <span className="font-mono text-[9px] text-muted">
              {conditions.length}
            </span>
          </div>
          {conditions.length === 0 ? (
            <p className="mt-2 text-[11px] text-muted">
              没有条件：账号收到的每条消息都会命中这条规则。
            </p>
          ) : (
            <div className="mt-2 space-y-2">
              {conditions.map((item) => (
                <div
                  key={item.key}
                  className="rounded-md border border-line bg-paper/40 p-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] text-muted">
                      {item.kind === "raw"
                        ? "组合条件（只读）"
                        : conditionLabels[item.kind]}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-label="删除条件"
                      onClick={() =>
                        setConditions((current) =>
                          current.filter((value) => value.key !== item.key),
                        )
                      }
                    >
                      <X className="h-3.5 w-3.5" />
                    </Button>
                  </div>

                  {item.kind === "keyword_any" || item.kind === "keyword_all" ? (
                    <input
                      value={item.text}
                      onChange={(event) =>
                        updateCondition(item.key, { text: event.target.value })
                      }
                      placeholder="关键词，逗号分隔"
                      className="mt-1.5 h-8 w-full rounded-md border border-line bg-surface px-2 text-[11px] text-ink outline-none placeholder:text-muted/50 focus:border-petrol"
                    />
                  ) : item.kind === "sender_in" ? (
                    <input
                      value={item.text}
                      onChange={(event) =>
                        updateCondition(item.key, { text: event.target.value })
                      }
                      placeholder="用户 ID，逗号分隔"
                      className="mt-1.5 h-8 w-full rounded-md border border-line bg-surface px-2 font-mono text-[11px] text-ink outline-none placeholder:text-muted/50 focus:border-petrol"
                    />
                  ) : item.kind === "message_kind_in" ? (
                    <div className="mt-1.5 grid grid-cols-3 gap-1.5">
                      {kindOptions.map((kind) => (
                        <label
                          key={kind}
                          className="flex cursor-pointer items-center gap-1.5 text-[11px] text-ink"
                        >
                          <input
                            type="checkbox"
                            checked={item.kinds.includes(kind)}
                            onChange={() => toggleKind(item.key, kind)}
                            className="h-3.5 w-3.5 accent-petrol"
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
                        disabled={saving}
                      />
                    </div>
                  ) : (
                    <p className="mt-1.5 break-all font-mono text-[10px] text-muted">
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

        <div>
          <div className="flex items-center justify-between">
            <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
              动作（按顺序执行）
            </span>
            <span className="font-mono text-[9px] text-muted">
              {actions.length}
            </span>
          </div>
          {actions.length === 0 ? (
            <p className="mt-2 text-[11px] text-muted">
              还没有动作；命中规则后不会做任何事。
            </p>
          ) : (
            <div className="mt-2 space-y-2">
              {actions.map((item) => (
                <div
                  key={item.key}
                  className="rounded-md border border-line bg-paper/40 p-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] text-muted">
                      {item.kind === "forward_to" ? "转发到会话" : "发送文本"}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      aria-label="删除动作"
                      onClick={() =>
                        setActions((current) =>
                          current.filter((value) => value.key !== item.key),
                        )
                      }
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
                        disabled={saving}
                      />
                    </div>
                  ) : (
                    <div className="mt-1.5 space-y-1.5">
                      <select
                        value={item.chatId === "" ? "" : String(item.chatId)}
                        onChange={(event) =>
                          updateAction(item.key, {
                            chatId: event.target.value
                              ? Number(event.target.value)
                              : "",
                          })
                        }
                        className="h-8 w-full rounded-md border border-line bg-surface px-2 text-[11px] text-ink outline-none focus:border-petrol"
                      >
                        <option value="">选择目标会话</option>
                        {chats.map((chat) => (
                          <option key={chat.id} value={chat.id}>
                            {chat.title}
                          </option>
                        ))}
                      </select>
                      <textarea
                        value={item.text}
                        onChange={(event) =>
                          updateAction(item.key, { text: event.target.value })
                        }
                        rows={3}
                        placeholder="要发送的文本"
                        className="w-full resize-y rounded-md border border-line bg-surface px-2 py-1.5 text-[11px] leading-relaxed text-ink outline-none placeholder:text-muted/50 focus:border-petrol"
                      />
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
          <div className="mt-2 flex flex-wrap gap-1">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => addAction("forward_to")}
            >
              <Plus className="h-3 w-3" />
              转发到会话
            </Button>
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

        <p className="text-[10px] leading-relaxed text-muted">
          规则只对所属账号收到的消息求值；自己发出的消息（包括本应用发送的）不会
          触发规则，因此规则动作产生的新消息不会再次触发同一条规则。
        </p>

        {localError ?? error ? (
          <p className="text-[11px] leading-relaxed text-err">
            {localError ?? error}
          </p>
        ) : null}
      </div>

      <div className="flex items-center justify-between gap-2 border-t border-line px-5 py-3">
        <div className="flex items-center gap-1">
          {rule ? (
            <>
              <Button
                variant="ghost"
                size="sm"
                className="text-err hover:bg-err/5"
                disabled={saving}
                onClick={() => {
                  if (window.confirm("删除这条规则？执行记录会保留，但不会再执行。")) {
                    onDelete?.();
                  }
                }}
              >
                <Trash2 className="h-3.5 w-3.5" />
                删除
              </Button>
              <Button
                variant="ghost"
                size="sm"
                disabled={saving}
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
        <Button size="sm" onClick={submit} disabled={saving}>
          <Save className="h-3.5 w-3.5" />
          {rule ? "保存修改" : "创建规则"}
        </Button>
      </div>
    </div>
  );
}

