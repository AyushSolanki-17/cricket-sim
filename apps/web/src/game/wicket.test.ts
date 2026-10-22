import { expect, it } from "vitest";
import type { Wicket } from "@cricket-sim/engine";
import { dismissalLine, dismissalTitle } from "./wicket";

const names = new Map([
  [1, "Bowler"],
  [5, "Fielder"],
  [9, "Keeper"],
]);
const name = (id: number) => names.get(id) ?? `Player ${id}`;
const wicket = (patch: Partial<Wicket>): Wicket => ({
  kind: "Bowled",
  batter: 3,
  fielder: null,
  bowler_credited: true,
  ...patch,
});

it("writes scorecard notation from the rules decision", () => {
  expect(dismissalLine(wicket({}), 1, name)).toBe("b Bowler");
  expect(dismissalLine(wicket({ kind: "Caught", fielder: 5 }), 1, name)).toBe("c Fielder b Bowler");
  expect(dismissalLine(wicket({ kind: "Caught", fielder: 1 }), 1, name)).toBe("c & b Bowler");
  expect(dismissalLine(wicket({ kind: "Lbw" }), 1, name)).toBe("lbw b Bowler");
  expect(dismissalLine(wicket({ kind: "Stumped", fielder: 9 }), 1, name)).toBe("st Keeper b Bowler");
  expect(dismissalLine(wicket({ kind: "HitWicket" }), 1, name)).toBe("hit wicket b Bowler");
});

it("credits the bowler only when the engine does", () => {
  expect(dismissalLine(wicket({ kind: "RunOut", fielder: 5, bowler_credited: false }), 1, name)).toBe("run out (Fielder)");
  expect(dismissalLine(wicket({ kind: "RunOut", bowler_credited: false }), 1, name)).toBe("run out");
  expect(dismissalLine(wicket({ kind: "Caught", fielder: 5 }), null, name)).toBe("c Fielder");
});

it("titles every mode of dismissal", () => {
  expect(dismissalTitle("Lbw")).toBe("LBW");
  expect(dismissalTitle("RunOut")).toBe("Run out");
  expect(dismissalTitle("HitWicket")).toBe("Hit wicket");
});
