import { Check, Loader2, Pause, Play, Plus, Save, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Alert } from "../../../components/common/Alert";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { ConfirmDialog } from "../../../components/common/ConfirmDialog";
import { chatKindLabels, messageKindLabels } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type {
  Chat,
  ForwardFilters,
  ForwardMapping,
  ForwardReplacement,
  ForwardStrategy,
  MessageKind,
} from "../../../types/api";
import { TargetPicker } from "./TargetPicker";

/** 编辑器提交的映射草稿。 */
export interface MappingDraft {
  sourceChatId: number;
  targetChatIds: number[];
  strategy: ForwardStrategy;
  filters: ForwardFilters;
}

interface MappingEditorProps {
  mapping: ForwardMapping | null;
  chats: Chat[];
  saving: boolean;
  deleting?: boolean;
  dirty?: boolean;
  error: string | null;
  onSave: (draft: MappingDraft) => void;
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

/** 新建或编辑转发映射。 */
export function MappingEditor({
  mapping,
  chats,
  saving,
  deleting = false,
  dirty = false,
  error,
  onSave,
  onDelete,
  onToggle,
  onDirtyChange,
}: MappingEditorProps) {
  const [sourceChatId, setSourceChatId] = useState<number | "">(
    mapping?.sourceChatId ?? chats[0]?.id ?? "",
  );
  const [targets, setTargets] = useState<number[]>(
    mapping?.targetChatIds ?? [],
  );
  const [strategy, setStrategy] = useState<ForwardStrategy>(
    mapping?.strategy ?? "native",
  );
  const [kinds, setKinds] = useState<MessageKind[]>(
    mapping?.filters.messageKinds ?? [],
  );
  const [keywords, setKeywords] = useState(
    mapping?.filters.keywords.join(", ") ?? "",
  );
  const [included, setIncluded] = useState(
    mapping?.filters.includedSenderIds.join(", ") ?? "",
  );
  const [excluded, setExcluded] = useState(
    mapping?.filters.excludedSenderIds.join(", ") ?? "",
  );
  const [replacements, setReplacements] = useState<ForwardReplacement[]>(
    mapping?.filters.replacements ?? [],
  );
  const [cleanupBlankLines, setCleanupBlankLines] = useState(
    mapping?.filters.cleanupBlankLines ?? false,
  );
  const [localError, setLocalError] = useState<string | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const markDirty = () => onDirtyChange?.(true);

  const sourceChat = useMemo(
    () => chats.find((chat) => chat.id === sourceChatId) ?? null,
    [chats, sourceChatId],
  );

  // 会话列表异步到达后，为新映射自动选中第一个会话。
  useEffect(() => {
    if (sourceChatId === "" && chats.length > 0) {
      setSourceChatId(chats[0].id);
    }
  }, [chats, sourceChatId]);

  const toggleKind = (kind: MessageKind) => {
    markDirty();
    setKinds((current) =>
      current.includes(kind)
        ? current.filter((item) => item !== kind)
        : [...current, kind],
    );
  };

  const updateReplacement = (
    index: number,
    patch: Partial<ForwardReplacement>,
  ) => {
    markDirty();
    setReplacements((current) =>
      current.map((item, itemIndex) =>
        itemIndex === index ? { ...item, ...patch } : item,
      ),
    );
  };

  const submit = () => {
    if (sourceChatId === "") {
      setLocalError("请选择源会话");
      return;
    }
    if (targets.length === 0) {
      setLocalError("至少选择一个目标会话");
      return;
    }
    setLocalError(null);
    onSave({
      sourceChatId,
      targetChatIds: targets,
      strategy,
      filters: {
        messageKinds: kinds,
        keywords: splitList(keywords),
        includedSenderIds: splitIds(included),
        excludedSenderIds: splitIds(excluded),
        replacements: replacements
          .map((item) => ({
            from: item.from.trim(),
            to: item.to,
            useRegex: item.useRegex,
            urlFrom: item.urlFrom.trim(),
            urlTo: item.urlTo,
            urlUseRegex: item.urlUseRegex,
          }))
          .filter((item) => item.from || item.urlFrom),
        cleanupBlankLines,
      },
    });
  };

  return (
    <div className="flex flex-col">
      <div className="space-y-4 px-5 py-4">
        <div>
          <label
            htmlFor="forward-source"
            className="field-label"
          >
            源会话
          </label>
          <select
            id="forward-source"
            value={sourceChatId === "" ? "" : String(sourceChatId)}
            onChange={(event) => {
              markDirty();
              setSourceChatId(
                event.target.value ? Number(event.target.value) : "",
              );
              setTargets((current) =>
                current.filter((id) => id !== Number(event.target.value)),
              );
            }}
            className="field mt-2"
          >
            <option value="">选择源会话</option>
            {chats.map((chat) => (
              <option key={chat.id} value={chat.id}>
                {chat.title}（{chatKindLabels[chat.kind]}）
              </option>
            ))}
          </select>
          {sourceChat ? (
            <p className="mt-1 font-mono text-[11px] text-secondary">
              #{sourceChat.id}
            </p>
          ) : null}
        </div>

        <div>
          <span className="micro-label">
            目标会话
          </span>
          <div className="mt-2">
            <TargetPicker
              chats={chats}
              selected={targets}
              sourceChatId={sourceChatId === "" ? null : sourceChatId}
              onChange={(chatIds) => {
                markDirty();
                setTargets(chatIds);
              }}
              disabled={saving || deleting}
            />
          </div>
        </div>

        <div>
          <span className="micro-label">
            转发策略
          </span>
          <div className="mt-2 grid grid-cols-2 gap-2">
            {(
              [
                {
                  key: "native" as const,
                  title: "原生转发",
                  hint: "保留「转发自」来源信息",
                },
                {
                  key: "copy" as const,
                  title: "复制转发",
                  hint: "不保留来源，可替换文本",
                },
              ] satisfies { key: ForwardStrategy; title: string; hint: string }[]
            ).map((option) => (
              <button
                key={option.key}
                type="button"
                onClick={() => {
                  markDirty();
                  setStrategy(option.key);
                }}
                aria-pressed={strategy === option.key}
                className={cn(
                  "relative rounded-control border px-3 py-2.5 text-left transition-colors focus-visible:outline-primary",
                  strategy === option.key
                    ? "border-primary bg-surface-selected"
                    : "border-border bg-surface-secondary hover:border-border-strong",
                )}
              >
                {strategy === option.key ? (
                  <Check
                    className="absolute top-2.5 right-2.5 h-3.5 w-3.5 text-primary"
                    strokeWidth={2}
                    aria-hidden="true"
                  />
                ) : null}
                <span className="block text-[12px] text-ink">
                  {option.title}
                </span>
                <span className="mt-0.5 block text-[11px] leading-relaxed text-secondary">
                  {option.hint}
                </span>
              </button>
            ))}
          </div>
        </div>

        <div>
          <span className="micro-label">
            消息类型（不选表示全部）
          </span>
          <div className="mt-2 grid grid-cols-3 gap-1.5">
            {kindOptions.map((kind) => (
              <label
                key={kind}
                className="flex cursor-pointer items-center gap-1.5 text-[12px] text-ink"
              >
                <input
                  type="checkbox"
                  checked={kinds.includes(kind)}
                  onChange={() => toggleKind(kind)}
                  className="h-3.5 w-3.5 accent-primary"
                />
                {messageKindLabels[kind]}
              </label>
            ))}
          </div>
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <label className="block">
            <span className="micro-label">
              关键词（任一命中）
            </span>
            <input
              value={keywords}
              onChange={(event) => {
                markDirty();
                setKeywords(event.target.value);
              }}
              placeholder="促销, 公告"
              className="mt-2 h-9 w-full rounded-md border border-border bg-surface-secondary px-2.5 text-[13px] text-ink placeholder:text-muted focus:border-primary"
            />
          </label>
          <label className="block">
            <span className="micro-label">
              只转发这些发送者
            </span>
            <input
              value={included}
              onChange={(event) => {
                markDirty();
                setIncluded(event.target.value);
              }}
              placeholder="用户 ID，逗号分隔"
              className="mt-2 h-9 w-full rounded-md border border-border bg-surface-secondary px-2.5 text-[13px] text-ink placeholder:text-muted focus:border-primary"
            />
          </label>
          <label className="block">
            <span className="micro-label">
              排除这些发送者
            </span>
            <input
              value={excluded}
              onChange={(event) => {
                markDirty();
                setExcluded(event.target.value);
              }}
              placeholder="用户 ID，逗号分隔"
              className="mt-2 h-9 w-full rounded-md border border-border bg-surface-secondary px-2.5 text-[13px] text-ink placeholder:text-muted focus:border-primary"
            />
          </label>
        </div>

        <div>
          <div className="flex items-center justify-between">
            <span className="micro-label">
              文本替换（文本与媒体说明）
            </span>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  markDirty();
                  setReplacements((current) => [
                    ...current,
                    {
                      from: "",
                      to: "",
                      useRegex: false,
                      urlFrom: "",
                      urlTo: "",
                      urlUseRegex: false,
                    },
                  ]);
                }}
              >
                <Plus className="h-3.5 w-3.5" />
                添加
              </Button>
            </div>
            {replacements.length === 0 ? null : (
              <div className="mt-2 space-y-2">
                {replacements.map((replacement, index) => (
                  <div
                    key={index}
                    className="rounded-md border border-border bg-surface-secondary p-2"
                  >
                    <div className="flex items-center gap-1.5">
                      <span className="w-9 shrink-0 micro-label">
                        文本
                      </span>
                      <input
                        aria-label="文本替换的原文或正则"
                        value={replacement.from}
                        onChange={(event) =>
                          updateReplacement(index, {
                            from: event.target.value,
                          })
                        }
                        placeholder={
                          replacement.useRegex
                            ? String.raw`正则，如 \+?8613\d{9}`
                            : "原文"
                        }
                        className="h-8 min-w-0 flex-1 rounded-md border border-border bg-surface-secondary px-2 font-mono text-[12px] text-ink focus:border-primary"
                      />
                      <label className="flex shrink-0 cursor-pointer items-center gap-1 text-[11px] text-secondary">
                        <input
                          type="checkbox"
                          checked={replacement.useRegex}
                          onChange={(event) =>
                            updateReplacement(index, {
                              useRegex: event.target.checked,
                            })
                          }
                          className="h-3 w-3 accent-primary"
                        />
                        正则
                      </label>
                      <span className="text-secondary">→</span>
                      <input
                        aria-label="文本替换后的内容"
                        value={replacement.to}
                        onChange={(event) =>
                          updateReplacement(index, { to: event.target.value })
                        }
                        placeholder={
                          replacement.useRegex
                            ? "替换（可用 $1，留空删除）"
                            : "替换为（留空删除）"
                        }
                      className="h-8 min-w-0 flex-1 rounded-md border border-border bg-surface-secondary px-2 font-mono text-[12px] text-ink focus:border-primary"
                      />
                      <Button
                        variant="ghost"
                        size="sm"
                        aria-label="删除替换规则"
                        onClick={() => {
                          markDirty();
                          setReplacements((current) =>
                            current.filter(
                              (_, itemIndex) => itemIndex !== index,
                            ),
                          );
                        }}
                      >
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </div>

                    <div className="mt-1.5 flex items-center gap-1.5">
                      <span className="w-9 shrink-0 micro-label">
                        链接
                      </span>
                      <input
                        aria-label="链接替换的原文或正则"
                        value={replacement.urlFrom}
                        onChange={(event) =>
                          updateReplacement(index, {
                            urlFrom: event.target.value,
                          })
                        }
                        placeholder={
                          replacement.urlUseRegex
                            ? "链接正则，如 start=A\\d+"
                            : "原链接片段，如 A000001"
                        }
                      className="h-8 min-w-0 flex-1 rounded-md border border-border bg-surface-secondary px-2 font-mono text-[12px] text-ink focus:border-primary"
                      />
                      <label className="flex shrink-0 cursor-pointer items-center gap-1 text-[11px] text-secondary">
                        <input
                          type="checkbox"
                          checked={replacement.urlUseRegex}
                          onChange={(event) =>
                            updateReplacement(index, {
                              urlUseRegex: event.target.checked,
                            })
                          }
                          className="h-3 w-3 accent-primary"
                        />
                        正则
                      </label>
                      <span className="text-secondary">→</span>
                      <input
                        aria-label="链接替换后的地址"
                        value={replacement.urlTo}
                        onChange={(event) =>
                          updateReplacement(index, {
                            urlTo: event.target.value,
                          })
                        }
                        placeholder="新地址（留空移除链接）"
                        className="h-8 min-w-0 flex-1 rounded-md border border-border bg-surface-secondary px-2 font-mono text-[12px] text-ink focus:border-primary"
                      />
                      <span className="w-6 shrink-0" />
                    </div>
                  </div>
                ))}
              </div>
            )}
            <p className="mt-2 text-[11px] leading-relaxed text-secondary">
              文本与链接可以只填一侧；替换内容留空表示删除匹配项。链接行替换为
              空会移除点击链接但保留文字；要连可见文字一起删，请在文本行填同样的
              匹配规则。正则使用 Rust regex 语法，替换内容可用{" "}
              <span className="font-mono">$1</span>、
              <span className="font-mono">${"{"}name{"}"}</span>{" "}
              引用捕获组。相册会先整组转发，再逐条替换说明文字。
            </p>
            <label className="mt-2 flex cursor-pointer items-start gap-2 text-[12px] text-ink">
              <input
                type="checkbox"
                checked={cleanupBlankLines}
                onChange={(event) => {
                  markDirty();
                  setCleanupBlankLines(event.target.checked);
                }}
                className="mt-0.5 h-3.5 w-3.5 accent-primary"
              />
              <span>
                替换后删除空行
                <span className="mt-0.5 block text-[11px] leading-relaxed text-secondary">
                  连首尾空白一起清理，适合删掉链接后留下的空行；会改变原始排版，按需开启。
                </span>
              </span>
            </label>
        </div>

        {localError ?? error ? (
          <Alert tone="error" title="保存未完成">
            {localError ?? error}
          </Alert>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-5 py-3">
        <div className="flex flex-wrap items-center gap-1">
          {dirty ? <Badge tone="warning">未保存</Badge> : null}
          {mapping ? (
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
                {mapping.status === "enabled" ? (
                  <>
                    <Pause className="h-3.5 w-3.5" />
                    暂停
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
          {mapping ? "保存修改" : "创建映射"}
        </Button>
      </div>
      <ConfirmDialog
        open={deleteOpen}
        title="删除转发映射？"
        description="映射删除后不会再执行转发；已有转发记录会保留。"
        confirmLabel="删除映射"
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
