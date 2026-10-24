import type {
  DeliveryEvent,
  Player,
  Timeline,
  Vec2,
  VenueView,
} from "@cricket-sim/engine";
import type { BoundaryMark } from "@/game/ground-geometry";
import { ballAt, batterAt, fielderAt, throwAt } from "@/game/timeline";

export type GroundCamera = {
  width: number;
  height: number;
  scale: number;
  /** Turned 180°, so end A is at the top. */
  flipped: boolean;
  /** Ground frame → canvas pixels. */
  point(spot: Vec2): Vec2;
  /** Canvas pixels → ground frame. */
  ground(pixel: Vec2): Vec2;
};

/**
 * Fits the ground to the canvas with end B at the top, or turned 180° with
 * `flipped` so the bowler's end can always be at the bottom. A rotation, not a
 * mirror: the off and leg sides stay true.
 */
export function groundCamera(
  venue: VenueView,
  width: number,
  height: number,
  flipped = false,
): GroundCamera {
  const extentX =
    Math.max(...venue.boundary.map((point) => Math.abs(point.x)), 1) + 12;
  const extentY =
    Math.max(...venue.boundary.map((point) => Math.abs(point.y)), 1) + 12;
  const scale = Math.min(width / (extentY * 2), height / (extentX * 2));
  const turn = flipped ? -1 : 1;
  return {
    width,
    height,
    scale,
    flipped,
    point: ({ x, y }) => ({
      x: width / 2 - turn * y * scale,
      y: height / 2 - turn * x * scale,
    }),
    ground: ({ x, y }) => ({
      x: (height / 2 - y) / (turn * scale),
      y: (width / 2 - x) / (turn * scale),
    }),
  };
}

function line(context: CanvasRenderingContext2D, from: Vec2, to: Vec2): void {
  context.beginPath();
  context.moveTo(from.x, from.y);
  context.lineTo(to.x, to.y);
  context.stroke();
}

function circle(
  context: CanvasRenderingContext2D,
  point: Vec2,
  radius: number,
): void {
  context.beginPath();
  context.arc(point.x, point.y, radius, 0, Math.PI * 2);
}

export function drawStaticGround(
  context: CanvasRenderingContext2D,
  venue: VenueView,
  camera: GroundCamera,
): void {
  const { width, height, scale, point } = camera;
  context.clearRect(0, 0, width, height);
  context.fillStyle = "#0a1426";
  context.fillRect(0, 0, width, height);
  context.beginPath();
  venue.boundary.forEach((spot, index) => {
    const p = point(spot);
    if (index === 0) context.moveTo(p.x, p.y);
    else context.lineTo(p.x, p.y);
  });
  context.closePath();
  context.fillStyle = "#28503a";
  context.fill();
  context.save();
  context.clip();
  context.fillStyle = "#ffffff04";
  const stripe = 10 * scale;
  for (let y = 0; y < height; y += stripe * 2)
    context.fillRect(0, y, width, stripe);
  context.restore();
  context.strokeStyle = "#bdcca8";
  context.lineWidth = 1.5;
  context.stroke();

  // Two semicircles centred on the stumps, joined by straight sides.
  const half = venue.pitch_length / 2;
  const radius = venue.inner_circle_radius * scale;
  const endA = point({ x: -half, y: 0 });
  const endB = point({ x: half, y: 0 });
  // Each semicircle bulges away from the pitch, whichever way up it is drawn.
  const [upper, lower] = endA.y < endB.y ? [endA, endB] : [endB, endA];
  context.beginPath();
  context.moveTo(upper.x - radius, upper.y);
  context.arc(upper.x, upper.y, radius, Math.PI, Math.PI * 2);
  context.lineTo(lower.x + radius, lower.y);
  context.arc(lower.x, lower.y, radius, 0, Math.PI);
  context.closePath();
  context.setLineDash([4, 5]);
  context.strokeStyle = "#afc7aa66";
  context.lineWidth = 1;
  context.stroke();
  context.setLineDash([]);

  context.fillStyle = "#a09566";
  context.fillRect(
    width / 2 - scale * 1.52,
    Math.min(endA.y, endB.y) - scale,
    scale * 3.04,
    (venue.pitch_length + 2) * scale,
  );
  context.strokeStyle = "#e1dfc6";
  context.lineWidth = 1;
  for (const end of [-1, 1]) {
    const stump = end * half;
    const crease = stump - end * venue.popping_crease;
    line(context, point({ x: crease, y: -2.3 }), point({ x: crease, y: 2.3 }));
    line(context, point({ x: stump, y: -1.32 }), point({ x: stump, y: 1.32 }));
    for (const y of [-1.32, 1.32])
      line(
        context,
        point({ x: stump, y }),
        point({ x: crease - end * 1.2, y }),
      );
    const p = point({ x: stump, y: 0 });
    context.fillStyle = "#fff8dd";
    for (const offset of [-2.5, 0, 2.5])
      context.fillRect(p.x + offset - 0.7, p.y - 2, 1.4, 4);
  }
  // The bowler's end is at the bottom (see `bowlerAtBottomFlip`).
  context.fillStyle = "#b0bfaa";
  context.font = '9px "SF Mono", Menlo, Consolas, monospace';
  context.textAlign = "center";
  const [nameA, nameB] = venue.ends;
  const [top, bottom] = camera.flipped ? [nameA, nameB] : [nameB, nameA];
  context.fillText(`${top.toUpperCase()} · STRIKER`, width / 2, 16);
  context.fillText(`${bottom.toUpperCase()} · BOWLER`, width / 2, height - 8);
}

/** Rope distances from the striker's stumps, drawn as spokes with labels at the rope. */
export function drawBoundaryMarks(
  context: CanvasRenderingContext2D,
  marks: readonly BoundaryMark[],
  origin: Vec2,
  camera: GroundCamera,
): void {
  const from = camera.point(origin);
  context.save();
  context.setLineDash([2, 6]);
  context.strokeStyle = "#e6ddae55";
  context.lineWidth = 1;
  for (const mark of marks) line(context, from, camera.point(mark.at));
  context.setLineDash([]);
  context.font = 'bold 10px "SF Mono", Menlo, Consolas, monospace';
  context.textAlign = "center";
  context.textBaseline = "middle";
  for (const mark of marks) {
    const rope = camera.point(mark.at);
    // Pull the label just inside the rope.
    const dx = from.x - rope.x;
    const dy = from.y - rope.y;
    const length = Math.hypot(dx, dy) || 1;
    const at = { x: rope.x + (dx / length) * 18, y: rope.y + (dy / length) * 12 };
    const text = `${Math.round(mark.distance)} m`;
    const width = context.measureText(text).width + 8;
    context.fillStyle = "#111d18d9";
    context.fillRect(at.x - width / 2, at.y - 8, width, 16);
    context.fillStyle = "#f4ecc8";
    context.fillText(text, at.x, at.y + 0.5);
  }
  context.restore();
}

function initials(name: string): string {
  return name
    .split(/[\s-]+/)
    .map((part) => part[0])
    .slice(0, 2)
    .join("");
}

function marker(
  context: CanvasRenderingContext2D,
  p: Vec2,
  label: string,
  kind: "fielder" | "keeper" | "bowler" | "batter",
  active = false,
): void {
  context.fillStyle =
    kind === "batter" ? "#efd5a4" : kind === "bowler" ? "#cfe995" : "#e0e8d9";
  context.strokeStyle = "#15251b";
  context.lineWidth = 2;
  const radius = active ? 9 : 7.5;
  if (kind === "keeper") {
    context.beginPath();
    context.rect(p.x - radius, p.y - radius, radius * 2, radius * 2);
  } else if (kind === "bowler") {
    context.beginPath();
    context.moveTo(p.x, p.y - 10);
    context.lineTo(p.x + 9, p.y + 7);
    context.lineTo(p.x - 9, p.y + 7);
    context.closePath();
  } else circle(context, p, radius);
  context.fill();
  context.stroke();
  if (active) {
    circle(context, p, 12);
    context.strokeStyle = "#efd5a4";
    context.lineWidth = 1;
    context.stroke();
  }
  context.font = 'bold 8px system-ui, -apple-system, "Segoe UI", Roboto, sans-serif';
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.fillStyle = "#142017";
  context.fillText(label, p.x, p.y + (kind === "bowler" ? 1.5 : 0.5));
  context.textBaseline = "alphabetic";
}

function trajectory(
  context: CanvasRenderingContext2D,
  timeline: Timeline,
  time: number,
  camera: GroundCamera,
): void {
  context.beginPath();
  let started = false;
  for (const key of timeline.ball) {
    if (key.t > time) break;
    const p = camera.point(key);
    if (!started) context.moveTo(p.x, p.y);
    else context.lineTo(p.x, p.y);
    started = true;
  }
  const ball = ballAt(timeline, time);
  if (ball && started) {
    const p = camera.point(ball);
    context.lineTo(p.x, p.y);
  }
  context.strokeStyle = "#e6ddae8c";
  context.lineWidth = 1.5;
  context.stroke();
  const thrown = timeline.throw;
  if (thrown && time >= thrown.t0) {
    context.setLineDash([3, 4]);
    context.strokeStyle = "#b7d8ed";
    const to = throwAt(timeline, Math.min(time, thrown.t1)) ?? thrown.to;
    line(context, camera.point(thrown.from), camera.point(to));
    context.setLineDash([]);
  }
}

export function drawDelivery(
  context: CanvasRenderingContext2D,
  delivery: DeliveryEvent,
  time: number,
  camera: GroundCamera,
  players: ReadonlyMap<number, Player>,
): void {
  const { timeline } = delivery;
  const t = Math.min(Math.max(time, 0), timeline.duration);
  trajectory(context, timeline, t, camera);
  for (const bounce of timeline.bounces) {
    if (bounce.t > t) continue;
    const p = camera.point(bounce);
    circle(context, p, t - bounce.t < 0.3 ? 7 : 4);
    context.strokeStyle = "#e9d393";
    context.lineWidth = 1.5;
    context.stroke();
  }
  const contact = timeline.contact;
  if (contact && contact.t <= t) {
    const p = camera.point(contact);
    context.strokeStyle = "#f3b16d";
    context.lineWidth = 1.5;
    line(context, { x: p.x - 4, y: p.y - 4 }, { x: p.x + 4, y: p.y + 4 });
    line(context, { x: p.x - 4, y: p.y + 4 }, { x: p.x + 4, y: p.y - 4 });
  }
  for (const track of timeline.fielders) {
    const player = players.get(track.player);
    const kind =
      track.position === "wicketkeeper"
        ? "keeper"
        : track.position === "bowler"
          ? "bowler"
          : "fielder";
    marker(
      context,
      camera.point(fielderAt(track, t)),
      initials(player?.name ?? String(track.player)),
      kind,
    );
  }
  timeline.batters.forEach((track, index) => {
    marker(
      context,
      camera.point(batterAt(track, t)),
      initials(players.get(track.player)?.name ?? String(track.player)),
      "batter",
      index === 0,
    );
  });
  const ball =
    timeline.throw && t >= timeline.throw.t0
      ? throwAt(timeline, Math.min(t, timeline.throw.t1))
      : ballAt(timeline, t);
  if (ball) {
    const p = camera.point(ball);
    const height = Math.max(0, ball.z) * camera.scale;
    context.fillStyle = "#00000055";
    context.beginPath();
    context.ellipse(
      p.x + height * 0.25,
      p.y + 2,
      Math.max(2, 4 - height * 0.03),
      2,
      0,
      0,
      Math.PI * 2,
    );
    context.fill();
    circle(context, { x: p.x, y: p.y - height * 0.65 }, 3.5);
    context.fillStyle = "#fff7eb";
    context.fill();
    context.strokeStyle = "#e57766";
    context.lineWidth = 1;
    context.stroke();
  }
}
