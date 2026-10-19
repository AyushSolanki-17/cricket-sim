import type { Catalog, Controller, MatchConfig, PitchProfile, Weather } from "@cricket-sim/engine";

export type Setup = {
  team: string;
  opponent: string;
  controller: Controller;
  ground: string;
  pitch: string;
  pitchProfile: PitchProfile;
  weather: Weather;
  seed: string;
};

export function createConfig(catalog: Catalog, setup: Setup): MatchConfig {
  const team = catalog.teams.find((item) => item.short === setup.team);
  const opponent = catalog.teams.find((item) => item.short === setup.opponent);
  const ground = catalog.grounds.find((item) => item.name === setup.ground);
  const pitch = catalog.pitches.find((item) => item.key === setup.pitch);
  const seed = Number(setup.seed);
  if (!team || !opponent || !ground || !pitch)
    throw new Error("Choose teams, a ground and a pitch.");
  if (!setup.seed.trim() || !Number.isSafeInteger(seed) || seed < 0)
    throw new Error("Seed must be a non-negative safe integer.");
  return {
    seed,
    teams: [team, opponent],
    controllers: [setup.controller, "ai"],
    ground,
    pitch: setup.pitchProfile,
    weather: setup.weather,
  };
}

export function randomSeed(): string {
  return String(crypto.getRandomValues(new Uint32Array(1))[0]);
}
