---
id: api.saves
title: Saves, replay and the state hash
area: api
kind: concept
summary: Event-sourced SavedMatch (config + commands + hashes/versions), how load replays and verifies, what the state hash and model fingerprint cover, and why saves get rejected.
sources: [engine/src/session/mod.rs, engine/src/session/types.rs, engine/src/lib.rs, engine/src/sim/mod.rs, engine/src/session/tests.rs, engine/tests/fixtures/model-guard.json]
related: [engine.determinism, api.session, web.analysis-saves-exports, engine.shot-knowledge, web.match-archive]
updated: 2026-11-22
---

# Saves, replay and the state hash

## `SavedMatch`

`{ api_version, engine_version, model_fingerprint, config, commands: [Command], state_hash }`.
This is event sourcing: replaying the accepted commands reproduces the match
exactly. Saves are small (a few KB), and they fully reproduce the match for
bug reports.

## `state_hash()`

A 16-hex-digit string. It is an FNV-style hash over the JSON of
`(innings, records.len(), ball condition, batting_first, result, (team sheets,
substitutions))` (substitutions sorted by innings, ball and team), combined
through `hash_key` with the record count and `Match::digest` (a rolling hash
of every delivery record's bytes). **Any change to any record changes it.**

## `model_fingerprint()` (`lib.rs`)

`"{MODEL_VERSION}+{8 hex digits}"`, where `MODEL_VERSION = "physics-0.8"` (bumped 2026-11-22 for the batter seeing the keeper and bowler, dive launch time, the leg glance's arc and relearned shot knowledge; `physics-0.7` was 2026-11-13 for shot knowledge learned with bowling exploration and neighbour shrinkage in the estimate; `physics-0.6` was 2026-11-01, for IPL team sheets after the toss and the AI's Impact Player; `physics-0.5` was 2026-10-28, for edges that carry, leading edges and the Slog line window; `physics-0.4` was 2026-10-27, for native/WASM float parity; `physics-0.3` was 2026-10-26, for wicketkeeping: line reading, takes and keeper catches; `physics-0.2` was 2026-10-23, for the swing gain and the angle-based conditions read)
and the suffix hashes the embedded `data/knowledge/shots.json`. It changes
when the shot knowledge is re-learned or `MODEL_VERSION` is bumped. Bump
`MODEL_VERSION` whenever simulation behaviour changes.

**Model guard (2026-10-24).** `engine/tests/fixtures/model-guard.json` is a
finished human-vs-AI save (seed 7, catalog teams 0 and 1, every
recommendation accepted). The `model_guard_replays_under_the_current_fingerprint`
test loads it. The test fails, with instructions, when:

- outcomes change but the fingerprint does not ("bump `MODEL_VERSION`"), or
- the fingerprint changes ("regenerate the guard").

Regenerate with `UPDATE_MODEL_GUARD=1 cargo test --release model_guard`.

The guard exists because user saves and exports are only replayable and
comparable if every change to outcomes also changes the fingerprint. Before
the guard, several behaviour changes shipped without a bump, so physics-0.1
covered more than one model. The guard only catches changes that its one
match exercises; rare paths still rely on the manual bump.

**What is not in the fingerprint, and why that is safe:** team, ground,
pitch, weather and rules data. `MatchConfig` embeds the full specs, so a
save carries its own copy, and catalog edits never change an existing
replay. Rules also carry their own `version` (`ipl-t20-2`).

`API_VERSION` 2 (2026-11-01): the `Ruleset` wire shape changed and team
sheets and substitutions became commands, so API-1 saves are refused as
`incompatible_version`. The model guard save (seed 7) now contains
`team_sheet` and `substitute` commands; its hash is `2c0c00f334964073`.

## `MatchSession::load(saved)`

1. `api_version` ≠ `API_VERSION` → `incompatible_version { what: "API version" }`.
2. Fingerprint ≠ current → `incompatible_version { what: "simulation model" }`.
   Old saves are refused rather than replayed inaccurately.
3. Build `MatchSession::new(config)` (which can fail with `invalid_config`).
4. For each command: step until a pending decision accepts it, then submit.
   A failure → `replay_failed { command_index, error }`.
5. Step on until the hash matches or the match ends. A mismatch →
   `replay_diverged { expected_hash, actual_hash }`.
6. Clear the replay's events (they already happened). Only what comes next
   is announced.

## Web handling (`docs/ui-handoff.md` M5)

- `incompatible_version`: tell the user the save is from an older engine
  version and offer a fresh start.
- `replay_diverged`: report the save as corrupt.

Browser storage and exports: see
[web/analysis-saves-exports.md](../web/analysis-saves-exports.md).

## Online play (future)

The same property supports multiplayer: a server runs the `MatchSession`,
clients send commands, and the state hash detects desyncs.
