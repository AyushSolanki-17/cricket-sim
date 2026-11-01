import { describe, expect, it } from "vitest";
import { sheetIds, sheetNames } from "./team-sheet-panel";

const squad = Array.from({ length: 16 }, (_, i) => ({ id: 101 + i, name: `P${i + 1}` }));
const name = (id: number) => squad.find((player) => player.id === id)?.name;
const id = (player: string) => squad.find((candidate) => candidate.name === player)?.id;
const sheet = {
  players: squad.slice(0, 11).map((player) => player.id),
  substitutes: squad.slice(11).map((player) => player.id),
  captain: 101,
  keeper: 105,
};

describe("team sheets", () => {
  it("round-trips between squad ids and names", () => {
    const named = sheetNames(sheet, name);
    expect(named.players[0]).toBe("P1");
    expect(named.substitutes).toEqual(["P12", "P13", "P14", "P15", "P16"]);
    expect(sheetIds(named, id)).toEqual(sheet);
  });

  it("reports an incomplete XI and roles outside it before asking the engine", () => {
    const named = sheetNames(sheet, name);
    expect(sheetIds({ ...named, players: named.players.slice(0, 10) }, id)).toBe("Select exactly 11 players (10 selected).");
    expect(sheetIds({ ...named, captain: "P12" }, id)).toBe("Choose a captain in the playing XI.");
    expect(sheetIds({ ...named, keeper: "Nobody" }, id)).toBe("Choose a wicketkeeper in the playing XI.");
  });
});
