"use client";

import { useState } from "react";
import type { End, FielderPosition, Player, Vec2, VenueView } from "@cricket-sim/engine";
import { bowlingEnd, stumpsAt } from "@/game/ground-geometry";
import type { GroundCamera } from "./draw-ground";

export type FieldPeople = {
  striker?: Player;
  nonStriker?: Player;
  bowler?: Player;
  keeper?: Player;
};

function initials(name: string): string {
  return name
    .split(/[\s-]+/)
    .map((part) => part[0])
    .slice(0, 2)
    .join("");
}

/** Metres a keyboard nudge moves a fielder on screen. */
const NUDGE = 3;

type Box = { x: number; y: number; w: number; h: number };
const overlaps = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/**
 * Where to put each fielder's name: on the side away from the bat, and not
 * at all where it would collide with another name or marker (the full name is
 * still in the marker's tooltip and the player list).
 */
function labelSpots(markers: Vec2[], names: string[], from: Vec2): Array<Vec2 | null> {
  const taken: Box[] = markers.map((p) => ({ x: p.x - 9, y: p.y - 9, w: 18, h: 18 }));
  return markers.map((p, index) => {
    const dx = p.x - from.x;
    const dy = p.y - from.y;
    const length = Math.hypot(dx, dy) || 1;
    const at = { x: p.x + (dx / length) * 18, y: p.y + (dy / length) * 15 };
    const w = (names[index]?.length ?? 0) * 4.9 + 4;
    const box = { x: at.x - w / 2, y: at.y - 5, w, h: 10 };
    if (taken.some((other, other_index) => other_index !== index && overlaps(box, other))) return null;
    taken.push(box);
    return at;
  });
}

/**
 * The field set for the next ball, drawn over the ground. The nine placed
 * fielders are where the engine resolves them; the keeper, bowler and batters
 * are shown at their nominal standing spots. Editable fielders can be dragged,
 * or moved with the arrow keys.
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
  const labels = labelSpots(points, positions.map((position) => position.name), camera.point(striker));

  function drop(index: number, pixel: Vec2) {
    setDrag({ index, at: pixel, from: positions });
    onMove?.(index, camera.ground(pixel));
  }
  function pixelOf(event: React.PointerEvent<SVGSVGElement>): Vec2 {
    const box = event.currentTarget.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  return (
    <svg
      className={`field-overlay${editable ? " editable" : ""}`}
      viewBox={`0 0 ${camera.width} ${camera.height}`}
      role="group"
      aria-label={label}
      onPointerMove={(event) => dragging && setDrag({ ...dragging, at: pixelOf(event) })}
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
      {positions.map((position, index) => {
        const p = points[index]!;
        const who = position.player === null ? undefined : players.get(position.player);
        const name = `${position.name}${who ? `, ${who.name}` : ""}`;
        return (
          <g
            key={`${position.name}-${index}`}
            className={`field-marker fielder${dragging?.index === index ? " dragging" : ""}${position.inside_circle ? "" : " outfield"}`}
            {...(editable
              ? {
                  role: "button",
                  tabIndex: 0,
                  "aria-label": `Move ${name}`,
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
            <text x={p.x} y={p.y + 0.5}>{who ? initials(who.name) : position.name.slice(0, 2)}</text>
            {labels[index] && <text className="field-name" x={labels[index].x} y={labels[index].y}>{position.name}</text>}
          </g>
        );
      })}
    </svg>
  );
}
