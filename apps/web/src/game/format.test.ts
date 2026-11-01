import { describe, expect, it } from "vitest";
import type { MatchView, Player, Ruleset, Substitution } from "@cricket-sim/engine";
import { bowlingLabel, findPlayer, formatLabel, overs, resultText, substitutionRole } from "./format";

function bowler(
  arm: "Right" | "Left",
  style: "Pace" | "FingerSpin" | "WristSpin",
  pace: number,
): Player {
  return { bowling: { arm, style, skills: { pace_kmh: pace } } } as Player;
}

describe("bowling labels mirror players.rs", () => {
  it.each([
    [145, "express"],
    [136, "fast"],
    [128, "fast-medium"],
    [127.9, "medium"],
  ])("labels pace %s", (pace, label) => {
    expect(bowlingLabel(bowler("Right", "Pace", pace))).toBe(`RA ${label}`);
  });
  it.each([
    ["Right", "FingerSpin", "RA off-spin"],
    ["Left", "FingerSpin", "LA orthodox"],
    ["Right", "WristSpin", "RA leg-spin"],
    ["Left", "WristSpin", "LA wrist-spin"],
  ] as const)("labels %s %s", (arm, style, label) =>
    expect(bowlingLabel(bowler(arm, style, 80))).toBe(label),
  );
  it("identifies the wicketkeeper as the bowling exception", () =>
    expect(bowlingLabel({ bowling: null, role: "WicketKeeper" } as Player)).toBe("Cannot bowl (WK)"));
});

it("shows ties without inventing a super over", () => {
  expect(resultText({ result: { type: "tie" } } as MatchView)).toBe(
    "Match tied",
  );
});

it("formats legal-ball counts and rates without manufacturing values for empty spells", async () => {
  const { overs, rate } = await import("./format");
  expect(overs(0)).toBe("0.0");
  expect(overs(17)).toBe("2.5");
  expect(overs(120)).toBe("20.0");
  expect(rate(17, 12, 6)).toBe("8.50");
  expect(rate(17, 12, 100)).toBe("141.67");
  expect(rate(0, 0, 6)).toBe("—");
});

describe("squads, formats and substitutions", () => {
  const player = (id: number, name: string) => ({ id, name }) as Player;
  const view = {
    teams: [
      { players: [player(1, "Kohli")], bench: [player(12, "Ostwal")] },
      { players: [player(101, "Rohit")], bench: [] },
    ],
  } as unknown as MatchView;

  it("finds players on the bench, so replaced players keep their names", () => {
    expect(findPlayer(view, 12)?.name).toBe("Ostwal");
    expect(findPlayer(view, 101)?.name).toBe("Rohit");
    expect(findPlayer(view, 999)).toBeNull();
  });

  it("labels a ruleset by its format, overs and side size", () => {
    const rules = { format: "t20", overs: 20, squad: { side_size: 11 } } as Ruleset;
    expect(formatLabel(rules)).toEqual({ format: "T20", detail: "20 OVERS · 11 A SIDE" });
    expect(formatLabel({ ...rules, format: "odi", overs: 50 }).format).toBe("ODI");
  });

  it("tells the Impact Player from the player they replaced", () => {
    const subs = [{ team: 0, out: 1, player_in: 12, innings: 1, legal_balls: 0, window: "innings_start", over_interrupted: false }] as Substitution[];
    expect(substitutionRole(subs, 12)).toBe("impact");
    expect(substitutionRole(subs, 1)).toBe("replaced");
    expect(substitutionRole(subs, 101)).toBeNull();
  });

  it("counts overs with the ruleset's balls per over", () => {
    expect(overs(20)).toBe("3.2");
    expect(overs(20, 8)).toBe("2.4");
  });
});
