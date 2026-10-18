# Match engine

How the authoritative engine (`engine/`, crate `cts-engine`) turns tactics into
runs and wickets. Scope today: IPL-style T20. Any mix of human and AI sides can
play through the game API described in `docs/api.md`.

## The causal chain of one delivery

`sim/delivery.rs` runs every ball through the same stages. Each stage draws
from its own keyed random stream (`rng.rs`), so a ball can be re-simulated in
isolation and a change to one stage does not reshuffle another.

| # | Stage | Module | What decides it |
|---|-------|--------|-----------------|
| 1 | Orders | `session`, `tactics` | Bowler, field, delivery plan and batting intent, from a human command or the AI advisors (`Match::ai_*`). The AI picks bowlers by phase fit, matchups and quota feasibility, adapts the field to the batter's scoring zones, and mixes delivery plans by phase |
| 2 | Release | `delivery/execution.rs` | Arm + over/around + crease position set the hand's lateral offset; front heel lands near the popping crease (no-ball if wholly over); back foot must land inside the return crease |
| 3 | Aim | `delivery/execution.rs` | Shooting solve for release elevation/azimuth that lands the ball on target *under the bowler's expectation* of the pitch |
| 4 | Execution error | `delivery/execution.rs` | Correlated speed/elevation errors, azimuth, seam and spin errors; σ from length-specific skill (yorker, bouncer, accuracy, slower ball, cutters), fatigue, pressure, dew; per-over rhythm bias; rare extreme errors |
| 5 | Flight | `ballistics.rs` | RK4 with gravity, drag, Magnus (spin drift/dip/lift) and swing (conventional → reverse as speed and roughness rise) |
| 6 | Bounce | `ballistics.rs`, `pitch.rs` | Rigid-sphere impact with Coulomb friction on the local surface: restitution, friction (spin turn, cutters, pace loss), seam kick, fixed cell unevenness + per-impact variation |
| 7 | Perception | `batting/perception.rs` | The ball the batter *believes* is coming: re-simulated from the real release with what they read (misread googly → wrong turn; misread slower ball → expects stock pace), the nominal pitch, imperfect swing anticipation, plus observation noise that grows with less viewing time |
| 8 | Decision | `batting/decision.rs`, `batting/knowledge.rs` | Footwork and shot from learned shot knowledge (runs and dismissal rate by ball type), the batter's own skills, the field, the rope, and aggression from the match situation |
| 9 | Contact | `batting/contact.rs` | Bat tracks the true ball except for uncorrectable late surprises (seam/bounce after pitching, late swing, misreads), residual tracking error and execution noise (worse for harder swings, faster balls, shots outside their natural envelope). Geometry against the bat face decides middle / edge (outside, inside, top, bottom) / glove / miss |
| 10 | Ball after contact | `ballistics.rs` | Exit velocity from an apparent bat–ball COR; flight, landing, outfield roll, rope crossing (four or six) |
| 11 | Fielding | `fielding/mod.rs` | Every fielder races the trajectory (reaction, acceleration, top speed, reach by ball height, dives); catch and pickup chances depend on that particular chance's difficulty; drops and fumbles re-launch the ball |
| 12 | Missed balls | `sim/delivery.rs` | Pad/body geometry by footwork, LBW from the unobstructed path (with umpire's-call on marginal "clipping"), bowled, keeper takes, byes, stumpings |
| 13 | Running | `running.rs` | Both batters' run times vs pickup + throw + gather; decisions on noisy estimates of the return; fielder chooses an end; direct hits and overthrows |
| 14 | Rules | `rules/` | Physical facts → legality (no-ball, wide, bouncer limit, beamer), runs and extras, which dismissals stand (free hit, no-ball, wide), strike rotation |

Every ball also produces ball tracking (`tracking.rs`): the actual path from
release to the stumps, and the intended path (the same aim with no execution
error, on the pitch the bowler expected). `previewDelivery` flies a plan the
same way before the ball, so planning, replay and LBW projection all come from
one model. Neither draws random numbers, so neither affects outcomes.

Nothing in that chain picks an outcome directly. A wicket is the end of a physical sequence such as a misread variation that leads to an edge that carries to a fielder who holds the catch.

## Coordinates

`geometry.rs`. World frame per delivery: origin at the base of the striker's
middle stump, `+x` towards the bowler, `+z` up, `+y` the bowler's right.
Batter-relative quantities use **off side positive** and convert through
`Handedness::off_sign`, so left- and right-handers share all logic. The ground
and the pitch wear grid live in a fixed ground frame; the world frame flips
with ends each over.

## What the bowler controls

- **Arm**: right/left.
- **Side of the wicket**: over or around.
- **Crease position** from tight to the stumps (0) to wide on the return crease (1). Wider creates more angle, costs accuracy away from the bowler's natural position, and risks a back-foot no-ball.
- **Family**: seam-up, out/inswing, wobble seam, off/leg cutters, knuckle, back-of-hand; for spinners stock, quicker, top-spinner, arm ball/slider, wrong'un (googly/doosra/carrom), flipper.
- **Length and line target, effort, and flight.**

For swing, the bowler holds the rough side on the seam side. Whether a given grip produces conventional or reverse swing is decided by the physics. The bowler's grip choice comes from their *belief* about reverse, which depends on their reverse-swing skill, so they can be wrong.

## Learned shot knowledge

Batters don't use hand-tuned run values. `sim-runner learn` plays thousands of
innings where batters choose shots at random across every pitch type and
ground. It records runs and dismissals for every (pace/spin × length band ×
line band × shot), and writes `data/knowledge/shots.json`, which is embedded at
compile time.

**Whenever the physics changes, re-run `learn` and rebuild.** Otherwise batters
are acting on stale experience. The table records `MODEL_VERSION`.

## Running it

```sh
cargo run --release -p sim-runner -- play  --seed 7 --pitch turner      # ball-by-ball + scorecards
cargo run --release -p sim-runner -- play  --seed 7 --json /tmp/m.json  # full event log
cargo run --release -p sim-runner -- batch --n 300 --pitch flat         # calibration statistics
cargo run --release -p sim-runner -- probe --n 400                      # bowling execution only
cargo run --release -p sim-runner -- learn --n 5000 && cargo build --release
cargo test --release
```

Pitches are `flat`, `turner`, `green` and `bouncy`; grounds are `harbour` and `garden`. A match takes about 70 ms.

## Calibration status (300 matches, flat pitch, Harbour Oval)

| Statistic | Engine | IPL reference (approx.) |
|-----------|--------|-------------------------|
| 1st-innings mean | 167 | 170–190 |
| 1st-innings sd | 54 | ~30 |
| Wickets per innings | 7.5 | ~6.5 |
| Fours / sixes per innings | 15 / 7 | ~15 / ~9 |
| Dot balls | 41% | ~33–35% |
| Run rate: powerplay / middle / death | 13.4 / 6.1 / 8.8 | ~8.5 / ~8 / ~10.5 |
| Caught / bowled / LBW / run out | 79 / 8 / 10 / 3 % | ~62 / 15 / 7 / 6 % |
| Pace release speed | 136 km/h | 130–150 |
| Mean swing (pace) / spin turn | 6 cm / 13 cm | — |

Known gaps, in priority order:
1. **Phase shape.** Powerplay scoring is too high and the middle overs too low. Powerplay fields concede too much square and behind; spinners are too hard to score off.
2. **Dismissal mix.** Too many catches, too few bowled and run outs. Edges carry to catchers too often, and batters are too conservative running.
3. **Variance.** Collapses are too common, giving a wide spread of totals.
4. **Bowling plans don't adapt yet.** Fields adapt to scoring zones, but bowlers don't learn from what batters do against them. The natural next step is a bowler-side knowledge table, mirroring the batting one.

Not yet modelled: super over, Impact Player, DRS reviews as a limited resource, hit wicket, obstructing the field, injuries, intra-match weather changes, rain/DLS, ODI/Test formats.
