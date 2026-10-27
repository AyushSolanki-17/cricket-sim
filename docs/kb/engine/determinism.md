---
id: engine.determinism
title: Determinism and keyed randomness
area: engine
kind: concept
summary: How the engine stays bit-reproducible — keyed xoshiro256++ streams per subsystem, libm maths, float-roundtrip JSON — and the list of streams.
sources: [engine/src/rng.rs, engine/src/math.rs, Cargo.toml, engine/src/sim/delivery.rs]
related: [api.saves, overview.invariants, engine.delivery-pipeline, web.match-archive]
updated: 2026-10-27
---

# Determinism and keyed randomness

## What it is

The same config, seed and command list always produce the same match on any
platform. This guarantee underpins saves, replays, desync detection and
reproducible bug reports.

## How it works

- **Generator:** xoshiro256++, seeded through SplitMix64 (`rng.rs::Rng`).
  Normal deviates use Box–Muller with `libm` `ln`, `cos` and `sqrt`.
- **Keyed streams:** `MatchSeed::rng(stream, key)` hashes
  `(match seed, stream id, key path)` into a fresh generator. Every logically
  distinct decision draws from its own stream and key, so a new draw in one
  subsystem never shifts another subsystem's numbers. Per-ball keys are
  `[innings_index, seq, extra]`.
- **Maths:** every transcendental goes through `math.rs`, which wraps the
  pure-Rust `libm`. IEEE `+ - * / sqrt` are correctly rounded everywhere, and
  Rust never fuses `a*b+c` on its own.
- **Serialisation:** `serde_json` has the `float_roundtrip` feature (workspace
  `Cargo.toml`), so floats survive JSON round trips through saves and the
  worker.
- **Fixed per-cell pitch texture** comes from a deterministic per-cell RNG
  (`hash_key(texture_seed, [cell])`).
- **Player generation** jitter is seeded from a name hash and the player id
  (`content.rs::build_player`), so it is independent of the match seed.

## Streams (`rng::Stream`)

| Stream | Id | Used for |
|---|---|---|
| `Toss` | 1 | Toss winner (`below(2)`) |
| `Execution` | 2 | Release, execution error, over rhythm |
| `Perception` | 3 | The batter's read and observation noise |
| `Decision` | 4 | Shot softmax |
| `Contact` | 5 | Bat execution noise |
| `Pitch` | 6 | Per-impact bounce jitter and seam noise |
| `Fielding` | 7 | Reactions, catches, pickups, throws |
| `Running` | 8 | Run decisions and estimates |
| `Tactics` | 9 | AI choices (bowler, plans, reactions) |
| `Umpiring` | 10 | Reserved; currently unused (LBW and umpire's call are geometric) |
| `Footwork` | 11 | Premeditation and committing the feet |

## Invariants and gotchas

- **Never reuse a stream id for a new purpose, and never renumber them.**
  Add a new variant with a new id instead.
- Presentation-only features (previews, tracking, `auto_field`) must draw no
  random numbers. `preview_delivery` and `seam_intent` with `rng = None`
  deliberately skip the draws.
- Do not use `f64::sin` and similar directly in authoritative code. Use
  `crate::math::*`.
- **Known violation (found 2026-10-27): native and WASM disagree.** The
  checked-in `model-guard.json` replays natively, but in WASM it ends with
  `d390c3d565ccc9b4` instead of `c74acc8dd0ffb841`. Over its 237 deliveries,
  41 floats differ in the last bit; runs, wickets and the result are
  identical. The first differences are `tracking.intended.swing_deg`
  (delivery 0.3) and `decision.utility` (delivery 10.3), which match the
  std `atan2` in `tracking.rs` (lines 216 and 225) and the std `ln` in
  `batting/decision.rs:439`. The std `powi` calls (batting, pitch, tactics)
  are also unverified. Fixing them changes outcomes: bump `MODEL_VERSION`,
  regenerate the model guard and update the pinned seed-7 values. Until
  then, saves from the browser can only be verified with the WASM engine
  (the match archive does this). No test compares native with WASM.
- Proof of neutrality for a refactor: run
  `sim-runner play --seed 7 --json /tmp/a.json` on both commits and byte-diff
  the output.

## Quick answers

- *Why did the state hash change after my "harmless" change?* You probably
  added or reordered an RNG draw, or changed a float expression's evaluation
  order.
