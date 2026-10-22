import { expect, it } from "vitest";
import type { Adjudication, BatterCard, BowlerCard, DeliveryEvent, MatchView } from "@cricket-sim/engine";
import { ballMoments, milestoneTitle } from "./highlights";

function ball(adjudication: Partial<Adjudication>): DeliveryEvent {
  return {
    record: {
      innings: 0,
      striker: 3,
      bowler: 7,
      adjudication: { batter_runs: 0, wicket: null, ...adjudication },
    },
  } as unknown as DeliveryEvent;
}

function view(batter: Partial<BatterCard>, bowler: Partial<BowlerCard> = {}): MatchView {
  return {
    innings: [
      {
        batters: [{ id: 3, runs: 0, balls: 0, fours: 0, sixes: 0, ...batter }],
        bowlers: [{ id: 7, wickets: 0, runs: 0, legal_balls: 0, ...bowler }],
      },
    ],
  } as unknown as MatchView;
}

const bowled = { kind: "Bowled", batter: 3, fielder: null, bowler_credited: true } as const;

it("finds batting milestones as the striker's card crosses each fifty", () => {
  expect(ballMoments(ball({ batter_runs: 4 }), view({ runs: 52, balls: 30 }))).toEqual([
    { type: "batting", batter: 3, milestone: 50, runs: 52, balls: 30, fours: 0, sixes: 0 },
  ]);
  expect(ballMoments(ball({ batter_runs: 6 }), view({ runs: 101 }))[0]).toMatchObject({ milestone: 100 });
  // Already past fifty before the ball, or no runs off the bat (byes): nothing new.
  expect(ballMoments(ball({ batter_runs: 1 }), view({ runs: 55 }))).toEqual([]);
  expect(ballMoments(ball({ batter_runs: 0 }), view({ runs: 50 }))).toEqual([]);
});

it("finds a five-wicket haul only on the credited fifth wicket", () => {
  expect(ballMoments(ball({ wicket: bowled }), view({}, { wickets: 5, runs: 22, legal_balls: 23 }))).toEqual([
    { type: "wicket", wicket: bowled },
    { type: "bowling", bowler: 7, wickets: 5, runs: 22, legalBalls: 23 },
  ]);
  expect(ballMoments(ball({ wicket: bowled }), view({}, { wickets: 4 }))).toHaveLength(1);
  // A run out is not the bowler's wicket, even when their tally stands at five.
  const runOut = { ...bowled, kind: "RunOut", bowler_credited: false } as const;
  expect(ballMoments(ball({ wicket: runOut }), view({}, { wickets: 5 }))).toEqual([{ type: "wicket", wicket: runOut }]);
});

it("names milestones", () => {
  expect(milestoneTitle(50)).toBe("Fifty");
  expect(milestoneTitle(100)).toBe("Hundred");
  expect(milestoneTitle(150)).toBe("150 up");
});
