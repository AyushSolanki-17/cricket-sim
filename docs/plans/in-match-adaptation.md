# Plan: batters adapt during a match

Status: **planned, not built** (2026-11-13). Follows the short-ball
investigation recorded in `docs/kb/overview/status.md` ("Short balls and
shot knowledge") and `docs/kb/overview/decisions.md` (2026-11-13).

## Objective

A batter facing the same ball again and again should learn from what it has
done in this match. Today every decision reads only the pre-learned table
(`data/knowledge/shots.json`), so a human can bowl one plan for a whole
innings and the AI keeps choosing the same shots. Real batters notice when a
length keeps getting their team-mates out and play it differently.

Out of scope: changing what slogging is worth in general (the owner wants
blind slogging to stay rewarding), AI bowling or field adaptation (a separate
follow-up, listed below), and anything that needs new saved state.

## Evidence

- Two human (MI) v AI games, 2026-11-13: 69 short (10 m) middle-stump
  balls, 36 runs, 12 wickets. The AI slogged 32% of them for 0.36 runs and a
  27% out-rate, and kept slogging after each wicket.
- `sim-runner batch --short-ball` (physics-0.7): against the plan the AI
  scores 2.01 runs a ball overall, but at a required rate of 14+ it slogs
  about a third of short balls for 1.32 runs and a 7.8% out-rate.
- Neither the table nor the batter changes during the innings, whatever
  happens.

## Design

### Match memory, derived from the records

`Match::records` already holds every delivery. A pure function builds a
**match memory** from it: the same `(pace/spin, length band, line band,
shot) → {n, runs, outs}` cells as `ShotKnowledge`, plus a per-ball-type
**danger** cell `(pace/spin, length band, line band) → {balls, false shots,
outs}`. A false shot is a miss, edge, top edge or leading edge, recorded
whatever the shot was.

- **What counts:** balls this innings at full weight, and balls of earlier
  innings on this pitch at `PITCH_MEMORY` weight (start at 0.5). Batters
  watch from the dugout, so team-mates' balls count as well as their own.
  The striker's own balls could count extra (`OWN_WEIGHT`, start at 1.5).
- **Conditions:** the memory ignores liveliness, because all its balls come
  from one pitch and sky. The conditions read already moves with the match.
- **Derived, never stored:** the memory is a function of `records`, so saves,
  replays and the state hash need nothing new. It draws no RNG, so keyed
  streams are untouched. Cache it on `Match` and update it per ball (a full
  rebuild is about 240 records × a few cells, also fine).

### Blending into the decision

In `batting::decision::decide`, after the table's estimate `e` for a shot:

```
runs = (m.runs + K · e.runs) / (m.n + K)
out  = (m.outs + K · e.out)  / (m.n + K)
```

Here `m` is the match-memory cell, and `K = MATCH_PRIOR` (start at 40). The
table becomes the prior and the match is the evidence.

Shots the batter has not tried against that ball still learn through the
danger cell. If false shots on that ball type are running above the table's
expectation, scale the risk of attacking shots there by
`clamp(observed_false / expected_false, 1, DANGER_CAP)` (start the cap at
2). It applies only to attacking shots, never to defence or leave.

- Add `DecisionInput.memory: Option<&MatchMemory>`. `None` (for example in
  `learn`, which must not adapt) leaves the current behaviour exactly.
- Humans' batters adapt too. The engine owns shot choice for both sides, so
  this is fair and adds no UI logic.

### Guardrails

- One wicket must not teach a batter never to play a shot. `K = 40` means a
  cell needs roughly a dozen balls to move a long way. Also cap the change
  per cell (for example, the out-rate at most 2.5× the table's).
- Adaptation is shrinkage, not a trigger, so a human cannot flip the AI's
  behaviour with one ball. Baiting with alternate lengths dilutes the
  evidence on its own.
- Memory never crosses matches.

## Interfaces

- `engine/src/batting/memory.rs` (new): `MatchMemory`, built by
  `MatchMemory::from_records(&[DeliveryRecord], innings, pitch weights)`,
  with `cell(...)` and `danger(...)`.
- `engine/src/batting/decision.rs`: the blend and the danger scale, behind
  `Option`.
- `engine/src/sim/mod.rs` and `sim/delivery.rs`: build or cache the memory
  and pass it through `DeliveryContext`.
- No API, WASM or TS change. No save-format change.
- Optional presentation, later: a commentary line when a batter's choice
  shifts ("Rana has stopped going after the short ball"), from a
  presentation-only diff with no RNG draws.

## Tests and calibration

1. Unit tests: memory from records (weights, innings filter, false-shot
   counting); the blend equals the table with an empty memory; the cap holds.
2. Session test: a scripted human who bowls 10 m at middle stump all
   innings. The AI's slog share against it in overs 11–20 must fall below
   that in overs 1–10, by a margin to be set from the probe.
3. `sim-runner batch --short-ball`: report outs/ball and slog share by
   over block (1–5, 6–10, 11–15, 16–20). Target: the out-rate falls across
   the innings, and the overall runs/ball rises.
4. Calibration guard, `batch --n 300` on flat and green: first-innings
   means within ±4 runs of physics-0.7 (154.3 flat, 117.5 green), chase
   wins 45–58%. AI-v-AI bowlers vary their plans, so adaptation should
   barely move these.
5. Determinism: `cargo test --release`, the WASM model guard and the web
   determinism test, then repin as usual.
6. Bump `MODEL_VERSION` (physics-0.8) and regenerate the model guard and
   pinned hashes. No relearn is needed, because the table is unchanged and
   `learn` passes `memory: None`.

## Steps

1. `MatchMemory` and its unit tests, unused (outcome-neutral; byte-diff
   `play --json` against HEAD).
2. Wire the memory into `decide` behind a constant set to off, then on;
   add the over-block report to `--short-ball`.
3. Tune `K`, the weights and the danger cap against the probe and the
   calibration guard.
4. Session test, version bump, repin, KB (`engine/batting.md`,
   `engine/shot-knowledge.md`, status, decisions, testing).

## Follow-ups (not in this plan)

- **AI bowling and field adaptation.** The AI's field for its own short
  balls leaks runs: in `batch --short-ball` on a green pitch at Wankhede, the
  human's field cut the AI's runs off those balls from 1.57 to 1.08 a ball.
  The AI's bowling plans could likewise favour what is working against
  this batter, using the same memory from the bowling side.
- **Chase realism.** At very high required rates the AI keeps swinging at
  8 or 9 down. Whether a hopeless chase should switch to batting out the
  overs is a separate question for the owner.
