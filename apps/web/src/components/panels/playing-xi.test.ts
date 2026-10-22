import { describe, expect, it } from "vitest";
import { inheritRole, placePlayer } from "./playing-xi";

const xi = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K"];

describe("placePlayer", () => {
  it("moves a selected player into the target batting slot", () => {
    expect(placePlayer(xi, "A", 2).slice(0, 4)).toEqual(["B", "C", "A", "D"]);
    expect(placePlayer(xi, "D", 0).slice(0, 4)).toEqual(["D", "A", "B", "C"]);
    expect(placePlayer(xi, "B", 11).at(-1)).toBe("B");
  });

  it("swaps a reserve into a full XI at the dropped slot", () => {
    const next = placePlayer(xi, "R", 3);
    expect(next).toHaveLength(11);
    expect(next.slice(2, 5)).toEqual(["C", "R", "E"]);
    expect(placePlayer(xi, "R", 11)).toBe(xi);
  });

  it("inserts a reserve into an open XI", () => {
    const ten = xi.slice(0, 10);
    expect(placePlayer(ten, "R", 1).slice(0, 3)).toEqual(["A", "R", "B"]);
    expect(placePlayer(ten, "R", 10).at(-1)).toBe("R");
  });
});

describe("inheritRole", () => {
  const first = (lineup: string[]) => lineup[0] ?? "";

  it("keeps the role while the holder stays in the XI, wherever they bat", () => {
    expect(inheritRole(xi, placePlayer(xi, "D", 0), "D", first)).toBe("D");
  });

  it("passes the role to the reserve who replaces the holder", () => {
    expect(inheritRole(xi, placePlayer(xi, "R", 3), "D", first)).toBe("R");
  });

  it("falls back when the holder simply leaves the XI", () => {
    const without = xi.filter((name) => name !== "D");
    expect(inheritRole(xi, without, "D", first)).toBe("A");
  });
});
