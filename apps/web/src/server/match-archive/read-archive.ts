import type { ArchiveCursor, MatchArchiveStore } from "./store";

/** One archived match as the read API returns it. `sim-runner ingest` reads the decompressed save. */
export type ArchivePageEntry = {
  match_id: string;
  state_hash: string;
  received_at: string;
  model_fingerprint: string;
  app_build: string;
  wasm_hash: string;
  /** Base64 of the gzipped `SavedMatch` JSON. */
  save_gzip_base64: string;
};

export type ArchivePage = { matches: ArchivePageEntry[]; next: string | null };

export type ArchiveReadOutcome =
  | { type: "page"; page: ArchivePage }
  | { type: "rejected"; error: "invalid_request" | "archive_unavailable"; message: string };

/** Saves are about 9 KB gzipped, so a full page stays far below response size limits. */
export const ARCHIVE_PAGE_MAX = 100;
const ARCHIVE_PAGE_DEFAULT = 50;

const RECEIVED_AT = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z$/;
const MATCH_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

export function encodeCursor({ receivedAt, matchId }: ArchiveCursor): string {
  return `${receivedAt}~${matchId}`;
}

export function decodeCursor(value: string): ArchiveCursor | null {
  const [receivedAt, matchId, extra] = value.split("~");
  if (extra !== undefined || !receivedAt || !matchId || !RECEIVED_AT.test(receivedAt) || !MATCH_ID.test(matchId)) return null;
  return { receivedAt, matchId };
}

/** One page of archived matches, oldest first, optionally for one model. */
export async function readArchive(
  params: { model: string | null; after: string | null; limit: string | null },
  store: MatchArchiveStore | null,
): Promise<ArchiveReadOutcome> {
  const limit = params.limit === null ? ARCHIVE_PAGE_DEFAULT : Number(params.limit);
  if (!Number.isInteger(limit) || limit < 1 || limit > ARCHIVE_PAGE_MAX) {
    return { type: "rejected", error: "invalid_request", message: `limit must be 1 to ${ARCHIVE_PAGE_MAX}.` };
  }
  const after = params.after === null ? undefined : decodeCursor(params.after);
  if (after === null) return { type: "rejected", error: "invalid_request", message: "after is not a cursor from this API." };
  if (!store) return { type: "rejected", error: "archive_unavailable", message: "The match archive is not configured." };

  const matches = await store.list({ modelFingerprint: params.model ?? undefined, after, limit });
  const last = matches.at(-1);
  return {
    type: "page",
    page: {
      matches: matches.map((match) => ({
        match_id: match.matchId,
        state_hash: match.stateHash,
        received_at: match.receivedAt,
        model_fingerprint: match.modelFingerprint,
        app_build: match.appBuild,
        wasm_hash: match.wasmHash,
        save_gzip_base64: Buffer.from(match.saveGzip).toString("base64"),
      })),
      next: matches.length === limit && last ? encodeCursor(last) : null,
    },
  };
}
