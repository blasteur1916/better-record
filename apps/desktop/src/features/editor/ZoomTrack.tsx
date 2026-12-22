import { memo, useRef, type KeyboardEvent, type PointerEvent } from "react";

import type { ClipBlock, ZoomBlock } from "../../ipc";
import { toOutput, toSource } from "../../lib/clips";
import { formatTime } from "../../lib/time";
import { formatScale, moveZoom, resizeZoom } from "../../lib/zooms";
import { cn, Icon } from "../../ui";

type Props = {
  /** In the recording's time, like `onChange`. */
  zooms: readonly ZoomBlock[];
  clips: readonly ClipBlock[];
  recordingMs: number;
  /** Of the edited video, which the track shows. */
  duration: number;
  width: number;
  enabled: boolean;
  selected: string | null;
  onSelect: (id: string) => void;
  onChange: (zooms: ZoomBlock[]) => void;
};

type Part = "body" | "start" | "end";
type Drag = { id: string; part: Part; x: number; zooms: readonly ZoomBlock[]; moved: boolean };

/** A press that moves less than this is a click. */
const THRESHOLD = 3;
/** Arrow keys move a zoom by this (Shift: ten times). */
const NUDGE_MS = 100;

/** The zooms, as blocks to move, stretch by their ends, and select. */
export const ZoomTrack = memo(function ZoomTrack({ zooms, clips, recordingMs, duration, width, enabled, selected, onSelect, onChange }: Props) {
  const drag = useRef<Drag | null>(null);

  const onPointerDown = (e: PointerEvent<HTMLElement>, id: string) => {
    if (!enabled || e.button !== 0) return;
    // Not a seek of the timeline behind.
    e.stopPropagation();
    const part = (e.target as HTMLElement).closest<HTMLElement>("[data-edge]")?.dataset["edge"];
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { id, part: part === "start" || part === "end" ? part : "body", x: e.clientX, zooms, moved: false };
  };
  const onPointerMove = (e: PointerEvent<HTMLElement>) => {
    const d = drag.current;
    if (!d || width <= 0) return;
    const dx = e.clientX - d.x;
    if (!d.moved && Math.abs(dx) < THRESHOLD) return;
    d.moved = true;
    const zoom = d.zooms.find((z) => z.id === d.id);
    if (!zoom) return;
    const by = (dx / width) * duration;
    const moved = (sourceMs: number) => toSource(clips, toOutput(clips, sourceMs) + by);
    onChange(
      d.part === "body"
        ? moveZoom(d.zooms, d.id, moved(zoom.startMs), recordingMs)
        : resizeZoom(d.zooms, d.id, d.part, moved(d.part === "start" ? zoom.startMs : zoom.endMs), recordingMs),
    );
  };
  const onPointerUp = () => {
    const d = drag.current;
    drag.current = null;
    if (d) onSelect(d.id);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLElement>, zoom: ZoomBlock) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onSelect(zoom.id);
    }
    const by = { ArrowLeft: -NUDGE_MS, ArrowRight: NUDGE_MS }[e.key];
    if (by === undefined) return;
    e.preventDefault();
    onChange(moveZoom(zooms, zoom.id, zoom.startMs + by * (e.shiftKey ? 10 : 1), recordingMs));
  };

  return (
    <div className="relative mt-3 h-13 rounded-lg bg-panel/60">
      {zooms.length === 0 && (
        <span className="pointer-events-none flex h-full items-center justify-center gap-2 text-xs text-fg-faint">
          <Icon name="zoomIn" size={18} />
          No zooms yet
        </span>
      )}
      {zooms.map((zoom) => ({ zoom, start: toOutput(clips, zoom.startMs), end: toOutput(clips, zoom.endMs) }))
        // Entirely in what was cut out.
        .filter((z) => z.end - z.start > 1)
        .map(({ zoom: z, start, end }) => (
        <button
          key={z.id}
          type="button"
          disabled={!enabled}
          aria-label={`Zoom ${formatScale(z.scale)} from ${formatTime(start)} to ${formatTime(end)}`}
          aria-pressed={z.id === selected}
          onPointerDown={(e) => { onPointerDown(e, z.id); }}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={() => { drag.current = null; }}
          onKeyDown={(e) => { onKeyDown(e, z); }}
          className={cn(
            "@container absolute inset-y-0 cursor-grab touch-none overflow-hidden rounded-lg bg-linear-to-b from-block-from to-block-to text-fg active:cursor-grabbing",
            z.id === selected ? "z-10 ring-2 ring-fg ring-inset" : "ring-1 ring-fg/30 ring-inset hover:brightness-110",
          )}
          style={{
            left: `${((start / duration) * 100).toFixed(3)}%`,
            width: `${(((end - start) / duration) * 100).toFixed(3)}%`,
          }}
        >
          <Handle edge="start" />
          <span className="flex h-full items-center justify-center gap-1.5 px-4 text-sm font-semibold">
            <Icon name="zoomIn" size={20} className="shrink-0 @max-[52px]:hidden" />
            <span className="@max-[92px]:hidden">{formatScale(z.scale)}</span>
          </span>
          <Handle edge="end" />
        </button>
      ))}
    </div>
  );
});

export function Handle({ edge }: { edge: "start" | "end" }) {
  return (
    <span
      data-edge={edge}
      className={cn("absolute inset-y-0 flex w-3 cursor-ew-resize items-center justify-center", edge === "start" ? "left-0" : "right-0")}
    >
      <span className="h-5 w-1 rounded-full bg-fg/80" />
    </span>
  );
}
