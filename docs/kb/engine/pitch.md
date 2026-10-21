---
id: engine.pitch
title: Pitch profile, surface patches and wear
area: engine
kind: feature
summary: PitchProfile fields and the four presets, user-painted PitchPatch treatments, the 0.2 m wear grid in the ground frame, surface property formulas, footmarks, and the nominal vs actual surface split.
sources: [engine/src/pitch.rs, engine/src/ballistics.rs, engine/src/content.rs]
related: [engine.physics, engine.conditions-read, web.match-setup, engine.ball-weather-ground]
updated: 2026-10-21
---

# Pitch profile, surface patches and wear

## What it is

The pitch is a `PitchProfile` (`MatchConfig.pitch`) plus a hidden,
spatially varying `PitchSurface`. The surface is a grid in the **fixed ground
frame**, so wear persists when the ends change. There is no match-wide "pitch
multiplier". Every property comes from the profile, the patches and the local
cell state.

## Profile fields (all 0..1)

| Field | Effect |
|---|---|
| `hardness` | Pace and bounce (restitution) |
| `grass` | Seam movement; small restitution and friction bonus |
| `moisture` | Seam help; deadens bounce; reduces friction |
| `abrasiveness` | Spinners grip (friction); scuffs the ball |
| `unevenness` | Inconsistency of bounce (tilt SD) |
| `wear_rate` | How fast impacts wear the cells |
| `patches: PitchPatch[]` | Local treatments (below) |
| `name` | Display name |

## Presets (`PitchProfile::by_key`, `catalog().pitches`)

| Key | Name | hardness | grass | moisture | abrasive | uneven | wear_rate |
|---|---|---|---|---|---|---|---|
| `flat` | Flat batting deck | 0.70 | 0.10 | 0.05 | 0.25 | 0.05 | 0.30 |
| `turner` | Dry slow turner | 0.40 | 0.02 | 0.02 | 0.80 | 0.35 | 0.80 |
| `green` | Green seamer | 0.60 | 0.75 | 0.45 | 0.15 | 0.15 | 0.30 |
| `bouncy` | Hard, true pace and bounce | 0.95 | 0.30 | 0.10 | 0.20 | 0.10 | 0.25 |

## Surface properties (`props_for_values`)

```
restitution  = clamp(0.50 + 0.18(h−0.5) − 0.10·moist + 0.03·grass − 0.06·wear, 0.3, 0.7)
friction     = clamp(0.17 + 0.16·abr + 0.16·wear + 0.22·footmark + 0.04·grass − 0.06·moist, 0.12, 0.7)
seam_response= clamp(0.12 + 0.7·grass·(0.6 + 0.4·moist) + 0.2·moist − 0.2·wear, 0.05, 1.0)
tilt_sd      = 0.003 + 0.012·uneven + 0.02·wear + 0.02·footmark   (radians)
```

- `nominal_props()` gives the profile average with an untouched cell. This is
  what bowlers aim on and what batters imagine.
- `props_at(p_world, striker_end)` gives the actual local value: it converts
  to the ground frame, finds the cell, blends the patches and applies the
  formulas.
- `local_tilt` is a fixed tilt per cell (deterministic from the
  `texture_seed` and the cell index), so two balls pitching on the same crack
  behave alike.

## Grid and wear

- Cells are `CELL = 0.2 m`. The strip extends over `±(10.06 + 1.6)` m along
  the pitch and `±(1.525 + 0.3)` m across it.
- `record_impact(p, end, normal_speed)` adds wear
  `k = 0.0012·wear_rate·(normal_speed/8)` in a radius of 0.25 m with linear
  falloff.
- `record_footmarks(side_y, end)` adds bowler follow-through footmarks near
  the bowler's end on the side they run down. Footmarks raise friction and
  tilt, which is the classic rough outside a left-hander's off stump.
- `max_wear()` reports the peak wear and footmark values.

## Patches (`PitchPatch`, painted in the web pitch workshop)

- Fields: `x_m` and `y_m` in **ground** coordinates (`+x` towards end B,
  `+y` ground-left); `radius_m` (half-length along the strip);
  `half_width_m` (half-width across it; defaults to `PITCH_HALF_WIDTH` for
  saves made before the field existed); and target `hardness`, `grass`,
  `moisture`, `abrasiveness` and `unevenness`.
- Blending at impact: `d = √((dx/radius)² + (dy/half_width)²)`. Inside
  `d < 1`, `influence = (1 − d)²·0.9`, and each property moves towards the
  patch value by that fraction. Overlapping patches apply in order.
- Rough patches raise friction and unevenness and lower restitution. Tested:
  a spin ball landing in a painted rough zone turns more.
- The web UI caps treatments at 240. The patch's "impact" control is baked
  into the property values when painting.

## Decisions

- **Hidden state:** players never see the cells. They form a read from the
  look of the pitch and from evidence ([conditions-read.md](conditions-read.md)).
- **Ground-frame grid** (2026-10-18): wear and footmarks must stay where
  they are when the ends swap.
- **Patches blended at impact** (2026-10-19), instead of rebuilding the grid,
  so a profile with patches stays plain data in `MatchConfig` (reproducible
  and saveable).

## Open gaps

The pitch does not change over time apart from wear. There is no drying,
rolling between innings, covers, or rain. Material recipes in the UI are
starting profiles, not claims about real national pitches.
