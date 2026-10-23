---
id: engine.physics
title: Ball physics — flight, swing, spin, bounce, hit ball
area: engine
kind: feature
summary: The force model (drag, Magnus, phenomenological swing with reverse), RK4 integration, rigid-sphere Coulomb bounce with seam kick, and post-contact flight/roll to the rope.
sources: [engine/src/ballistics.rs, engine/src/ball.rs, engine/src/pitch.rs]
related: [engine.pitch, engine.bowling, engine.ball-weather-ground, engine.delivery-pipeline]
updated: 2026-10-23
---

# Ball physics

## What it is

`ballistics.rs` moves the ball. It covers a delivery from release to just
behind the striker's stumps (`simulate_delivery`), and a hit, padded or
fumbled ball until it stops or crosses the rope (`simulate_hit`).

## Forces in flight (`accel`)

`m·dv/dt = m·g + F_drag + F_magnus + F_swing`. All aerodynamic forces use the
velocity relative to the air, so wind is included.

| Force | Formula | Notes |
|---|---|---|
| Drag | `½ρ·C_d·A·|v|·v` | `C_d = 0.42 + 0.06·mean(roughness)` (0.42–0.48); a hit ball uses 0.45 |
| Magnus | `½ρ·C_L·A·|v|²·(ω̂×v̂)` | `C_L = 0.12·S/(S+0.25)`, `S = Rω/|v|`. Back-spin holds seamers up; top-spin makes spinners dip; side-spin drifts |
| Swing | `½ρ·C_s·A·|v|²` along `ẑ×v̂` (left of travel) | `C_s` from `BallAero::swing_coefficient`. This is a phenomenological fit to Mehta's qualitative behaviour, and the magnitudes are tuning parameters |

### Swing model (`BallAero::new`)

- Seam-angle factor rises linearly to an optimum at about 20°
  (`SIGMA_OPT = 0.35` rad), then decays (`exp(-0.9(r-1))`).
- Stability = `1 − 0.85·wobble`. Asymmetry = rough(seam side) − rough(other side).
- **Conventional** swing (towards the seam) needs the seam to trip the
  boundary layer. It ramps in with `smoothstep(15, 23 m/s)` and dies out
  approaching the reverse speed. Its gain is
  `0.30·(1−0.6·rough_other)·(1+0.12·cloud)·trip_gain`, where
  `trip_gain = 0.55+0.45·seam_prominence`.
- **Reverse** swing (away from the seam) applies above the critical speed
  `v_rev = 43 − 12·rough_seam_side − 3·rough_other` m/s. Roughness lowers
  it. Its gain is `0.28·(0.35+0.65·asym)`.
- The conventional gain was raised from 0.24 to 0.30 on 2026-10-23, so a
  new ball's peak side-force coefficient (about 0.30–0.34 at a 20° seam)
  matches Mehta's wind-tunnel figure of about 0.3. Swingers went from 0.52°
  to 0.63° mean swing, and pace powerplay swing from 0.25° to 0.31°. That is
  still below Test red-ball averages (about 1°): only about 12% of pace
  balls are dedicated swingers, and the seam-up ball (7° × `natural_swing`)
  barely swings. See [status](../overview/status.md).
- Cloud gives a small, **explicitly speculative** boost. The link between
  humidity, cloud and swing is disputed.
- Whether a grip produces conventional or reverse swing is decided by the
  physics. The **bowler's belief** about reverse (`execution::seam_intent`)
  uses their `reverse_swing` skill with noise, so they can be wrong.

## Integration

- RK4 at a fixed `dt`. The delivery stops when it passes `stop_x`, comes to
  rest, or after 3 s. A hit stops after 12 s, when it stops moving, or at the
  rope.
- After the first bounce the seam is no longer presented consistently
  (`wobble = 1`, `seam_gain = 0`).
- Rolling starts when the vertical speed after a bounce is below 0.4 m/s or
  after 6 bounces. On the pitch the rolling deceleration is 2.5 m/s². On the
  outfield it is `outfield.rolling_decel + drag`.

## Pitch bounce (`bounce_on_pitch`, `impact`)

1. **Surface:** `Surface::Expected(props)` is the noise-free, profile-average
   pitch that bowlers and batters imagine. `Surface::Actual{pitch, end, rng}`
   is the real strip: local properties from `PitchSurface::props_at`, the
   fixed per-cell `local_tilt`, plus jitter `0.35·tilt_sd` and a restitution
   variation `1 + N(0, 0.03 + 2.5·tilt_sd)`.
2. **Restitution:**
   `e = clamp(restitution·var·(1 − 0.015·(vn − 7)), 0.2, 0.8)·(0.9 + 0.1·ball.hardness)`.
   Harder impacts bounce relatively less, and a soft ball comes off slower.
3. **Friction:** `μ = friction·(1 − 0.3·wetness)·(0.85 + 0.15·upright)`,
   where `upright = 1 − 0.7·wobble`.
4. **Impact:** a rigid sphere with Coulomb friction (Brody/Cross). The normal
   impulse is `(1+e)·|vn|`. The tangential impulse either stops the contact
   point slipping (grip, `2/7·|v_c|`) or is capped at `μ·J_n` (slide). Spin
   therefore turns the ball through friction: more on abrasive or worn
   surfaces and for loopier balls. Seamers lose pace off the surface the same
   way.
5. **Seam kick:** a lateral velocity
   `sd = 0.12·vn·seam_response·seam_prominence·upright`, times
   `(N(0,1) + 0.3·sign(seam azimuth))`. It is mostly random in sign and
   slightly biased towards where the seam points.

Each bounce is recorded as a `BounceEvent` (t, pos, vel in/out, props,
seam_kick).

## Hit ball (`simulate_hit`)

Drag only (`BallAero::plain`). The first landing is recorded. Outfield
landings use `outfield.restitution·(1 − 0.012·(|vz| − 5))`, clamped at a
minimum of 0.12. Crossing the rope (`GroundView::contains`) is recorded as
`RopeCrossing { on_the_full }`: a six if the ball had not touched the
ground, otherwise a four. `max_height` and `ground_contacts` are recorded too.

## Bat–ball exit

See [engine/batting.md](batting.md). The exit speed is
`v_out ≈ 0.22·v_in + 1.22·v_bat`, degraded by contact quality.

## When you change this

Any change here changes outcomes. Re-learn shot knowledge
(`sim-runner learn --n 5000`), rebuild, re-run `batch` for calibration,
update the pinned hashes, and update [overview/status.md](../overview/status.md).

## Quick answers

- *Is reverse swing granted by ball age?* No. Only roughness asymmetry and
  speed produce it ([engine/ball-weather-ground.md](ball-weather-ground.md)).
- *Why does a misread slower ball get batters out?* The believed ball is
  flown at stock pace, so the real one dips shorter and arrives later
  ([engine/batting.md](batting.md)).
