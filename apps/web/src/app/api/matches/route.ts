import { MATCH_UPLOAD_MAX_BYTES, type MatchUploadError, type MatchUploadResponse } from "@/game/match-upload";
import { archiveMatch, matchArchive } from "@/server/match-archive";

export const runtime = "nodejs";

const STATUS: Record<MatchUploadError, number> = {
  invalid_request: 400,
  too_large: 413,
  outdated_model: 409,
  invalid_save: 422,
  incomplete_match: 422,
  archive_unavailable: 503,
};

function respond(body: MatchUploadResponse, status: number): Response {
  return Response.json(body, { status });
}

function fail(error: MatchUploadError, message: string): Response {
  return respond({ error, message }, STATUS[error]);
}

/** Archives a completed match. Business rules live in `server/match-archive`. */
export async function POST(request: Request): Promise<Response> {
  if (Number(request.headers.get("content-length") ?? 0) > MATCH_UPLOAD_MAX_BYTES) {
    return fail("too_large", "The upload is larger than a match save.");
  }
  const text = await request.text();
  if (Buffer.byteLength(text) > MATCH_UPLOAD_MAX_BYTES) return fail("too_large", "The upload is larger than a match save.");
  let body: unknown;
  try {
    body = JSON.parse(text);
  } catch {
    return fail("invalid_request", "The request body is not JSON.");
  }
  try {
    const outcome = await archiveMatch(body, matchArchive());
    if (outcome.type === "rejected") return fail(outcome.error, outcome.message);
    return respond({ status: outcome.type }, outcome.type === "stored" ? 201 : 200);
  } catch (error) {
    console.error("match archive failed", error);
    return fail("archive_unavailable", "The match archive is unavailable. The match will be sent again later.");
  }
}
