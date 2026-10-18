import { expect, it } from "vitest";
import { PlaybackClock } from "./playback";

it.each([0.5, 1, 2, 4] as const)(
  "advances at %s× independently of the engine",
  (speed) => {
    const clock = new PlaybackClock();
    clock.reset(10);
    expect(clock.sample(1000, speed, false)).toBe(0);
    expect(clock.sample(2000, speed, false)).toBe(speed);
    expect(clock.sample(100_000, speed, false)).toBe(10);
  },
);

it("pauses without losing progress and excludes time spent suspended", () => {
  const clock = new PlaybackClock();
  clock.reset(10);
  clock.sample(0, 1, false);
  expect(clock.sample(1000, 1, false)).toBe(1);
  expect(clock.sample(5000, 1, true)).toBe(1);
  clock.suspend();
  expect(clock.sample(10_000, 1, false)).toBe(1);
  expect(clock.sample(11_000, 1, false)).toBe(2);
  clock.finish();
  expect(clock.time).toBe(10);
  clock.reset(5);
  expect(clock.time).toBe(0);
});
