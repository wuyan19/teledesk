import type { ButtonHTMLAttributes } from "react";

import { cn } from "../../lib/utils";

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** 图标按钮必须提供可读名称，并同时作为悬浮提示。 */
  label: string;
  size?: "sm" | "md";
  tone?: "default" | "danger";
}

export function IconButton({
  label,
  size = "md",
  tone = "default",
  className,
  type = "button",
  ...props
}: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      title={label}
      className={cn(
        "inline-flex shrink-0 items-center justify-center rounded-control transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary active:bg-surface-hover disabled:pointer-events-none disabled:opacity-40",
        size === "sm" ? "h-7 w-7" : "h-8 w-8",
        tone === "danger"
          ? "text-secondary hover:bg-danger/10 hover:text-danger"
          : "text-secondary hover:bg-surface-hover hover:text-ink",
        className,
      )}
      {...props}
    />
  );
}
