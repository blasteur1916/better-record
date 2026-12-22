import type { ZoomBlock } from "../ipc";

/** The shortest zoom that can be made by hand. */
export const MIN_ZOOM_MS = 500;
const NEW_ZOOM_MS = 3000;
/** The camera has arrived this long after a zoom starts (`ENTRY` in br-render). */
export const ARRIVAL_MS = 800;

/** The scales the app accepts, percent. */
export const SCALE = { min: 110, max: 500, initial: 180 } as const;

const clamp = (v: number, low: number, high: number) => Math.round(Math.min(Math.max(v, low), high));

/** The free time around the zoom at `index` (or a gap before it). */
function room(zooms: readonly ZoomBlock[], index: number, durationMs: number): [number, number] {
  return [zooms[index - 1]?.endMs ?? 0, zooms[index + 1]?.startMs ?? durationMs];
}

/** Changes one zoom, which then belongs to the user. */
export function changeZoom(zooms: readonly ZoomBlock[], id: string, change: Partial<Omit<ZoomBlock, "id" | "auto">>): ZoomBlock[] {
  return zooms.map((z) => (z.id === id ? { ...z, ...change, auto: false } : z));
}

/** Moves a zoom as close to `startMs` as its neighbours allow. */
export function moveZoom(zooms: readonly ZoomBlock[], id: string, startMs: number, durationMs: number): ZoomBlock[] {
  const i = zooms.findIndex((z) => z.id === id);
  const zoom = zooms[i];
  if (!zoom) return [...zooms];
  const [low, high] = room(zooms, i, durationMs);
  const length = zoom.endMs - zoom.startMs;
  const start = clamp(startMs, low, high - length);
  return changeZoom(zooms, id, { startMs: start, endMs: start + length });
}

/** Moves one end of a zoom, up to its neighbour or its shortest length. */
export function resizeZoom(
  zooms: readonly ZoomBlock[],
  id: string,
  edge: "start" | "end",
  timeMs: number,
  durationMs: number,
): ZoomBlock[] {
  const i = zooms.findIndex((z) => z.id === id);
  const zoom = zooms[i];
  if (!zoom) return [...zooms];
  const [low, high] = room(zooms, i, durationMs);
  // One that is already shorter may stay so.
  const shortest = Math.min(MIN_ZOOM_MS, zoom.endMs - zoom.startMs);
  return changeZoom(
    zooms,
    id,
    edge === "start"
      ? { startMs: clamp(timeMs, low, zoom.endMs - shortest) }
      : { endMs: clamp(timeMs, zoom.startMs + shortest, high) },
  );
}

/** Adds a zoom that starts at `timeMs`, or earlier if the next one is close; `null` without room there. */
export function addZoom(zooms: readonly ZoomBlock[], id: string, timeMs: number, durationMs: number): ZoomBlock[] | null {
  const next = zooms.findIndex((z) => z.endMs > timeMs);
  const at = next === -1 ? zooms.length : next;
  const low = zooms[at - 1]?.endMs ?? 0;
  const high = zooms[at]?.startMs ?? durationMs;
  if (high < timeMs || high - low < MIN_ZOOM_MS) return null;
  const length = Math.min(NEW_ZOOM_MS, high - low);
  const start = clamp(timeMs, low, high - length);
  const zoom: ZoomBlock = {
    id,
    startMs: start,
    endMs: start + length,
    scale: SCALE.initial,
    focus: { kind: "cursor" },
    style: "camera",
    auto: false,
  };
  return [...zooms.slice(0, at), zoom, ...zooms.slice(at)];
}

/** `180` as `1.8x`. */
export const formatScale = (scale: number) => `${(scale / 100).toFixed(1)}x`;
