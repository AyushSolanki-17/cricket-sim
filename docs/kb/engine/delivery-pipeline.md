---
id: engine.delivery-pipeline
title: The causal chain of one delivery
area: engine
kind: concept
summary: The 15 stages resolve_delivery runs for every ball — orders, release, aim, error, flight, bounce, perception, footwork, decision, contact, hit flight, fielding, missed balls, running, rules — with module and RNG stream for each.
sources: [engine/src/sim/delivery.rs, engine/src/sim/mod.rs, docs/engine.md]
related: [engine.bowling, engine.physics, engine.batting, engine.fielding-running, engine.rules, engine.determinism, engine.timeline-tracking, engine.match-state]
updated: 2026-10-21
---

# The causal chain of one delivery

## What it is

`sim::delivery::resolve_delivery(ctx: &DeliveryContext) -> DeliveryOutcome`
resolves one ball end to end. `Match::deliver(field, intent, batting, running)`
calls it after building the context: rules, seed, innings index, ball `seq`,
teams, ground, pitch, weather, ball condition, over rhythm and fatigue,
`recent_balls()` and `conditions_read()`. **No stage picks an outcome
directly.**

```
plan → execute → true flight → perception → footwork → decision → contact →
  (hit flight → fielding → running)  or  (pad / body / stumps / keeper) → facts → rules → record
```

## Stages

| # | Stage | Module | RNG stream | What decides it |
|---|---|---|---|---|
| 1 | Orders | `session`, `tactics` | `Tactics` (AI, in `sim/mod.rs`), `Footwork` | Field, delivery intent and batting intent from a human command or `Match::ai_*`. The batter may premeditate (`footwork::premeditate`). A bowler who spots early movement can change the ball (`tactics::react_to_early_movement`). `record.intent` is then the ball actually attempted and `bowler_reacted` is set |
| 2 | Release | `delivery/execution.rs` | `Execution` | Arm, side and crease set the hand's lateral offset. The front heel lands near the popping crease (a no-ball if no part is behind the line). The back foot must land inside the return crease |
| 3 | Aim | `execution::solve_aim` | — | Shooting solve for elevation and azimuth that pitch on the target length and pass the target line, **under the bowler's expected (nominal) pitch** |
| 4 | Execution error | `execution::execute` | `Execution` | Correlated speed and elevation errors, azimuth, seam and spin errors. σ comes from the length-specific skill, fatigue, pressure × temperament, crease distance from natural, wetness and side. Plus the per-over `Rhythm` bias and rare extreme errors (×3) |
| 5 | Flight | `ballistics::simulate_delivery` | — | RK4 integration with gravity, drag, Magnus and swing (conventional → reverse) |
| 6 | Bounce | `ballistics::bounce_on_pitch`, `pitch.rs` | `Pitch` | Rigid-sphere impact with Coulomb friction on the **actual** local surface: restitution, friction, seam kick, fixed per-cell tilt plus per-impact jitter |
| 7 | Perception | `batting/perception.rs` | `Perception` | The believed ball is re-simulated from the real release with what the batter read: a misread variation → stock assumptions; nominal pitch; swing expectation from recent balls; observation noise that grows with less viewing time |
| 8 | Footwork | `batting/footwork.rs` | `Footwork` | Premeditated move, else front or back from the *perceived* length against the batter's own boundary; indecisive batters can be caught on the crease |
| 9 | Decision | `batting/decision.rs`, `knowledge.rs` | `Decision` | A softmax over the shots the feet allow, valued by learned knowledge, skill, repertoire comfort, field, rope and aggression; the plan's area and elevation lean on it |
| 10 | Contact | `batting/contact.rs`, `technique.rs` | `Contact` | The bat tracks the true ball except uncorrectable late surprises; execution noise; geometry against the face decides middle / edge / glove / miss |
| 11 | Ball after contact | `ballistics::simulate_hit` | — | Exit velocity from an apparent COR; flight, landing, outfield roll, rope (four or six) |
| 12 | Fielding | `fielding/mod.rs` | `Fielding` | Every fielder races the trajectory; catch and pickup chances depend on that chance's difficulty; drops and fumbles re-launch the ball |
| 13 | Missed balls | `sim/delivery.rs`, `technique.rs` | `Fielding` (keeper takes) | Pad and body position from feet, stance and technique; LBW from the unobstructed path (umpire's call on clipping); bowled; through the gate; keeper takes, byes, stumpings |
| 14 | Running | `running.rs` | `Running` | Both batters' times vs pickup + throw + gather; decisions on noisy estimates; throw end; direct hits and overthrows |
| 15 | Rules | `rules/mod.rs::adjudicate` | — | Physical facts → legality, runs, extras, which dismissals stand, strike rotation |
| — | Record | `events.rs`, `timeline.rs`, `tracking.rs`, `commentary.rs` | none | `DeliveryRecord`, `Timeline`, `DeliveryTracking` (actual + intended) and a commentary line |

Every stream is keyed `seed.rng(stream, &[innings_index, seq, extra])`, so a
ball can be re-simulated in isolation. See
[engine/determinism.md](determinism.md).

## Key details inside `sim/delivery.rs`

- Fielder slots: index 9 = `KEEPER`, 10 = `BOWLER`.
- Ring fielders walk in 1.5 m as the ball is bowled, so timelines start
  slightly inside the set field.
- The bowler is still finishing the follow-through, so they get no head
  start, and by the time the ball reaches the bat the follow-through has
  carried them down the pitch.
- **Beamer height** = 52% of the striker's standing height, evaluated at the
  popping crease. **Shoulder height** = 80% of height (bouncer counting and
  above-head calls). Shorter batters therefore have a lower beamer limit, and
  the same bounce is relatively more threatening to them.
- Beaten on the inside with no pad behind the bat → bowled "through the gate".
- After a pathological chain of fumbles, the nearest fielder finally gathers.
- `preview_delivery(&PlanInput) -> DeliveryPreview` (same file) flies a plan
  with no error and no RNG. See [engine/timeline-tracking.md](timeline-tracking.md).

## Invariants and gotchas

- Do not add RNG draws or reorder draws inside `execute()` for
  presentation-only features (see [overview/invariants.md](../overview/invariants.md)).
- Any change to stages 2–14 changes outcomes. Re-learn shot knowledge and
  update the pinned hashes ([overview/workflows.md](../overview/workflows.md)).
- About 70 ms per match natively and about 100 ms in wasm.

## Quick answers

- *Where is LBW decided?* Stage 13 in `sim/delivery.rs`, using the tracking
  projection (`StumpsVerdict`). The rules engine then applies legality
  (for example, no LBW off a no-ball).
- *Why do good lengths take edges?* Seam and bounce surprises after pitching
  happen too late to correct, and good length sits on most batters'
  front/back boundary.
