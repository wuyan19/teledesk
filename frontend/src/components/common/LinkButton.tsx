import type { VariantProps } from "class-variance-authority";
import type { ReactNode } from "react";
import { Link, type LinkProps } from "react-router-dom";

import { cn } from "../../lib/utils";
import { buttonStyles } from "./Button";

type LinkButtonProps = LinkProps &
  VariantProps<typeof buttonStyles> & {
    children: ReactNode;
  };

/** 与应用内按钮保持同样视觉表现的站内链接。 */
export function LinkButton({
  className,
  variant,
  size,
  children,
  ...props
}: LinkButtonProps) {
  return (
    <Link
      className={cn(buttonStyles({ variant, size }), className)}
      {...props}
    >
      {children}
    </Link>
  );
}
