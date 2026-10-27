import { engineVersions, initEngineSync, MatchClient, type MatchResult, type SavedMatch } from "@cricket-sim/engine";

export type ReplayOutcome =
  | { type: "complete"; teams: [string, string]; result: MatchResult | null; legalBalls: number }
  | { type: "incomplete" }
  | { type: "failed"; reason: string };

/** Replays saves with the engine. The archive accepts only what this reproduces. */
export type MatchReplayer = {
  versions(): { api: number; model: string };
  replay(saved: SavedMatch): ReplayOutcome;
};

/**
 * Replays with the same WebAssembly engine the browser runs. Native builds
 * differ from it in the last bits of some floats, which changes the state
 * hash, so a native replay cannot verify browser saves.
 */
export function wasmReplayer(loadWasm: () => BufferSource): MatchReplayer {
  let loaded = false;
  const load = () => {
    if (!loaded) initEngineSync(loadWasm());
    loaded = true;
  };
  return {
    versions() {
      load();
      const { api, model } = engineVersions();
      return { api, model };
    },
    replay(saved) {
      load();
      let match: MatchClient;
      try {
        // Replays every command and checks the final state hash.
        match = MatchClient.load(saved);
      } catch (error) {
        return { type: "failed", reason: error instanceof Error ? error.message : String(error) };
      }
      try {
        if (!match.isComplete()) return { type: "incomplete" };
        const view = match.view();
        const [first, second] = view.teams;
        if (!first || !second) return { type: "failed", reason: "the match does not have two teams" };
        return {
          type: "complete",
          teams: [first.short, second.short],
          result: view.result,
          legalBalls: view.innings.reduce((balls, innings) => balls + innings.legal_balls, 0),
        };
      } finally {
        match.dispose();
      }
    },
  };
}
