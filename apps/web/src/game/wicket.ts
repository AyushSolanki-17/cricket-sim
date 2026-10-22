import type { DismissalKind, Wicket } from "@cricket-sim/engine";

const TITLES: Record<DismissalKind, string> = {
  Bowled: "Bowled",
  Caught: "Caught",
  Lbw: "LBW",
  Stumped: "Stumped",
  RunOut: "Run out",
  HitWicket: "Hit wicket",
};

/** The mode of dismissal as a heading. */
export function dismissalTitle(kind: DismissalKind): string {
  return TITLES[kind];
}

/**
 * Scorecard notation from the rules decision ("c Fielder b Bowler", "lbw b Bowler",
 * "run out (Fielder)"). The bowler appears only when the engine credits them.
 */
export function dismissalLine(
  wicket: Wicket,
  bowler: number | null,
  name: (id: number) => string,
): string {
  const credited = wicket.bowler_credited && bowler !== null ? `b ${name(bowler)}` : "";
  const fielder = wicket.fielder === null ? null : name(wicket.fielder);
  const parts: Record<DismissalKind, string[]> = {
    Bowled: [credited],
    Caught:
      fielder !== null && wicket.fielder === bowler
        ? [`c & b ${fielder}`]
        : [`c ${fielder ?? "fielder"}`, credited],
    Lbw: ["lbw", credited],
    Stumped: [`st ${fielder ?? "keeper"}`, credited],
    RunOut: [fielder === null ? "run out" : `run out (${fielder})`],
    HitWicket: ["hit wicket", credited],
  };
  return parts[wicket.kind].filter(Boolean).join(" ");
}
