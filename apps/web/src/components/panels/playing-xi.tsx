"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import type { DragEvent, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { Catalog } from "@cricket-sim/engine";

type CatalogTeam = Catalog["teams"][number];
type CatalogPlayer = CatalogTeam["players"][number];

type PlayingXiProps = {
  teams: CatalogTeam[];
  lineups: Record<string, string[]>;
  keepers: Record<string, string>;
  captains: Record<string, string>;
  onLineupChange: (short: string, lineup: string[]) => void;
  onKeeperChange: (short: string, name: string) => void;
  onCaptainChange: (short: string, name: string) => void;
  /** Named substitutes (the IPL team sheet). Leave out where the rules have none. */
  substitutes?: Record<string, string[]>;
  maxSubstitutes?: number;
  onSubstitutesChange?: (short: string, names: string[]) => void;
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

/**
 * Who holds a role (captain or wicketkeeper) after the XI changes. The holder keeps it while
 * still selected; a newcomer who takes the holder's batting slot inherits it; otherwise the
 * role falls back.
 */
export function inheritRole(previous: string[], next: string[], holder: string, fallback: (lineup: string[]) => string): string {
  if (next.includes(holder)) return holder;
  const slot = previous.indexOf(holder);
  const replacement = slot >= 0 ? next[slot] : undefined;
  if (replacement !== undefined && !previous.includes(replacement)) return replacement;
  return fallback(next);
}

type RoleMenu = { short: string; name: string; x: number; y: number };

/** Captain and wicketkeeper choices for one player, opened by right-click or the row's ⋯ button. */
function RoleMenuPopup({ menu, captain, keeper, onCaptain, onKeeper, onRemove, onClose }: {
  menu: RoleMenu;
  captain: boolean;
  keeper: boolean;
  onCaptain(): void;
  onKeeper(): void;
  onRemove(): void;
  onClose(): void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
    function outside(event: PointerEvent) {
      const target = event.target as Element;
      // The ⋯ button that opened the menu toggles it itself.
      if (!ref.current?.contains(target) && !target.closest?.(".xi-more[aria-expanded='true']")) onClose();
    }
    window.addEventListener("pointerdown", outside);
    window.addEventListener("resize", onClose);
    window.addEventListener("scroll", onClose, true);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("resize", onClose);
      window.removeEventListener("scroll", onClose, true);
    };
  }, [onClose]);
  function keyboard(event: ReactKeyboardEvent) {
    const items = [...(ref.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(index + step + items.length) % items.length]?.focus();
    }
  }
  // Keep the menu inside the viewport.
  const left = Math.min(menu.x, window.innerWidth - 200);
  const top = Math.min(menu.y, window.innerHeight - 150);
  function choose(action: () => void) {
    action();
    onClose();
  }
  return <div ref={ref} className="xi-role-menu" role="menu" aria-label={`${menu.name} options`} style={{ left, top }} onKeyDown={keyboard} onContextMenu={(event) => event.preventDefault()}>
    <p className="xi-role-menu-title" aria-hidden="true">{menu.name}</p>
    <button type="button" role="menuitemradio" aria-checked={captain} disabled={captain} onClick={() => choose(onCaptain)}>
      <span className="xi-role-badge captain" aria-hidden="true">C</span>{captain ? "Captain" : "Make captain"}
    </button>
    <button type="button" role="menuitemradio" aria-checked={keeper} disabled={keeper} onClick={() => choose(onKeeper)}>
      <span className="xi-role-badge keeper" aria-hidden="true">WK</span>{keeper ? "Wicketkeeper" : "Make wicketkeeper"}
    </button>
    <hr />
    <button type="button" role="menuitem" onClick={() => choose(onRemove)}>Remove from XI</button>
  </div>;
}

function battingStyle(style: string) {
  return style.split("_").map((word) => word[0]!.toUpperCase() + word.slice(1)).join(" ");
}

function PlayerSummary({ player, keeper, captain }: {
  player: CatalogPlayer;
  keeper?: boolean;
  captain?: boolean;
}) {
  return <>
    <span className="xi-player-main">
      <span className="xi-player-name">
        <strong>{player.name}</strong>
        {captain && <span className="xi-role-badge captain" title="Captain"><span aria-hidden="true">C</span><span className="sr-only">(captain)</span></span>}
        {keeper && <span className="xi-role-badge keeper" title="Wicketkeeper"><span aria-hidden="true">WK</span><span className="sr-only">(wicketkeeper)</span></span>}
      </span>
      <small>{keeper === undefined ? (player.keeper ? "Wicketkeeper" : battingStyle(player.batting)) : battingStyle(player.batting)} · {player.bats === "Right" ? "RHB" : "LHB"}{player.overseas ? " · OS" : ""}</small>
    </span>
    <span className="xi-ratings">{([["BAT", player.batting_tier], ["BWL", player.bowling?.tier], ["FLD", player.fielding_tier]] as const).map(([label, value]) => <span key={label} className="xi-rating"><span>{label}</span>{value ? <meter min={0} max={100} value={value} aria-label={`${player.name} ${label} tier ${Math.round(value)} out of 100`} /> : <span className="xi-na" aria-label={`${label} not applicable`}>—</span>}</span>)}</span>
  </>;
}

export function PlayingXi({ teams, lineups, keepers, captains, onLineupChange, onKeeperChange, onCaptainChange, substitutes, maxSubstitutes = 0, onSubstitutesChange }: PlayingXiProps) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const [target, setTarget] = useState<DropTarget | null>(null);
  const [menu, setMenu] = useState<RoleMenu | null>(null);
  const menuTrigger = useRef<HTMLButtonElement | null>(null);
  const closeMenu = useCallback(() => {
    setMenu(null);
    menuTrigger.current?.focus();
    menuTrigger.current = null;
  }, []);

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
      const subs = substitutes?.[short] ?? [];
      const named = subs.map((name) => players.find((player) => player.name === name)).filter((player) => player !== undefined);
      const reserves = players.filter((player) => !lineup.includes(player.name) && !subs.includes(player.name));
      const full = lineup.length >= 11;
      const benchFull = subs.length >= maxSubstitutes;
      const draggingHere = drag?.short === short;
      const xiTarget = target?.short === short && target.zone === "xi" ? target.index : null;
      const reserveTarget = target?.short === short && target.zone === "reserve";
      return <fieldset className="lineup-picker" key={short}>
        <legend><span className="lineup-team-name">{team.name}</span><span className="lineup-count">{lineup.length}<small> / 11 · {starting.filter((player) => player.overseas).length} OS</small></span></legend>
        <p className="lineup-caption">PLAYING XI · BATTING ORDER · DRAG TO REORDER · RIGHT-CLICK FOR C / WK</p>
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
              onContextMenu={(event) => {
                event.preventDefault();
                menuTrigger.current = null;
                setMenu({ short, name: player.name, x: event.clientX, y: event.clientY });
              }}
            >
              <span className="lineup-player-number">{String(index + 1).padStart(2, "0")}</span>
              <PlayerSummary player={player} keeper={keepers[short] === player.name} captain={captains[short] === player.name} />
              <span className="xi-order-controls"><button type="button" aria-label={`Move ${player.name} up in batting order`} disabled={index === 0} onClick={() => onLineupChange(short, placePlayer(lineup, player.name, index - 1))}>↑</button><button type="button" aria-label={`Move ${player.name} down in batting order`} disabled={index === starting.length - 1} onClick={() => onLineupChange(short, placePlayer(lineup, player.name, index + 1))}>↓</button></span>
              <button
                type="button"
                className="xi-more"
                aria-haspopup="menu"
                aria-expanded={menu?.short === short && menu.name === player.name}
                aria-label={`${player.name} options: captain, wicketkeeper`}
                onClick={(event) => {
                  if (menu?.short === short && menu.name === player.name) return closeMenu();
                  const box = event.currentTarget.getBoundingClientRect();
                  menuTrigger.current = event.currentTarget;
                  setMenu({ short, name: player.name, x: box.right - 180, y: box.bottom + 4 });
                }}
              >⋯</button>
              <button type="button" className="xi-remove" aria-label={`Remove ${player.name} from playing XI`} onClick={() => onLineupChange(short, lineup.filter((name) => name !== player.name))}>×</button>
              {swap && <span className="xi-swap-label" aria-hidden="true">SWAP IN</span>}
            </li>;
          })}
          {Array.from({ length: Math.max(0, 11 - starting.length) }, (_, slot) => <li key={`open-${slot}`} className="xi-open-slot" aria-hidden="true">
            <span className="lineup-player-number">{String(starting.length + slot + 1).padStart(2, "0")}</span>
            <span>Drag a reserve here</span>
          </li>)}
        </ol>
        {substitutes && <section className="xi-substitutes" aria-label={`${team.name} named substitutes`}>
          <p className="lineup-caption"><span>SUBSTITUTES · {subs.length} / {maxSubstitutes}</span><span>ONE MAY COME ON AS THE IMPACT PLAYER</span></p>
          <ul className="xi-player-list xi-substitute-list">
            {named.map((player) => <li key={player.name}>
              <span className="lineup-player-number" aria-hidden="true">S</span>
              <PlayerSummary player={player} />
              <button type="button" className="xi-remove" aria-label={`Remove ${player.name} from the substitutes`} onClick={() => onSubstitutesChange?.(short, subs.filter((name) => name !== player.name))}>×</button>
            </li>)}
            {Array.from({ length: Math.max(0, maxSubstitutes - named.length) }, (_, slot) => <li key={`open-sub-${slot}`} className="xi-open-slot" aria-hidden="true">
              <span className="lineup-player-number">S</span>
              <span>Name a substitute from the reserves</span>
            </li>)}
          </ul>
        </section>}
        <section
          className={`xi-reserves${reserveTarget && drag?.from === "xi" ? " drop-remove" : ""}`}
          aria-label={`${team.name} squad reserves`}
          onDragOver={(event) => hover(event, { short, zone: "reserve" })}
          onDrop={(event) => drop(event, lineup, { short, zone: "reserve" })}
        >
          <p className="lineup-caption xi-reserves-caption"><span>SQUAD RESERVES · {reserves.length}</span><span>{full ? "DROP ON A PLAYER TO SWAP" : "DRAG INTO THE XI OR ADD"}</span></p>
          <ul className={`xi-player-list xi-reserve-list${substitutes ? " with-subs" : ""}`}>
            {reserves.map((player) => <li
              key={player.name}
              className={drag?.name === player.name && draggingHere ? "is-dragging" : undefined}
              draggable
              onDragStart={(event) => startDrag(event, { short, name: player.name, from: "reserve" })}
              onDragEnd={endDrag}
            >
              <span className="lineup-player-number" aria-hidden="true">··</span>
              <PlayerSummary player={player} />
              {substitutes && <button type="button" className="xi-add xi-add-sub" disabled={benchFull} aria-label={`Name ${player.name} as a substitute`} title="Name as a substitute" onClick={() => onSubstitutesChange?.(short, [...subs, player.name])}>S＋</button>}
              <button type="button" className="xi-add" disabled={full} aria-label={`Add ${player.name} to playing XI`} onClick={() => onLineupChange(short, [...lineup, player.name])}>＋</button>
            </li>)}
          </ul>
        </section>
        {menu?.short === short && lineup.includes(menu.name) && <RoleMenuPopup
          menu={menu}
          captain={captains[short] === menu.name}
          keeper={keepers[short] === menu.name}
          onCaptain={() => onCaptainChange(short, menu.name)}
          onKeeper={() => onKeeperChange(short, menu.name)}
          onRemove={() => onLineupChange(short, lineup.filter((name) => name !== menu.name))}
          onClose={closeMenu}
        />}
      </fieldset>;
    })}
  </div>;
}
