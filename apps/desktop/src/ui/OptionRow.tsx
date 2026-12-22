import type { ReactNode } from "react";

import { cn } from "./cn";
import { Icon, type IconName } from "./Icon";

type Props = {
  icon: IconName;
  title: string;
  detail?: ReactNode;
  selected: boolean;
  disabled?: boolean;
  onSelect: () => void;
};

/** One choice of a list: an icon, a title, a detail line. */
export function OptionRow({ icon, title, detail, selected, disabled = false, onSelect }: Props) {
  return (
    <button
      type="button"
      role="option"
      aria-selected={selected}
      disabled={disabled}
      onClick={onSelect}
      className={cn(
        "flex w-full items-center gap-3 rounded-md border px-2.5 py-2 text-left transition-colors disabled:cursor-not-allowed disabled:opacity-60",
        selected ? "border-line-strong bg-active" : "border-transparent hover:bg-hover",
      )}
    >
      <Icon name={icon} className={selected ? "text-fg" : "text-fg-subtle"} />
      <span className="flex min-w-0 flex-col">
        <span className={cn("truncate text-sm", selected ? "text-fg" : "text-fg-muted")}>{title}</span>
        {detail !== undefined && <span className="truncate text-2xs text-fg-subtle tabular">{detail}</span>}
      </span>
    </button>
  );
}
