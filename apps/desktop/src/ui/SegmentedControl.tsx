import { cn } from "./cn";
import { Icon, type IconName } from "./Icon";

type Option<T extends string> = { value: T; label: string; icon?: IconName };

type Props<T extends string> = {
  label: string;
  options: readonly Option<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
};

/** One choice among a few, shown side by side (a radio group). */
export function SegmentedControl<T extends string>({ label, options, value, onChange, disabled = false }: Props<T>) {
  return (
    <div role="radiogroup" aria-label={label} className="flex h-9 gap-2">
      {options.map((o) => {
        const selected = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={disabled}
            onClick={() => {
              onChange(o.value);
            }}
            className={cn(
              "flex flex-1 items-center justify-center gap-1.5 rounded-md px-3 text-xs font-semibold transition-colors disabled:cursor-not-allowed",
              selected ? "bg-accent-soft text-accent-text" : "bg-raised text-fg-muted hover:bg-hover hover:text-fg",
            )}
          >
            {o.icon && <Icon name={o.icon} size={18} />}
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
