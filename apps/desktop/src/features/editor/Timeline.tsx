import { memo, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import type { Filmstrip, ProjectInfo, TimelineEvent, ZoomBlock } from "../../ipc";
import { formatTime } from "../../lib/time";
import { stripTiles } from "../../lib/timeline";
import { cn } from "../../ui";
import type { Player } from "./usePlayer";
import { ZoomTrack } from "./ZoomTrack";

type Props = {
  project: ProjectInfo;
  strip: Filmstrip | null;
  player: Player;
  enabled: boolean;
  /** Magnification of the time axis. */
  zoom: number;
  selected: string | null;
  onSelect: (id: string | null) => void;
  onZooms: (zooms: ZoomBlock[]) => void;
};

/** The frames inside the screen clip, and the space between them. */
const FRAME_HEIGHT = 42;
const FRAME_GAP = 6;

const position = (ms: number, duration: number) =>
  `${((Math.min(Math.max(ms, 0), duration) / duration) * 100).toFixed(3)}%`;

function useWidth<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      setWidth(el.clientWidth);
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
    };
  }, []);
  return [ref, width] as const;
}

/**
 * The recording on a time axis: marks for clicks and shortcuts, the screen
 * clip, and the zooms. Click or drag beside the zooms to move the playhead;
 * arrow keys step by a second (Shift: 10 s).
 */
export function Timeline({ project, strip, player, enabled, zoom, selected, onSelect, onZooms }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const [area, width] = useWidth<HTMLDivElement>();
  const [dragging, setDragging] = useState(false);
  const { state, seek, setScrubbing } = player;
  const duration = Math.max(project.durationMs, 1);

  // Zooming keeps the playhead in the middle; playing and jumping keep it in view.
  const time = useRef(state.timeMs);
  useEffect(() => {
    time.current = state.timeMs;
  }, [state.timeMs]);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el) el.scrollLeft = (time.current / duration) * width - el.clientWidth / 2;
  }, [zoom, width, duration]);
  useEffect(() => {
    const el = scroller.current;
    if (!el || dragging) return;
    const x = (state.timeMs / duration) * width;
    if (x < el.scrollLeft || x > el.scrollLeft + el.clientWidth - 48) el.scrollLeft = x - 48;
  }, [dragging, state.timeMs, width, duration]);

  const seekAt = (clientX: number) => {
    const rect = area.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    seek(Math.min(Math.max((clientX - rect.left) / rect.width, 0), 1) * duration);
  };
  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (!enabled || e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    onSelect(null);
    setDragging(true);
    setScrubbing(true);
    seekAt(e.clientX);
  };
  const end = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    setDragging(false);
    setScrubbing(false);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 10_000 : 1000;
    const targets: Partial<Record<string, number>> = {
      ArrowLeft: state.timeMs - step,
      ArrowRight: state.timeMs + step,
      Home: 0,
      End: duration,
    };
    const target = targets[e.key];
    if (target === undefined || !enabled) return;
    e.preventDefault();
    seek(Math.min(Math.max(target, 0), duration));
  };

  return (
    <section aria-label="Timeline" className="h-timeline shrink-0">
      <div ref={scroller} className="h-full overflow-x-auto overflow-y-hidden px-7">
        <div
          ref={area}
          onPointerDown={onPointerDown}
          onPointerMove={(e) => {
            if (dragging) seekAt(e.clientX);
          }}
          onPointerUp={end}
          onPointerCancel={end}
          className={cn("relative h-full", enabled ? "cursor-pointer" : "cursor-not-allowed")}
          style={{ width: `${(zoom * 100).toString()}%` }}
        >
          <div
            role="slider"
            tabIndex={enabled ? 0 : -1}
            aria-label="Playhead"
            aria-valuemin={0}
            aria-valuemax={duration}
            aria-valuenow={state.timeMs}
            aria-valuetext={`${formatTime(state.timeMs)} of ${formatTime(duration)}`}
            onKeyDown={onKeyDown}
            className="pt-7"
          >
            <Marks events={project.events} duration={duration} />
            <Clip project={project} strip={strip} width={width} />
          </div>
          <ZoomTrack
            zooms={project.zooms}
            duration={duration}
            width={width}
            enabled={enabled}
            selected={selected}
            onSelect={onSelect}
            onChange={onZooms}
          />
          <div
            className="pointer-events-none absolute inset-y-0 z-20 w-px -translate-x-1/2 bg-record"
            style={{ left: position(state.timeMs, duration) }}
            aria-hidden="true"
          >
            <span className="absolute top-1 left-1/2 size-4 -translate-x-1/2 rounded-full bg-record" />
          </div>
        </div>
      </div>
    </section>
  );
}

type ClipProps = { project: ProjectInfo; strip: Filmstrip | null; width: number };

/** The recorded screen as a strip of its own frames. */
const Clip = memo(
  function Clip({ project, strip, width }: ClipProps) {
    const tile = Math.max(24, (FRAME_HEIGHT * project.width) / Math.max(project.height, 1));
    return (
      <div
        aria-hidden="true"
        className="flex h-13 items-center overflow-hidden rounded-lg bg-panel ring-1 ring-accent/60 ring-inset"
        style={{ gap: FRAME_GAP }}
      >
        {strip &&
          stripTiles(width, tile + FRAME_GAP, strip.frames).map((frame, i) => (
            <span
              key={i}
              className="shrink-0"
              style={{
                width: tile,
                height: FRAME_HEIGHT,
                backgroundImage: `url(${strip.url})`,
                backgroundSize: `${(tile * strip.frames).toString()}px 100%`,
                backgroundPosition: `${(-tile * frame).toString()}px 0`,
              }}
            />
          ))}
      </div>
    );
  },
  (a, b) => a.project.path === b.project.path && a.strip === b.strip && a.width === b.width,
);

/** When something was clicked or typed. */
const Marks = memo(function Marks({ events, duration }: { events: readonly TimelineEvent[]; duration: number }) {
  return (
    <div className="absolute inset-x-0 top-4 h-1" aria-hidden="true">
      {events.map((e, i) => (
        <span
          key={`${e.timeMs.toString()}-${i.toString()}`}
          className="absolute size-1 -translate-x-1/2 rounded-full bg-fg-subtle"
          style={{ left: position(e.timeMs, duration) }}
        />
      ))}
    </div>
  );
});
