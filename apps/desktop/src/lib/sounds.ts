import type { ClipBlock, SoundBlock, SoundWave } from "../ipc";
import { placeClips } from "./clips";
import { addSpan, moveSpan, resizeSpan } from "./spans";

export type SoundTrackName = SoundBlock["track"];

/** The shortest part, in the recording's time. */
export const MIN_PART_MS = 100;
const NEW_PART_MS = 2000;

export const partsOf = (levels: readonly SoundBlock[], track: SoundTrackName): SoundBlock[] =>
  levels.filter((l) => l.track === track);

/** `parts` in place of those of `track`. */
export const withParts = (levels: readonly SoundBlock[], track: SoundTrackName, parts: readonly SoundBlock[]): SoundBlock[] =>
  [...levels.filter((l) => l.track !== track), ...parts].sort((a, b) => a.startMs - b.startMs);

export const movePart = (parts: readonly SoundBlock[], id: string, startMs: number, durationMs: number) =>
  moveSpan(parts, id, startMs, durationMs);

export const resizePart = (parts: readonly SoundBlock[], id: string, edge: "start" | "end", timeMs: number, durationMs: number) =>
  resizeSpan(parts, id, edge, timeMs, durationMs, MIN_PART_MS);

/** A new part at `timeMs`; `null` without room there. */
export const addPart = (parts: readonly SoundBlock[], id: string, track: SoundTrackName, timeMs: number, durationMs: number) =>
  addSpan(parts, timeMs, durationMs, MIN_PART_MS, NEW_PART_MS, (startMs, endMs) => ({ id, track, startMs, endMs, volume: 100 }));

/**
 * A new part from where the mouse was pressed to where it is, up to the
 * neighbours; `null` when it would be too short.
 */
export function drawPart(
  parts: readonly SoundBlock[],
  id: string,
  track: SoundTrackName,
  fromMs: number,
  toMs: number,
  durationMs: number,
): SoundBlock[] | null {
  if (parts.some((p) => fromMs >= p.startMs && fromMs < p.endMs)) return null;
  const low = Math.max(0, ...parts.filter((p) => p.endMs <= fromMs).map((p) => p.endMs));
  const high = Math.min(durationMs, ...parts.filter((p) => p.startMs > fromMs).map((p) => p.startMs));
  const startMs = Math.round(Math.max(low, Math.min(fromMs, toMs)));
  const endMs = Math.round(Math.min(high, Math.max(fromMs, toMs)));
  if (endMs - startMs < MIN_PART_MS) return null;
  return [...parts, { id, track, startMs, endMs, volume: 100 }].sort((a, b) => a.startMs - b.startMs);
}

/**
 * Heights (0 to 1) of `count` bars that show the edited video's sound: what
 * was cut is not there, and each part has its own volume. `parts` are those of
 * one track; `volume` is the track's, in percent.
 */
export function waveBars(
  wave: SoundWave,
  clips: readonly ClipBlock[],
  parts: readonly SoundBlock[],
  volume: number,
  durationMs: number,
  count: number,
): number[] {
  const placed = placeClips(clips);
  const step = durationMs / Math.max(count, 1);
  const bars: number[] = [];
  let [clip, part] = [0, 0];
  for (let i = 0; i < count; i++) {
    const middle = (i + 0.5) * step;
    while (clip < placed.length - 1 && middle >= (placed[clip]?.start ?? 0) + (placed[clip]?.length ?? 0)) clip++;
    const p = placed[clip];
    if (!p || middle > p.start + p.length) {
      bars.push(0);
      continue;
    }
    const speed = p.clip.speed / 100;
    const at = p.clip.startMs + (middle - p.start) * speed;
    // The loudest of what the bar covers, inside the clip.
    const from = Math.max(p.clip.startMs, at - (step * speed) / 2);
    const to = Math.min(p.clip.endMs, at + (step * speed) / 2);
    const last = Math.max(Math.floor(from / wave.stepMs) + 1, Math.ceil(to / wave.stepMs));
    let peak = 0;
    for (let k = Math.floor(from / wave.stepMs); k < last; k++) peak = Math.max(peak, wave.peaks[k] ?? 0);
    while (part < parts.length && (parts[part]?.endMs ?? 0) <= at) part++;
    const level = parts[part];
    const own = level && level.startMs <= at ? level.volume : 100;
    // The peaks are square roots.
    bars.push(Math.min(1, (peak / 255) * Math.sqrt((own / 100) * (volume / 100))));
  }
  return bars;
}
