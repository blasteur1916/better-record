/**
 * Which frame each tile of a clip `width` px wide shows, for tiles
 * `tileWidth` px wide and `frames` evenly spaced frames: the one nearest to
 * the middle of the tile.
 */
export function stripTiles(width: number, tileWidth: number, frames: number): number[] {
  if (width <= 0 || tileWidth <= 0 || frames <= 0) return [];
  return Array.from({ length: Math.ceil(width / tileWidth) }, (_, i) => {
    const middle = Math.min(((i + 0.5) * tileWidth) / width, 1);
    return Math.min(Math.floor(middle * frames), frames - 1);
  });
}

type Timed = { timeMs: number };

export type Moment<T> = { startMs: number; endMs: number; events: T[] };

// A block starts a little before its first event and ends after its last.
const LEAD_MS = 300;
const TAIL_MS = 700;
/** Events closer than this belong to the same moment. */
const JOIN_MS = 1200;

/**
 * Groups events (in time order) into separate moments, each at least `minMs`
 * long and inside the recording.
 */
export function moments<T extends Timed>(events: readonly T[], durationMs: number, minMs: number): Moment<T>[] {
  const found: Moment<T>[] = [];
  for (const e of events) {
    const startMs = Math.max(0, Math.min(e.timeMs - LEAD_MS, durationMs - minMs));
    const endMs = Math.min(durationMs, Math.max(e.timeMs + TAIL_MS, startMs + minMs));
    const last = found.at(-1);
    if (last && startMs <= last.endMs + JOIN_MS) {
      last.endMs = Math.max(last.endMs, endMs);
      last.events.push(e);
    } else {
      found.push({ startMs, endMs, events: [e] });
    }
  }
  return found;
}

// Seeking lands on whole milliseconds: an event this close is the current one.
const HERE_MS = 1;

/** The time of the last event before `timeMs`, or `null`. */
export function previousEvent(events: readonly Timed[], timeMs: number): number | null {
  return events.reduce<number | null>((found, e) => (e.timeMs < timeMs - HERE_MS ? e.timeMs : found), null);
}

/** The time of the first event after `timeMs`, or `null`. */
export function nextEvent(events: readonly Timed[], timeMs: number): number | null {
  return events.find((e) => e.timeMs > timeMs + HERE_MS)?.timeMs ?? null;
}
