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
  lineups: Record<string, string[]>;
  keepers: Record<string, string>;
  captains: Record<string, string>;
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
  const selectTeam = (selectedTeam: typeof team, lineup: string[] | undefined) => {
    if (!lineup) return selectedTeam;
    const roster = [...selectedTeam.players, ...selectedTeam.reserves];
    if (lineup.length !== 11 || new Set(lineup).size !== 11) {
      throw new Error(`${selectedTeam.name}: select exactly 11 players (${new Set(lineup).size} selected).`);
    }
    const players = lineup.map((name) => roster.find((player) => player.name === name));
    if (players.some((player) => player === undefined)) {
      throw new Error(`${selectedTeam.name}: a selected player is not in the squad.`);
    }
    const keeper = setup.keepers[selectedTeam.short] ?? "";
    const captain = setup.captains[selectedTeam.short] ?? "";
    if (!lineup.includes(keeper)) throw new Error(`${selectedTeam.name}: choose a wicketkeeper in the playing XI.`);
    if (!lineup.includes(captain)) throw new Error(`${selectedTeam.name}: choose a captain in the playing XI.`);
    return {
      ...selectedTeam,
      captain: captain || null,
      players: (players as typeof selectedTeam.players).map((player) => ({
        ...player,
        keeper: player.name === keeper,
        // The selected keeper cannot bowl. A former keeper becomes a part-time option
        // through the engine's normal missing-profile rule.
        bowling: player.name === keeper ? null : player.bowling,
      })),
    };
  };
  return {
    seed,
    teams: [selectTeam(team, setup.lineups[team.short]), selectTeam(opponent, setup.lineups[opponent.short])],
    controllers: [setup.controller, "ai"],
    ground,
    pitch: setup.pitchProfile,
    weather: setup.weather,
  };
}

export function randomSeed(): string {
  return String(crypto.getRandomValues(new Uint32Array(1))[0]);
}
