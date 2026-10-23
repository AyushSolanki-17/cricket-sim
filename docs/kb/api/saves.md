---
id: api.saves
title: Saves, replay and the state hash
area: api
kind: concept
summary: Event-sourced SavedMatch (config + commands + hashes/versions), how load replays and verifies, what the state hash and model fingerprint cover, and why saves get rejected.
sources: [engine/src/session/mod.rs, engine/src/session/types.rs, engine/src/lib.rs, engine/src/sim/mod.rs]
related: [engine.determinism, api.session, web.analysis-saves-exports, engine.shot-knowledge]
updated: 2026-10-23
---

# Saves, replay and the state hash

## `SavedMatch`

`{ api_version, engine_version, model_fingerprint, config, commands: [Command], state_hash }`.
This is event sourcing: replaying the accepted commands reproduces the match
exactly. Saves are small (a few KB), and they fully reproduce the match for
bug reports.

## `state_hash()`

A 16-hex-digit string. It is an FNV-style hash over the JSON of
`(innings, records.len(), ball condition, batting_first, result)`, combined
through `hash_key` with the record count and `Match::digest` (a rolling hash
of every delivery record's bytes). **Any change to any record changes it.**

## `model_fingerprint()` (`lib.rs`)

`"{MODEL_VERSION}+{8 hex digits}"`, where `MODEL_VERSION = "physics-0.2"` (bumped 2026-10-23 for the swing gain and the angle-based conditions read)
and the suffix hashes the embedded `data/knowledge/shots.json`. It changes
when the shot knowledge is re-learned or `MODEL_VERSION` is bumped. Bump
`MODEL_VERSION` whenever simulation behaviour changes.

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
