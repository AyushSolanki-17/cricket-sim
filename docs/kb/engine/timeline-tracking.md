---
id: engine.timeline-tracking
title: Timelines, ball tracking and delivery previews
area: engine
kind: feature
summary: Timeline (ground-frame animation data per ball), BallTrack/DeliveryTracking (delivery-frame actual vs intended paths, interception, stumps verdict), and the pure DeliveryPreview with plan warnings.
sources: [engine/src/timeline.rs, engine/src/tracking.rs, engine/src/sim/delivery.rs, engine/src/session/mod.rs]
related: [overview.coordinates, web.ball-tracking, web.live-match, engine.bowling, api.session]
updated: 2026-10-23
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
| `fielders: [FielderTrack]` | All 11 fielders: `player`, `position` name (the spot they stand on; see [fielding](fielding-running.md)), `start`, `moves: [FielderMove{t0,t1,to,action}]`. Actions are chase, catch, drop, field, dive, misfield, gather |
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
- `swing` (air) and `deviation` (off the pitch), both off positive, in metres;
- `swing_deg`, `deviation_deg` and `swing_curvature`: the same movement the
  way broadcast ball tracking (Hawk-Eye, CricViz) quotes it. See
  [movement angles](#movement-angles) below;
- `path`: points every 10 ms (`STEP = 0.01`) plus each bounce, up to the
  stumps. After `stopped`, the points are the **projection** of the
  unobstructed ball;
- `stopped: Option<Interception{by: bat|pad|body, at, line}>`;
- `stumps: Option<AtStumps{line, height, verdict, projected}>`.

### Movement angles

All three are measured in plan view (top-down, height ignored) and are positive towards off,
like the metre values. They are pure functions of the metre values, so the
`sim-runner` probe can compute them from a `DeliveryRecord`:

| Field | Function | Definition |
|---|---|---|
| `swing_deg` | `swing_degrees(release_x, pitched_x, swing)` | `atan(swing / (release_x − pitched_x))`: the angle between the release direction and the chord from release to bounce. This is CricViz's "degrees of swing". |
| `deviation_deg` | `deviation_degrees(pitched_x, deviation)` | `atan(deviation / pitched_x)`: the angle between the pre-bounce line and the line from the bounce to where the ball crosses the stumps (seam for pace, turn for spin). |
| `swing_curvature` | `swing_curvature(release_x, pitched_x, swing)` | `2·swing / l²`, in 1/m, where `l` is the release-to-bounce distance. This is the curvature of a parabolic flight. It is ×1/0.0077 off the "swing coefficient" in the Swing Doctor articles; that constant's units are not published, so it is not used. |

All three are 0 for a full toss and for a ball that pitches behind the
stumps (`pitched_x ≤ 0` for `deviation_deg`). Because the swing angle is
measured against the chord, it depends on length: the same curve shows more
degrees on a fuller ball. Curvature does not depend on length. Typical
published values come from Tests with the red ball: James Anderson's career
averages are 1.18° of swing and 0.63° of seam, typical match averages run
0.8–1.8° of swing, and turn is a few degrees. Our calibration against these is
in [status](../overview/status.md).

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
