import { memo, useMemo, useRef, useState, type PointerEvent } from "react";

import type { ClipBlock, SoundBlock, SoundWave } from "../../ipc";
import { toSource } from "../../lib/clips";
import { drawPart, movePart, partsOf, resizePart, waveBars, withParts, type SoundTrackName } from "../../lib/sounds";
import { Icon } from "../../ui";
import { t } from "../../i18n";
import { BlockTrack, type TrackFrame } from "./BlockTrack";

type Props = TrackFrame & {
  track: SoundTrackName;
  wave: SoundWave | null;
  /** Percent, of the whole track. */
  volume: number;
  /** Of every track. */
  levels: readonly SoundBlock[];
  onChange: (levels: SoundBlock[]) => void;
  /** Moves the playhead, in the edited video's time. */
  onSeek: (timeMs: number) => void;
};

const HEIGHT = 30;
/** A bar and the space after it. */
const PITCH = 3;
/** A press that moves less than this is a click. */
const THRESHOLD = 3;

const names = {
  microphone: { name: t("Microphone"), icon: "microphone" },
  system: { name: t("Computer"), icon: "sound" },
} as const;

/**
 * A recorded sound, drawn. Drag on it to choose a part, whose volume is then
 * its own; click to move the playhead.
 */
export const SoundTrack = memo(function SoundTrack({ track, wave, volume, levels, onChange, onSeek, ...frame }: Props) {
  const { clips, recordingMs, duration, width, enabled, onSelect } = frame;
  const { name, icon } = names[track];
  const parts = useMemo(() => partsOf(levels, track), [levels, track]);
  const press = useRef<number | null>(null);
  /** What is being chosen, in pixels. */
  const [draft, setDraft] = useState<readonly [number, number] | null>(null);

  const xOf = (e: PointerEvent<HTMLElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return Math.min(Math.max(e.clientX - rect.left, 0), rect.width);
  };
  const timeOf = (x: number) => (x / Math.max(width, 1)) * duration;
  const onPointerDown = (e: PointerEvent<HTMLElement>) => {
    if (!enabled || e.button !== 0) return;
    // Not a seek of the timeline behind.
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    press.current = xOf(e);
  };
  const onPointerMove = (e: PointerEvent<HTMLElement>) => {
    const from = press.current;
    if (from === null) return;
    const x = xOf(e);
    if (draft !== null || Math.abs(x - from) >= THRESHOLD) setDraft([from, x]);
  };
  const cancel = () => {
    press.current = null;
    setDraft(null);
  };
  const onPointerUp = () => {
    const from = press.current;
    if (from === null) return;
    if (draft) {
      const id = crypto.randomUUID();
      const [start, end] = draft.map((x) => toSource(clips, timeOf(x))) as [number, number];
      const added = drawPart(parts, id, track, start, end, recordingMs);
      if (added) {
        onChange(withParts(levels, track, added));
        onSelect(id);
      }
    } else {
      onSelect("");
      onSeek(timeOf(from));
    }
    cancel();
  };

  return (
    <div
      className="relative mt-1.5"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={cancel}
    >
      <BlockTrack
        {...frame}
        blocks={parts}
        describe={(b) => ({ name, icon, text: b.volume === 0 ? t("Muted") : `${b.volume.toString()}%` })}
        move={movePart}
        resize={resizePart}
        onChange={(changed) => { onChange(withParts(levels, track, changed)); }}
        behind={<Bars wave={wave} clips={clips} parts={parts} volume={volume} duration={duration} width={width} />}
        rowHeight={HEIGHT}
      />
      {draft && (
        <span
          className="pointer-events-none absolute inset-y-0 rounded-md bg-accent/40 ring-1 ring-accent-text ring-inset"
          style={{ left: Math.min(...draft), width: Math.abs(draft[1] - draft[0]) }}
        />
      )}
      <span className="pointer-events-none absolute inset-0 flex items-center" aria-hidden="true">
        <span className="sticky left-0 flex size-5.5 items-center justify-center rounded-md bg-bg/80 text-fg-muted">
          <Icon name={icon} size={15} />
        </span>
      </span>
    </div>
  );
});

type BarsProps = {
  wave: SoundWave | null;
  clips: readonly ClipBlock[];
  parts: readonly SoundBlock[];
  volume: number;
  duration: number;
  width: number;
};

/** One line for the whole sound: light to draw, however long it is. */
const Bars = memo(function Bars({ wave, clips, parts, volume, duration, width }: BarsProps) {
  const count = Math.floor(width / PITCH);
  const path = useMemo(() => {
    if (!wave) return "";
    const middle = HEIGHT / 2;
    return waveBars(wave, clips, parts, volume, duration, count)
      .map((height, i) => {
        const half = Math.max(height * (middle - 3), 0.1).toFixed(1);
        return `M${(i * PITCH + 1).toString()} ${(middle - Number(half)).toFixed(1)}v${(Number(half) * 2).toFixed(1)}`;
      })
      .join("");
  }, [wave, clips, parts, volume, duration, count]);
  return (
    <svg
      viewBox={`0 0 ${Math.max(count * PITCH, 1).toString()} ${HEIGHT.toString()}`}
      preserveAspectRatio="none"
      className="pointer-events-none absolute inset-0 size-full text-fg-subtle"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d={path} />
    </svg>
  );
});
