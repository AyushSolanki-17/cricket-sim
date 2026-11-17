---
id: ml.opportunities
title: AI and ML opportunities (research backlog)
area: ml
kind: concept
summary: Unbuilt ideas for machine-learning and deep-learning models in the simulator (win probability, a learned shot policy, a search- or RL-based captain, opponent modelling), ranked, with the constraints any model must respect; research notes, not implemented features.
sources: [data/knowledge/shots.json, engine/src/batting/knowledge.rs, tools/sim-runner/src/main.rs, MASTER_SPEC.md]
related: [engine.shot-knowledge, engine.tactics-ai, engine.determinism, api.saves, tools.sim-runner, overview.status, web.match-archive]
updated: 2026-11-13
---

# AI and ML opportunities (research backlog)

## What it is

A parking place for ML and deep-learning ideas, recorded on 2026-10-23
for further research. **None of this is implemented or decided.** When an
idea moves into development, give it its own page in this folder and record
the decision in [decisions.md](../overview/decisions.md).

## What already exists

The engine already has one learned model. `data/knowledge/shots.json` is a
tabular value model: `sim-runner learn` plays innings with uniform random
shot choice (`BattingPolicy::Explore`) and records runs and outs in 3,960
cells (pace/spin × liveliness × length × line × shot). Batters estimate
each shot's value from those cells, shrunk toward the neighbouring lengths
and lines and then the shot's overall rate, with `PRIOR_WEIGHT = 25` at each
level. Since 2026-11-13 the bowlers explore too (40% of deliveries at a
random length and line). In ML terms this is a contextual bandit with
uniform exploration and hierarchical Bayesian shrinkage. Batters do not yet
update it during a match ([plan](../../plans/in-match-adaptation.md)). See
[shot knowledge](../engine/shot-knowledge.md).

## Candidate ideas (suggested order)

### 1. Win-probability model (recommended first)

- **Why:** `MASTER_SPEC.md` (analysis section) asks for a "win-probability
  timeline, clearly labelled as a model estimate". It is display-only, so
  it cannot change outcomes or the state hash.
- **Data:** millions of match states from simulated matches (a new
  `sim-runner` export, built on `batch`). Possible features: innings, balls
  left, wickets in hand, runs needed or scored, pitch, ground, remaining
  batting quality and bowler overs left. Label: the final result.
- **Model:** a GBDT or small MLP; judge it on calibration (reliability
  curves, Brier score) as well as accuracy.
- **Side benefit:** it builds the pipeline the other ideas reuse: engine →
  dataset → offline Python training → weights embedded in Rust. It also
  gives later models a value function (ΔWP).

### 2. Function-approximator shot policy

- **Gap it closes:** the table bins continuous inputs (length, line, pace,
  movement) coarsely and **ignores match situation**. A slog needing 12 an
  over is valued the same as one needing 6.
- **Idea:** a small network over continuous ball features plus game state,
  trained on explore-policy data. Its target could be risk-aware (ΔWP from
  idea 1) instead of expected runs and out-rate.
- **Cost:** it affects outcomes, so it changes `model_fingerprint()` and
  invalidates saves, as re-learning does today.

### 3. AI captain using search or RL

- **Idea:** MCTS over bowler choice, fields and delivery plans with the WP
  model as the value function, or a policy trained through self-play.
- **Obstacles:** about 80 ms per simulated match today (150 matches take
  about 12 s in `batch`). The [AI captain](../engine/tactics-ai.md) must stay
  explainable and must issue the same commands a human can.

### 4. Opponent modelling

`MASTER_SPEC.md` work item 10 ("AI planning and opponent modelling"):
learn a batter's weak zones during a match. Bayesian updating probably fits
better than deep learning.

### Diagnostic only: comparison with real data

Comparing simulated and real ball-by-ball distributions (for example, open
Cricsheet data) can show which mechanism is wrong. **Do not fit engine
parameters to real rates.** That goes against the calibration approach of
closing gaps with cricket mechanisms.

## Constraints any model must respect

- **Training data:** real human matches now arrive in the match archive
  (2026-10-27) as replayable saves; the commands are the player's decisions.
  `pnpm archive:fetch` then `sim-runner ingest --json` turns them into a
  per-delivery dataset with human-vs-AI decision flags. See
  [match archive](../web/match-archive.md).
- **Offline:** no remote services at inference. Embed weights in the build and run
  inference in Rust (native and WASM). A hand-written MLP forward pass is
  enough. `tract` or `candle` add bundle weight.
- **Determinism:** inference must give bit-identical results on native and
  WASM. Use `libm` maths, avoid SIMD and fused multiply-add, and take any
  randomness from keyed RNG streams. See [determinism](../engine/determinism.md).
- **Fingerprint:** weights that affect outcomes must feed into
  `model_fingerprint()`. See [saves](../api/saves.md).
- **No learned physics:** models drive decisions (shot choice, captaincy)
  or analysis (WP). They must not replace ball flight, contact or
  adjudication. Runs and wickets must still come from causal mechanisms.
- **Explainability:** AI decisions should still be explainable to the
  player.

## Open gaps

- Nothing here has been prototyped or measured.
- Open questions: training-data volume per idea; native/WASM float parity
  for an MLP (the engine itself is at parity since physics-0.4, enforced by clippy and a test); the WASM bundle-size budget; where Python training code
  should live (the spec's layout lists a `pyproject.toml`).

## Quick answers

- *Is there ML in the engine today?* Yes, one table: learned shot values in
  `shots.json`. It is a contextual bandit, not a neural network.
- *Where should ML work start?* Win probability: display-only, and it
  builds the pipeline the other ideas reuse.
