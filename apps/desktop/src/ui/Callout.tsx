import type { ReactNode } from "react";

import { cn } from "./cn";
import { Icon, type IconName } from "./Icon";
import { IconButton } from "./IconButton";
import { t } from "../i18n";

type Props = {
  tone?: "danger" | "warning" | "neutral";
  icon?: IconName;
  /** At its end, for what can be done about it. */
  action?: ReactNode;
  children: ReactNode;
  onDismiss?: () => void;
};

const tones = {
  danger: "text-danger",
  warning: "text-warning",
  neutral: "text-fg-muted",
} as const;

/** An inline message in the flow of a panel (never over the preview). */
export function Callout({ tone = "neutral", icon = "alert", action, children, onDismiss }: Props) {
  return (
    <div
      role={tone === "neutral" ? "status" : "alert"}
      className={cn("flex gap-2 rounded-lg bg-raised px-3 py-2.5 text-xs", action ? "items-center" : "items-start")}
    >
      <Icon name={icon} size={17} className={cn("shrink-0", !action && "mt-px", tones[tone])} />
      <div className="min-w-0 flex-1 break-words text-fg-muted">{children}</div>
      {action}
      {onDismiss && <IconButton icon="close" label={t("Dismiss")} size="sm" className="-my-1 -mr-1" onClick={onDismiss} />}
    </div>
  );
}
