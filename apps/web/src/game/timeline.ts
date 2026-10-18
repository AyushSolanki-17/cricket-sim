import type {
  BallKey,
  BatterTrack,
  FielderTrack,
  RunLeg,
  Timeline,
  Vec2,
  Vec3,
} from "@cricket-sim/engine";

function fraction(time: number, start: number, end: number): number {
  return end <= start
    ? 1
    : Math.max(0, Math.min(1, (time - start) / (end - start)));
}

function between(from: Vec2, to: Vec2, amount: number): Vec2 {
  return {
    x: from.x + (to.x - from.x) * amount,
    y: from.y + (to.y - from.y) * amount,
  };
}

/** Interpolate ground coordinates. Timelines and their inputs are never mutated. */
export function ballAt(timeline: Timeline, time: number): Vec3 | null {
  const keys = timeline.ball;
  const first = keys[0];
  if (!first) return null;
  const t = Math.max(0, Math.min(timeline.duration, time));
  if (t <= first.t) return point(first);
  let low = 0;
  let high = keys.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (keys[middle]!.t <= t) low = middle;
    else high = middle - 1;
  }
  const from = keys[low]!;
  const to = keys[low + 1];
  if (!to) return point(from);
  const amount = fraction(t, from.t, to.t);
  return { ...between(from, to, amount), z: from.z + (to.z - from.z) * amount };
}

function point(key: BallKey): Vec3 {
  return { x: key.x, y: key.y, z: key.z };
}

function trackAt(start: Vec2, legs: readonly RunLeg[], time: number): Vec2 {
  let from = start;
  for (const leg of legs) {
    if (time < leg.t0) break;
    if (time < leg.t1)
      return between(from, leg.to, fraction(time, leg.t0, leg.t1));
    from = leg.to;
  }
  return { ...from };
}

export function fielderAt(track: FielderTrack, time: number): Vec2 {
  return trackAt(track.start, track.moves, time);
}

export function batterAt(track: BatterTrack, time: number): Vec2 {
  return trackAt(track.start, track.legs, time);
}

/** The engine supplies a separate straight return throw after fielding. */
export function throwAt(timeline: Timeline, time: number): Vec3 | null {
  const mark = timeline.throw;
  if (!mark || time < mark.t0 || time > mark.t1) return null;
  return {
    ...between(mark.from, mark.to, fraction(time, mark.t0, mark.t1)),
    z: 0,
  };
}
