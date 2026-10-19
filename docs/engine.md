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
| 1 | Orders | `session`, `tactics` | Bowler, field, delivery plan and batting intent, from a human command or the AI advisors (`Match::ai_*`). The AI picks bowlers by phase fit, matchups and quota feasibility, adapts the field to the batter's scoring zones, and mixes delivery plans by phase; crafty bowlers weight plans towards the batter's technical weaknesses and set them up with sequences (see *Technique*) |
| 2 | Release | `delivery/execution.rs` | Arm + over/around + crease position set the hand's lateral offset; front heel lands near the popping crease (no-ball if wholly over); back foot must land inside the return crease |
| 3 | Aim | `delivery/execution.rs` | Shooting solve for release elevation/azimuth that lands the ball on target *under the bowler's expectation* of the pitch |
| 4 | Execution error | `delivery/execution.rs` | Correlated speed/elevation errors, azimuth, seam and spin errors; σ from length-specific skill (yorker, bouncer, accuracy, slower ball, cutters), fatigue, pressure, dew; per-over rhythm bias; rare extreme errors |
| 5 | Flight | `ballistics.rs` | RK4 with gravity, drag, Magnus (spin drift/dip/lift) and swing (conventional → reverse as speed and roughness rise) |
| 6 | Bounce | `ballistics.rs`, `pitch.rs` | Rigid-sphere impact with Coulomb friction on the local surface: restitution, friction (spin turn, cutters, pace loss), seam kick, fixed cell unevenness + per-impact variation |
| 7 | Perception | `batting/perception.rs` | The ball the batter *believes* is coming: re-simulated from the real release with what they read (misread googly → wrong turn; misread slower ball → expects stock pace), the nominal pitch, imperfect swing anticipation filled in from the bowler's recent balls, plus observation noise that grows with less viewing time |
| 8 | Footwork | `batting/footwork.rs` | Premeditation before release (charge, sweep, ramp), else front or back from the *perceived* length against the batter's own boundary; indecisive batters get caught on the crease |
| 9 | Decision | `batting/decision.rs`, `batting/knowledge.rs` | A shot those feet allow, from learned shot knowledge (runs and dismissal rate by ball type), the batter's skills and repertoire, the field, the rope, and aggression from the match situation |
| 10 | Contact | `batting/contact.rs`, `batting/technique.rs` | Bat meets ball at the plane the feet put it. It tracks the true ball except for uncorrectable late surprises (seam/bounce after pitching, late swing, misreads), residual tracking error and execution noise (worse for harder swings, faster balls, shots played to the wrong length or line, unfamiliar shots, and technique flaws). Geometry against the bat face decides middle / edge (outside, inside, top, bottom) / glove / miss |
| 11 | Ball after contact | `ballistics.rs` | Exit velocity from an apparent bat–ball COR; flight, landing, outfield roll, rope crossing (four or six) |
| 12 | Fielding | `fielding/mod.rs` | Every fielder races the trajectory (reaction, acceleration, top speed, reach by ball height, dives); catch and pickup chances depend on that particular chance's difficulty, including chances that arrive inside the fielder's reaction time and the bowler's follow-through; drops and fumbles re-launch the ball |
| 13 | Missed balls | `sim/delivery.rs`, `batting/technique.rs` | Pad/body position from the feet, stance, bat line and technique (the gate between bat and pad, the front pad across when the head falls over), LBW off pad or body from the unobstructed path (with umpire's-call on marginal "clipping"), bowled, keeper takes, byes, stumpings |
| 14 | Running | `running.rs` | Both batters' run times vs pickup + throw + gather; decisions on noisy estimates of the return; fielder chooses an end; direct hits and overthrows |
| 15 | Rules | `rules/` | Physical facts → legality (no-ball, wide, bouncer limit, beamer), runs and extras, which dismissals stand (free hit, no-ball, wide), strike rotation |

### Batter stature and delivery height

Player height is part of the delivery matchup. The simulated ball keeps its
physical trajectory and bounce from the bowler, pitch and conditions; the
engine evaluates that path against the striker's stature for waist-high
beamers, shoulder-height bouncers and above-head calls. Batter contact windows
and perceived stump threat scale with height, and the AI gives pace bowlers a
height-adjusted bouncer weight (shorter batters make the same bounce relatively
more threatening). This keeps the delivery and tracking coordinates physical
while making player height matter to legality, shot outcomes and bowling plans.

### Squad bowling eligibility

All players have batting attributes. Every non-wicketkeeper has a bowling
profile and is considered by the normal quota and over-coverage eligibility
rules. Unspecified profiles become modest part-time medium pace; authored
specialist profiles retain their authored style and skill. The wicketkeeper is
always excluded from bowling, and a roster that explicitly assigns the keeper
a bowling profile is rejected.

Every ball also produces ball tracking (`tracking.rs`): the actual path from
release to the stumps, and the intended path (the same aim with no execution
error, on the pitch the bowler expected). `previewDelivery` flies a plan the
same way before the ball, so planning, replay and LBW projection all come from
one model. Neither draws random numbers, so neither affects outcomes.

Nothing in that chain picks an outcome directly. A wicket is the end of a physical sequence such as a misread variation that leads to an edge that carries to a fielder who holds the catch.

## Technique and the batter's ball cycle

Skill ratings (0–100) say how *precisely* a player does something. Technique
(`players.rs`, `BattingTechnique` and `BowlingTechnique`, 0..1 tendencies)
says *what* their body does. Most traits have a cost as well as a benefit,
and none decides an outcome: each moves the bat, the pads or the batter's
judgement, and the ball's true path does the rest.

| Trait | Read in | Effect |
|---|---|---|
| `stride` | `footwork.rs`, `technique.rs` | Long strides meet the ball nearer the pitch (smothering spin) and push the front/back boundary back; short strides are crease-bound |
| `trigger` | same | Back-and-across (−) starts the batter on off stump, so the pads are in line more often; a forward press (+) commits forward and is caught on the front foot by the ball that gets big |
| `head_fall` | `contact.rs`, `technique.rs` | The bat comes across the line, the front pad goes across the stumps, and a ball that moves in more than expected can't be followed: beaten on the inside, LBW |
| `gate` | `technique.rs` | Gap between bat and front pad. Above ~0.55 a ball that beats the inside edge goes between them and on to the stumps |
| `hard_hands` | `contact.rs`, `decision.rs` | Edges carry further; the batter chases wide balls and leaves less |
| `decisiveness` | `footwork.rs` | Less judgement noise on length; indecisive batters get caught on the crease around their boundary |
| `short_ball` | `contact.rs` | Below chest height nothing changes; above it a poor method loses precision and sometimes fends (`Glove`) |
| `backlift` | `contact.rs` | Late on full, fast balls: timing error and the bat coming down over the yorker |
| `repertoire` | `decision.rs`, `contact.rs`, `footwork.rs` | Per-shot comfort. Shots outside it are never played; low comfort is a habit penalty in choice and extra execution error |
| `natural_swing` (bowler) | `delivery/execution.rs` | The stock seam-up ball's natural shape from the wrist |
| `craft` (bowler) | `tactics/mod.rs` | Weights plans towards the batter's flaws (inswingers at a head that falls over, bouncers at a poor short-ball method, yorkers at a high backlift), sets batters up with sequences, goes to variations when nothing is happening, and spots a batter moving early |

Content (`content.rs`) generates technique from the batting archetype with
per-player jitter, plus one notable weakness per batter, smaller for better
players. Authored teams can override any trait (`PlayerSpec.technique`,
including `avoids` for shots the player never plays) and a bowler's
`natural_swing` and `craft`. Technique draws from its own generator, so it
never shifts the skill ratings.

**The ball cycle for the batter** is now: premeditation before release →
perception → committing the feet → choosing a shot those feet allow →
playing it. The shot is chosen from the committed feet (`footwork::allows`):
a batter who went back can cut, pull, punch or defend but not drive.
Good length is good because it sits on most batters' front/back boundary;
a misjudged length sends them back to a full ball (LBW in front of the
stumps) or forward to a short one (edges, gloves). Shots carry their natural
length (`ShotSpec::len`), so a drive to a short ball or a slog to a
back-of-length ball is less precise. Sweeps, scoops and (less so) slogs are
committed early, head down: the bat goes where the ball was expected and
barely follows it after that.

**Setting batters up.** Batters fill in the swing they don't read from the
hand with what the bowler's last few balls did (`tactics::expected_swing`,
balls watched from the other end count half). After a run of away-swingers
an unread inswinger is played for the away-swinger, and a crafty bowler knows
it: `plan_delivery` raises the weight of the ball going the other way after a
run of two or more, and the wrong'un after a run of stock balls.

**What gets recorded.** `BatDecision` records `premeditated`,
`caught_on_crease` and `wrong_foot`; `ContactSummary.flaw` names a
`TechniqueFlaw` when one measurably shaped the ball. `commentary::dismissal_mode`
turns those, the contact and the catcher into a dismissal story ("edged,
caught behind", "lbw, falling over", "bowled through the gate", "mistimed,
caught in the ring"), and the commentary line describes the footwork.

## Reading the conditions

`conditions.rs`. Nobody is told the pitch's hidden state. Both sides start
from what they can see before a ball is bowled — grass and moisture (seam), a
dry abrasive surface (turn), cloud, humidity and a shiny new ball (swing),
worth about ten balls of evidence — and then watch what the ball does
(`Match::conditions_read`). Seam and turn evidence carries across both
innings; swing belongs to the ball and is a moving average over about 18
balls of this innings. Each delivery records the batter's read in
`perception.conditions`.

The read turns into behaviour, never directly into outcomes:
- **Batters' sense of risk.** Shot knowledge is learned separately for
  conditions read as *doing nothing*, *doing a bit* and *doing plenty*. On a
  good length at the stumps, forward defence gets a batter out about 2% of the
  time when the read is "nothing" and 9% when it is "plenty", so a batter who
  has watched the ball go straight trusts their shots, and one on a seaming
  green top doesn't.
- **Bowling plans.** Pace bowlers pitch it up for swing only when it is
  swinging, hit a hard length at off stump when it seams, and (the craftier,
  the more) take pace off and use cutters and slower balls when nothing is
  happening. Spinners give it air and rip on a turner and bowl flatter,
  quicker and wider when it isn't turning.
- **Captains' intent.** A flat deck raises the par score and the batting intent.

## Reacting to the other side

- **The bowler sees early movement** (`tactics::react_to_early_movement`). A
  premeditated charge, sweep or ramp starts in the bowler's delivery stride. A
  bowler who spots it (15–60% of the time, by craft) changes the ball: drags it
  wide and shorter of the charging batter (stumpings), fires it in flat at the
  sweep, follows the ramp with a wide yorker. The record's `intent` is what was
  actually bowled and `bowler_reacted` says it changed.
- **The captain scouts the batter** (`tactics::protect_hitting_arcs`). In the
  powerplay, with only two allowed out, the outfielders go where this batter
  hits in the air, from their repertoire (cow corner for a slogger, deep cover
  for an inside-out player), not where the template has them.

## Bodies and actions

Player height is drawn by role (express quicks around 1.88 m, spinners and
batters around 1.76 m, spread 6.5 cm) unless authored (`PlayerSpec.height_m`).
Release height comes from the action, not a fixed multiple of height: the
shoulder in the delivery stride (78% of height) plus the bowling arm (44% of
height, shorter for spinners' bent, front-on actions), which reaches less
high the further the hand swings out from the body. A tall high-arm quick
releases around 2.3 m; a slinger or a spinner nearer 1.9–2.0 m.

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

## Calibration status (300 matches, flat pitch, Harbour Oval, 2026-10-19)

| Statistic | Engine | IPL reference (approx.) |
|-----------|--------|-------------------------|
| 1st-innings mean | 153 | 170–190 |
| 1st-innings sd | 44 | ~30 |
| Wickets per innings | 7.5 | ~6.5 |
| Fours / sixes per innings | 13.4 / 5.5 | ~15 / ~9 |
| Dot balls | 44% | ~33–35% |
| Run rate: powerplay / middle / death | 11.9 / 5.7 / 7.4 | ~8.5 / ~8 / ~10.5 |
| Caught / bowled / LBW / run out / stumped | 71 / 15 / 10.5 / 3 / 0.6 % | ~62 / 15 / 7 / 6 / 3 % |
| Caught behind or in the cordon | 7% of wickets | ~10–15% |
| Pace release speed | 136 km/h | 130–150 |
| Mean swing (pace) / spin turn | 6 cm / 13 cm | — |

Surfaces now differ through what players read and do, not through tuned
targets (150 matches each): flat 153; bouncy 143; turner 133 (16% bowled,
12% LBW); green 111 (19% bowled, 21% LBW, batters read "doing plenty" on most
pace balls).

`batch` also prints how wickets fell (dismissal stories), footwork shares and
their dismissal rates (including how often the bowler saw early movement),
technique flaws per innings, the conditions the batters read, which lengths
each shot is played to, and economy by phase for pace and spin.

The overall scoring level is most sensitive to the across-the-face width of
contact quality in `contact.rs` (3.0 cm gave a 143 mean, 3.5 cm 176, 4.0 cm 196
before the conditions read and scouted fields).

Known gaps, in priority order (to be closed with mechanisms, not targets):
1. **The batting side doesn't counter-adapt yet.** Bowlers read conditions, target technique, set batters up, react to early movement and captains scout fields; batters only read conditions. Missing: batters manipulating the field (shuffling, backing away to open the off side, targeting the short boundary and the gaps the scouted field leaves), and using the depth of the crease against spin. Middle-overs spin (5 rpo) and death overs are where this shows.
2. **Powerplay pace is still the easiest phase** (12 rpo): ground shots that beat the ring run away with only two out.
3. **Dismissal mix.** Top edges and mistimed catches dominate; too few caught behind, stumpings (0.6%) and run outs (the running model is too conservative).
4. **Variance.** Collapses are too common, giving a wide spread of totals.
5. **No learning across the match.** Nobody learns from what happens beyond the conditions read; a bowler-side knowledge table is the next step.

Not yet modelled: super over, Impact Player, DRS reviews as a limited resource, hit wicket, obstructing the field, injuries, intra-match weather changes, rain/DLS, ODI/Test formats.
