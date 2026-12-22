import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import { cn } from "./cn";

type Props = {
  label: string;
  /** Position and length, in the same unit (milliseconds here). */
  value: number;
  max: number;
  /** Called continuously while dragging, and on keyboard steps. */
  onSeek: (value: number) => void;
  /** Called when a drag starts and ends (playback pauses meanwhile). */
  onScrubbingChange?: (scrubbing: boolean) => void;
  /** Keyboard step; Shift multiplies it by 10. */
  step?: number;
  disabled?: boolean;
  valueText?: string;
};

/**
 * A horizontal position bar: click or drag anywhere to seek, arrow keys to
 * step, Home / End for the ends. A slider for assistive technology.
 */
export function Scrubber({ label, value, max, onSeek, onScrubbingChange, step = 1000, disabled = false, valueText }: Props) {
  const track = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);
  const fraction = max > 0 ? Math.min(Math.max(value / max, 0), 1) : 0;

  const seekAt = (clientX: number) => {
    const rect = track.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const f = Math.min(Math.max((clientX - rect.left) / rect.width, 0), 1);
    onSeek(f * max);
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (disabled || e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    onScrubbingChange?.(true);
    seekAt(e.clientX);
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (dragging) seekAt(e.clientX);
  };
  const end = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    setDragging(false);
    onScrubbingChange?.(false);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const big = e.shiftKey ? 10 : 1;
    const target = (() => {
      switch (e.key) {
        case "ArrowLeft":
        case "ArrowDown":
          return value - step * big;
        case "ArrowRight":
        case "ArrowUp":
          return value + step * big;
        case "Home":
          return 0;
        case "End":
          return max;
        default:
          return null;
      }
    })();
    if (target === null) return;
    e.preventDefault();
    onSeek(Math.min(Math.max(target, 0), max));
  };

  return (
    <div
      ref={track}
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={Math.round(max)}
      aria-valuenow={Math.round(value)}
      aria-valuetext={valueText}
      aria-disabled={disabled || undefined}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      onKeyDown={onKeyDown}
      className={cn("group relative flex h-6 flex-1 items-center", disabled ? "cursor-not-allowed" : "cursor-pointer")}
    >
      <div className="relative h-1 w-full overflow-hidden rounded-full bg-active">
        <div className="absolute inset-y-0 left-0 bg-fg-muted" style={{ width: `${(fraction * 100).toFixed(3)}%` }} />
      </div>
      {!disabled && (
        <div
          className={cn(
            "absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full bg-fg shadow transition-opacity",
            dragging ? "opacity-100" : "opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100",
          )}
          style={{ left: `${(fraction * 100).toFixed(3)}%` }}
        />
      )}
    </div>
  );
}
