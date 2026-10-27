import type { SavedMatch } from "@cricket-sim/engine";
import { buildInfo, type BuildInfo } from "@/game/build-info";

/**
 * The contract of `POST /api/matches`: a completed match sent to the archive.
 * Only the save travels; replaying it regenerates every delivery exactly.
 */
export type MatchUpload = { match_id: string; saved: SavedMatch; build: BuildInfo };

export type MatchUploadError =
  | "invalid_request"
  | "too_large"
  | "outdated_model"
  | "invalid_save"
  | "incomplete_match"
  | "archive_unavailable";

export type MatchUploadResponse =
  | { status: "stored" | "duplicate" }
  | { error: MatchUploadError; message: string };

export const MATCH_UPLOAD_PATH = "/api/matches";
/** A finished T20 save is about 135 KB of JSON; anything far larger is not a save. */
export const MATCH_UPLOAD_MAX_BYTES = 1024 * 1024;

export function buildMatchUpload(id: string, saved: SavedMatch): MatchUpload {
  return { match_id: id, saved, build: buildInfo() };
}
