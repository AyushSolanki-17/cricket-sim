---
id: engine.timeline-tracking
title: Timelines, ball tracking and delivery previews
area: engine
kind: feature
summary: Timeline (ground-frame animation data per ball), BallTrack/DeliveryTracking (delivery-frame actual vs intended paths, interception, stumps verdict), and the pure DeliveryPreview with plan warnings.
sources: [engine/src/timeline.rs, engine/src/tracking.rs, engine/src/sim/delivery.rs, engine/src/session/mod.rs]
related: [overview.coordinates, web.ball-tracking, web.live-match, engine.bowling, api.session]
updated: 2026-10-21
---

# Timelines, ball tracking and delivery previews

These three outputs exist for presentation. **None of them draws random
numbers or changes the outcome.**

## Timeline (`timeline.rs`): the ground frame, for animation

A timeline describes what already happened, in a form a renderer can play
back. Times are seconds from release. The ground never flips;
`striker_end` says which end the striker is at.

| Field | Contents |
|---|---|
| `striker_end`, `duration` | |
| `ball: [BallKey{t,x,y,z}]` | Keyframes every 20–40 ms, plus every bounce and contact; **interpolate linearly** |
| `bounces: [Mark{t,x,y}]` | Pitch bounces |
| `contact: Option<ContactMark>` | Where and when bat met ball, and the `ContactKind` |
| `fielders: [FielderTrack]` | All 11 fielders: `player`, `position` name, `start`, `moves: [FielderMove{t0,t1,to,action}]`. Actions are chase, catch, drop, field, dive, misfield, gather |
| `batters: [BatterTrack]` | Striker then non-striker: `start`, `legs: [RunLeg]` |
| `throw: Option<ThrowMark>` | The throw back: player, `t0`, `t1`, `from`, `to` |

It is built during resolution by the crate-private `Trace` in the world
frame and converted on `finish()`. Ring fielders start 1.5 m inside the set
field, because they walk in.

## Ball tracking (`tracking.rs`): the delivery frame, release to stumps

`DeliveryTracking { actual, intended }` is on every delivery event.

`BallTrack`:
- `release: TrackPoint` and `speed_kmh`;
- `pitched` and `pitched_line` (`outside_off` / `in_line` / `outside_leg`);
- `swing` (air) and `deviation` (off the pitch), both off positive;
- `path`: points every 10 ms (`STEP = 0.01`) plus each bounce, up to the
  stumps. After `stopped`, the points are the **projection** of the
  unobstructed ball;
- `stopped: Option<Interception{by: bat|pad|body, at, line}>`;
- `stumps: Option<AtStumps{line, height, verdict, projected}>`.

`stumps_verdict`:
- `Hitting`: the centre is within the stumps (|y| ≤ 0.1143 and z ≤ 0.711);
- `Clipping` (umpire's call): within 0.1143 + ball radius, and
  z ≤ bail top + ½ radius;
- otherwise `Missing`.

`stump_line` judges on the ball's edge, as the LBW law does.

**Intended track:** the same bowler's aim from the same release point, with
no execution error, on the pitch they expected. It reuses `Release.planned`
from `execute()`, so no extra aim solve is needed. **LBW decisions use
exactly the projection shown.**

## Delivery preview (`preview_delivery`)

`MatchSession::preview_delivery(team, intent)` →
`Match::preview_delivery` → `sim::delivery::preview_delivery(&PlanInput)`.
It flies `execution::plan(...)` on the expected surface. It is pure: no
random draws and no change to state or the hash, and it takes about 0.1 ms
in wasm.

- **Access:** only a human bowling side, while the ball is theirs to plan
  (otherwise `not_human_controlled` or `not_expected`). It validates the
  intent like `submit`.
- **Returns** `DeliveryPreview { track, length: Option<LengthBand>, line: String, back_foot_margin, warnings }`.
- **`PlanWarning`:**

| Warning | Meaning | UI text (handoff) |
|---|---|---|
| `wide` | Outside the guideline or down leg | "Wide: outside the guideline" |
| `above_head` | Bounces over the head | "Wide: over the batter's head" |
| `beamer` | Full toss above the waist | "No-ball: full toss above the waist" |
| `uses_bouncer` | Uses one of this over's bouncers | "Uses a bouncer (N left this over)" |
| `bouncer_limit` | None left: a no-ball | "No-ball: no bouncers left" |
| `back_foot_no_ball` | The back foot lands outside the return crease | |
| `back_foot_risk` | Close to the line; small errors become no-balls | |
| `full_toss` | Arrives on the full | |

## Decisions

- Ball tracking and the intended path were added on 2026-10-18 (API
  version 1, additive). They were verified outcome-neutral by byte-diffing
  `sim-runner play --json` against the previous commit.
- Height is part of the matchup: the path is physical, and it is evaluated
  against the striker's waist (52%) and shoulder (80%) heights.
