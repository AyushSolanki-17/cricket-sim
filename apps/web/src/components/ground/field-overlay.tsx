"use client";

import { useState } from "react";
import type { End, FielderPosition, MatchView, Player, Vec2, VenueView } from "@cricket-sim/engine";
import { bowlingEnd, stumpsAt } from "@/game/ground-geometry";
import type { GroundCamera } from "./draw-ground";

export type FieldPeople = {
  striker?: Player;
  nonStriker?: Player;
  bowler?: Player;
  keeper?: Player;
  fielders: Player[];
};

export function fieldPeople(view: MatchView): FieldPeople {
  const live = view.live;
  if (!live) return { fielders: [] };
  const batting = view.teams[live.batting]?.players ?? [];
  const bowling = view.teams[live.bowling]?.players ?? [];
  const find = (players: Player[], id: number | null) => players.find((player) => player.id === id);
  const keeper = bowling.find((player) => player.role === "WicketKeeper");
  return {
    striker: find(batting, live.striker),
    nonStriker: find(batting, live.non_striker),
    bowler: find(bowling, live.bowler),
    keeper,
    fielders: bowling.filter((player) => player.id !== keeper?.id && player.id !== live.bowler),
  };
}

function initials(name: string): string {
  return name
    .split(/[\s-]+/)
    .map((part) => part[0])
    .slice(0, 2)
    .join("");
}

/** Metres a keyboard nudge moves a fielder on screen. */
const NUDGE = 3;

function inside(point: Vec2, polygon: readonly Vec2[]): boolean {
  let result = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
    const a = polygon[i]!;
    const b = polygon[j]!;
    if ((a.y > point.y) !== (b.y > point.y) && point.x < ((b.x - a.x) * (point.y - a.y)) / (b.y - a.y) + a.x) result = !result;
  }
  return result;
}

/** Keep the full marker just inside the rope when a fielder is moved. */
function withinBoundary(point: Vec2, polygon: readonly Vec2[], inset: number): Vec2 {
  if (polygon.length < 3) return point;
  let nearest = polygon[0]!;
  let bestDistance = Number.POSITIVE_INFINITY;
  let edgeIndex = 0;
  for (let i = 0; i < polygon.length; i++) {
    const start = polygon[i]!;
    const end = polygon[(i + 1) % polygon.length]!;
    const dx = end.x - start.x;
    const dy = end.y - start.y;
    const lengthSquared = dx * dx + dy * dy;
    const t = lengthSquared === 0 ? 0 : Math.max(0, Math.min(1, ((point.x - start.x) * dx + (point.y - start.y) * dy) / lengthSquared));
    const candidate = { x: start.x + t * dx, y: start.y + t * dy };
    const distance = (candidate.x - point.x) ** 2 + (candidate.y - point.y) ** 2;
    if (distance < bestDistance) {
      bestDistance = distance;
      nearest = candidate;
      edgeIndex = i;
    }
  }
  if (inside(point, polygon) && bestDistance >= inset * inset) return point;
  const start = polygon[edgeIndex]!;
  const end = polygon[(edgeIndex + 1) % polygon.length]!;
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const orientation = polygon.reduce((sum, p, i) => {
    const next = polygon[(i + 1) % polygon.length]!;
    return sum + p.x * next.y - next.x * p.y;
  }, 0);
  const sign = orientation >= 0 ? 1 : -1;
  const length = Math.hypot(dx, dy) || 1;
  const inward = { x: (-dy / length) * sign, y: (dx / length) * sign };
  let offset = inset;
  for (let attempt = 0; attempt < 8; attempt++, offset /= 2) {
    const candidate = { x: nearest.x + inward.x * offset, y: nearest.y + inward.y * offset };
    if (inside(candidate, polygon)) return candidate;
  }
  return inside(point, polygon) ? point : nearest;
}

/**
 * The field for the next ball, drawn over the ground. The nine placed
 * fielders are where the engine resolves them; the keeper, bowler and batters
 * appear at nominal spots. Unassigned slots use engine roster order so each
 * marker can show the fielder's initials. Position names stay in tooltips and
 * accessible labels; no assigned position name is shown on the marker because
 * the captain can move that player anywhere on the ground. Editable fielders
 * can be dragged or moved with the arrow keys.
 */
export function FieldOverlay({
  camera,
  venue,
  positions,
  players,
  people,
  strikerEnd,
  keeperUp,
  editable,
  onMove,
  label,
}: {
  camera: GroundCamera;
  venue: VenueView;
  positions: readonly FielderPosition[];
  players: ReadonlyMap<number, Player>;
  people: FieldPeople;
  strikerEnd: End;
  keeperUp: boolean;
  editable: boolean;
  onMove?(index: number, ground: Vec2): void;
  label: string;
}) {
  const [drag, setDrag] = useState<{ index: number; at: Vec2; from: readonly FielderPosition[] } | null>(null);
  // A drop shows where it landed until the engine resolves the new field.
  const dragging = drag && drag.from === positions ? drag : null;
  const striker = stumpsAt(strikerEnd, venue.pitch_length);
  const bowlers = stumpsAt(bowlingEnd(strikerEnd), venue.pitch_length);
  const towardsBowler = Math.sign(bowlers.x - striker.x);
  const nominal: Array<{ key: string; at: Vec2; kind: "keeper" | "bowler" | "batter"; who?: Player; title: string }> = [
    { key: "keeper", at: { x: striker.x - towardsBowler * (keeperUp ? 1 : 14), y: 0 }, kind: "keeper", who: people.keeper, title: `Wicketkeeper, standing ${keeperUp ? "up" : "back"}` },
    { key: "bowler", at: { x: bowlers.x + towardsBowler * 3, y: 1.5 }, kind: "bowler", who: people.bowler, title: "Bowler" },
    { key: "striker", at: { x: striker.x + towardsBowler * venue.popping_crease, y: 0.4 }, kind: "batter", who: people.striker, title: "Striker" },
    { key: "non-striker", at: { x: bowlers.x - towardsBowler * venue.popping_crease, y: -1.6 }, kind: "batter", who: people.nonStriker, title: "Non-striker" },
  ];

  const points = positions.map((position, index) => (dragging?.index === index ? dragging.at : camera.point(position.ground)));
  const assignedIds = new Set(positions.flatMap((position) => position.player === null ? [] : [position.player]));
  const pool = people.fielders.filter((player) => player.id !== people.keeper?.id && player.id !== people.bowler?.id && !assignedIds.has(player.id));
  let poolIndex = 0;
  const fieldPlayers = positions.map((position) => {
    const assigned = position.player === null ? undefined : players.get(position.player);
    return assigned ?? pool[poolIndex++];
  });
  const umpireSpots = [
    { key: "bowler-umpire", title: "Bowler's-end umpire", at: { x: bowlers.x + towardsBowler * 1.6, y: 0 } },
    { key: "square-leg-umpire", title: "Square-leg umpire", at: { x: striker.x + towardsBowler * 0.5, y: people.striker?.bats === "Left" ? -13.7 : 13.7 } },
  ];

  function boundedPixel(pixel: Vec2): Vec2 {
    const ground = withinBoundary(camera.ground(pixel), venue.boundary, 10 / camera.scale);
    return camera.point(ground);
  }

  function drop(index: number, pixel: Vec2) {
    const bounded = boundedPixel(pixel);
    setDrag({ index, at: bounded, from: positions });
    onMove?.(index, camera.ground(bounded));
  }
  function pixelOf(event: React.PointerEvent<SVGSVGElement>): Vec2 {
    const box = event.currentTarget.getBoundingClientRect();
    return {
      x: ((event.clientX - box.left) * camera.width) / box.width,
      y: ((event.clientY - box.top) * camera.height) / box.height,
    };
  }

  return (
    <svg
      className={`field-overlay${editable ? " editable" : ""}`}
      viewBox={`0 0 ${camera.width} ${camera.height}`}
      role="group"
      aria-label={label}
      onPointerMove={(event) => dragging && setDrag({ ...dragging, at: boundedPixel(pixelOf(event)) })}
      onPointerUp={(event) => dragging && drop(dragging.index, pixelOf(event))}
      onPointerCancel={() => setDrag(null)}
    >
      {nominal.map((spot) => {
        const p = camera.point(spot.at);
        return (
          <g key={spot.key} className={`field-marker ${spot.kind}`}>
            <title>{`${spot.title}${spot.who ? `: ${spot.who.name}` : ""}`}</title>
            {spot.kind === "keeper" ? (
              <rect x={p.x - 7} y={p.y - 7} width={14} height={14} />
            ) : spot.kind === "bowler" ? (
              <path d={`M ${p.x} ${p.y - 9} L ${p.x + 8} ${p.y + 6} L ${p.x - 8} ${p.y + 6} Z`} />
            ) : (
              <circle cx={p.x} cy={p.y} r={7} />
            )}
            <text x={p.x} y={p.y + 0.5}>{spot.who ? initials(spot.who.name) : ""}</text>
          </g>
        );
      })}
      {umpireSpots.map((spot) => {
        const p = camera.point(spot.at);
        return <g key={spot.key} className="field-marker umpire" role="img" aria-label={spot.title}>
          <title>{spot.title}</title>
          <circle cx={p.x} cy={p.y} r={7} />
          <text x={p.x} y={p.y + 0.5}>U</text>
        </g>;
      })}
      {positions.map((position, index) => {
        const p = points[index]!;
        const who = fieldPlayers[index];
        const name = who?.name ?? "Fielder";
        const labelWidth = Math.min(150, Math.max(48, name.length * 4.8 + 10));
        const labelX = p.x + labelWidth + 22 > camera.width ? p.x - labelWidth - 11 : p.x + 11;
        const labelY = Math.max(9, p.y - 17);
        return (
          <g
            key={`${position.name}-${index}`}
            className={`field-marker fielder${dragging?.index === index ? " dragging" : ""}${position.inside_circle ? "" : " outfield"}`}
            {...(editable
              ? {
                  role: "button",
                  tabIndex: 0,
                  "aria-label": `Move fielder ${name}`,
                  onPointerDown: (event: React.PointerEvent<SVGGElement>) => {
                    event.preventDefault();
                    event.currentTarget.ownerSVGElement?.setPointerCapture(event.pointerId);
                    setDrag({ index, at: p, from: positions });
                  },
                  onKeyDown: (event: React.KeyboardEvent<SVGGElement>) => {
                    const step = NUDGE * camera.scale;
                    const delta = { ArrowUp: [0, -step], ArrowDown: [0, step], ArrowLeft: [-step, 0], ArrowRight: [step, 0] }[event.key];
                    if (!delta) return;
                    event.preventDefault();
                    drop(index, { x: p.x + delta[0]!, y: p.y + delta[1]! });
                  },
                }
              : {})}
          >
            <title>{name}</title>
            <circle cx={p.x} cy={p.y} r={8} />
            {who && <text x={p.x} y={p.y + 0.5}>{initials(who.name)}</text>}
            {who && <g className="fielder-name-tooltip" aria-hidden="true">
              <rect x={labelX} y={labelY - 8} width={labelWidth} height={17} rx={4} />
              <text x={labelX + 5} y={labelY + 0.5}>{name}</text>
            </g>}
          </g>
        );
      })}
    </svg>
  );
}
