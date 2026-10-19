/** Geometry for the plan's dial controls: a gauge over the top of a circle and a straight lane. */

/** Angle (SVG radians, y down) of `value` in [0, 1] on a gauge from the left, over the top, to the right. */
export function gaugeAngle(value: number): number {
  return Math.PI + clamp01(value) * Math.PI;
}

/** The gauge value under a pointer at (dx, dy) from the centre; below the centre it pins to the nearer end. */
export function gaugeValue(dx: number, dy: number): number {
  if (dy > 0) return dx < 0 ? 0 : 1;
  return clamp01((Math.atan2(dy, dx) + Math.PI) / Math.PI);
}

/** A point on a circle at an SVG angle. */
export function polar(cx: number, cy: number, r: number, angle: number): [number, number] {
  return [cx + r * Math.cos(angle), cy + r * Math.sin(angle)];
}

/** Position along a lane running from `start` to `end` (either direction). */
export function laneValue(at: number, start: number, end: number): number {
  return end === start ? 0 : clamp01((at - start) / (end - start));
}

/** Snap to the nearest named value when within `tolerance`. */
export function snap(value: number, marks: readonly number[], tolerance = 0.03): number {
  let best = value;
  let distance = tolerance;
  for (const mark of marks) {
    const gap = Math.abs(mark - value);
    if (gap <= distance) {
      best = mark;
      distance = gap;
    }
  }
  return best;
}

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}
