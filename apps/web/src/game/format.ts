import type { MatchView, Player } from "@cricket-sim/engine";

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

export function overs(legalBalls: number): string {
  return `${Math.floor(legalBalls / 6)}.${legalBalls % 6}`;
}

export function rate(runs: number, balls: number, multiplier: number): string {
  return balls > 0 ? ((runs / balls) * multiplier).toFixed(2) : "—";
}
