import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";

import { useToastStore, type ToastTone } from "../../stores/toasts";
import { cn } from "../../lib/utils";
import { IconButton } from "./IconButton";

const toneMeta: Record<
  ToastTone,
  { icon: typeof Info; iconColor: string; label: string }
> = {
  success: {
    icon: CheckCircle2,
    iconColor: "text-success",
    label: "操作成功",
  },
  error: {
    icon: AlertCircle,
    iconColor: "text-danger",
    label: "操作失败",
  },
  info: {
    icon: Info,
    iconColor: "text-primary",
    label: "提示",
  },
};

export function Toaster() {
  const toasts = useToastStore((state) => state.toasts);
  const dismiss = useToastStore((state) => state.dismiss);

  return (
    <div
      aria-live="polite"
      aria-atomic="false"
      className="pointer-events-none fixed right-4 bottom-4 z-[60] flex w-[min(360px,calc(100vw-2rem))] flex-col gap-2"
    >
      {toasts.map((notice) => {
        const meta = toneMeta[notice.tone];
        const Icon = meta.icon;
        return (
          <div
            key={notice.id}
            role={notice.tone === "error" ? "alert" : "status"}
            className="animate-toast-in pointer-events-auto flex items-start gap-3 rounded-panel border border-border bg-surface p-3.5 shadow-overlay"
          >
            <Icon
              className={cn("mt-0.5 h-4 w-4 shrink-0", meta.iconColor)}
              strokeWidth={1.75}
              aria-hidden="true"
            />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-medium text-ink">
                <span className="sr-only">{meta.label}：</span>
                {notice.title}
              </p>
              {notice.description ? (
                <p className="mt-0.5 text-[12px] leading-5 break-words text-secondary">
                  {notice.description}
                </p>
              ) : null}
            </div>
            <IconButton
              label="关闭提示"
              size="sm"
              className="-mt-1 -mr-1"
              onClick={() => dismiss(notice.id)}
            >
              <X className="h-3.5 w-3.5" strokeWidth={1.75} />
            </IconButton>
          </div>
        );
      })}
    </div>
  );
}
