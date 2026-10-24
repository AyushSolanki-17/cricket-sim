import type { End, GroundSpec, Vec2 } from "@cricket-sim/engine";

/** Display names of end A and end B, as the engine names them when a ground has none. */
export function groundEnds(ground: Pick<GroundSpec, "end_a" | "end_b"> | undefined): [string, string] {
  return [ground?.end_a ?? "End A", ground?.end_b ?? "End B"];
}

/** The end the bowler runs in from: always opposite the striker. */
export function bowlingEnd(strikerEnd: End): End {
  return strikerEnd === "A" ? "B" : "A";
}

/**
 * Whether the ground is drawn turned 180° so the bowler's end is at the
 * bottom. The ground frame has `+x` towards end B, which is drawn at the top.
 */
export function bowlerAtBottomFlip(strikerEnd: End): boolean {
  return bowlingEnd(strikerEnd) === "B";
}

/** Ground-frame position of the stumps at `end`. */
export function stumpsAt(end: End, pitchLength: number): Vec2 {
  return { x: ((end === "B" ? 1 : -1) * pitchLength) / 2, y: 0 };
}

/** Distance from `origin` along the unit direction `dir` to the rope polygon, or null if it is never crossed. */
export function ropeDistance(boundary: readonly Vec2[], origin: Vec2, dir: Vec2): number | null {
  let best: number | null = null;
  for (let i = 0; i < boundary.length; i++) {
    const a = boundary[i]!;
    const b = boundary[(i + 1) % boundary.length]!;
    const ex = b.x - a.x;
    const ey = b.y - a.y;
    const denom = dir.x * ey - dir.y * ex;
    if (Math.abs(denom) < 1e-12) continue;
    const ox = a.x - origin.x;
    const oy = a.y - origin.y;
    const t = (ox * ey - oy * ex) / denom;
    const u = (ox * dir.y - oy * dir.x) / denom;
    if (t > 0 && u >= 0 && u <= 1 && (best === null || t < best)) best = t;
  }
  return best;
}

export type BoundaryMark = {
  /** Degrees from straight down the ground, measured anticlockwise in the ground frame. */
  angle: number;
  distance: number;
  at: Vec2;
};

/** Rope distances from the striker's stumps every 45°, starting straight down the ground. */
export function boundaryMarks(boundary: readonly Vec2[], strikerEnd: End, pitchLength: number): BoundaryMark[] {
  const origin = stumpsAt(strikerEnd, pitchLength);
  const straight = strikerEnd === "A" ? 0 : Math.PI;
  const marks: BoundaryMark[] = [];
  for (let step = 0; step < 8; step++) {
    const angle = step * 45;
    const radians = straight + (angle * Math.PI) / 180;
    const dir = { x: Math.cos(radians), y: Math.sin(radians) };
    const distance = ropeDistance(boundary, origin, dir);
    if (distance === null) continue;
    marks.push({ angle, distance, at: { x: origin.x + dir.x * distance, y: origin.y + dir.y * distance } });
  }
  return marks;
}
