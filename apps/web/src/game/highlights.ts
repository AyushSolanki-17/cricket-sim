import type { DeliveryEvent, MatchView, Wicket } from "@cricket-sim/engine";

/** A moment worth stopping play for. Every value is read from the engine's record and scorecard. */
export type Moment =
  | { type: "wicket"; wicket: Wicket }
  | { type: "batting"; batter: number; milestone: number; runs: number; balls: number; fours: number; sixes: number }
  | { type: "bowling"; bowler: number; wickets: number; runs: number; legalBalls: number };

export type Highlight = { delivery: DeliveryEvent; moments: Moment[] };

/** Batting milestones fall every 50 runs. */
export const BATTING_MILESTONE = 50;
export const BOWLING_HAUL = 5;

/**
 * The moments this ball produced, given the view committed after it. The cards already
 * include the ball, so the value before it is the card less this ball's own contribution.
 */
export function ballMoments(delivery: DeliveryEvent, view: MatchView): Moment[] {
  const { record } = delivery;
  const decision = record.adjudication;
  const innings = view.innings[record.innings];
  const moments: Moment[] = [];
  if (decision.wicket) moments.push({ type: "wicket", wicket: decision.wicket });
  const batter = innings?.batters.find((card) => card.id === record.striker);
  if (batter && decision.batter_runs > 0) {
    const before = Math.floor((batter.runs - decision.batter_runs) / BATTING_MILESTONE);
    const after = Math.floor(batter.runs / BATTING_MILESTONE);
    if (after > before)
      moments.push({
        type: "batting",
        batter: batter.id,
        milestone: after * BATTING_MILESTONE,
        runs: batter.runs,
        balls: batter.balls,
        fours: batter.fours,
        sixes: batter.sixes,
      });
  }
  const bowler = innings?.bowlers.find((card) => card.id === record.bowler);
  if (bowler && decision.wicket?.bowler_credited && bowler.wickets === BOWLING_HAUL)
    moments.push({ type: "bowling", bowler: bowler.id, wickets: bowler.wickets, runs: bowler.runs, legalBalls: bowler.legal_balls });
  return moments;
}

export function milestoneTitle(runs: number): string {
  if (runs === 50) return "Fifty";
  if (runs === 100) return "Hundred";
  if (runs === 200) return "Double hundred";
  return `${runs} up`;
}
