import { describe, expect, it } from "vitest";
import type { BatterTrack, FielderTrack, Timeline } from "@cricket-sim/engine";
import { ballAt, batterAt, fielderAt, throwAt } from "./timeline";

export function timelineFixture(): Timeline {
  return {
    striker_end: "A",
    duration: 5,
    ball: [
      { t: 0.2, x: 10, y: -2, z: 2 },
      { t: 1, x: -10, y: 0, z: 0 },
      { t: 2, x: 20, y: 6, z: 4 },
    ],
    bounces: [{ t: 1, x: -10, y: 0 }],
    contact: null,
    fielders: [],
    batters: [],
    throw: {
      player: 5,
      t0: 3,
      t1: 4,
      from: { x: 20, y: 6 },
      to: { x: 10.06, y: 0 },
    },
  };
}

const fielder: FielderTrack = {
  player: 5,
  position: "cover",
  start: { x: 0, y: 0 },
  moves: [
    { t0: 1, t1: 2, to: { x: 10, y: -4 }, action: "chase" },
    { t0: 3, t1: 4, to: { x: 20, y: 6 }, action: "field" },
  ],
};
const batter: BatterTrack = {
  player: 1,
  start: fielder.start,
  legs: fielder.moves,
};

describe("ball timeline", () => {
  it("clamps before release and beyond the final key and duration", () => {
    const timeline = timelineFixture();
    expect(ballAt(timeline, -1)).toEqual({ x: 10, y: -2, z: 2 });
    expect(ballAt(timeline, 0.2)).toEqual({ x: 10, y: -2, z: 2 });
    expect(ballAt(timeline, 5)).toEqual({ x: 20, y: 6, z: 4 });
    expect(ballAt(timeline, 500)).toEqual({ x: 20, y: 6, z: 4 });
  });
  it("interpolates height and horizontal position and hits bounce keys exactly", () => {
    const timeline = timelineFixture();
    expect(ballAt(timeline, 0.6)?.x).toBeCloseTo(0);
    expect(ballAt(timeline, 0.6)?.y).toBeCloseTo(-1);
    expect(ballAt(timeline, 0.6)?.z).toBeCloseTo(1);
    expect(ballAt(timeline, 1)).toEqual({ x: -10, y: 0, z: 0 });
    expect(ballAt(timeline, 1.5)).toEqual({ x: 5, y: 3, z: 2 });
  });
  it("handles empty and single-key tracks without modifying the data", () => {
    const timeline = timelineFixture();
    const before = structuredClone(timeline);
    ballAt(timeline, 1.4);
    expect(timeline).toEqual(before);
    expect(ballAt({ ...timeline, ball: [] }, 3)).toBeNull();
    expect(ballAt({ ...timeline, ball: [timeline.ball[0]!] }, 3)).toEqual({
      x: 10,
      y: -2,
      z: 2,
    });
  });
  it("retains the fixed ground frame when the striker end changes", () => {
    const timeline = timelineFixture();
    expect(ballAt({ ...timeline, striker_end: "B" }, 1.5)).toEqual(
      ballAt(timeline, 1.5),
    );
  });
});

for (const [label, at] of [
  ["fielder", (t: number) => fielderAt(fielder, t)],
  ["batter", (t: number) => batterAt(batter, t)],
] as const) {
  describe(`${label} track`, () => {
    it("starts still, interpolates legs, holds between legs and stays at the end", () => {
      expect(at(-1)).toEqual({ x: 0, y: 0 });
      expect(at(1)).toEqual({ x: 0, y: 0 });
      expect(at(1.5)).toEqual({ x: 5, y: -2 });
      expect(at(2)).toEqual({ x: 10, y: -4 });
      expect(at(2.5)).toEqual({ x: 10, y: -4 });
      expect(at(3.5)).toEqual({ x: 15, y: 1 });
      expect(at(10)).toEqual({ x: 20, y: 6 });
    });
  });
}

it("handles instantaneous movement and no movement", () => {
  expect(
    batterAt({ ...batter, legs: [{ t0: 1, t1: 1, to: { x: 8, y: 4 } }] }, 1),
  ).toEqual({ x: 8, y: 4 });
  expect(fielderAt({ ...fielder, moves: [] }, 10)).toEqual(fielder.start);
});

it("interpolates the recorded throw only within its time window", () => {
  const timeline = timelineFixture();
  expect(throwAt(timeline, 2.99)).toBeNull();
  expect(throwAt(timeline, 3)).toEqual({ x: 20, y: 6, z: 0 });
  expect(throwAt(timeline, 3.5)?.x).toBeCloseTo(15.03);
  expect(throwAt(timeline, 4)).toEqual({ x: 10.06, y: 0, z: 0 });
  expect(throwAt(timeline, 4.01)).toBeNull();
});
