import { describe, expect, it } from "vitest";
import type { Catalog, PlayerSpec, Ruleset } from "@cricket-sim/engine";
import { createConfig, picksAfterToss, type Setup } from "./config";

const spec = (name: string, keeper = false) => ({ name, keeper, bowling: keeper ? null : {} }) as unknown as PlayerSpec;
const team = (short: string) => ({
  name: short,
  short,
  captain: null,
  players: Array.from({ length: 11 }, (_, i) => spec(`${short}${i}`, i === 4)),
  reserves: [spec(`${short}R`)],
});
const rules = (key: string, sheet: "after_toss" | "before_toss") => ({ key, squad: { team_sheet: sheet } }) as Ruleset;
const catalog = {
  teams: [team("A"), team("B")],
  grounds: [{ name: "Ground" }],
  pitches: [{ key: "flat", profile: {} }],
  rules: [rules("ipl", "after_toss"), rules("t20i", "before_toss")],
} as unknown as Catalog;
const lineup = (short: string) => [`${short}R`, ...Array.from({ length: 10 }, (_, i) => `${short}${i}`)];
const setup = (key: string): Setup => ({
  rules: key,
  team: "A",
  opponent: "B",
  controller: "human",
  ground: "Ground",
  pitch: "flat",
  pitchProfile: {} as Setup["pitchProfile"],
  weather: {} as Setup["weather"],
  seed: "7",
  lineups: { A: lineup("A"), B: lineup("B") },
  keepers: { A: "A4", B: "B4" },
  captains: { A: "A0", B: "B0" },
});

describe("createConfig", () => {
  it("sends IPL squads untouched: the XI is named on the team sheet after the toss", () => {
    const config = createConfig(catalog, setup("ipl"));
    expect(config.rules?.key).toBe("ipl");
    expect(config.teams[0]).toBe(catalog.teams[0]);
    expect(picksAfterToss(config.rules!)).toBe(true);
  });

  it("applies the setup XI when the rules fix it before the toss", () => {
    const config = createConfig(catalog, setup("t20i"));
    expect(config.teams[0].players.map((player) => player.name)).toEqual(lineup("A"));
    expect(config.teams[0].players.find((player) => player.keeper)?.name).toBe("A4");
  });

  it("refuses an unknown format", () => {
    expect(() => createConfig(catalog, setup("hundred"))).toThrow("Choose a format");
  });
});
