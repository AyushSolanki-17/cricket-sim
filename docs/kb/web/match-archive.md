---
id: web.match-archive
title: Match archive (automatic upload of completed matches)
area: web
kind: feature
summary: Every completed match's SavedMatch is queued in a localStorage outbox and POSTed to /api/matches, which replays it in the browser's WASM engine and stores it through a database-agnostic MatchArchiveStore (libSQL/Turso adapter today); what is stored, the response codes, configuration, and the native/WASM hash caveat.
sources: [apps/web/src/server/match-archive/read-archive.ts, apps/web/src/server/match-archive/read-token.ts, apps/web/src/server/match-archive/read-archive.test.ts, apps/web/scripts/fetch-archive.mjs, tools/sim-runner/src/ingest.rs, apps/web/src/server/match-archive/store.ts, apps/web/src/server/match-archive/archive-match.ts, apps/web/src/server/match-archive/replay.ts, apps/web/src/server/match-archive/libsql-store.ts, apps/web/src/server/match-archive/memory-store.ts, apps/web/src/server/match-archive/index.ts, apps/web/src/server/match-archive/archive-match.test.ts, apps/web/src/app/api/matches/route.ts, apps/web/src/game/match-upload.ts, apps/web/src/game/build-info.ts, apps/web/src/storage/match-outbox.ts, apps/web/src/storage/match-outbox.test.ts, apps/web/src/components/game-provider.tsx, apps/web/next.config.ts]
related: [tools.sim-runner, api.saves, web.analysis-saves-exports, web.architecture, overview.invariants, engine.determinism, ml.opportunities]
updated: 2026-11-01
---

# Match archive

## What it is

The archive collects every completed match so the model can be studied and
tuned from real play. It stores only the engine's `SavedMatch` (config,
commands, final state hash, versions). Replaying the save under the same
`model_fingerprint` regenerates every delivery exactly, so nothing else is
needed. Uploading is automatic. There is no opt-in prompt, by the owner's
decision (2026-10-27), because only engine data is sent: no account, no
install id, and nothing that identifies a person.

## How it works

Layers, from the outside in. Only the composition root knows which database
is in use.

| Layer | File | Knows about |
|---|---|---|
| Contract | `game/match-upload.ts` | `MatchUpload { match_id, saved, build }`, `MatchUploadResponse`, error codes, `MATCH_UPLOAD_MAX_BYTES` (1 MiB). Shared by client and server |
| HTTP | `app/api/matches/route.ts` | Size limit, JSON parsing, mapping outcomes to status codes. No rules |
| Archive rules | `server/match-archive/archive-match.ts` | Envelope validation, model check, replay check, gzip, building the `ArchivedMatch`. Depends only on the `MatchArchiveStore` and `MatchReplayer` interfaces |
| Replay | `server/match-archive/replay.ts` | `wasmReplayer`: `MatchClient.load` in Node with the browser's wasm, then `isComplete()` and a summary from `view()` |
| Storage port | `server/match-archive/store.ts` | `ArchivedMatch` and `MatchArchiveStore.insert(match) → boolean` (false = duplicate) |
| Adapters | `libsql-store.ts`, `memory-store.ts` | SQL and the client library; nothing about matches beyond the record |
| Composition | `server/match-archive/index.ts` | `storeFromEnv` picks an adapter from the `MATCH_ARCHIVE_URL` scheme; `matchArchive()` builds the dependencies once per process |

**Client (`storage/match-outbox.ts`, `GameProvider`):**

1. `watchAutosave` saves after each presented ball. The first save after the
   controller's status becomes `complete` calls
   `enqueueMatchUpload(buildMatchUpload(id, saved))`, then
   `flushMatchOutbox()`.
2. The outbox is `localStorage["cricket-sim.match-outbox.v1"]`, an array of
   `MatchUpload`, deduplicated by `match_id/state_hash` and capped at
   `MATCH_OUTBOX_LIMIT` = 8 (the oldest are dropped).
3. `flushMatchOutbox` sends in order and stops at the first upload that must
   be retried. `uploadSettled(status)`: 2xx and 4xx finish the upload (a
   rejected save would be rejected again), except 408 and 429; 5xx and
   network errors keep it. It does nothing while `navigator.onLine` is false.
4. `GameProvider` also flushes on mount and on every `online` event.
5. Failures are silent. The match, its local save and its export never
   depend on the upload.

**Server (`archiveMatch`):**

1. Envelope check (`parseMatchUpload`): `match_id` is a UUID (lower-cased),
   `build.app`/`build.wasm` are 1–120 characters, `saved` has the
   `SavedMatch` fields. The engine validates the save's contents itself.
2. No store configured → `archive_unavailable`.
3. `saved.api_version` and `model_fingerprint` must equal the server engine's
   → otherwise `outdated_model`. The server can only verify the model it runs.
4. Replay with `MatchClient.load`, which replays every command and checks the
   final state hash → `invalid_save` on any `SessionFailed`;
   not complete → `incomplete_match`.
5. Insert an `ArchivedMatch` with `saveGzip = gzip(JSON.stringify(saved))`.

**Responses:** `201 {status:"stored"}`, `200 {status:"duplicate"}`, and
errors as `{error, message}`: `invalid_request` 400, `too_large` 413,
`outdated_model` 409, `invalid_save` 422, `incomplete_match` 422,
`archive_unavailable` 503 (also for any thrown store error, which is logged).

**Table `matches` (libSQL adapter, created on first insert):**
`match_id, state_hash` (primary key), `received_at`, `api_version`,
`engine_version`, `model_fingerprint`, `app_build`, `wasm_hash`, `team_a`,
`team_b` (short names in config order), `result` (`won:<0|1>`, `tie` or
`none`), `legal_balls`, `save_gzip` (BLOB). Index
`matches_by_model (model_fingerprint, received_at)`. Inserts use
`ON CONFLICT DO NOTHING`, which Postgres also supports.

## Reading the archive (learning loop)

1. **`GET /api/matches`** (same route file). Disabled with 404 unless
   `MATCH_ARCHIVE_READ_TOKEN` is set; otherwise needs
   `Authorization: Bearer <token>` (401), compared in constant time
   (`read-token.ts`). Query: `model` (fingerprint filter), `after` (cursor),
   `limit` (1–100, default 50; 400 otherwise). Returns
   `{ matches: [{match_id, state_hash, received_at, model_fingerprint,
   app_build, wasm_hash, save_gzip_base64}], next }`. Rules live in
   `read-archive.ts::readArchive`; stores implement
   `list({modelFingerprint, after, limit})` in `received_at, match_id`
   order, and the cursor is `<received_at>~<match_id>`.
2. **`pnpm archive:fetch --url <site> [--model FP] [--out DIR]`**
   (`apps/web/scripts/fetch-archive.mjs`, token from
   `MATCH_ARCHIVE_READ_TOKEN`) pages through the API and writes
   `exports/archive/<match_id>-<state_hash>.json` =
   `{match_id, state_hash, received_at, model_fingerprint, app_build,
   wasm_hash, saved}`. Existing files are kept, so runs are incremental.
   `exports/` is gitignored.
3. **`sim-runner ingest [--dir DIR] [--json FILE]`** replays every file
   natively under the current model and verifies its hash, then reports
   results and how often humans took the AI's recommendation per decision
   kind (`substitute` counted on its own, `team_sheet` compared with the
   recommended sheet); `--json` writes a per-match NDJSON dataset with every
   `DeliveryRecord` ([tools/sim-runner.md](../tools/sim-runner.md)).

Measured 2026-10-27 against `next start` with a SQLite file: 3 browser-made
saves (two human v AI, one AI v AI) uploaded, fetched (second run: 0 new),
and verified natively (450 deliveries); an old physics-0.3 save was reported
as another model, and a save with a tampered hash failed with exit 1.

## Key values

- Save size, measured 2026-10-27: the seed-7 human-vs-AI save (264 commands)
  is 133 KB of JSON and 8.8 KB gzipped; an AI-vs-AI save (CSK v MI, seed 11)
  is 13.9 KB and 1.8 KB gzipped. Turso's free tier (5 GB) holds about
  500,000 human matches.
- Server replay: about 100 ms per match in Node; a full POST took 135 ms
  against `next start` with a local SQLite file.

## Configuration

| Variable | Meaning |
|---|---|
| `MATCH_ARCHIVE_URL` | Selects the adapter by scheme. `libsql://`, `https://`, `wss://` → Turso; `file:<path>` → local SQLite file (libSQL); `:memory:` in tests. Unset → in-memory store in development, **no archive (503)** in production |
| `MATCH_ARCHIVE_AUTH_TOKEN` | Turso database token |
| `MATCH_ARCHIVE_READ_TOKEN` | Enables `GET /api/matches` for that bearer token; unset → 404. Long random value; never expose it to the browser |

`next.config.ts` traces `public/cts_engine_bg.wasm` into the `/api/matches`
function (`outputFileTracingIncludes`) and keeps `@libsql/client` external
(`serverExternalPackages`). The route runs on the Node runtime.

## Decisions

- **Automatic, no consent prompt** (owner, 2026-10-27). Only engine data;
  no identifiers. Rejected: opt-in toggle, off-by-default sharing.
- **Store the save only**, not the export. Rejected: the v2 export (0.12 MB
  gzipped against 8.8 KB, about 14× larger, and fully regenerable).
- **Turso (libSQL) behind a storage interface.** Free tier fits; SQLite
  semantics; works from Vercel functions over HTTP. Rejected: Neon Postgres
  (owner: cost), a SQLite file on Vercel (function disks are temporary),
  Cloudflare D1 (Workers-first). Switching databases means one new adapter
  and one `storeFromEnv` branch.
- **Verify on the server with the browser's WASM.** Only replayable saves are
  stored, which rejects corrupt and fabricated data. Native replay was
  rejected because native and WASM hashes differed under physics-0.3 (fixed in physics-0.4); WASM also matches the browser exactly.

## Invariants and gotchas

- Gameplay never waits for the archive. The offline e2e test plays a whole
  match offline, sees the match queued, reconnects and expects a 201 and an
  empty outbox.
- `flushMatchOutbox` clears its single-flight promise in `.finally`. Clearing
  it inside the async body broke every later flush once an empty outbox had
  been flushed (the body finished synchronously, before the assignment).
- **Native and WASM agree since physics-0.4.** Under physics-0.3 they
  differed in the last bits of some floats, so the server verifies with WASM.
  Native tools can now replay archived saves too. See
  [engine/determinism.md](../engine/determinism.md).
- After a model change, older clients' uploads get `outdated_model` and are
  dropped from their outbox.

## When you change this

- New database: implement `MatchArchiveStore` in a new adapter and add its
  scheme to `storeFromEnv`. Do not move rules into the adapter.
- New column: add it to `ArchivedMatch`, every adapter and its schema. The
  libSQL schema uses `CREATE TABLE IF NOT EXISTS`, so an existing table needs
  an `ALTER TABLE`.
- Contract change: `game/match-upload.ts` is shared; keep old clients' bodies
  valid or rename the outbox key.

## Open gaps

- No rate limit; each upload costs about 100 ms of server CPU.
- No Vercel deployment exists yet; see
  [overview/workflows.md](../overview/workflows.md).
- Spec §25 asks that collection be explained; there is no notice in the UI.

## Quick answers

- *Where is a finished match before it is uploaded?* In
  `cricket-sim.match-outbox.v1` in localStorage.
- *How do I run it locally with a real database?*
  `MATCH_ARCHIVE_URL=file:/tmp/archive.db pnpm web:dev`.
- *How do I get archived matches into an analysis?* `MATCH_ARCHIVE_READ_TOKEN=… pnpm archive:fetch --url <site>`, then `cargo run --release -p sim-runner -- ingest --json /tmp/archive.ndjson`.
- *Why was my upload rejected with 409?* Its `model_fingerprint` is not the
  server's.
