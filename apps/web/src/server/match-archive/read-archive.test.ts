import { gunzipSync, gzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { LibsqlMatchArchiveStore } from "./libsql-store";
import { MemoryMatchArchiveStore } from "./memory-store";
import { decodeCursor, encodeCursor, readArchive } from "./read-archive";
import { hasReadToken } from "./read-token";
import type { ArchivedMatch, MatchArchiveStore } from "./store";

function match(n: number, receivedAt: string, modelFingerprint = "physics-0.4+aaaaaaaa"): ArchivedMatch {
  return {
    matchId: `00000000-0000-4000-8000-${String(n).padStart(12, "0")}`,
    stateHash: `${n}`.padStart(16, "0"),
    receivedAt,
    apiVersion: 1,
    engineVersion: "0.1.0",
    modelFingerprint,
    appBuild: "0.1.0+test",
    wasmHash: "test",
    teams: ["RCB", "MI"],
    result: "won:1",
    legalBalls: 236,
    saveGzip: gzipSync(JSON.stringify({ n })),
  };
}

const stores: [string, () => MatchArchiveStore][] = [
  ["memory", () => new MemoryMatchArchiveStore()],
  ["libSQL", () => LibsqlMatchArchiveStore.connect(":memory:")],
];

describe.each(stores)("readArchive with the %s store", (_name, create) => {
  async function filled(): Promise<MatchArchiveStore> {
    const store = create();
    // Two matches share a timestamp, so the match id must break the tie.
    for (const m of [match(3, "2026-10-27T10:00:01.000Z"), match(1, "2026-10-27T10:00:00.000Z"), match(2, "2026-10-27T10:00:00.000Z"), match(4, "2026-10-27T10:00:02.000Z", "physics-0.3+bbbbbbbb")]) {
      await store.insert(m);
    }
    return store;
  }

  it("pages through every match in order with the cursor", async () => {
    const store = await filled();
    const seen: string[] = [];
    let after: string | null = null;
    for (let page = 0; page < 5; page++) {
      const outcome = await readArchive({ model: null, after, limit: "2" }, store);
      if (outcome.type !== "page") throw new Error(outcome.message);
      seen.push(...outcome.page.matches.map((m) => m.state_hash.replace(/^0+/, "")));
      after = outcome.page.next;
      if (!after) break;
    }
    expect(seen).toEqual(["1", "2", "3", "4"]);
  });

  it("filters by model and returns the gzipped save", async () => {
    const outcome = await readArchive({ model: "physics-0.3+bbbbbbbb", after: null, limit: null }, await filled());
    if (outcome.type !== "page") throw new Error(outcome.message);
    expect(outcome.page.next).toBeNull();
    expect(outcome.page.matches).toHaveLength(1);
    const entry = outcome.page.matches[0]!;
    expect(JSON.parse(gunzipSync(Buffer.from(entry.save_gzip_base64, "base64")).toString("utf8"))).toEqual({ n: 4 });
  });
});

describe("readArchive requests", () => {
  it("rejects bad limits and cursors, and an unconfigured store", async () => {
    const store = new MemoryMatchArchiveStore();
    for (const limit of ["0", "101", "x", "1.5"]) {
      expect(await readArchive({ model: null, after: null, limit }, store)).toMatchObject({ error: "invalid_request" });
    }
    expect(await readArchive({ model: null, after: "nope", limit: null }, store)).toMatchObject({ error: "invalid_request" });
    expect(await readArchive({ model: null, after: null, limit: null }, null)).toMatchObject({ error: "archive_unavailable" });
  });

  it("round-trips cursors", () => {
    const cursor = { receivedAt: "2026-10-27T10:00:00.000Z", matchId: "00000000-0000-4000-8000-000000000001" };
    expect(decodeCursor(encodeCursor(cursor))).toEqual(cursor);
  });
});

describe("hasReadToken", () => {
  it("accepts only the exact bearer token", () => {
    expect(hasReadToken("Bearer secret", "secret")).toBe(true);
    for (const header of [null, "", "Bearer ", "Bearer secre", "Bearer secret2", "secret", "Basic secret"]) {
      expect(hasReadToken(header, "secret")).toBe(false);
    }
  });
});
