import type { BallTrack, Handedness, StumpLine, StumpsVerdict } from "@cricket-sim/engine";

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

function movement(verb: string, metres: number, air: boolean): string {
  if (Math.abs(metres) < 0.01) return air ? "went straight in the air" : "held its line off the pitch";
  return `${verb} ${cm(metres)} ${metres > 0 ? "away" : "in"}`;
}

/** What the ball did, and how it differed from what the bowler aimed, in a captain's words. */
export function describeDelivery(actual: BallTrack, intended: BallTrack | null, spin: boolean): string[] {
  const lines: string[] = [];
  const air = movement(spin ? "drifted" : "swung", actual.swing, true);
  const pitch = movement(spin ? "turned" : "seamed", actual.deviation, false);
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
