import { MATCH_UPLOAD_PATH, type MatchUpload } from "@/game/match-upload";

const OUTBOX_KEY = "cricket-sim.match-outbox.v1";
/** Saves are about 135 KB; this keeps the outbox well inside the localStorage quota. */
export const MATCH_OUTBOX_LIMIT = 8;

type KeyValue = Pick<Storage, "getItem" | "setItem">;
/** Sends one upload and returns the HTTP status. Throws when the network fails. */
export type SendMatchUpload = (upload: MatchUpload) => Promise<number>;

function browserStorage(): KeyValue | null {
  try {
    return localStorage;
  } catch {
    return null;
  }
}

function key(upload: MatchUpload): string {
  return `${upload.match_id}/${upload.saved.state_hash}`;
}

export function readMatchOutbox(store: KeyValue | null = browserStorage()): MatchUpload[] {
  try {
    const value = JSON.parse(store?.getItem(OUTBOX_KEY) ?? "[]") as unknown;
    return Array.isArray(value) ? (value as MatchUpload[]) : [];
  } catch {
    return [];
  }
}

function writeMatchOutbox(uploads: MatchUpload[], store: KeyValue | null): void {
  try {
    store?.setItem(OUTBOX_KEY, JSON.stringify(uploads));
  } catch {
    // Full or disabled storage: the match is still played and saved; only the upload is lost.
  }
}

/** Queues a completed match. The oldest uploads are dropped beyond the limit. */
export function enqueueMatchUpload(upload: MatchUpload, store: KeyValue | null = browserStorage()): void {
  const others = readMatchOutbox(store).filter((queued) => key(queued) !== key(upload));
  writeMatchOutbox([...others, upload].slice(-MATCH_OUTBOX_LIMIT), store);
}

/**
 * Whether an upload is finished after the server answered `status`. Accepted
 * and rejected uploads are finished: a rejected save would be rejected again.
 * Server errors, timeouts and rate limits are retried later.
 */
export function uploadSettled(status: number): boolean {
  if (status === 408 || status === 429) return false;
  return status < 500;
}

export const postMatchUpload: SendMatchUpload = async (upload) => {
  const response = await fetch(MATCH_UPLOAD_PATH, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(upload),
  });
  return response.status;
};

async function sendQueued(send: SendMatchUpload, store: KeyValue | null): Promise<void> {
  for (const upload of readMatchOutbox(store)) {
    let status: number;
    try {
      status = await send(upload);
    } catch {
      return;
    }
    if (!uploadSettled(status)) return;
    writeMatchOutbox(readMatchOutbox(store).filter((queued) => key(queued) !== key(upload)), store);
  }
}

let flushing: Promise<void> | null = null;

/** Sends queued matches in order, stopping at the first one that must be retried. */
export function flushMatchOutbox(
  { send = postMatchUpload, store = browserStorage() }: { send?: SendMatchUpload; store?: KeyValue | null } = {},
): Promise<void> {
  if (typeof navigator !== "undefined" && navigator.onLine === false) return Promise.resolve();
  // Cleared in a later microtask: an empty outbox finishes synchronously, and
  // clearing inside the send loop would run before this assignment.
  flushing ??= sendQueued(send, store).finally(() => {
    flushing = null;
  });
  return flushing;
}
