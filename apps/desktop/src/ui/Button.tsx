import type { ButtonHTMLAttributes, ReactNode } from "react";

import { cn } from "./cn";
import { Icon, type IconName } from "./Icon";
import { Spinner } from "./Spinner";

type Variant = "primary" | "secondary" | "ghost" | "record";
type Size = "sm" | "md" | "lg";

const variants: Record<Variant, string> = {
  primary: "bg-fg text-inverse hover:bg-fg-muted disabled:bg-active disabled:text-fg-faint",
  secondary: "bg-raised text-fg border border-line hover:bg-hover hover:border-line-strong disabled:text-fg-faint",
  ghost: "text-fg-muted hover:text-fg hover:bg-hover disabled:text-fg-faint disabled:hover:bg-transparent",
  record: "bg-record text-fg hover:bg-record-hover disabled:bg-active disabled:text-fg-faint",
};

const sizes: Record<Size, string> = {
  sm: "h-7 px-2.5 gap-1.5 text-xs rounded-md",
  md: "h-8 px-3 gap-2 text-sm rounded-md",
  lg: "h-10 px-4 gap-2 text-sm rounded-lg",
};

type Props = {
  variant?: Variant;
  size?: Size;
  icon?: IconName;
  /** Shows a spinner in place of the icon and disables the button. */
  busy?: boolean;
  children?: ReactNode;
} & ButtonHTMLAttributes<HTMLButtonElement>;

export function Button({
  variant = "secondary",
  size = "md",
  icon,
  busy = false,
  disabled,
  className,
  children,
  type = "button",
  ...rest
}: Props) {
  return (
    <button
      type={type}
      disabled={disabled === true || busy}
      aria-busy={busy || undefined}
      className={cn(
        "inline-flex shrink-0 items-center justify-center font-medium whitespace-nowrap transition-colors disabled:cursor-not-allowed",
        variants[variant],
        sizes[size],
        className,
      )}
      {...rest}
    >
      {busy ? <Spinner size={size === "sm" ? 12 : 14} /> : icon && <Icon name={icon} size={size === "sm" ? 14 : 16} />}
      {children}
    </button>
  );
}
