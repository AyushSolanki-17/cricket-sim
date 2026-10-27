import { gzipSync } from "node:zlib";
import type { MatchResult, SavedMatch } from "@cricket-sim/engine";
import type { MatchUpload, MatchUploadError } from "@/game/match-upload";
import type { MatchReplayer } from "./replay";
import type { MatchArchiveStore } from "./store";

export type ArchiveDeps = {
  /** `null` when no database is configured. */
  store: MatchArchiveStore | null;
  replayer: MatchReplayer;
  now: () => Date;
};

export type ArchiveOutcome =
  | { type: "stored" | "duplicate" }
  | { type: "rejected"; error: MatchUploadError; message: string };

const MATCH_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const MAX_LABEL = 120;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isLabel(value: unknown): value is string {
  return typeof value === "string" && value.length > 0 && value.length <= MAX_LABEL;
}

/** Checks the envelope only; the engine validates the save itself when it replays it. */
export function parseMatchUpload(body: unknown): MatchUpload | null {
  if (!isRecord(body) || !isRecord(body.saved) || !isRecord(body.build)) return null;
  const { match_id: matchId, saved, build } = body;
  if (typeof matchId !== "string" || !MATCH_ID.test(matchId)) return null;
  if (!isLabel(build.app) || !isLabel(build.wasm)) return null;
  if (typeof saved.api_version !== "number" || !isLabel(saved.engine_version) || !isLabel(saved.model_fingerprint)) return null;
  if (!isLabel(saved.state_hash) || !isRecord(saved.config) || !Array.isArray(saved.commands)) return null;
  return { match_id: matchId.toLowerCase(), saved: saved as SavedMatch, build: { app: build.app, wasm: build.wasm } };
}

function resultLabel(result: MatchResult | null): string {
  if (!result) return "none";
  return result.type === "won" ? `won:${result.winner}` : "tie";
}

function reject(error: MatchUploadError, message: string): ArchiveOutcome {
  return { type: "rejected", error, message };
}

/**
 * Archives a completed match after replaying it. Only saves that the current
 * engine reproduces exactly are stored, so every archived match can be
 * regenerated delivery by delivery for analysis.
 */
export async function archiveMatch(body: unknown, { store, replayer, now }: ArchiveDeps): Promise<ArchiveOutcome> {
  const upload = parseMatchUpload(body);
  if (!upload) return reject("invalid_request", "The request is not a match upload.");
  if (!store) return reject("archive_unavailable", "The match archive is not configured.");

  const { saved } = upload;
  const current = replayer.versions();
  if (saved.api_version !== current.api || saved.model_fingerprint !== current.model) {
    return reject("outdated_model", `The archive replays ${current.model}; this match was played under ${saved.model_fingerprint}.`);
  }

  const replay = replayer.replay(saved);
  if (replay.type === "failed") return reject("invalid_save", `The save did not replay: ${replay.reason}.`);
  if (replay.type === "incomplete") return reject("incomplete_match", "Only completed matches are archived.");

  const stored = await store.insert({
    matchId: upload.match_id,
    stateHash: saved.state_hash,
    receivedAt: now().toISOString(),
    apiVersion: saved.api_version,
    engineVersion: saved.engine_version,
    modelFingerprint: saved.model_fingerprint,
    appBuild: upload.build.app,
    wasmHash: upload.build.wasm,
    teams: replay.teams,
    result: resultLabel(replay.result),
    legalBalls: replay.legalBalls,
    saveGzip: gzipSync(JSON.stringify(saved)),
  });
  return { type: stored ? "stored" : "duplicate" };
}
