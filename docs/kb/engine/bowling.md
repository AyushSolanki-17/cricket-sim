---
id: engine.bowling
title: Bowling — intent, families, bands and execution
area: engine
kind: feature
summary: DeliveryIntent fields and validation, the 14 delivery families with pace factors and spin recipes, length/line bands in metres, the bowling menu, release geometry, the aim solve and every execution-error term.
sources: [engine/src/delivery/mod.rs, engine/src/delivery/execution.rs, engine/src/session/mod.rs, engine/src/players.rs]
related: [engine.physics, engine.tactics-ai, engine.players-content, api.session, web.decision-panels, engine.timeline-tracking]
updated: 2026-10-21
---

# Bowling: intent, families, bands and execution

## What it is

A ball starts as a `DeliveryIntent`: what the hand does, where the bowler
runs in from, and where they aim. `delivery::execution::execute` turns it into
an actual `Release` with realistic error. The physics decides everything
after that.

## `DeliveryIntent`

| Field | Meaning | Valid range (`session::validate_delivery`) |
|---|---|---|
| `family` | Delivery type | Must match pace/spin style. Must be the style's stock ball or in the bowler's `repertoire` |
| `side` | `Over` / `Around` the wicket | — |
| `crease` | 0 = tight to the stumps, 1 = wide on the return crease | 0..1 |
| `length_m` | Target pitching distance from the striker's stumps | −1..16 |
| `line_m` | Target line **as the ball passes the striker's stumps**, off positive | −1.5..1.5 |
| `effort` | 0..1; 1 = the family's full pace | 0..1 |
| `flight` | Spinners: 0 flat and darted, 1 tossed up | 0..1 |
| `label` | Plain summary, e.g. "off-cutter, good length, fourth stump, wide of the crease" | ≤ 80 chars |

Non-finite values are rejected with `invalid_value`. A wrong style or
repertoire is rejected with `invalid_delivery`.

## Families

| Family | Pace/spin | Variation (must be read) | `pace_factor` | Spin recipe (turn, top, side, rpm×, reverses) |
|---|---|---|---|---|
| SeamUp | pace | no | 1.00 | 0, −1 (back-spin), 0, 1.0 |
| Outswinger / Inswinger | pace | no | 1.00 | 0, −1, 0, 1.0 |
| WobbleSeam | pace | no | 1.00 | 0.1, −0.9, 0, 0.8 |
| OffCutter | pace | yes | 0.88 | 0.8, −0.35, 0.15, 1.25 |
| LegCutter | pace | yes | 0.88 | 0.8, −0.35, 0.15, 1.25, reverses |
| KnuckleBall | pace (slower ball) | yes | 0.80 | 0.1, −0.3, 0.05, 0.25 |
| BackOfHand | pace (slower ball) | yes | 0.77 | 0.3, 0.7, 0.1, 0.6 |
| StockSpin | spin | no | 1.00 | 0.7, 0.45, 0.45, 1.0 |
| Quicker | spin | yes | 1.12 | 0.55, 0.2, 0.3, 0.85 |
| TopSpinner | spin | yes | 0.97 | 0.15, 1.0, 0.1, 1.0 |
| Slider (arm ball / slider) | spin | yes | 1.06 | 0.1, −0.5, 0.15, 0.6 |
| WrongUn (googly / carrom ball) | spin | yes | 0.97 | 0.7, 0.45, 0.4, 0.95, reverses |
| Flipper | spin | yes | 1.06 | back-spun, skids through low |

Labels depend on style and arm (`DeliveryFamily::label`). StockSpin is a
"leg-break", "left-arm wrist spin", "off-break" or "left-arm orthodox".
Slider is a "slider" for wrist spin and an "arm ball" otherwise. WrongUn is a
"googly" for wrist spin and a "carrom ball" otherwise. `turn_sign(arm, style)`:
off-breaks and off-cutters from a right-armer turn towards world +y,
leg-breaks the other way, left-armers mirror, and wrong'uns flip. A batter who
fails to read a variation assumes `stock_for(style)` (SeamUp or StockSpin).

## Length and line bands

| `LengthBand` | Pace (m) | Spin (m) |
|---|---|---|
| Yorker | 1.25 | 1.5 |
| Full | 3.5 | 3.0 |
| Good | 6.0 | 4.3 |
| BackOfLength | 8.0 | 5.4 |
| Short | 10.0 | 6.8 |
| Bouncer | 12.0 | 8.5 |

`LengthBand::classify(len, spin)` returns the nearest band.

| `LineBand` | `line_m` (off +) |
|---|---|
| wide outside off | 0.72 |
| outside off | 0.40 |
| fourth stump | 0.24 |
| off stump | 0.11 |
| middle | 0.0 |
| leg stump | −0.11 |
| at the pads | −0.22 |

## The bowling menu (`BowlingOptions.menu`, built by `session::bowling_menu`)

For **this** bowler: `families` (repertoire with labels and the `variation`
flag), `lengths` (bands with the style-specific metres), `lines`, `creases`
("close to the stumps" 0.0, "natural" = `action.natural_crease`, "wide of
the crease" 0.85), `natural_crease`, `efforts` ("within themselves" 0.7,
"stock" 0.95, "everything" 1.0), and `flights` (spin only: "flat and quick"
0.15, "stock" 0.5, "tossed up" 0.9). The UI must take every metre value from
here and never hard-code one.

## Execution (`execute(inp, rng)`)

1. **Release geometry** (`release_lateral`): body offset `0.45 + 0.75·crease`.
   Over the wicket the hand is at `body − arm_offset` (minimum 0.08); around the
   wicket it is at `body + arm_offset`. The sign comes from the arm and the
   side. The crease gets noise `N(0, 0.04)`. The back foot lands at
   `body + 0.1` with noise `N(0, 0.035)`. The front heel lands at
   `BOWLER_POPPING_X + N(front_foot_margin_m, 0.045 + 0.04·fatigue)`. The
   ball leaves 0.45 m (pace) or 0.30 m (spin) ahead of the heel. Release
   height comes from the action, with noise `N(0, 0.015)`.
   - `front_foot_no_ball` = heel at or beyond the popping crease.
   - `back_foot_no_ball` = |back foot| ≥ `RETURN_CREASE_HALF` (1.32).
2. **Aim** (`aim` → `solve_aim`): intended speed
   `pace_kmh × pace_factor × (0.9 + 0.1·effort) × (1 − 0.08·flight for spin) × (1 − 0.05·fatigue)`.
   rpm is `spin_rpm × recipe.rpm`. Cutters are scaled by `0.6 + 0.4·cutters`.
   Spin gets `×(1 + 0.1·flight)(1 − 0.12·wetness)`. The seam intent
   (`seam_intent`) depends on the family:
   - Swingers: azimuth 20° towards the wanted side. The grip flips for
     reverse if the bowler *believes* `0.93·speed > v_rev`. The belief has
     noise `0.5 + 2.5·(1 − reverse_swing)`.
   - SeamUp: `7° × technique.natural_swing`, moving away from a batter of the
     bowler's own hand.
   - WobbleSeam: random azimuth, wobble 0.75.
   - Cutters, knuckle ball and back-of-hand: upright, scrambled.
   - Slider: 18° by arm.
   - Spin: wobble 0.9.

   The shooting solve then finds the elevation and azimuth that pitch on
   `length_m` and pass `line_m`, on the **expected** surface.
3. **Error:**
   - Precision skill: spin → `spin_control`; length < 2.4 → `yorker`;
     > 9.5 → `bouncer`; else `accuracy`. It is averaged with `slower_ball`
     for the knuckle ball and back-of-hand, and with `cutters` for cutters.
   - `σ_elev = 0.28 + 0.7·(1−precision)` degrees. `σ_az = 0.18 + 0.45·(1−control)` degrees.
   - Multiplier = `(1 + 0.7·fatigue) × (1 + 0.6·pressure·(1−temperament)) × (1 + 0.35·|crease − natural|) × wetness term × 1.12 if around the wicket`.
   - Extreme-error probability is `0.002 + 0.010·(1−consistency) + 0.008·fatigue + 0.004` (the last term for yorkers and slower balls). An extreme error multiplies the error by 3, producing beamers and wides.
   - Speed and elevation errors are correlated (ρ = −0.3). Speed σ is
     `0.010 + 0.022·(1−consistency) + 0.01·fatigue`, clamped to −12%..+8%.
   - rpm σ is `0.04 + 0.08·(1−spin_control)`. The spin axis jitters by
     `0.03 + 0.12·(1−spin_control)`. Seam azimuth σ is `3° + 9°·(1−swing)`
     for pace and 4° for spin.
   - Plus the per-over `Rhythm` bias (drawn at the start of each over:
     `k = 0.35 + 0.25·(1 − consistency)` times the base sigmas).
4. **Output `Release`:** `pos`, `vel`, `spin`, `seam`, `speed_kmh`,
   `spin_rpm`, `turn_sign`, `reverse_grip`, `front_heel_x`,
   `back_foot_lateral`, both no-ball flags, `aimed` / `actual` angles,
   `extreme_error`, and `planned` (the aimed velocity, spin and seam with no
   error). `planned` produces the **intended** track at no extra cost.

`plan(inp)` gives the release the bowler *means* (intended crease, usual
stride and height, aim, no error). `preview_delivery` uses it.

## Decisions

- The crease and the side are real choices with a cost: wider means more
  angle, more inaccuracy away from the natural position, and a back-foot
  no-ball risk.
- The aim is solved on the **expected** pitch, so the actual pitch's
  surprises are physical, not scripted.
- The intended track reuses the aim from `execute()` (2026-10-18). A second
  aim solve per ball made matches 43% slower.

## When you change this

This changes outcomes: re-learn and update the hashes. If you change the
menu labels or values, update the web bowling panel tests and
`game/bowling-plan.ts` quick plans if needed. If you add a family, update
`label`, `is_pace`, `is_variation`, `pace_factor`, `spin_recipe`,
`turn_sign`, the content repertoires, the TS types, and this page.
