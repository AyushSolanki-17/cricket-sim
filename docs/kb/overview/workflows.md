---
id: overview.workflows
title: Build, test and change workflows
area: overview
kind: workflow
summary: Commands to build/test each layer, and the follow-on steps each kind of change requires (relearn, regenerate types, copy wasm, update pinned hashes, update KB).
sources: [Makefile, package.json, apps/web/package.json, packages/engine/package.json, packages/engine/scripts/gen-types.mjs, apps/web/scripts/copy-wasm.mjs, AGENTS.md]
related: [overview.invariants, overview.testing, engine.shot-knowledge, api.wasm-ts-package, tools.sim-runner]
updated: 2026-11-19
---

# Build, test and change workflows

## Toolchain

Node 26, pnpm 10.18.3 (pinned in the root `package.json`), Rust (rustup) and
wasm-pack 0.15. **`cargo` is not on PATH in non-login shells here. Run
`source ~/.cargo/env` first.**

## Commands

| Command | What it does |
|---|---|
| `pnpm install` | Installs the workspace |
| `pnpm engine:build` | `build:types` (ts-rs via `cargo test --features ts export_bindings`) → `build:wasm` (wasm-pack, `--target web --release`, `wasm-opt -O3`) → `build:ts` (tsc) |
| `pnpm engine:test` | Node tests against the real wasm (`packages/engine/test/*.test.mjs`) |
| `pnpm engine:check-types` | Fails if the committed `src/generated/` is stale |
| `cargo test --release` | Engine unit, integration and session tests. With the `ts` feature it also regenerates `packages/engine/src/generated` |
| `pnpm web:dev` | `predev` builds the engine and copies the wasm, then `next dev --webpack` on :3000 |
| `pnpm web:build` | `prebuild` does the same, then `next build --webpack` |
| `pnpm web:check` | ESLint, `tsc --noEmit` and Vitest |
| `pnpm web:test:e2e` | Playwright against a running server (`PLAYWRIGHT_BASE_URL` for production on :3001) |
| `cargo clippy --release --workspace` | Must be clean. `clippy.toml` bans std float functions in engine code (native/WASM parity); use `engine/src/math.rs` |
| `pnpm kb:build` / `pnpm kb:check` | Regenerate `docs/kb/kb.json` / validate the KB |
| `cargo run --release -p sim-runner -- play --seed 7` | One commented match. See [tools/sim-runner.md](../tools/sim-runner.md) |
| `MATCH_ARCHIVE_READ_TOKEN=… pnpm archive:fetch --url <site>` then `cargo run --release -p sim-runner -- ingest` | Pulls archived matches into `exports/archive/` and replays them natively ([web/match-archive.md](../web/match-archive.md)) |
| `MATCH_ARCHIVE_URL=file:/tmp/archive.db pnpm web:dev` | Archives completed matches into a local SQLite file. Unset, development uses an in-memory archive and production returns 503. Production uses Turso: `MATCH_ARCHIVE_URL=libsql://…` and `MATCH_ARCHIVE_AUTH_TOKEN`. See [web/match-archive.md](../web/match-archive.md) |

**Makefile:** `make` (or `make help`) lists shortcuts for the commands above
(`make install`, `make engine-build`, `make engine-test`, `make web-check`,
`make kb-check`, and so on). `make check` runs the engine build and tests, the
Rust tests, the web checks and the KB build and check. It adds
`~/.cargo/bin` to PATH, so `cargo` works from a non-login shell. The pnpm
scripts stay the source of truth; the Makefile only calls them.

**Deployment:** none yet. The target is Vercel. Vercel's build image has no
Rust or wasm-pack, so the planned route is to build in GitHub Actions and
deploy with `vercel deploy --prebuilt`; the archive needs the two
`MATCH_ARCHIVE_*` variables in the Vercel project.

## What each kind of change requires

| You changed | Then you must |
|---|---|
| **Physics, batting, fielding or anything that changes outcomes** | `cargo run --release -p sim-runner -- learn --n 5000`, then rebuild (`cargo build --release`). Batters otherwise act on stale knowledge. This changes `shots.json` and therefore `model_fingerprint()`, which invalidates old saves (by design). Then update the pinned seed-7 values (below) |
| **Behaviour in a way that should not change outcomes** | Prove it: byte-diff `sim-runner play --json` output against a worktree of the previous commit, and check that the seed-7 hash is unchanged |
| **Any public API type** (`session/types.rs` or any `ts-rs` type) | `pnpm --filter @cricket-sim/engine build:types` (or `cargo test`), commit the `generated/` diff, run `pnpm engine:check-types`, and bump `API_VERSION` (`session/types.rs`, currently 1) if the change is breaking |
| **The engine, while `next dev` is running** | The dev server copies the wasm only at start. Run `pnpm --filter @cricket-sim/web copy:wasm` or restart it, or the e2e tests will run a stale engine |
| **Seed-7 outcomes** | Update `apps/web/src/engine/determinism.test.ts` (expected hash) and the pinned result line, hash and first ball in `apps/web/e2e/live-match.spec.ts` and `match.spec.ts` |
| **Anything outside `apps/`** | Run `pnpm engine:test` and `cargo test --release` |
| **Rust API** | Also run `pnpm engine:check-types` |
| **Anything at all** | Update `docs/kb` (see [docs/kb/README.md](../README.md)), then `pnpm kb:build && pnpm kb:check` |

## Process rules (AGENTS.md and spec §26)

- Implement handoff milestones in order and validate their acceptance checks
  before moving on.
- Record objective, scope, interfaces, tests, assumptions and remaining work
  in the relevant development doc (`docs/ui-development.md` for UI work).
- Report the checks actually run, the failures, and anything unverified. A
  successful compile alone does not establish completion. Keep unfinished
  milestones explicit.
- Verify UI work with Playwright screenshots against the dev server on :3000.
  Scratch specs must live under `apps/web/e2e/` (the configured `testDir`) and
  be deleted afterwards.
- Calibration: ablate by toggling one change and running `batch --n 150`
  (about 12 s). Close gaps with mechanisms, not targets.

## Coding conventions (AGENTS.md)

- TypeScript is strict, with `noUncheckedIndexedAccess`. Use generated
  contract types, explicit props, type-only imports and discriminated unions.
- Use two-space indentation, double quotes and semicolons. Use PascalCase for
  components and types, camelCase for functions, and kebab-case for web file
  names.
- Engine code runs only in client components and the Web Worker, never
  during SSR.
- Use accessible native controls, visible focus, meaningful labels,
  colour-independent cues, and reduced-motion support.
