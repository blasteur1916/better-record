import { describe, expect, it } from "vitest";

import { moments, nextEvent, previousEvent, stripTiles } from "./timeline";

describe("moments", () => {
  const at = (...times: number[]) => times.map((timeMs) => ({ timeMs }));
  const spans = (times: number[], duration: number, min: number) =>
    moments(at(...times), duration, min).map((m) => [m.startMs, m.endMs, m.events.length]);

  it("joins events close together and separates the others", () => {
    expect(spans([1000, 1500, 6000], 10_000, 0)).toEqual([
      [700, 2200, 2],
      [5700, 6700, 1],
    ]);
    expect(spans([], 10_000, 500)).toEqual([]);
  });
  it("keeps blocks inside the recording, wide enough and apart", () => {
    expect(spans([0, 9900], 10_000, 2000)).toEqual([
      [0, 2000, 1],
      [8000, 10_000, 1],
    ]);
    expect(spans([100, 400], 500, 2000)).toEqual([[0, 500, 2]]);
    const many = moments(at(...Array.from({ length: 50 }, (_, i) => i * 1700)), 90_000, 3000);
    many.slice(1).forEach((m, i) => {
      expect(m.startMs).toBeGreaterThan(many[i]?.endMs ?? Infinity);
    });
  });
});

describe("stripTiles", () => {
  it("picks the frame nearest to each tile's middle", () => {
    expect(stripTiles(400, 100, 16)).toEqual([2, 6, 10, 14]);
    expect(stripTiles(1600, 100, 16)).toEqual(Array.from({ length: 16 }, (_, i) => i));
  });
  it("stays within the frames on a cut last tile", () => {
    expect(stripTiles(101, 100, 4)).toEqual([1, 3]);
    expect(stripTiles(0, 100, 4)).toEqual([]);
  });
});

describe("event jumps", () => {
  const events = [{ timeMs: 100 }, { timeMs: 500 }, { timeMs: 900 }];
  it("skips the event under the playhead", () => {
    expect(previousEvent(events, 500)).toBe(100);
    expect(nextEvent(events, 500)).toBe(900);
    expect(nextEvent(events, 499)).toBe(900);
  });
  it("stops at the ends", () => {
    expect(previousEvent(events, 50)).toBeNull();
    expect(nextEvent(events, 900)).toBeNull();
  });
});
