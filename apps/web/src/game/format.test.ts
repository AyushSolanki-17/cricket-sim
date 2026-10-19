import { describe, expect, it } from "vitest";
import type { MatchView, Player } from "@cricket-sim/engine";
import { bowlingLabel, resultText } from "./format";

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
