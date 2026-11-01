"use client";

import { useState } from "react";
import type { Catalog, Command, Decision, MatchView, TeamSheet } from "@cricket-sim/engine";
import { PlayingXi, inheritRole } from "./playing-xi";

type CatalogTeam = Catalog["teams"][number];
type SheetDecision = Extract<Decision, { type: "team_sheet" }>;

/** The sheet as names, the way the XI editor works with it. */
export type NamedSheet = { players: string[]; substitutes: string[]; captain: string; keeper: string };

/** Ids to names and back, through the squad the engine built. */
export function sheetNames(sheet: TeamSheet, name: (id: number) => string | undefined): NamedSheet {
  const names = (ids: number[]) => ids.map(name).filter((value) => value !== undefined);
  return { players: names(sheet.players), substitutes: names(sheet.substitutes), captain: name(sheet.captain) ?? "", keeper: name(sheet.keeper) ?? "" };
}

export function sheetIds(sheet: NamedSheet, id: (name: string) => number | undefined): TeamSheet | string {
  const ids = (names: string[]) => names.map(id);
  const players = ids(sheet.players);
  const substitutes = ids(sheet.substitutes);
  const captain = id(sheet.captain);
  const keeper = id(sheet.keeper);
  if (players.length !== 11 || players.some((value) => value === undefined)) return `Select exactly 11 players (${sheet.players.length} selected).`;
  if (substitutes.some((value) => value === undefined)) return "A substitute is not in the squad.";
  if (captain === undefined || !sheet.players.includes(sheet.captain)) return "Choose a captain in the playing XI.";
  if (keeper === undefined || !sheet.players.includes(sheet.keeper)) return "Choose a wicketkeeper in the playing XI.";
  return { players: players as number[], substitutes: substitutes as number[], captain, keeper };
}

/**
 * The team sheet, handed in once the toss is decided: the XI in batting order
 * and up to five substitutes, one of whom may come on as the Impact Player.
 * The other side never sees it until both sheets are in.
 */
export function TeamSheetPanel({ decision, view, catalogTeam, disabled, error, submit }: {
  decision: SheetDecision;
  view: MatchView;
  catalogTeam: CatalogTeam;
  disabled: boolean;
  error: string | null;
  submit(command: Command): void;
}) {
  const team = view.teams[decision.team]!;
  const squad = [...team.players, ...team.bench];
  const nameOf = (id: number) => squad.find((player) => player.id === id)?.name;
  const idOf = (name: string) => squad.find((player) => player.name === name)?.id;
  const [sheet, setSheet] = useState<NamedSheet>(() => sheetNames(decision.recommended, nameOf));
  const [problem, setProblem] = useState<string | null>(null);
  const short = team.short;
  const roster = [...catalogTeam.players, ...catalogTeam.reserves];
  // The editor shows the squad as the engine built it, whatever order the catalog lists it in.
  const squadTeam: CatalogTeam = {
    ...catalogTeam,
    players: squad.map((player) => roster.find((spec) => spec.name === player.name)).filter((spec) => spec !== undefined),
    reserves: [],
  };
  function hand(next: NamedSheet) {
    const result = sheetIds(next, idOf);
    if (typeof result === "string") return setProblem(result);
    setProblem(null);
    submit({ type: "team_sheet", team: decision.team, sheet: result });
  }
  return <div className="team-sheet-backdrop">
    <section className="team-sheet-dialog" role="dialog" aria-modal="true" aria-labelledby="team-sheet-title">
      <header className="team-sheet-head">
        <div>
          <p className="eyebrow">AFTER THE TOSS · TEAM SHEET</p>
          <h2 id="team-sheet-title">Name your XI. You {decision.bat_first ? "bat" : "bowl"} first.</h2>
          <p>Pick the XI in batting order and up to {decision.substitutes} substitutes. One substitute may replace any player as the Impact Player: before an innings, between overs or after a wicket. Your opponent sees your sheet only when both are in.</p>
        </div>
        <div className="team-sheet-actions">
          <button type="button" disabled={disabled} onClick={() => { setSheet(sheetNames(decision.recommended, nameOf)); hand(sheetNames(decision.recommended, nameOf)); }}>Use the suggested sheet</button>
          <button type="button" className="primary" disabled={disabled} onClick={() => hand(sheet)}>Hand in the team sheet <span aria-hidden="true">→</span></button>
        </div>
      </header>
      {(problem ?? error) && <p className="error" role="alert">{problem ?? error}</p>}
      <PlayingXi
        teams={[squadTeam]}
        lineups={{ [short]: sheet.players }}
        keepers={{ [short]: sheet.keeper }}
        captains={{ [short]: sheet.captain }}
        substitutes={{ [short]: sheet.substitutes }}
        maxSubstitutes={decision.substitutes}
        onLineupChange={(_, lineup) => setSheet((current) => ({
          ...current,
          players: lineup,
          substitutes: current.substitutes.filter((name) => !lineup.includes(name)),
          keeper: inheritRole(current.players, lineup, current.keeper, (next) => next.find((name) => roster.find((spec) => spec.name === name)?.keeper) ?? next[0] ?? ""),
          captain: inheritRole(current.players, lineup, current.captain, (next) => next[0] ?? ""),
        }))}
        onKeeperChange={(_, keeper) => setSheet((current) => ({ ...current, keeper }))}
        onCaptainChange={(_, captain) => setSheet((current) => ({ ...current, captain }))}
        onSubstitutesChange={(_, substitutes) => setSheet((current) => ({ ...current, substitutes }))}
      />
    </section>
  </div>;
}
