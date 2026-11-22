---
id: overview.repository-map
title: Repository map
area: overview
kind: reference
summary: Every directory and notable file in the repository, what it contains and which KB page covers it.
sources: [engine/src/lib.rs, apps/web/src, packages/engine/src, tools/sim-runner/src/main.rs, data]
related: [overview.architecture, overview.workflows]
updated: 2026-11-22
---

# Repository map

## Root

| Path | Purpose |
|---|---|
| `MASTER_SPEC.md` | Product specification (the source of product intent) |
| `AGENTS.md`, `CLAUDE.md` | Agent rules: ownership, conventions, validation, KB maintenance |
| `README.md` | Quick start |
| `docs/engine.md`, `docs/api.md` | Long-form engine and API docs, for humans |
| `docs/ui-handoff.md` | UI brief: milestones M0–M6, rules, coordinates, acceptance checks |
| `docs/ui-development.md` | Per-increment UI development log (objective, scope, verification) |
| `docs/kb/` | This knowledge base |
| `tools/kb/kb.mjs` | KB index builder and checker (`pnpm kb:build`, `pnpm kb:check`) |
| `Cargo.toml` | Rust workspace; `serde_json` has `float_roundtrip`; release profile has line tables |
| `package.json` | pnpm root scripts (`engine:*`, `web:*`, `kb:*`); `packageManager: pnpm@10.18.3` |
| `exports/` | Target folder for completed-match JSON exports from the browser |
| `match-*-40066bdd9f7ac540.*` | Untracked analysis artefacts from one match; not part of the product |

## `engine/src` (crate `cts-engine`)

| File | KB page |
|---|---|
| `lib.rs`: module list, `ENGINE_VERSION`, `MODEL_VERSION = "physics-0.8"`, `model_fingerprint()` | [api/saves.md](../api/saves.md) |
| `format/mod.rs` (`MatchFormat`, innings order, results), `rules/presets.rs` (IPL, T20I) | [engine/formats.md](../engine/formats.md) |
| `rules/substitution.rs`, `tactics/selection.rs` (AI sheet and Impact Player) | [engine/impact-player.md](../engine/impact-player.md) |
| `math.rs` (libm wrappers, `sq`, Vec2/Vec3), `rng.rs` (keyed streams); root `clippy.toml` bans std float functions | [engine/determinism.md](../engine/determinism.md) |
| `geometry.rs`: frames and pitch constants | [overview/coordinates.md](coordinates.md) |
| `ballistics.rs`: flight, swing, Magnus, bounce, hit ball | [engine/physics.md](../engine/physics.md) |
| `pitch.rs`: profiles, patches, wear grid | [engine/pitch.md](../engine/pitch.md) |
| `ball.rs`, `environment.rs`, `ground.rs` | [engine/ball-weather-ground.md](../engine/ball-weather-ground.md) |
| `delivery/mod.rs`, `delivery/execution.rs` | [engine/bowling.md](../engine/bowling.md) |
| `players.rs`, `content.rs` | [engine/players-content.md](../engine/players-content.md) |
| `batting/*` (perception, footwork, decision, knowledge, contact, technique) | [engine/batting.md](../engine/batting.md), [engine/shot-knowledge.md](../engine/shot-knowledge.md) |
| `conditions.rs` | [engine/conditions-read.md](../engine/conditions-read.md) |
| `fielding/mod.rs`, `running.rs` | [engine/fielding-running.md](../engine/fielding-running.md) |
| `rules/mod.rs`, `rules/state.rs` | [engine/rules.md](../engine/rules.md) |
| `tactics/mod.rs` (AI captain, bowling planner, fields, intent) | [engine/tactics-ai.md](../engine/tactics-ai.md) |
| `sim/mod.rs` (Match state machine), `sim/delivery.rs` (one ball) | [engine/match-state.md](../engine/match-state.md), [engine/delivery-pipeline.md](../engine/delivery-pipeline.md) |
| `events.rs`, `commentary.rs`, `scorecard.rs` | [engine/records-commentary.md](../engine/records-commentary.md) |
| `timeline.rs`, `tracking.rs` | [engine/timeline-tracking.md](../engine/timeline-tracking.md) |
| `session/mod.rs`, `session/types.rs`, `session/tests.rs` | [api/session-api.md](../api/session-api.md) |
| `engine/tests/*.rs`: physics, invariants, technique | [overview/testing.md](testing.md) |

## Other crates and packages

| Path | KB page |
|---|---|
| `bindings/wasm/src/lib.rs` | [api/wasm-ts-package.md](../api/wasm-ts-package.md) |
| `packages/engine/src/{index,worker,worker-client,protocol}.ts`, `scripts/gen-types.mjs`, `test/*.mjs` | [api/wasm-ts-package.md](../api/wasm-ts-package.md) |
| `packages/engine/src/generated/` (145 files, generated, committed, never hand-edited) | [api/wasm-ts-package.md](../api/wasm-ts-package.md) |
| `tools/sim-runner/src/main.rs`, `ingest.rs`, `bench.rs`; `data/bench/human/*.json` (bench fixtures) | [tools/sim-runner.md](../tools/sim-runner.md) |
| `data/teams/*.json`, `data/grounds/*.json`, `data/knowledge/shots.json` | [data/content-files.md](../data/content-files.md) |

## `apps/web/src`

| Path | KB page |
|---|---|
| `app/`: routes `/`, `/new`, `/match/[id]`, `/debug`; `globals.css` (about 4.1k lines, all styling) | [web/architecture.md](../web/architecture.md) |
| `app/api/matches/route.ts`, `server/match-archive/*` (archive rules, replay, store port and adapters), `game/match-upload.ts`, `storage/match-outbox.ts` | [web/match-archive.md](../web/match-archive.md) |
| `engine/`: `connect.ts`, `engine.worker.ts`, `controller.ts` (+ tests) | [web/architecture.md](../web/architecture.md) |
| `components/game-provider.tsx`, `client-game.tsx`, `engine-lab.tsx` | [web/architecture.md](../web/architecture.md) |
| `components/panels/match-setup.tsx`, `playing-xi.tsx`, `team-sheet-panel.tsx`, `squad.tsx`, `pitch-workshop.tsx`, `toss-panel.tsx` | [web/match-setup.md](../web/match-setup.md) |
| `components/match/*`, `components/ground/*` | [web/live-match.md](../web/live-match.md) |
| `components/panels/bowling-panel.tsx`, `delivery-controls.tsx`, `live-decisions.tsx`, `impact-player.tsx`, `plan-tracking.tsx` | [web/decision-panels.md](../web/decision-panels.md) |
| `components/tracking/*`, `game/tracking.ts` | [web/ball-tracking.md](../web/ball-tracking.md) |
| `game/*.ts`: pure helpers (timeline, playback, tracking, bowling-plan, dials, field-book, format, ground-geometry, config, delivery-label, highlights, wicket, pitch-material, build-info) | the relevant web page |
| `storage/matches.ts`, `storage/exports.ts`, `components/match/match-analysis.tsx`, `match-export-button.tsx` | [web/analysis-saves-exports.md](../web/analysis-saves-exports.md) |
| `storage/theme.ts`, `components/theme-toggle.tsx`, `app/globals.css` (tokens) | [web/visual-design.md](../web/visual-design.md) |
| `apps/web/e2e/*.spec.ts`, `toss.ts` | [overview/testing.md](testing.md) |
| `apps/web/scripts/copy-wasm.mjs`: copies wasm to `public/cts_engine_bg.wasm` | [overview/workflows.md](workflows.md) |
| `apps/web/scripts/fetch-archive.mjs` (`pnpm archive:fetch`) | [web/match-archive.md](../web/match-archive.md) |

## Ignored build outputs

`target/`, `node_modules/`, `packages/engine/dist/`, `packages/engine/wasm/`,
`.next/`, `apps/web/public/cts_engine_bg.wasm` (copied). `.pnpm-store/` is
present but untracked.
