---
id: engine.conditions-read
title: Reading the conditions
area: engine
kind: feature
summary: ConditionsRead — how both sides form beliefs about swing, seam and turn from the look of the pitch/sky/ball plus observed movement, and how the read changes batting risk, bowling plans and captains' intent.
sources: [engine/src/conditions.rs, engine/src/sim/mod.rs, engine/src/tactics/mod.rs]
related: [engine.shot-knowledge, engine.tactics-ai, engine.pitch, engine.batting]
updated: 2026-10-21
---

# Reading the conditions

## What it is

Nobody is told the pitch's hidden state. Both sides start from what they can
see and then watch what the ball actually does. `Match::conditions_read()`
returns a `ConditionsRead { swing, seam, turn, swing_weight, seam_weight, turn_weight }`.
The values are expected magnitudes in metres, and the weights count the balls
of evidence behind each one. Every delivery records the batter's read in
`record.perception.conditions`.

## How it works

1. **Prior from the look of things** (`from_look`), worth
   `PRIOR_WEIGHT = 10` balls:
   - swing = `0.025 + 0.03·ball.shine + 0.03·cloud + 0.01·humidity`
   - seam = `0.026 + 0.05·grass + 0.035·moisture`
   - turn = `0.105 + 0.1·abrasiveness`
2. **Evidence:**
   - `observe_swing(air)`: each pace ball's air movement from **this
     innings' ball**. It is a moving average over about `SWING_MEMORY = 18`
     balls, because swing belongs to the ball and fades as the ball ages.
   - `observe_surface(spin, movement)`: movement off the pitch. It has no cap,
     and pitch evidence carries **across both innings**.
3. **Liveliness index** (0..1):
   - spin: `(turn − 0.115)/0.07`
   - pace: `(swing + seam − 0.075)/0.06`

   The index maps to Benign (< 0.3, "doing nothing"), Moderate (< 0.6,
   "doing a bit") or Lively ("doing plenty"). `swinging()`, `seaming()` and
   `turning()` give per-mode strengths.

## What the read changes (behaviour, never outcomes)

- **Batters' risk sense:** shot knowledge is learned separately per
  liveliness level ([shot-knowledge.md](shot-knowledge.md)). On a deck seen
  doing nothing they trust their shots.
- **Bowling plans** (`tactics::plan_delivery`):
  - Pace pitches it up for swing only when it is swinging, and hits a hard
    length at off stump when it seams. When nothing is happening, the
    craftier the bowler, the more they take pace off and use cutters and
    slower balls.
  - Spinners give it air and rip on a turner, and bowl flatter, quicker and
    wider when it isn't turning.
- **Captains' intent:** `batting_intent` adds `0.1·(0.5 − liveliness)`. A
  flat deck raises the par and the aggression.

## Decision

Added 2026-10-19 to close the gap between surfaces through what players read
and do, instead of tuned targets. Result (150 matches each): flat 153,
bouncy 143, turner 133, green 111.

## Gotchas

`ConditionsRead` is deliberately evidence-based. The AI must not read
`PitchSurface` cells or the true profile when making decisions
([overview/invariants.md](../overview/invariants.md)).
