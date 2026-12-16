import {
  AlertTriangle,
  CheckCircle2,
  Info,
  X,
  XCircle,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "../../lib/utils";
import { IconButton } from "./IconButton";

export type AlertTone = "info" | "success" | "warning" | "error";

const toneMeta: Record<
  AlertTone,
  { icon: LucideIcon; container: string; iconColor: string; title: string }
> = {
  info: {
    icon: Info,
    container: "border-primary/20 bg-primary-light",
    iconColor: "text-primary",
    title: "text-primary-hover",
  },
  success: {
    icon: CheckCircle2,
    container: "border-success/25 bg-success/[0.06]",
    iconColor: "text-success",
    title: "text-success",
  },
  warning: {
    icon: AlertTriangle,
    container: "border-warning/25 bg-warning/[0.06]",
    iconColor: "text-warning",
    title: "text-warning",
  },
  error: {
    icon: XCircle,
    container: "border-danger/25 bg-danger/[0.06]",
    iconColor: "text-danger",
    title: "text-danger",
  },
};

interface AlertProps {
  tone?: AlertTone;
  title?: ReactNode;
  children?: ReactNode;
  action?: ReactNode;
  onDismiss?: () => void;
  className?: string;
}

/** 页面内的反馈条：统一错误、警告、成功与说明信息的表达。 */
export function Alert({
  tone = "info",
  title,
  children,
  action,
  onDismiss,
  className,
}: AlertProps) {
  const meta = toneMeta[tone];
  const Icon = meta.icon;
  return (
    <div
      role={tone === "error" || tone === "warning" ? "alert" : "status"}
      className={cn(
        "flex items-start gap-2.5 rounded-control border px-3.5 py-2.5 text-[12px] leading-5",
        meta.container,
        className,
      )}
    >
      <Icon
        className={cn("mt-0.5 h-4 w-4 shrink-0", meta.iconColor)}
        strokeWidth={1.75}
        aria-hidden="true"
      />
      <div className="min-w-0 flex-1 text-secondary">
        {title ? <p className={cn("font-medium", meta.title)}>{title}</p> : null}
        {children ? <div className={cn(title && "mt-0.5")}>{children}</div> : null}
      </div>
      {action || onDismiss ? (
        <div className="flex shrink-0 items-center gap-1">
          {action}
          {onDismiss ? (
            <IconButton label="关闭提示" size="sm" onClick={onDismiss}>
              <X className="h-3.5 w-3.5" strokeWidth={1.75} />
            </IconButton>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
