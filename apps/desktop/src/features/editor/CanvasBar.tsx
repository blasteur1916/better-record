import type { Appearance } from "../../ipc";
import { cn, Icon, type IconName } from "../../ui";

type Aspect = Appearance["aspect"];

const shapes: readonly { value: Aspect; label: string; icon: IconName }[] = [
  { value: "source", label: "Auto", icon: "auto" },
  { value: "landscape", label: "16:9", icon: "wide" },
  { value: "square", label: "1:1", icon: "square" },
];
const portrait = { value: "portrait", label: "9:16", icon: "tall" } as const;

type Props = { aspect: Aspect; onChange: (aspect: Aspect) => void; enabled: boolean };

/** Above the preview: the canvas's shape. */
export function CanvasBar({ aspect, onChange, enabled }: Props) {
  // 9:16 is shown only for a project that already has it.
  const options = aspect === "portrait" ? [...shapes, portrait] : shapes;
  return (
    <div role="radiogroup" aria-label="Canvas shape" className="flex h-11 shrink-0 items-center justify-center gap-1">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === aspect}
          disabled={!enabled}
          onClick={() => {
            onChange(o.value);
          }}
          className={cn(
            "flex h-8 items-center gap-2 rounded-md px-3 text-xs font-semibold transition-colors",
            o.value === aspect ? "bg-raised text-fg" : "text-fg-subtle hover:text-fg",
          )}
        >
          <Icon name={o.icon} size={18} />
          {o.label}
        </button>
      ))}
    </div>
  );
}
