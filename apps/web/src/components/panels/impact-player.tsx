"use client";

import { useState } from "react";
import type { Command, ImpactOptions, MatchView, Player, SubstitutionWindow } from "@cricket-sim/engine";
import { bowlingLabel, findPlayer } from "@/game/format";

const WINDOW: Record<SubstitutionWindow, string> = {
  innings_start: "before the innings",
  over_end: "between overs",
  wicket: "after the wicket",
};

const ROLE: Record<Player["role"], string> = {
  Batter: "Batter",
  WicketKeeper: "Wicketkeeper",
  AllRounder: "All-rounder",
  Bowler: "Bowler",
};

function describe(player: Player): string {
  return `${ROLE[player.role]} · ${player.bowling ? bowlingLabel(player) : "does not bowl"}${player.overseas ? " · overseas" : ""}`;
}

/**
 * Bring on the Impact Player, offered alongside the side's decision whenever
 * the rules allow it. The swap is final and public: the player who leaves
 * takes no further part, and the substitute can bat and bowl in full.
 */
export function ImpactPlayerControl({ team, options, view, disabled, submit, compact = false }: {
  team: number;
  options: ImpactOptions;
  view: MatchView;
  disabled: boolean;
  submit(command: Command): void;
  /** A chip that opens over the panel, for the bowling plan that must fit one screen. */
  compact?: boolean;
}) {
  const side = view.teams[team]!;
  const name = (id: number) => findPlayer(view, id)?.name ?? `Player ${id}`;
  const suggestion = options.recommended;
  // Without a suggestion, start from the last player who is neither captain nor keeper.
  const ordinary = options.out.filter((id) => id !== side.captain && id !== side.keeper);
  const [out, setOut] = useState<number>(suggestion?.out ?? ordinary.at(-1) ?? options.out[0]!);
  // A fielding side most often wants a bowler; a batting side, a batter.
  const fielding = view.live?.bowling === team;
  const usual = options.player_in.find((id) => fielding === Boolean(findPlayer(view, id)?.bowling));
  const [playerIn, setPlayerIn] = useState<number>(suggestion?.player_in ?? usual ?? options.player_in[0]!);
  const [captain, setCaptain] = useState<number>(() => side.players.find((player) => player.id !== side.captain)?.id ?? side.captain);
  const leaving = findPlayer(view, out);
  const coming = findPlayer(view, playerIn);
  const live = view.live;
  const replacingCaptain = out === side.captain;
  const replacingKeeper = out === side.keeper;
  const keeperProblem = replacingKeeper && coming?.role !== "WicketKeeper";
  const midOver = live !== null && live.bowling === team && live.bowler === out && live.balls_this_over > 0;
  const batting = live?.batting === team;
  function bringOn(request: { out: number; player_in: number; captain: number | null }) {
    submit({ type: "substitute", team, substitution: { ...request, bat_at: null } });
  }
  return (
    <details className={`impact-player${compact ? " compact" : ""}`}>
      <summary title={`Impact Player available ${WINDOW[options.window]}`}>
        <span className="impact-badge" aria-hidden="true">IP</span>
        {compact ? <span>Impact Player<span className="sr-only"> available {WINDOW[options.window]}</span></span> : <>Impact Player available {WINDOW[options.window]}</>}
      </summary>
      <div className="impact-body">
        <div className="control-hint">One substitute may replace any player in the XI. The player who leaves takes no further part; the substitute can bat and bowl a full quota.</div>
        {suggestion && (
          <div className="impact-suggestion">
            AI captain: bring on <strong>{name(suggestion.player_in)}</strong> for <strong>{name(suggestion.out)}</strong>.
            <button type="button" disabled={disabled} onClick={() => bringOn({ out: suggestion.out, player_in: suggestion.player_in, captain: suggestion.captain ?? null })}>Use suggestion</button>
          </div>
        )}
        <div className="impact-fields">
          <label>
            Leaves the match
            <select value={out} disabled={disabled} onChange={(event) => setOut(Number(event.target.value))}>
              {options.out.map((id) => {
                const player = findPlayer(view, id);
                return <option key={id} value={id}>{name(id)}{id === side.captain ? " (c)" : ""}{id === side.keeper ? " (wk)" : ""}{player ? ` — ${ROLE[player.role]}` : ""}</option>;
              })}
            </select>
          </label>
          <label>
            Comes on
            <select value={playerIn} disabled={disabled} onChange={(event) => setPlayerIn(Number(event.target.value))}>
              {options.player_in.map((id) => {
                const player = findPlayer(view, id);
                return <option key={id} value={id}>{name(id)}{player ? ` — ${describe(player)}` : ""}</option>;
              })}
            </select>
          </label>
          {replacingCaptain && (
            <label>
              New captain
              <select value={captain} disabled={disabled} onChange={(event) => setCaptain(Number(event.target.value))}>
                {side.players.filter((player) => player.id !== out).map((player) => <option key={player.id} value={player.id}>{player.name}</option>)}
              </select>
            </label>
          )}
        </div>
        {leaving && coming && (
          <div className="impact-consequence" role="status">
            {keeperProblem
              ? `${leaving.name} is keeping wicket: only a wicketkeeper can replace them.`
              : midOver
                ? `${leaving.name} leaves mid-over. You choose who finishes it; ${coming.name} cannot bowl the rest of this over.`
                : batting
                  ? `${coming.name} takes ${leaving.name}’s place in the batting order.`
                  : `${coming.name} joins the field${coming.bowling ? " and can bowl a full quota" : ""}.`}
          </div>
        )}
        <button type="button" className="primary" disabled={disabled || keeperProblem} onClick={() => bringOn({ out, player_in: playerIn, captain: replacingCaptain ? captain : null })}>
          Bring on {coming?.name ?? "the substitute"}
        </button>
      </div>
    </details>
  );
}
