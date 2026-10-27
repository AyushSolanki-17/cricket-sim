import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { catalogConfig, MatchClient, type SavedMatch } from "@cricket-sim/engine";
import type { MatchUpload } from "@/game/match-upload";
import { archiveMatch, type ArchiveDeps } from "./archive-match";
import { storeFromEnv } from "./index";
import { LibsqlMatchArchiveStore } from "./libsql-store";
import { MemoryMatchArchiveStore } from "./memory-store";
import { wasmReplayer } from "./replay";

const replayer = wasmReplayer(() =>
  readFileSync(fileURLToPath(new URL("../../../../../packages/engine/wasm/cts_engine_bg.wasm", import.meta.url))),
);
// Loads the engine before MatchClient is used below.
replayer.versions();

const config = catalogConfig({ seed: 7, teams: ["RCB", "MI"], controllers: ["ai", "ai"] });

function play(maxDeliveries: number): SavedMatch {
  const match = MatchClient.create(config);
  try {
    match.run(maxDeliveries);
    return match.save();
  } finally {
    match.dispose();
  }
}

const finished = play(1000);
const upload: MatchUpload = {
  match_id: "0b6f3c1e-8f2a-4d1b-9c3e-5a7d2f1e4b6a",
  saved: finished,
  build: { app: "0.1.0+test", wasm: "test" },
};

function deps(store: ArchiveDeps["store"] = new MemoryMatchArchiveStore()): ArchiveDeps {
  return { store, replayer, now: () => new Date("2026-10-27T10:00:00Z") };
}

describe("archiveMatch", () => {
  it("stores a completed match once, with the save gzipped", async () => {
    const store = new MemoryMatchArchiveStore();
    expect(await archiveMatch(upload, deps(store))).toEqual({ type: "stored" });
    expect(await archiveMatch(upload, deps(store))).toEqual({ type: "duplicate" });
    const [record] = [...store.matches.values()];
    expect(record).toMatchObject({
      matchId: upload.match_id,
      stateHash: finished.state_hash,
      modelFingerprint: finished.model_fingerprint,
      appBuild: "0.1.0+test",
      teams: ["RCB", "MI"],
      receivedAt: "2026-10-27T10:00:00.000Z",
    });
    expect(record?.legalBalls).toBeGreaterThan(200);
    expect(record?.result).toMatch(/^(won:[01]|tie)$/);
    expect(JSON.parse(gunzipSync(record!.saveGzip).toString("utf8"))).toEqual(finished);
  });

  it("rejects a save that does not replay to its hash", async () => {
    const outcome = await archiveMatch({ ...upload, saved: { ...finished, state_hash: "0000000000000000" } }, deps());
    expect(outcome).toMatchObject({ type: "rejected", error: "invalid_save" });
  });

  it("rejects a save from another model", async () => {
    const outcome = await archiveMatch({ ...upload, saved: { ...finished, model_fingerprint: "physics-0.1+00000000" } }, deps());
    expect(outcome).toMatchObject({ type: "rejected", error: "outdated_model" });
  });

  it("rejects an unfinished match", async () => {
    const outcome = await archiveMatch({ ...upload, saved: play(30) }, deps());
    expect(outcome).toMatchObject({ type: "rejected", error: "incomplete_match" });
  });

  it("rejects malformed uploads before replaying", async () => {
    for (const body of [null, [], { ...upload, match_id: "../x" }, { ...upload, build: {} }, { ...upload, saved: { ...finished, commands: "x" } }]) {
      expect(await archiveMatch(body, deps())).toMatchObject({ type: "rejected", error: "invalid_request" });
    }
  });

  it("reports an unconfigured archive", async () => {
    expect(await archiveMatch(upload, deps(null))).toMatchObject({ type: "rejected", error: "archive_unavailable" });
  });

  it("stores through the libSQL adapter", async () => {
    const store = LibsqlMatchArchiveStore.connect(":memory:");
    expect(await archiveMatch(upload, deps(store))).toEqual({ type: "stored" });
    expect(await archiveMatch(upload, deps(store))).toEqual({ type: "duplicate" });
  });
});

describe("storeFromEnv", () => {
  it("picks an adapter from the URL scheme", () => {
    expect(storeFromEnv({ NODE_ENV: "development" })).toBeInstanceOf(MemoryMatchArchiveStore);
    expect(storeFromEnv({ NODE_ENV: "production" })).toBeNull();
    expect(storeFromEnv({ MATCH_ARCHIVE_URL: "libsql://example.turso.io", MATCH_ARCHIVE_AUTH_TOKEN: "t" })).toBeInstanceOf(LibsqlMatchArchiveStore);
    expect(() => storeFromEnv({ MATCH_ARCHIVE_URL: "postgres://localhost/db" })).toThrow(/no match archive adapter/);
  });
});
