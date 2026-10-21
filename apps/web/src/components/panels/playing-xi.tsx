"use client";

import { useState } from "react";
import type { DragEvent } from "react";
import type { Catalog } from "@cricket-sim/engine";

type CatalogTeam = Catalog["teams"][number];
type CatalogPlayer = CatalogTeam["players"][number];

type PlayingXiProps = {
  teams: CatalogTeam[];
  lineups: Record<string, string[]>;
  onLineupChange: (short: string, lineup: string[]) => void;
};

type Drag = { short: string; name: string; from: "xi" | "reserve" };
type DropTarget = { short: string; zone: "xi"; index: number } | { short: string; zone: "reserve" };

/**
 * Puts `name` into batting slot `index`, moving it if it is already in the XI.
 * A reserve dropped on a full XI replaces the player in that slot, so the
 * order of the remaining players is preserved.
 */
export function placePlayer(lineup: string[], name: string, index: number): string[] {
  const from = lineup.indexOf(name);
  if (from >= 0) {
    const next = lineup.filter((player) => player !== name);
    next.splice(Math.min(index, next.length), 0, name);
    return next;
  }
  if (lineup.length >= 11) {
    if (index >= lineup.length) return lineup;
    return lineup.map((player, slot) => (slot === index ? name : player));
  }
  const next = [...lineup];
  next.splice(Math.min(index, next.length), 0, name);
  return next;
}

function battingStyle(style: string) {
  return style.split("_").map((word) => word[0]!.toUpperCase() + word.slice(1)).join(" ");
}

function PlayerSummary({ player }: { player: CatalogPlayer }) {
  return <>
    <span className="xi-player-main"><strong>{player.name}</strong><small>{player.keeper ? "Wicketkeeper" : battingStyle(player.batting)} · {player.bats === "Right" ? "RHB" : "LHB"}{player.overseas ? " · OS" : ""}</small></span>
    <span className="xi-ratings">{([["BAT", player.batting_tier], ["BWL", player.bowling?.tier], ["FLD", player.fielding_tier]] as const).map(([label, value]) => <span key={label} className="xi-rating"><span>{label}</span>{value ? <meter min={0} max={100} value={value} aria-label={`${player.name} ${label} tier ${Math.round(value)} out of 100`} /> : <span className="xi-na" aria-label={`${label} not applicable`}>—</span>}</span>)}</span>
  </>;
}

export function PlayingXi({ teams, lineups, onLineupChange }: PlayingXiProps) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const [target, setTarget] = useState<DropTarget | null>(null);

  function startDrag(event: DragEvent, next: Drag) {
    event.dataTransfer.setData("text/plain", next.name);
    event.dataTransfer.effectAllowed = "move";
    setDrag(next);
  }
  function endDrag() {
    setDrag(null);
    setTarget(null);
  }
  function hover(event: DragEvent, next: DropTarget) {
    if (!drag || drag.short !== next.short) return;
    event.preventDefault();
    event.stopPropagation();
    event.dataTransfer.dropEffect = "move";
    if (target?.short !== next.short || target.zone !== next.zone || (next.zone === "xi" && target.zone === "xi" && target.index !== next.index)) setTarget(next);
  }
  function drop(event: DragEvent, lineup: string[], next: DropTarget) {
    event.preventDefault();
    event.stopPropagation();
    if (drag && drag.short === next.short) {
      if (next.zone === "xi") onLineupChange(next.short, placePlayer(lineup, drag.name, next.index));
      else if (drag.from === "xi") onLineupChange(next.short, lineup.filter((player) => player !== drag.name));
    }
    endDrag();
  }

  return <div className="lineup-selectors xi-selectors">
    {teams.map((team) => {
      const short = team.short;
      const players = [...team.players, ...team.reserves];
      const lineup = lineups[short] ?? team.players.map((player) => player.name);
      const starting = lineup.map((name) => players.find((player) => player.name === name)).filter((player) => player !== undefined);
      const reserves = players.filter((player) => !lineup.includes(player.name));
      const full = lineup.length >= 11;
      const draggingHere = drag?.short === short;
      const xiTarget = target?.short === short && target.zone === "xi" ? target.index : null;
      const reserveTarget = target?.short === short && target.zone === "reserve";
      return <fieldset className="lineup-picker" key={short}>
        <legend><span className="lineup-team-name">{team.name}</span><span className="lineup-count">{lineup.length}<small> / 11</small></span></legend>
        <p className="lineup-caption">PLAYING XI · BATTING ORDER · DRAG TO REORDER</p>
        <ol
          className={`xi-player-list${draggingHere ? " is-drop-zone" : ""}${xiTarget === starting.length ? " drop-at-end" : ""}`}
          aria-label={`${team.name} playing XI and batting order`}
          onDragOver={(event) => hover(event, { short, zone: "xi", index: starting.length })}
          onDrop={(event) => drop(event, lineup, { short, zone: "xi", index: starting.length })}
        >
          {starting.map((player, index) => {
            const swap = xiTarget === index && drag?.from === "reserve" && full;
            const below = drag?.from === "xi" && lineup.indexOf(drag.name) < index;
            const className = [drag?.name === player.name && draggingHere ? "is-dragging" : "", xiTarget === index ? (swap ? "drop-swap" : below ? "drop-after" : "drop-before") : ""].filter(Boolean).join(" ");
            return <li
              key={player.name}
              className={className || undefined}
              draggable
              onDragStart={(event) => startDrag(event, { short, name: player.name, from: "xi" })}
              onDragEnd={endDrag}
              onDragOver={(event) => hover(event, { short, zone: "xi", index })}
              onDrop={(event) => drop(event, lineup, { short, zone: "xi", index })}
            >
              <span className="lineup-player-number">{String(index + 1).padStart(2, "0")}</span>
              <PlayerSummary player={player} />
              <span className="xi-order-controls"><button type="button" aria-label={`Move ${player.name} up in batting order`} disabled={index === 0} onClick={() => onLineupChange(short, placePlayer(lineup, player.name, index - 1))}>↑</button><button type="button" aria-label={`Move ${player.name} down in batting order`} disabled={index === starting.length - 1} onClick={() => onLineupChange(short, placePlayer(lineup, player.name, index + 1))}>↓</button></span>
              <button type="button" className="xi-remove" aria-label={`Remove ${player.name} from playing XI`} onClick={() => onLineupChange(short, lineup.filter((name) => name !== player.name))}>×</button>
              {swap && <span className="xi-swap-label" aria-hidden="true">SWAP IN</span>}
            </li>;
          })}
          {Array.from({ length: Math.max(0, 11 - starting.length) }, (_, slot) => <li key={`open-${slot}`} className="xi-open-slot" aria-hidden="true">
            <span className="lineup-player-number">{String(starting.length + slot + 1).padStart(2, "0")}</span>
            <span>Drag a reserve here</span>
          </li>)}
        </ol>
        <section
          className={`xi-reserves${reserveTarget && drag?.from === "xi" ? " drop-remove" : ""}`}
          aria-label={`${team.name} squad reserves`}
          onDragOver={(event) => hover(event, { short, zone: "reserve" })}
          onDrop={(event) => drop(event, lineup, { short, zone: "reserve" })}
        >
          <p className="lineup-caption xi-reserves-caption"><span>SQUAD RESERVES · {reserves.length}</span><span>{full ? "DROP ON A PLAYER TO SWAP" : "DRAG INTO THE XI OR ADD"}</span></p>
          <ul className="xi-player-list xi-reserve-list">
            {reserves.map((player) => <li
              key={player.name}
              className={drag?.name === player.name && draggingHere ? "is-dragging" : undefined}
              draggable
              onDragStart={(event) => startDrag(event, { short, name: player.name, from: "reserve" })}
              onDragEnd={endDrag}
            >
              <span className="lineup-player-number" aria-hidden="true">··</span>
              <PlayerSummary player={player} />
              <button type="button" className="xi-add" disabled={full} aria-label={`Add ${player.name} to playing XI`} onClick={() => onLineupChange(short, [...lineup, player.name])}>＋</button>
            </li>)}
          </ul>
        </section>
      </fieldset>;
    })}
  </div>;
}
