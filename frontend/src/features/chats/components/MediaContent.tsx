import { useQuery } from "@tanstack/react-query";
import { FileText, Film, ImageOff, Mic, Music, Sticker } from "lucide-react";

import { api } from "../../../lib/api";
import { formatBytes, formatDuration, messageKindLabels } from "../../../lib/format";
import { cn } from "../../../lib/utils";
import type { MessageKind, MessageMedia } from "../../../types/api";

interface MediaContentProps {
  accountId: string;
  kind: MessageKind;
  media: MessageMedia;
  mine: boolean;
}

/** 可以直接用缩略图渲染的消息类型。 */
const previewKinds = new Set<MessageKind>([
  "photo",
  "sticker",
  "animation",
  "video_note",
]);

const kindIcons: Partial<Record<MessageKind, typeof FileText>> = {
  photo: ImageOff,
  video: Film,
  video_note: Film,
  animation: Film,
  file: FileText,
  audio: Music,
  voice: Mic,
  sticker: Sticker,
};

/** 媒体消息的预览与元数据；图片类消息按需下载缩略图。 */
export function MediaContent({ accountId, kind, media, mine }: MediaContentProps) {
  const previewId = media.thumbnailFileId ?? media.fileId;
  const wantsPreview = previewKinds.has(kind) && previewId != null;
  const previewQuery = useQuery({
    queryKey: ["media-thumbnail", accountId, previewId],
    queryFn: () => api.thumbnail(accountId, previewId as number),
    enabled: wantsPreview,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30 * 60 * 1000,
    retry: false,
  });

  const Icon = kindIcons[kind] ?? FileText;
  const details = describeMedia(media);
  const label = media.fileName ?? media.title ?? messageKindLabels[kind];

  return (
    <div className="mt-1.5 space-y-1.5">
      {wantsPreview ? (
        previewQuery.data ? (
          <img
            src={previewQuery.data}
            alt={label}
            loading="lazy"
            className="max-h-52 w-auto max-w-full rounded-control border border-border/60 object-contain"
          />
        ) : previewQuery.isLoading ? (
          <div
            className={cn(
              "h-24 w-40 animate-pulse rounded-control",
              mine ? "bg-on-primary/10" : "bg-surface-hover",
            )}
          />
        ) : (
          <p
            className={cn(
              "flex items-center gap-1.5 rounded-control px-2 py-1.5 text-[11px]",
              mine
                ? "bg-on-primary/10 text-on-primary"
                : "bg-surface-hover text-secondary",
            )}
          >
            <ImageOff className="h-3 w-3" strokeWidth={1.75} />
            预览不可用（账号离线或文件未下载）
          </p>
        )
      ) : null}

      <div
        className={cn(
          "flex items-start gap-2 rounded-control px-2.5 py-2",
          mine ? "bg-on-primary/10" : "bg-surface-hover",
        )}
      >
        <Icon
          className={cn(
            "mt-0.5 h-3.5 w-3.5 shrink-0",
            mine ? "text-on-primary" : "text-secondary",
          )}
          strokeWidth={1.75}
        />
        <div className="min-w-0">
          <p
            className={cn(
              "truncate text-[12px]",
              mine ? "text-on-primary" : "text-ink",
            )}
          >
            {label}
          </p>
          {details ? (
            <p
              className={cn(
                "mt-0.5 font-mono text-[11px]",
                mine ? "text-on-primary" : "text-secondary",
              )}
            >
              {details}
            </p>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/** 汇总文件大小、时长、分辨率等元数据为一行。 */
export function describeMedia(media: MessageMedia): string {
  const parts: string[] = [];
  if (media.durationSeconds) {
    parts.push(formatDuration(media.durationSeconds));
  }
  if (media.width && media.height) {
    parts.push(`${media.width}×${media.height}`);
  }
  if (media.size) {
    parts.push(formatBytes(media.size));
  }
  if (media.mimeType) {
    parts.push(media.mimeType);
  }
  if (media.performer) {
    parts.push(media.performer);
  }
  if (media.emoji) {
    parts.push(media.emoji);
  }
  return parts.join(" · ");
}
