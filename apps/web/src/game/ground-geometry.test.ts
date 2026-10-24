import { describe, expect, it } from "vitest";
import { bowlerAtBottomFlip, bowlingEnd, boundaryMarks, groundEnds, ropeDistance, stumpsAt } from "./ground-geometry";

const square = [
  { x: -80, y: -60 },
  { x: 80, y: -60 },
  { x: 80, y: 60 },
  { x: -80, y: 60 },
];

describe("ground orientation", () => {
  it("keeps the bowler's end at the bottom", () => {
    expect(bowlingEnd("A")).toBe("B");
    expect(bowlingEnd("B")).toBe("A");
    // End B is drawn at the top of the fixed frame, so a bowler there needs the turn.
    expect(bowlerAtBottomFlip("A")).toBe(true);
    expect(bowlerAtBottomFlip("B")).toBe(false);
    expect(stumpsAt("B", 20.12)).toEqual({ x: 10.06, y: 0 });
  });
});

describe("rope distances", () => {
  it("measures along a ray to the nearest crossing", () => {
    expect(ropeDistance(square, { x: 0, y: 0 }, { x: 1, y: 0 })).toBeCloseTo(80);
    expect(ropeDistance(square, { x: 10, y: 0 }, { x: -1, y: 0 })).toBeCloseTo(90);
    expect(ropeDistance(square, { x: 0, y: 0 }, { x: 0, y: -1 })).toBeCloseTo(60);
    expect(ropeDistance(square, { x: 200, y: 0 }, { x: 1, y: 0 })).toBeNull();
  });

  it("measures from the striker's stumps, straight first", () => {
    const fromA = boundaryMarks(square, "A", 20);
    expect(fromA).toHaveLength(8);
    // Striker at end A (x = -10): straight is towards end B.
    expect(fromA[0]!.distance).toBeCloseTo(90);
    expect(fromA[4]!.distance).toBeCloseTo(70);
    expect(fromA[2]!.distance).toBeCloseTo(60);
    const fromB = boundaryMarks(square, "B", 20);
    expect(fromB[0]!.distance).toBeCloseTo(90);
    expect(fromB[0]!.at.x).toBeCloseTo(-80);
  });
});

it("names ground ends, falling back to End A and End B", () => {
  expect(groundEnds({ end_a: "Garware Pavilion End", end_b: "Tata End" })).toEqual(["Garware Pavilion End", "Tata End"]);
  expect(groundEnds({ end_a: null, end_b: null })).toEqual(["End A", "End B"]);
  expect(groundEnds(undefined)).toEqual(["End A", "End B"]);
});
