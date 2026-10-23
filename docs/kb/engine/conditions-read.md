---
id: engine.conditions-read
title: Reading the conditions
area: engine
kind: feature
summary: ConditionsRead — how both sides form beliefs about swing, seam and turn from the look of the pitch/sky/ball plus observed movement, and how the read changes batting risk, bowling plans and captains' intent.
sources: [engine/src/conditions.rs, engine/src/sim/mod.rs, engine/src/tactics/mod.rs, engine/src/events.rs]
related: [engine.timeline-tracking, engine.shot-knowledge, engine.tactics-ai, engine.pitch, engine.batting]
updated: 2026-10-23
---

# Reading the conditions

## What it is

Nobody is told the pitch's hidden state. Both sides start from what they can
see and then watch what the ball actually does. `Match::conditions_read()`
returns a `ConditionsRead { swing, seam, turn, swing_weight, seam_weight, turn_weight }`.
The values are expected magnitudes **in degrees**, the way ball tracking
quotes them. Swing is the angle over the standard 12 m flight
(`tracking::standard_swing_degrees`, from the curvature), so a full ball is
no stronger evidence than a good length. Seam and turn are the deviation
angle off the pitch (`DeliveryRecord::deviation_deg`). The weights count the
balls of evidence behind each one. Every delivery records the batter's read in
`record.perception.conditions`.

## How it works

1. **Prior from the look of things** (`from_look`), worth
   `PRIOR_WEIGHT = 10` balls:
   - swing° = `0.1 + 0.12·ball.shine + 0.12·cloud + 0.04·humidity`
   - seam° = `0.21 + 0.4·grass + 0.28·moisture`
   - turn° = `1.5 + 1.45·abrasiveness`
2. **Evidence:**
   - `observe_swing(deg)`: each pace ball's standard-flight swing angle from
     **this innings' ball**. It is a moving average over about `SWING_MEMORY = 18`
     balls, because swing belongs to the ball and fades as the ball ages.
   - `observe_surface(spin, deg)`: the deviation angle off the pitch, for
     balls that pitched in front of the stumps. It has no cap,
     and pitch evidence carries **across both innings**.
3. **Liveliness index** (0..1):
   - spin: `(turn° − 1.5)/1.0`
   - pace: `(2·swing° + seam° − 0.6)/0.48`. A degree of swing over 12 m
     moves the ball about twice as far as a degree of seam from a good
     length, so it counts double.

   The index maps to Benign (< 0.3, "doing nothing"), Moderate (< 0.6,
   "doing a bit") or Lively ("doing plenty"). `swinging()` (`(swing° − 0.14)/0.2`),
   `seaming()` (`(seam° − 0.2)/0.4`) and `turning()` (`(turn° − 1.42)/1.0`)
   give per-mode strengths, each clamped to 0..1.5.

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

**2026-10-23: read in angles.** The read moved from metres to angles. The
old metre values were length-biased: a fuller ball swings more cm for the
same curve, and a shorter ball deviates more cm at the stumps for the same
kick. The constants were converted with ratios measured by `sim-runner batch`
(about 4° per metre of swing over 12 m, 8° per metre of seam and 14.4° per
metre of turn), and the spin thresholds were then trimmed so the share of
each read matched the metre version. With 100 matches on a flat deck, pace
is read as 24% "doing a bit" and 10% "doing plenty", and spin as 15%
"doing a bit", close to the metre version's 20%, 12% and 14%.

## Gotchas

`ConditionsRead` is deliberately evidence-based. The AI must not read
`PitchSurface` cells or the true profile when making decisions
([overview/invariants.md](../overview/invariants.md)).
