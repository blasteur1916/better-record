import { memo, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import type { Filmstrip, ProjectInfo, TimelineEvent } from "../../ipc";
import { formatTime } from "../../lib/time";
import { moments, stripTiles } from "../../lib/timeline";
import { cn, Icon } from "../../ui";
import { useFilmstrip } from "./useFilmstrip";
import type { Player } from "./usePlayer";

type Props = { project: ProjectInfo; player: Player; enabled: boolean; zoom: number };

/** The frames inside the screen clip, and the space between them. */
const FRAME_HEIGHT = 42;
const FRAME_GAP = 6;
/** The narrowest block that still holds its icon. */
const MIN_BLOCK = 40;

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
 * The recording on a time axis: the screen clip above the moments with
 * clicks and shortcuts. Click or drag anywhere to move the playhead; arrow
 * keys step by a second (Shift: 10 s).
 */
export function Timeline({ project, player, enabled, zoom }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const [area, width] = useWidth<HTMLDivElement>();
  const [dragging, setDragging] = useState(false);
  const strip = useFilmstrip(project.path);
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
          role="slider"
          tabIndex={enabled ? 0 : -1}
          aria-label="Playhead"
          aria-valuemin={0}
          aria-valuemax={duration}
          aria-valuenow={state.timeMs}
          aria-valuetext={`${formatTime(state.timeMs)} of ${formatTime(duration)}`}
          onPointerDown={onPointerDown}
          onPointerMove={(e) => {
            if (dragging) seekAt(e.clientX);
          }}
          onPointerUp={end}
          onPointerCancel={end}
          onKeyDown={onKeyDown}
          className={cn("relative h-full pt-7", enabled ? "cursor-pointer" : "cursor-not-allowed")}
          style={{ width: `${(zoom * 100).toString()}%` }}
        >
          <Clip project={project} strip={strip} width={width} />
          <Moments events={project.events} duration={duration} width={width} />
          <div
            className="pointer-events-none absolute inset-y-0 w-px -translate-x-1/2 bg-record"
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

type MomentsProps = { events: readonly TimelineEvent[]; duration: number; width: number };

/** What was clicked and typed, as one block per moment. */
const Moments = memo(function Moments({ events, duration, width }: MomentsProps) {
  if (width <= 0) return <div className="mt-3 h-13" />;
  return (
    <div className="relative mt-3 h-13" aria-hidden="true">
      {events.length === 0 && (
        <span className="flex h-full items-center justify-center rounded-lg bg-panel text-xs text-fg-faint">
          No clicks or shortcuts in this recording
        </span>
      )}
      {moments(events, duration, (MIN_BLOCK / width) * duration).map((m) => {
        const clicks = m.events.filter((e) => e.kind === "click").length;
        const shortcuts = m.events.filter((e) => e.kind === "shortcut").map((e) => e.label);
        return (
          <div
            key={m.startMs}
            className="@container absolute inset-y-0 overflow-hidden rounded-lg border border-fg/35 bg-linear-to-b from-block-from to-block-to text-fg"
            style={{ left: position(m.startMs, duration), width: position(m.endMs - m.startMs, duration) }}
          >
            <div className="flex h-full flex-col items-center justify-center px-2">
              <span className="text-2xs leading-4 font-medium text-fg/60 @max-[84px]:hidden">
                {clicks === 0 ? "Keyboard" : shortcuts.length === 0 ? "Mouse" : "Activity"}
              </span>
              <span className="flex max-w-full items-center gap-2 text-sm font-semibold">
                {clicks > 0 && (
                  <span className="flex shrink-0 items-center gap-1">
                    <Icon name="click" size={20} />
                    <span className="@max-[84px]:hidden">{clicks === 1 ? "1 click" : `${clicks.toString()} clicks`}</span>
                  </span>
                )}
                {shortcuts.length > 0 && (
                  <span className={cn("flex min-w-0 items-center gap-1", clicks > 0 && "@max-[160px]:hidden")}>
                    <Icon name="keyboard" size={20} className="shrink-0" />
                    <span className="truncate @max-[84px]:hidden">{shortcuts.join(", ")}</span>
                  </span>
                )}
              </span>
            </div>
          </div>
        );
      })}
    </div>
  );
});
