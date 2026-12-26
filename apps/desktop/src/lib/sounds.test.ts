import { describe, expect, it } from "vitest";

import type { ClipBlock, SoundBlock } from "../ipc";
import { addPart, drawPart, partsOf, waveBars, withParts } from "./sounds";

const part = (id: string, startMs: number, endMs: number, volume = 100, track: SoundBlock["track"] = "microphone"): SoundBlock => ({
  id,
  track,
  startMs,
  endMs,
  volume,
});
const clip = (startMs: number, endMs: number, speed = 100): ClipBlock => ({ id: startMs.toString(), startMs, endMs, speed });

describe("drawPart", () => {
  const parts = [part("a", 1000, 2000), part("b", 5000, 6000)];
  const drawn = (from: number, to: number) => drawPart(parts, "n", "microphone", from, to, 10_000)?.find((p) => p.id === "n");
  it("goes both ways, and stops at its neighbours", () => {
    expect(drawn(3000, 4000)).toMatchObject({ startMs: 3000, endMs: 4000, volume: 100 });
    expect(drawn(3000, 500)).toMatchObject({ startMs: 2000, endMs: 3000 });
    expect(drawn(3000, 9000)).toMatchObject({ startMs: 3000, endMs: 5000 });
    expect(drawn(7000, 99_000)).toMatchObject({ startMs: 7000, endMs: 10_000 });
  });
  it("needs a length and a free place", () => {
    expect(drawn(3000, 3050)).toBeUndefined();
    expect(drawn(1500, 3000)).toBeUndefined();
  });
});

describe("the parts of a track", () => {
  it("are changed without the other track's", () => {
    const levels = [part("a", 0, 500, 0, "system"), part("b", 100, 400)];
    const added = addPart(partsOf(levels, "microphone"), "c", "microphone", 1000, 10_000);
    expect(withParts(levels, "microphone", added ?? []).map((l) => l.id)).toEqual(["a", "b", "c"]);
    expect(withParts(levels, "microphone", []).map((l) => l.id)).toEqual(["a"]);
  });
});

describe("waveBars", () => {
  // A second of silence, then one at full scale, twice.
  const wave = { stepMs: 100, peaks: Array.from({ length: 40 }, (_, i) => (i % 20 < 10 ? 0 : 255)) };
  it("shows the recording, and nothing after its end", () => {
    expect(waveBars(wave, [clip(0, 4000)], [], 100, 4000, 4)).toEqual([0, 1, 0, 1]);
    expect(waveBars(wave, [clip(0, 2000)], [], 100, 4000, 4)).toEqual([0, 1, 0, 0]);
  });
  it("leaves out what is cut, and follows the speed", () => {
    expect(waveBars(wave, [clip(1000, 2000), clip(3000, 4000)], [], 100, 2000, 2)).toEqual([1, 1]);
    expect(waveBars(wave, [clip(0, 4000, 200)], [], 100, 2000, 4)).toEqual([0, 1, 0, 1]);
  });
  it("shows the volumes", () => {
    expect(waveBars(wave, [clip(0, 4000)], [part("a", 1000, 2000, 0)], 100, 4000, 4)).toEqual([0, 0, 0, 1]);
    expect(waveBars(wave, [clip(0, 4000)], [part("a", 3000, 4000, 25)], 100, 4000, 4)).toEqual([0, 1, 0, 0.5]);
    expect(waveBars(wave, [clip(0, 4000)], [], 0, 4000, 2)).toEqual([0, 0]);
  });
});
