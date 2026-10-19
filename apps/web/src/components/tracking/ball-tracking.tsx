"use client";

import { useEffect, useState } from "react";
import type { BallTrack, DeliveryEvent, Handedness, MatchView, TrackPoint } from "@cricket-sim/engine";
import {
  PITCH_HALF_WIDTH,
  PITCH_LENGTH,
  POPPING_CREASE,
  RETURN_CREASE,
  STUMP_HALF_WIDTH,
  STUMP_HEIGHT,
  behindBowlerProjector,
  describeDelivery,
  keeperProjector,
  pitchProjector,
  polyline,
  sideProjector,
  splitAtStop,
  stumpLineText,
  verdictText,
  type Point,
} from "@/game/tracking";

/** `ball` is one of several earlier balls drawn faintly for comparison. */
export type TrackKind = "actual" | "intended" | "plan" | "ball";
/** `tag` labels the pitching point (a ball's number in the over); `tone` is its outcome. */
export type TrackLayer = { track: BallTrack; kind: TrackKind; tag?: string; tone?: string };
export type TrackView = "pitch" | "side" | "behind" | "keeper";

const SPIN_FAMILIES = new Set(["StockSpin", "Quicker", "TopSpinner", "Slider", "WrongUn", "Flipper"]);

export function isSpinFamily(family: string): boolean {
  return SPIN_FAMILIES.has(family);
}
const STUMP_OFFS = [-STUMP_HALF_WIDTH, 0, STUMP_HALF_WIDTH];
/** Slow-motion factor for the replayed ball. */
const SLOW = 3;

export function usePrefersReducedMotion(): boolean {
  const [reduced, setReduced] = useState(false);
  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => setReduced(media.matches);
    sync();
    media.addEventListener("change", sync);
    return () => media.removeEventListener("change", sync);
  }, []);
  return reduced;
}

/** A ball travelling along `points`, timed by the track's own clock. */
function MovingBall({ points, times, r, className }: { points: Point[]; times: number[]; r: number; className: string }) {
  const first = times[0];
  const last = times.at(-1);
  if (points.length < 2 || first === undefined || last === undefined || last <= first) return null;
  const d = `M ${points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" L ")}`;
  const lengths = [0];
  for (let i = 1; i < points.length; i++) {
    const [ax, ay] = points[i - 1]!;
    const [bx, by] = points[i]!;
    lengths.push(lengths[i - 1]! + Math.hypot(bx - ax, by - ay));
  }
  const total = lengths.at(-1)! || 1;
  const keyTimes = times.map((t) => ((t - first) / (last - first)).toFixed(4)).join(";");
  const keyPoints = lengths.map((l) => Math.min(1, l / total).toFixed(4)).join(";");
  return (
    <circle r={r} className={className}>
      <animateMotion dur={`${((last - first) * SLOW).toFixed(2)}s`} path={d} keyTimes={keyTimes} keyPoints={keyPoints} calcMode="linear" fill="freeze" />
    </circle>
  );
}

function pathPoints<T>(points: TrackPoint[], project: (p: TrackPoint) => T | null): T[] {
  return points.map(project).filter((p): p is T => p !== null);
}

/**
 * One track. `labelRelease` writes the release height beside the release
 * point (side-on and keeper's views, where height reads true).
 */
export function TrackOverlay({ layer, project, shadow, animate, labelRelease = false }: { layer: TrackLayer; project: (p: TrackPoint) => Point | null; shadow?: (p: TrackPoint) => Point | null; animate: boolean; labelRelease?: boolean }) {
  const { real, projected } = splitAtStop(layer.track);
  const pitched = layer.track.pitched ? project(layer.track.pitched) : null;
  const stop = layer.track.stopped ? project(layer.track.stopped.at) : null;
  const end = layer.track.stumps && !layer.track.stopped ? project({ t: 0, x: 0, off: layer.track.stumps.off, z: layer.track.stumps.z }) : null;
  const visible = pathPoints(real, project);
  const tagAt = pitched ?? stop ?? end;
  const release = project(layer.track.release);
  const named = labelRelease && (layer.kind === "actual" || layer.kind === "plan");
  return (
    <g className={`track track-${layer.kind}${layer.tone ? ` tone-${layer.tone}` : ""}`}>
      {shadow && <polyline className="track-shadow" points={polyline(real.map(shadow))} />}
      <polyline className="track-line" points={polyline(visible)} />
      {projected.length > 0 && <polyline className="track-projection" points={polyline(projected.map(project))} />}
      {pitched && <circle className="track-pitch" cx={pitched[0]} cy={pitched[1]} r={3.2} />}
      {stop && <circle className="track-stop" cx={stop[0]} cy={stop[1]} r={3.6} />}
      {end && <circle className="track-end" cx={end[0]} cy={end[1]} r={2.6} />}
      {release && <rect className="track-release" x={release[0] - 2.4} y={release[1] - 2.4} width={4.8} height={4.8} transform={`rotate(45 ${release[0]} ${release[1]})`} />}
      {named && release && <text className="track-release-label" x={release[0] + 6} y={release[1] - 5}>release {layer.track.release.z.toFixed(2)} m</text>}
      {layer.tag && tagAt && <text className="track-tag" x={tagAt[0] + 4} y={tagAt[1] - 4}>{layer.tag}</text>}
      {animate && (layer.kind === "actual" || layer.kind === "plan") && <MovingBall points={visible} times={real.filter((p) => project(p) !== null).map((p) => p.t)} r={3.4} className="track-ball" />}
    </g>
  );
}

/** Top-down pitch from behind the bowler: striker's stumps at the top. */
export function PitchSurface({ project, width, height }: { project: (x: number, off: number) => Point; width: number; height: number }) {
  const line = (x1: number, o1: number, x2: number, o2: number, className = "pitch-marking") => {
    const [ax, ay] = project(x1, o1);
    const [bx, by] = project(x2, o2);
    return <line className={className} x1={ax} y1={ay} x2={bx} y2={by} />;
  };
  const [left, top] = project(-0.6, PITCH_HALF_WIDTH);
  const [right, bottom] = project(PITCH_LENGTH + 0.8, -PITCH_HALF_WIDTH);
  return (
    <g>
      <rect className="outfield" x={0} y={0} width={width} height={height} />
      <rect className="pitch-surface" x={Math.min(left, right)} y={top} width={Math.abs(right - left)} height={bottom - top} />
      {[0, PITCH_LENGTH].map((x) => (
        <g key={x}>
          {line(x, RETURN_CREASE, x, -RETURN_CREASE)}
          {line(x === 0 ? POPPING_CREASE : PITCH_LENGTH - POPPING_CREASE, PITCH_HALF_WIDTH, x === 0 ? POPPING_CREASE : PITCH_LENGTH - POPPING_CREASE, -PITCH_HALF_WIDTH)}
          {[RETURN_CREASE, -RETURN_CREASE].map((off) => <g key={off}>{line(x === 0 ? -0.6 : PITCH_LENGTH - POPPING_CREASE, off, x === 0 ? POPPING_CREASE : PITCH_LENGTH + 0.6, off)}</g>)}
          {line(x, STUMP_HALF_WIDTH + 0.02, x, -STUMP_HALF_WIDTH - 0.02, "stumps-top")}
        </g>
      ))}
    </g>
  );
}

function SideSurface({ project, width, height, batterHeight }: { project: (x: number, z: number) => Point; width: number; height: number; batterHeight?: number }) {
  const [x0, ground] = project(PITCH_LENGTH + 0.6, 0);
  const [x1] = project(-0.6, 0);
  const stumps = (x: number) => {
    const [sx, sy] = project(x, STUMP_HEIGHT);
    return <rect className="stumps-side" x={sx - 1.5} y={sy} width={3} height={ground - sy} />;
  };
  return (
    <g>
      <rect className="sky" x={0} y={0} width={width} height={ground} />
      <rect className="pitch-surface" x={x0} y={ground} width={x1 - x0} height={height - ground} />
      {stumps(0)}
      {stumps(PITCH_LENGTH)}
      {batterHeight ? ([
        [0.52 * batterHeight, "waist"],
        [0.8 * batterHeight, "shoulder"],
        [batterHeight, "head"],
      ] as Array<[number, string]>).map(([z, label]) => {
        const [, y] = project(0, z);
        return <g key={label} className={`batter-height batter-height-${label}`}><line className="height-guide" x1={0} y1={y} x2={width} y2={y} /><text className="axis-label" x={width - 4} y={y - 3} textAnchor="end">{label} · {z.toFixed(2)} m</text></g>;
      }) : [1, 2].map((z) => {
        const [, y] = project(0, z);
        return <g key={z}><line className="height-guide" x1={0} y1={y} x2={width} y2={y} /><text className="axis-label" x={width - 4} y={y - 3} textAnchor="end">{z} m</text></g>;
      })}
    </g>
  );
}

function BehindSurface({ project, width, height, batterHeight }: { project: (x: number, off: number, z: number) => Point | null; width: number; height: number; batterHeight?: number }) {
  const quad = (corners: Array<[number, number]>, className: string) => <polygon className={className} points={polyline(corners.map(([x, off]) => project(x, off, 0)))} />;
  const seg = (a: [number, number, number], b: [number, number, number], className = "pitch-marking") => {
    const p = project(...a);
    const q = project(...b);
    return p && q ? <line className={className} x1={p[0]} y1={p[1]} x2={q[0]} y2={q[1]} /> : null;
  };
  const wicket = (x: number) => (
    <g key={x}>
      {STUMP_OFFS.map((off) => <g key={off}>{seg([x, off, 0], [x, off, STUMP_HEIGHT], "stump-3d")}</g>)}
      {seg([x, -STUMP_HALF_WIDTH, STUMP_HEIGHT + 0.01], [x, STUMP_HALF_WIDTH, STUMP_HEIGHT + 0.01], "bail-3d")}
    </g>
  );
  return (
    <g>
      <rect className="outfield" x={0} y={0} width={width} height={height} />
      {quad([[-2, PITCH_HALF_WIDTH], [-2, -PITCH_HALF_WIDTH], [PITCH_LENGTH + 2, -PITCH_HALF_WIDTH], [PITCH_LENGTH + 2, PITCH_HALF_WIDTH]], "pitch-surface")}
      {[0, PITCH_LENGTH].map((x) => (
        <g key={x}>
          {seg([x, RETURN_CREASE, 0], [x, -RETURN_CREASE, 0])}
          {seg([x === 0 ? POPPING_CREASE : PITCH_LENGTH - POPPING_CREASE, PITCH_HALF_WIDTH, 0], [x === 0 ? POPPING_CREASE : PITCH_LENGTH - POPPING_CREASE, -PITCH_HALF_WIDTH, 0])}
          {[RETURN_CREASE, -RETURN_CREASE].map((off) => <g key={off}>{seg([x === 0 ? -1 : PITCH_LENGTH - POPPING_CREASE, off, 0], [x === 0 ? POPPING_CREASE : PITCH_LENGTH + 1, off, 0])}</g>)}
        </g>
      ))}
      {batterHeight && <g aria-hidden="true" className="batter-height-profile">
        {([ [0.52 * batterHeight, "waist"], [0.8 * batterHeight, "shoulder"], [batterHeight, "head"] ] as Array<[number, string]>).map(([z, label]) => {
          const a = project(0, -0.18, z);
          const b = project(0, 0.18, z);
          const tag = project(0, 0.22, z);
          return a && b && tag ? <g key={label} className={`batter-height batter-height-${label}`}><line className="height-guide" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} /><text className="axis-label" x={tag[0] + 3} y={tag[1] - 2}>{label}</text></g> : null;
        })}
      </g>}
      {wicket(PITCH_LENGTH)}
      {wicket(0)}
    </g>
  );
}

/**
 * From behind the striker's stumps, looking at the bowler: the bowler's
 * wicket and crease at the far end with height guides at the popping crease
 * (where the ball is released), so a release point's height and the bounce
 * can be read against them. The striker's own stumps are drawn as outlines so
 * they never hide the ball.
 */
function KeeperSurface({ project, width, height }: { project: (x: number, off: number, z: number) => Point | null; width: number; height: number }) {
  const at = (x: number, off: number, z: number) => project(x, off, z) ?? ([width / 2, height] as Point);
  const quad = (corners: Array<[number, number]>, className: string) => <polygon className={className} points={polyline(corners.map(([x, off]) => at(x, off, 0)))} />;
  const seg = (a: [number, number, number], b: [number, number, number], className = "pitch-marking") => {
    const p = project(...a);
    const q = project(...b);
    return p && q ? <line className={className} x1={p[0]} y1={p[1]} x2={q[0]} y2={q[1]} /> : null;
  };
  const crease = PITCH_LENGTH - POPPING_CREASE;
  const [, horizon] = at(1000, 0, 1.1);
  return (
    <g>
      <rect className="sky" x={0} y={0} width={width} height={horizon} />
      <rect className="outfield" x={0} y={horizon} width={width} height={height - horizon} />
      {quad([[0.4, PITCH_HALF_WIDTH], [0.4, -PITCH_HALF_WIDTH], [PITCH_LENGTH + 2, -PITCH_HALF_WIDTH], [PITCH_LENGTH + 2, PITCH_HALF_WIDTH]], "pitch-surface")}
      {seg([POPPING_CREASE, PITCH_HALF_WIDTH, 0], [POPPING_CREASE, -PITCH_HALF_WIDTH, 0])}
      {seg([crease, PITCH_HALF_WIDTH, 0], [crease, -PITCH_HALF_WIDTH, 0])}
      {seg([PITCH_LENGTH, RETURN_CREASE, 0], [PITCH_LENGTH, -RETURN_CREASE, 0])}
      {[RETURN_CREASE, -RETURN_CREASE].map((off) => <g key={off}>{seg([crease, off, 0], [PITCH_LENGTH + 1, off, 0])}</g>)}
      <g aria-hidden="true" className="release-guides">
        {[1.5, 2, 2.5].map((z) => {
          const a = project(crease, -PITCH_HALF_WIDTH - 0.6, z);
          const b = project(crease, PITCH_HALF_WIDTH + 0.6, z);
          return a && b ? <g key={z}><line className="height-guide" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} /><text className="axis-label" x={Math.min(a[0], b[0]) - 3} y={a[1] + 3} textAnchor="end">{z.toFixed(1)} m</text></g> : null;
        })}
      </g>
      {STUMP_OFFS.map((off) => <g key={off}>{seg([PITCH_LENGTH, off, 0], [PITCH_LENGTH, off, STUMP_HEIGHT], "stump-3d")}</g>)}
      {seg([PITCH_LENGTH, -STUMP_HALF_WIDTH, STUMP_HEIGHT + 0.01], [PITCH_LENGTH, STUMP_HALF_WIDTH, STUMP_HEIGHT + 0.01], "bail-3d")}
      {STUMP_OFFS.map((off) => <g key={`near-${off}`}>{seg([0, off, 0], [0, off, STUMP_HEIGHT], "stump-near")}</g>)}
    </g>
  );
}

const SIZES: Record<TrackView, [number, number]> = { pitch: [170, 340], side: [340, 150], behind: [340, 260], keeper: [340, 260] };
/** Drawing order: earlier balls underneath, then the aim, then what was bowled or planned. */
const DEPTH: Record<TrackKind, number> = { ball: 0, intended: 1, actual: 2, plan: 3 };

/** Ball-tracking drawing of one or more tracks in the engine's delivery frame. */
export function TrackDrawing({ hand, layers, view, animate, label, children, batterHeight }: { hand: Handedness; layers: TrackLayer[]; view: TrackView; animate: boolean; label: string; children?: React.ReactNode; batterHeight?: number }) {
  const [width, height] = SIZES[view];
  let surface: React.ReactNode;
  let project: (p: TrackPoint) => Point | null;
  let shadow: ((p: TrackPoint) => Point | null) | undefined;
  if (view === "pitch") {
    const pitch = pitchProjector(hand, width, height);
    surface = <PitchSurface project={pitch} width={width} height={height} />;
    project = (p) => pitch(p.x, p.off);
  } else if (view === "side") {
    const side = sideProjector(width, height);
    surface = <SideSurface project={side} width={width} height={height} batterHeight={batterHeight} />;
    project = (p) => side(p.x, p.z);
  } else if (view === "keeper") {
    const camera = keeperProjector(hand, width, height);
    surface = <KeeperSurface project={camera} width={width} height={height} />;
    project = (p) => camera(p.x, p.off, p.z);
    shadow = (p) => camera(p.x, p.off, 0);
  } else {
    const camera = behindBowlerProjector(hand, width, height);
    surface = <BehindSurface project={camera} width={width} height={height} batterHeight={batterHeight} />;
    project = (p) => camera(p.x, p.off, p.z);
    shadow = (p) => camera(p.x, p.off, 0);
  }
  // One release label per drawing: the plan's if there is one, else the ball's
  // (they leave the same hand, so two labels would sit on top of each other).
  const named = view === "side" || view === "keeper" ? (layers.find((l) => l.kind === "plan") ?? layers.find((l) => l.kind === "actual")) : undefined;
  return (
    <svg className={`track-drawing track-${view}`} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label}>
      {surface}
      {children}
      {[...layers].sort((a, b) => DEPTH[a.kind] - DEPTH[b.kind]).map((layer) => (
        <TrackOverlay key={`${layer.kind}-${layer.tag ?? ""}-${layer.track.path.length}-${layer.track.release.off}`} layer={layer} project={project} shadow={shadow} animate={animate} labelRelease={layer === named} />
      ))}
    </svg>
  );
}

/** `compact` uses one-word names (with the full name as the tooltip) for tight spaces. */
export function ViewSwitch({ value, onChange, views = ["behind", "keeper", "side", "pitch"], compact = false }: { value: TrackView; onChange(view: TrackView): void; views?: TrackView[]; compact?: boolean }) {
  const names: Record<TrackView, string> = { behind: "Behind the bowler", keeper: "Keeper's view", side: "Side-on", pitch: "Pitch map" };
  const short: Record<TrackView, string> = { behind: "Bowler", keeper: "Keeper", side: "Side", pitch: "Pitch" };
  return (
    <div className="segmented small" role="radiogroup" aria-label="Tracking view">
      {views.map((v) => (
        <button key={v} type="button" role="radio" aria-checked={value === v} aria-label={names[v]} title={names[v]} onClick={() => onChange(v)}>{compact ? short[v] : names[v]}</button>
      ))}
    </div>
  );
}

/** Pitching, impact and wickets, the way a review shows an LBW. */
export function LbwPanel({ track, decision }: { track: BallTrack; decision: string | null }) {
  if (!track.stopped || track.stopped.by === "bat") return null;
  const cells: Array<[string, string, boolean]> = [
    ["Pitching", track.pitched_line ? stumpLineText[track.pitched_line] : "Full toss", track.pitched_line !== "outside_leg"],
    ["Impact", stumpLineText[track.stopped.line], track.stopped.line === "in_line"],
    ["Wickets", track.stumps ? verdictText[track.stumps.verdict] : "Missing", track.stumps?.verdict === "hitting"],
  ];
  return (
    <div className="lbw-panel" aria-label="LBW ball tracking">
      {cells.map(([title, value, good]) => (
        <div key={title} className={`lbw-cell ${good ? "lbw-for" : value === "Umpire's call" ? "lbw-call" : "lbw-against"}`}>
          <span>{title}</span>
          <strong>{value}</strong>
        </div>
      ))}
      {decision && <p className="lbw-decision">{decision}</p>}
    </div>
  );
}

export function TrackLegend({ kinds }: { kinds: TrackKind[] }) {
  const names: Record<TrackKind, string> = { actual: "Bowled", intended: "Aimed", plan: "Planned", ball: "Other balls (numbered)" };
  return (
    <ul className="track-legend">
      {kinds.map((kind) => <li key={kind} className={`legend-${kind}`}>{names[kind]}</li>)}
      <li className="legend-pitch">Pitched</li>
      <li className="legend-projection">Projected</li>
    </ul>
  );
}

export function playerName(view: MatchView, id: number) {
  for (const team of view.teams) {
    const player = team.players.find((candidate) => candidate.id === id);
    if (player) return player;
  }
  return null;
}

/** The umpire's call on a ball that hit the pad or body, or `null` if it didn't. */
export function reviewDecision({ record, tracking }: DeliveryEvent): string | null {
  if (!tracking.actual.stopped || tracking.actual.stopped.by === "bat") return null;
  if (record.adjudication.wicket?.kind === "Lbw") return "Out, leg before wicket.";
  return record.adjudication.reprieve === "Lbw" ? "Out, but reprieved by the rules." : "Not out.";
}

/** The ball-tracking replay of one delivery: bowled vs aimed, with review panels for pad impacts. */
export function BallTracking({ delivery, view, heading = true, initialView = "behind" }: { delivery: DeliveryEvent; view: MatchView; heading?: boolean; initialView?: TrackView }) {
  const [mode, setMode] = useState<TrackView>(initialView);
  const reduced = usePrefersReducedMotion();
  const { record, tracking } = delivery;
  const striker = playerName(view, record.striker);
  const bowler = playerName(view, record.bowler);
  const hand = striker?.bats ?? "Right";
  const spin = isSpinFamily(record.intent.family);
  const decision = reviewDecision(delivery);
  return (
    <div className="ball-tracking">
      {heading && (
        <p className="eyebrow">
          BALL TRACKING · {record.over + 1}.{record.ball} · {bowler?.name ?? "Bowler"} to {striker?.name ?? "batter"} ({hand === "Right" ? "RHB" : "LHB"})
        </p>
      )}
      <p className="tracking-aim">Aimed: {record.intent.label}</p>
      <ViewSwitch value={mode} onChange={setMode} />
      <TrackDrawing
        key={`${record.innings}-${record.seq}-${mode}`}
        hand={hand}
        batterHeight={striker?.physical.height_m}
        view={mode}
        animate={!reduced}
        label={`Ball tracking of delivery ${record.over + 1}.${record.ball}, ${mode} view`}
        layers={[{ track: tracking.intended, kind: "intended" }, { track: tracking.actual, kind: "actual" }]}
      />
      <TrackLegend kinds={["actual", "intended"]} />
      {striker && <p className="tracking-height-note">{striker.name} · {striker.physical.height_m.toFixed(2)} m. Side-on guides mark waist, shoulder and head height; the same ball can reach a different relative height for each batter.</p>}
      <ul className="tracking-summary">
        {describeDelivery(tracking.actual, tracking.intended, spin).map((line) => <li key={line}>{line}</li>)}
      </ul>
      <LbwPanel track={tracking.actual} decision={decision} />
    </div>
  );
}
