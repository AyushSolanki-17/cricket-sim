import type { MatchView, Player, Ruleset, Substitution } from "@cricket-sim/engine";

/** Anyone in either squad, on the field or not: replaced players keep their cards. */
export function findPlayer(view: MatchView, id: number): Player | null {
  for (const team of view.teams) {
    const player = team.players.find((candidate) => candidate.id === id) ?? team.bench.find((candidate) => candidate.id === id);
    if (player) return player;
  }
  return null;
}

/** "T20 · 20 OVERS · 11 A SIDE" for a ruleset. */
export function formatLabel(rules: Ruleset): { format: string; detail: string } {
  const format = rules.format === "odi" ? "ODI" : rules.format === "test" ? "Test" : "T20";
  return { format, detail: `${rules.overs} OVERS · ${rules.squad.side_size} A SIDE` };
}

/** How a player came into or left the match, if they were part of a substitution. */
export function substitutionRole(substitutions: readonly Substitution[], id: number): "impact" | "replaced" | null {
  if (substitutions.some((sub) => sub.player_in === id)) return "impact";
  if (substitutions.some((sub) => sub.out === id)) return "replaced";
  return null;
}

export function bowlingLabel(player: Player): string {
  const bowling = player.bowling;
  if (!bowling) return player.role === "WicketKeeper" ? "Cannot bowl (WK)" : "Bowling profile unavailable";
  const arm = bowling.arm === "Right" ? "RA" : "LA";
  let kind: string;
  if (bowling.style === "Pace") {
    const pace = bowling.skills.pace_kmh;
    kind =
      pace >= 145
        ? "express"
        : pace >= 136
          ? "fast"
          : pace >= 128
            ? "fast-medium"
            : "medium";
  } else if (bowling.style === "FingerSpin") {
    kind = bowling.arm === "Right" ? "off-spin" : "orthodox";
  } else {
    kind = bowling.arm === "Right" ? "leg-spin" : "wrist-spin";
  }
  return `${arm} ${kind}`;
}

export function resultText(view: MatchView): string {
  if (!view.result) return "Match in progress";
  if (view.result.type === "tie") return "Match tied";
  return `${view.teams[view.result.winner]?.name ?? "Team"} won ${view.result.margin}`;
}

export function errorText(error: unknown): string {
  if (error && typeof error === "object" && "error" in error) {
    const detail = error.error;
    if (detail && typeof detail === "object" && "reason" in detail)
      return String(detail.reason);
  }
  return error instanceof Error
    ? error.message
    : "Something went wrong. Please try again.";
}

export function overs(legalBalls: number, ballsPerOver = 6): string {
  return `${Math.floor(legalBalls / ballsPerOver)}.${legalBalls % ballsPerOver}`;
}

export function rate(runs: number, balls: number, multiplier: number): string {
  return balls > 0 ? ((runs / balls) * multiplier).toFixed(2) : "—";
}
