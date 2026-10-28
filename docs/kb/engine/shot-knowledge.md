---
id: engine.shot-knowledge
title: Learned shot knowledge
area: engine
kind: feature
summary: The learned table of expected runs and dismissal rate per shot × ball type × conditions that batters choose from; its dimensions, shrinkage, how `sim-runner learn` produces it, and its coupling to the model fingerprint.
sources: [engine/src/batting/knowledge.rs, data/knowledge/shots.json, tools/sim-runner/src/main.rs, engine/src/lib.rs]
related: [engine.batting, engine.conditions-read, tools.sim-runner, api.saves, overview.workflows]
updated: 2026-10-28
---

# Learned shot knowledge

## What it is

Batters do not use hand-tuned run values. `data/knowledge/shots.json` is a
table of **runs and outs per observation** for each cell. The engine itself
learns it by playing thousands of innings in which batters choose shots at
random. Because the numbers come from the engine, the batters' expectations
stay consistent with the physics. If a slog to a good-length ball on the
stumps gets people out, batters learn that and stop playing it.

## Dimensions (`knowledge.rs`)

`cells` is a flat `Vec<Cell { n, runs, outs }>` indexed by
`(spin?, liveliness, length band, line band, shot)`:

| Dimension | Values |
|---|---|
| Pace or spin | 2 |
| Liveliness (`conditions::Liveliness`) | Benign "doing nothing", Moderate "doing a bit", Lively "doing plenty" |
| Length (pace-equivalent m, edges `[2.5, 4.5, 7.0, 9.5, 11.5]`) | yorker/full toss, full, good, back of length, short, bouncer |
| Line (off-positive m at the stumps, edges `[0.45, 0.17, −0.17, −0.40]`) | wide off, outside off, stumps, pads, down leg |
| Shot | the 22 in `batting::SHOTS` |

That is 2 × 3 × 6 × 5 × 22 = 3,960 cells. `model_version` records
`MODEL_VERSION`.

## How estimates work (`ShotKnowledge::estimate`)

The estimate shrinks the cell towards the shot's average in the same
pace/spin and liveliness, with `PRIOR_WEIGHT = 25` observations:
`runs = (c.runs + 25·prior_rate)/(c.n + 25)`, and the same for outs. With no
data at all the prior is 0.5 runs and a 0.1 out-rate.

Example of the conditions effect: forward defence on a good length at the
stumps gets a batter out about 2% of the time when the read is "nothing" and
about 9% when it is "plenty".

## Producing it

```sh
cargo run --release -p sim-runner -- learn --n 5000   # explore policy: uniform random shots
cargo build --release                                  # re-embed (include_str!)
```

`learn` cycles the pitches (flat, turner, green, bouncy) and the grounds
(chinnaswamy, wankhede, chepauk) with RCB vs MI, plays with `BattingPolicy::Explore`, and records each
delivery's (pace/spin, conditions read, pitched length, line, shot) → runs
and dismissal.

The bundled table was re-learned on 2026-10-28 for `physics-0.5` (edges
that carry, leading edges, the Slog's narrower line window), with
`learn --n 5000` on RCB vs MI. Example of what it learned: the slog at a
good-length pace ball outside off was the best option in its cell under
`physics-0.4` (2.5 runs/ball, 12.7% out), and batters slogged 23% of
pace balls outside off. They now slog about 10%.

## Invariants and gotchas

- **Any change to physics, batting, fielding or running → re-learn and
  rebuild.** Otherwise batters act on stale experience.
- The table is embedded at compile time, and `model_fingerprint()` hashes
  it. A new table **invalidates every existing save** (by design).
- `ShotKnowledge::builtin()` silently falls back to an **empty** table if
  the JSON fails to parse or the cell count differs (for example after you
  add a shot, a band or a liveliness level). Decisions then use heuristics.
  Re-learn whenever the dimensions change.
- Never edit `shots.json` by hand, and never edit it as part of UI work.
