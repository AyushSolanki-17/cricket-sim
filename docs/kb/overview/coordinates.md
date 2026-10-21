---
id: overview.coordinates
title: Coordinate frames and pitch geometry
area: overview
kind: reference
summary: The four frames (world/delivery-physics, ground, batter polar, tracking delivery frame), their axes, conversions and the fixed pitch dimensions.
sources: [engine/src/geometry.rs, engine/src/tracking.rs, engine/src/timeline.rs, apps/web/src/game/tracking.ts, apps/web/src/game/ground-geometry.ts]
related: [engine.timeline-tracking, web.ball-tracking, web.live-match, engine.fielding-running]
updated: 2026-10-21
---

# Coordinate frames and pitch geometry

## What it is

Four coordinate frames are in use. Mixing them up is the most common source
of mirrored or flipped drawings. Every frame uses metres and SI units.

## Frames

| Frame | Origin | Axes | Used by |
|---|---|---|---|
| **World (physics)**, `geometry.rs` | Base of the **striker's** middle stump | `+x` down the pitch towards the bowler (bowler's stumps at `x = 20.12`); `+z` up; `+y` the bowler's right as they run in (right-handed frame) | All physics in `ballistics`, `delivery`, `batting` and `fielding`. It is fixed for an over and flips with ends each over |
| **Ground**, `geometry.rs`, `timeline.rs` | Pitch centre | `+x` towards end **B** (stumps at `x = ±10.06`); `+y` to the left looking from end A to end B; `+z` up. **Never flips** | Timelines, venue boundary, field previews, pitch wear grid, pitch patches, wind direction |
| **Batter polar** (field placements), `geometry.rs::polar_to_world` | Striker's stumps | `angle` in degrees from straight down the ground, **off side positive** (the keeper is about ±180); `dist` in metres. `dist <= 0` means "on the rope" | `Placement`, `FieldSpot`, scoring areas, `hit.region_angle` |
| **Delivery (tracking)**, `tracking.rs` | Striker's middle stump | `x` metres towards the bowler (popping crease 1.22, bowler's stumps 20.12); `off` lateral with the **striker's off side positive**; `z` height; `t` seconds since release | `BallTrack`, `TrackPoint`, `DeliveryPreview`, all web tracking views |

Batter-relative quantities (line, field angles, swing and deviation in
tracks) always use **off side positive**. They convert to world `y` through
`Handedness::off_sign()`: Right gives −1 (a right-hander's off side is
world −y), Left gives +1. One code path serves both hands. The spec requires
this: "handedness through geometry transforms, not duplicate logic".

## Conversions (`geometry.rs`)

- `ground_to_world(p, striker_end)`: at end A, `x + 10.06`; at end B,
  `(10.06 − x, −y)` (a 180° rotation). `world_to_ground` is its inverse.
  `ground_dir_to_world` negates directions at end B.
- `polar_to_world(angle, dist, hand)` and `world_to_polar` round-trip for
  both hands (tested).
- `off_to_y` and `y_to_off` multiply by `off_sign`.
- `inside_inner_circle(p)`: the 30-yard circle is **two semicircles of
  radius 27.43 m centred on each middle stump, joined by straight lines**.
  It is not a single circle.

## Key values

| Constant | Value | Meaning |
|---|---|---|
| `PITCH_LENGTH` | 20.12 m | Stump to stump |
| `POPPING_CREASE` | 1.22 m | In front of each set of stumps |
| `RETURN_CREASE_HALF` | 1.32 m | Return creases either side of the middle-stump line |
| `PITCH_HALF_WIDTH` | 1.525 m | |
| `STUMP_HEIGHT` / `BAIL_TOP` | 0.711 / 0.724 m | |
| `WICKET_HALF_WIDTH` | 0.1143 m | Off stump is about 0.11 m |
| `BALL_RADIUS` / `BALL_MASS` | 0.036 m / 0.160 kg | "Clipping" adds the ball radius to the stump half-width |
| `INNER_CIRCLE_RADIUS` | 27.43 m | 30 yards |
| `GRAVITY` | 9.80665 m/s² | |

## Drawing rules (web)

- **Broadcast view from behind the bowler:** a right-hander's off side is on
  the screen's left: `screenX = cx + scale * off * (hand === "Right" ? -1 : 1)`.
  Mirror nothing else; the engine already reports everything relative to the
  striker.
- **Ground canvas:** end B is drawn at the top, with `+y` to the left. The
  match desk turns the camera 180° when the striker is at end A
  (`bowlerAtBottomFlip` in `game/ground-geometry.ts`), so the bowler's end is
  always at the bottom. It is a rotation, not a mirror, so off and leg stay
  true.
- **Comparing balls to batters of both hands on one drawing:** use
  `trackForHand`, which mirrors the off-positive coordinates. The ball itself
  is unchanged.

## Quick answers

- *Why does a field automatically mirror for a left-hander?* Placements are
  batter-polar with off positive. Never convert them yourself; use
  `previewField`, `fieldSpot(x, y)` and `spotToGround(spot)`.
- *Where is the pitch wear stored?* In a fixed ground-frame grid, so wear
  persists correctly when the ends change.
