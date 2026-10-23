import type { BallTrack, DeliveryEvent, Handedness, StumpLine, StumpsVerdict, TrackPoint } from "@cricket-sim/engine";

/** Laws-of-cricket geometry in the engine's delivery frame (metres). */
export const PITCH_LENGTH = 20.12;
export const POPPING_CREASE = 1.22;
export const RETURN_CREASE = 1.32;
export const PITCH_HALF_WIDTH = 1.52;
export const STUMP_HALF_WIDTH = 0.1143;
export const STUMP_HEIGHT = 0.711;

export type Point = readonly [number, number];

/**
 * Screen-right sign of the engine's `off` axis, seen from behind the bowler
 * the way broadcasts show it: a right-hander's off side is on the left.
 */
export function offSign(hand: Handedness): 1 | -1 {
  return hand === "Right" ? -1 : 1;
}

/** Where the keeper's eye is: just behind the striker's stumps, crouched, looking at the bowler. */
export const KEEPER_EYE = { x: -2.4, z: 1.1 };

/**
 * The wicketkeeper's view: perspective from behind the striker's stumps,
 * looking straight down the pitch at the bowler. The camera is level, so the
 * horizon sits at a fixed height on screen and a release point's height above
 * or below it reads directly. Seen from this end, a right-hander's off side is
 * on screen-right (the mirror of the bowler's-end views). Returns null for
 * points beside or behind the camera.
 */
export function keeperProjector(hand: Handedness, width: number, height: number) {
  const focal = 1.75 * width;
  const horizon = height * 0.42;
  const sign = -offSign(hand);
  return (x: number, off: number, z: number): Point | null => {
    const depth = x - KEEPER_EYE.x;
    if (depth < 0.6) return null;
    return [width / 2 + (focal * sign * off) / depth, horizon - (focal * (z - KEEPER_EYE.z)) / depth];
  };
}

/** Top-down pitch, striker's stumps at the top. The lateral scale is exaggerated so movement is visible. */
export function pitchProjector(hand: Handedness, width: number, height: number, xMin = -0.6, xMax = 20.9) {
  const lateral = (width / 2 - 6) / (PITCH_HALF_WIDTH + 0.1);
  const along = height / (xMax - xMin);
  const sign = offSign(hand);
  return (x: number, off: number): Point => [width / 2 + sign * off * lateral, (x - xMin) * along];
}

/** Side-on: the bowler on the left, the striker's stumps on the right, height exaggerated. */
export function sideProjector(width: number, height: number, xMin = -0.6, xMax = 20.9, zMax = 2.8) {
  const along = width / (xMax - xMin);
  const up = (height - 14) / zMax;
  return (x: number, z: number): Point => [(xMax - x) * along, height - 10 - z * up];
}

/**
 * Front-on at the striker's stumps, from the bowler's end. True proportions by
 * default; `stretch` fills the width, widening the line corridors for a
 * control while heights keep their own scale.
 */
export function stumpsProjector(hand: Handedness, width: number, height: number, offMin = -0.45, offMax = 1, zMax = 1.6, stretch = false) {
  const sign = offSign(hand);
  const up = (height - 16) / zMax;
  const across = stretch ? width / (offMax - offMin) : Math.min(width / (offMax - offMin), up);
  const zScale = stretch ? up : across;
  const centre = width / 2 - sign * ((offMax + offMin) / 2) * across;
  return (off: number, z: number): Point => [centre + sign * off * across, height - 12 - z * zScale];
}

/**
 * Perspective camera high behind the bowler's arm, looking down the pitch
 * like the broadcast ball-tracking view. Returns null behind the camera.
 */
export function behindBowlerProjector(hand: Handedness, width: number, height: number) {
  const camera = { x: 45, z: 9 };
  const target = { x: 0, z: 0.3 };
  const theta = Math.atan2(camera.z - target.z, camera.x - target.x);
  const [cos, sin] = [Math.cos(theta), Math.sin(theta)];
  const focal = 7 * width;
  const sign = offSign(hand);
  return (x: number, off: number, z: number): Point | null => {
    const dx = x - camera.x;
    const dz = z - camera.z;
    const depth = -dx * cos - dz * sin;
    if (depth < 1) return null;
    const up = -dx * sin + dz * cos;
    return [width / 2 + (focal * sign * off) / depth, height * 0.24 - (focal * up) / depth];
  };
}

export type Zone<T> = { item: T; value: number; from: number; to: number };

/** Bands around named values, with boundaries halfway between neighbours. */
export function zones<T>(items: readonly T[], value: (item: T) => number, lo: number, hi: number): Zone<T>[] {
  const sorted = [...items].sort((a, b) => value(a) - value(b));
  return sorted.map((item, index) => {
    const v = value(item);
    const prev = sorted[index - 1];
    const next = sorted[index + 1];
    return {
      item,
      value: v,
      from: prev === undefined ? lo : (value(prev) + v) / 2,
      to: next === undefined ? hi : (value(next) + v) / 2,
    };
  });
}

export function nearest<T>(items: readonly T[], value: (item: T) => number, target: number): T | undefined {
  let best: T | undefined;
  let gap = Infinity;
  for (const item of items) {
    const d = Math.abs(value(item) - target);
    if (d < gap) [best, gap] = [item, d];
  }
  return best;
}

export function polyline(points: Array<Point | null>): string {
  return points.filter((p): p is Point => p !== null).map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
}

/** The path split at the interception: what really happened, then the projection. */
export function splitAtStop(track: BallTrack) {
  const stop = track.stopped?.at.t ?? Infinity;
  const real = track.path.filter((p) => p.t <= stop);
  const projected = track.path.filter((p) => p.t >= stop);
  if (track.stopped) {
    real.push(track.stopped.at);
    projected.unshift(track.stopped.at);
  }
  return { real, projected: track.stopped ? projected : [] };
}

export const verdictText: Record<StumpsVerdict, string> = {
  hitting: "Hitting",
  clipping: "Umpire's call",
  missing: "Missing",
};

export const stumpLineText: Record<StumpLine, string> = {
  outside_off: "Outside off",
  in_line: "In line",
  outside_leg: "Outside leg",
};

const cm = (metres: number) => `${Math.round(Math.abs(metres) * 100)} cm`;

/** An angle the way ball tracking quotes it: two decimals under a degree, one above. */
export const degrees = (deg: number) => `${Math.abs(deg).toFixed(Math.abs(deg) < 1 ? 2 : 1)}°`;

/** Sideways movement as an angle with its distance, e.g. "swung 0.38° away (8 cm)". */
export function movementText(verb: string, metres: number, deg: number): string {
  return `${verb} ${degrees(deg)} ${metres > 0 ? "away" : "in"} (${cm(metres)})`;
}

function movement(verb: string, metres: number, deg: number, air: boolean): string {
  if (Math.abs(metres) < 0.01) return air ? "went straight in the air" : "held its line off the pitch";
  return movementText(verb, metres, deg);
}

/** What the ball did, and how it differed from what the bowler aimed, in a captain's words. */
export function describeDelivery(actual: BallTrack, intended: BallTrack | null, spin: boolean): string[] {
  const lines: string[] = [];
  const air = movement(spin ? "drifted" : "swung", actual.swing, actual.swing_deg, true);
  const pitch = movement(spin ? "turned" : "seamed", actual.deviation, actual.deviation_deg, false);
  lines.push(`${Math.round(actual.speed_kmh)} km/h. ${actual.pitched ? `${capitalise(air)}, ${pitch}.` : "Arrived on the full."}`);
  if (intended) {
    const parts: string[] = [];
    if (actual.pitched && intended.pitched) {
      const d = actual.pitched.x - intended.pitched.x;
      if (Math.abs(d) >= 0.1) parts.push(`${Math.abs(d).toFixed(1)} m ${d > 0 ? "shorter" : "fuller"}`);
    } else if (!actual.pitched && intended.pitched) parts.push("a full toss");
    if (actual.stumps && intended.stumps) {
      const d = actual.stumps.off - intended.stumps.off;
      if (Math.abs(d) >= 0.02) parts.push(`${cm(d)} further ${d > 0 ? "to the off side" : "to the leg side"}`);
    }
    lines.push(parts.length ? `Against the plan: ${parts.join(", ")}.` : "Landed where it was aimed.");
  }
  if (actual.stumps) {
    const s = actual.stumps;
    const where = s.verdict !== "missing" ? (s.projected ? "Was going on to hit the stumps" : "On target for the stumps") : s.z > STUMP_HEIGHT ? "Passing over the stumps" : s.off > 0 ? "Passing outside off" : "Passing down the leg side";
    lines.push(`${where}${s.verdict === "clipping" ? " (clipping)" : ""}.`);
  }
  return lines;
}

function capitalise(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** A ball as it appears in an over-by-over comparison: its number in the over (1-based, extras included). */
export type NumberedBall = { delivery: DeliveryEvent; number: number };

function numbered(deliveries: readonly DeliveryEvent[]): NumberedBall[] {
  const counts = new Map<number, number>();
  return deliveries.map((delivery) => {
    const n = (counts.get(delivery.record.over) ?? 0) + 1;
    counts.set(delivery.record.over, n);
    return { delivery, number: n };
  });
}

/** Every delivery of one over, in order. */
export function ballsOfOver(deliveries: readonly DeliveryEvent[], innings: number, over: number): NumberedBall[] {
  return numbered(deliveries.filter((d) => d.record.innings === innings && d.record.over === over));
}

/** A bowler's current spell this innings: their latest over and every over they bowled before it without a break. */
export function spellBalls(deliveries: readonly DeliveryEvent[], innings: number, bowler: number): NumberedBall[] {
  const mine = deliveries.filter((d) => d.record.innings === innings && d.record.bowler === bowler);
  const overs = [...new Set(mine.map((d) => d.record.over))].sort((a, b) => b - a);
  let first = overs[0];
  for (const over of overs.slice(1)) {
    if (first === undefined || first - over !== 2) break;
    first = over;
  }
  return first === undefined ? [] : numbered(mine.filter((d) => d.record.over >= first));
}

/** How a planned ball compares with one already bowled, in a captain's words. */
export function comparePlan(plan: BallTrack, bowled: BallTrack, name: string): string {
  const parts: string[] = [];
  if (plan.pitched && bowled.pitched) {
    const d = plan.pitched.x - bowled.pitched.x;
    if (Math.abs(d) >= 0.1) parts.push(`pitches ${Math.abs(d).toFixed(1)} m ${d > 0 ? "shorter" : "fuller"}`);
  } else if (plan.pitched && !bowled.pitched) parts.push("pitches, where that one was a full toss");
  if (plan.stumps && bowled.stumps) {
    const d = plan.stumps.off - bowled.stumps.off;
    if (Math.abs(d) >= 0.02) parts.push(`passes the stumps ${cm(d)} ${d > 0 ? "wider of off" : "further to leg"}`);
  }
  return parts.length ? `This plan against ${name}: ${parts.join(", ")}.` : `This plan follows ${name}'s line and length.`;
}

const OTHER_SIDE: Record<StumpLine, StumpLine> = { outside_off: "outside_leg", in_line: "in_line", outside_leg: "outside_off" };

/**
 * A track bowled to a batter of hand `from`, expressed in the frame of a batter
 * of hand `to`, so balls to left- and right-handers can share one drawing on
 * the same physical pitch. The ball itself is unchanged.
 */
export function trackForHand(track: BallTrack, from: Handedness, to: Handedness): BallTrack {
  if (from === to) return track;
  const m = (p: TrackPoint): TrackPoint => ({ ...p, off: -p.off });
  return {
    ...track,
    release: m(track.release),
    pitched: track.pitched && m(track.pitched),
    pitched_line: track.pitched_line && OTHER_SIDE[track.pitched_line],
    swing: -track.swing,
    deviation: -track.deviation,
    swing_deg: -track.swing_deg,
    deviation_deg: -track.deviation_deg,
    swing_curvature: -track.swing_curvature,
    path: track.path.map(m),
    stopped: track.stopped && { ...track.stopped, at: m(track.stopped.at), line: OTHER_SIDE[track.stopped.line] },
    stumps: track.stumps && { ...track.stumps, off: -track.stumps.off },
  };
}
