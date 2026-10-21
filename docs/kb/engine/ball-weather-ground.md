---
id: engine.ball-weather-ground
title: Ball condition, weather and grounds
area: engine
kind: feature
summary: Ball ageing (shine, rough, seam, hardness, wetness), Weather fields and defaults with air density and wind, and GroundSpec → boundary polygon with outfield properties and the two bundled grounds.
sources: [engine/src/ball.rs, engine/src/environment.rs, engine/src/ground.rs, data/grounds/harbour_oval.json, data/grounds/garden_park.json]
related: [engine.physics, engine.pitch, engine.conditions-read, data.content-files]
updated: 2026-10-21
---

# Ball condition, weather and grounds

## Ball condition (`ball.rs::BallCondition`)

The fielding side polishes one side and lets the other deteriorate, so the
ball is modelled as a maintained (shiny) side and a rough side. A new white
ball has `shine 1.0, rough 0.05, seam 1.0, hardness 1.0, wetness 0`.

After every delivery (`after_delivery(legal, pitch_abrasion, outfield_contacts, dew)`):

| Field | Change per ball | Bounds |
|---|---|---|
| `legal_deliveries` | +1 if legal | — |
| `rough` | `+0.0026·(0.4 + abrasion) + 0.0012·outfield_contacts` | 0..1 |
| `shine` | `−0.0022 − 0.002·abrasion` | 0.25..1 |
| `seam` | `−0.0022` | 0.35..1 |
| `hardness` | `−0.0018` | 0.4..1 |
| `wetness` | moves 8% towards `0.7·dew` (towelling stops saturation) | 0..1 |

`smooth_side_rough() = (1 − shine)·0.5`. **Reverse swing never comes from age
alone**, only from accumulated roughness asymmetry ([physics.md](physics.md)).
Wetness reduces bounce friction (`1 − 0.3·wetness`), spinners' rpm
(`1 − 0.12·wetness`) and execution accuracy (spin ×`1 + 0.3·wet`, pace
×`1 + 0.1·wet`).

The live view exposes `BallView { legal_deliveries, shine, rough, wetness }`.
The bowling panel shows these values but cannot edit them.

## Weather (`environment.rs::Weather`, `MatchConfig.weather`)

| Field | Default (warm, slightly humid subcontinental evening) |
|---|---|
| `temperature_c` | 29.0 |
| `pressure_hpa` | 1008.0 |
| `humidity` (0..1) | 0.62 |
| `cloud_cover` (0..1) | 0.15 |
| `wind_speed_ms` | 3.0 |
| `wind_toward_deg` | 40 (the direction the wind blows **towards**, in the ground frame: 0° = towards end B, 90° = ground +y) |
| `dew` (0..1) | 0.35. Wets the ball and the outfield as the match goes on |

- `air_density()` is moist-air density with the Tetens saturation pressure
  (1.225 at 15 °C, dry, 1013.25 hPa; below 1.15 when hot and humid).
- `wind_world(striker_end)` rotates the wind into the world frame.
- Weather is constant for the whole match. It does not change during the
  match, and rain is not modelled.

## Grounds (`ground.rs`)

- `GroundSpec { name, straight_a, straight_b, square_pos, square_neg, outfield }`
  gives four boundary radii in metres from the pitch centre: behind end A,
  behind end B, on the ground +y side and on the −y side.
- `Ground::from_spec` builds a 96-point counter-clockwise polygon, blending
  each quadrant as an ellipse, so straight and square distances differ
  independently (asymmetric grounds).
- `contains` uses ray casting. `distance_to_rope(from, dir)` measures to the
  rope. `GroundView { ground, striker_end }` answers the same questions with
  world-frame inputs.
- `Outfield { rolling_decel (m/s²), restitution, friction }` defaults to
  1.9 / 0.42 / 0.45. Lush, slow outfields have a higher `rolling_decel`.

| Ground | straight A / B | square +y / −y | rolling_decel | restitution | friction |
|---|---|---|---|---|---|
| Harbour Oval | 73 / 70 | 66 / 63 | 1.9 | 0.42 | 0.45 |
| Garden Park | 67 / 65 | 60 / 58 | 1.6 | 0.45 | 0.40 |

The `sim-runner` CLI calls these grounds `harbour` and `garden`. The venue
reaches the UI as `MatchView.venue` (`boundary`, `pitch_length`,
`popping_crease`, `inner_circle_radius`, `pitch`, `weather`).
