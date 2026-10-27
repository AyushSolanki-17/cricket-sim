import { describe, expect, it } from "vitest";
import type { SavedMatch } from "@cricket-sim/engine";
import type { MatchUpload } from "@/game/match-upload";
import { enqueueMatchUpload, flushMatchOutbox, MATCH_OUTBOX_LIMIT, readMatchOutbox, uploadSettled } from "./match-outbox";

function memoryStorage() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  };
}

function upload(id: number, hash = "h"): MatchUpload {
  return {
    match_id: `match-${id}`,
    saved: { state_hash: hash } as SavedMatch,
    build: { app: "test", wasm: "test" },
  };
}

describe("match outbox", () => {
  it("queues each match once and keeps the newest within the limit", () => {
    const store = memoryStorage();
    enqueueMatchUpload(upload(1), store);
    enqueueMatchUpload(upload(1), store);
    expect(readMatchOutbox(store)).toHaveLength(1);
    for (let id = 2; id <= MATCH_OUTBOX_LIMIT + 2; id++) enqueueMatchUpload(upload(id), store);
    const ids = readMatchOutbox(store).map((queued) => queued.match_id);
    expect(ids).toHaveLength(MATCH_OUTBOX_LIMIT);
    expect(ids.at(-1)).toBe(`match-${MATCH_OUTBOX_LIMIT + 2}`);
  });

  it("drops accepted and rejected uploads, and keeps the rest for later", async () => {
    const store = memoryStorage();
    [1, 2, 3].forEach((id) => enqueueMatchUpload(upload(id), store));
    const statuses = [201, 409, 503];
    const sent: string[] = [];
    await flushMatchOutbox({ store, send: async (queued) => (sent.push(queued.match_id), statuses.shift() ?? 500) });
    expect(sent).toEqual(["match-1", "match-2", "match-3"]);
    expect(readMatchOutbox(store).map((queued) => queued.match_id)).toEqual(["match-3"]);
  });

  it("stops at a network failure without losing the match", async () => {
    const store = memoryStorage();
    [1, 2].forEach((id) => enqueueMatchUpload(upload(id), store));
    await flushMatchOutbox({ store, send: async () => { throw new TypeError("Failed to fetch"); } });
    expect(readMatchOutbox(store)).toHaveLength(2);
  });

  it("still sends after flushing an empty outbox", async () => {
    const store = memoryStorage();
    await flushMatchOutbox({ store, send: async () => 201 });
    enqueueMatchUpload(upload(1), store);
    await flushMatchOutbox({ store, send: async () => 201 });
    expect(readMatchOutbox(store)).toHaveLength(0);
  });

  it("retries server errors, timeouts and rate limits only", () => {
    expect([200, 201, 400, 409, 413, 422].every(uploadSettled)).toBe(true);
    expect([408, 429, 500, 503].some(uploadSettled)).toBe(false);
  });
});
