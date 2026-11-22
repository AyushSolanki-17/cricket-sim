---
id: engine.batting
title: Batting — perception, footwork, shot decision, contact and technique
area: engine
kind: feature
summary: The batter's ball cycle — premeditation, perceiving a believed ball, committing feet, choosing a shot by softmax over learned value, and resolving bat-on-ball geometry — plus the 22 shots, batting intent/plans, and technique flaws.
sources: [engine/src/batting/mod.rs, engine/src/batting/perception.rs, engine/src/batting/footwork.rs, engine/src/batting/decision.rs, engine/src/batting/contact.rs, engine/src/batting/technique.rs]
related: [engine.shot-knowledge, engine.conditions-read, engine.delivery-pipeline, engine.players-content, engine.tactics-ai, api.session]
updated: 2026-11-22
---

# Batting

## What it is

The batter's ball cycle is premeditation (before release) → perception →
committing the feet → choosing a shot those feet allow → playing it. The
engine keeps the **true ball** and the batter's **believed ball** separate.
Shot choice is made against the believed ball. Contact is resolved
geometrically against the true ball.

## Shots (`batting::Shot`, `SHOTS: [ShotSpec]`)

There are 22 shots: Leave, ForwardDefence, BackDefence, StraightDrive,
CoverDrive, OnDrive, Flick, Glance, Punch, SquareCut, LateCut, Pull, Hook,
Sweep, SlogSweep, ReverseSweep, LoftedDrive, InsideOut, Slog, Scoop, UpperCut
and AdvanceLoft.

Each `ShotSpec` has `footwork` (Front, Back, Advance, Stay), `plane`
(Vertical, Horizontal, None), `arc` (the natural direction, batter frame
degrees, off positive), `launch` (degrees), `bat_speed` (m/s at full power),
`len` (the ideal pitching window, pace-equivalent metres), `line` and
`height` windows at the contact plane, the `skill` it uses (defence, drive,
flick = ½(drive+timing), control, back, cut_pull, sweep, lofted,
power = ½(power+lofted)), `difficulty`, `lofted`, `attacking`, `timing_sign`
(+1, or −1 for reverse shots) and `spin_only`.

## 1. Perception (`perception.rs::perceive`)

- The believed ball is **re-simulated from the actual release** with what the
  batter reads. If a variation (`is_variation`) is not picked
  (`read_variation = false`), they assume the stock family. A misread googly
  turns the other way. A misread slower ball is expected at stock pace, so it
  dips shorter and arrives later.
- They imagine the **nominal pitch**, so footmarks, cracks and seam movement
  are surprises.
- **Swing expectation:** the swing not read from the hand is filled in from
  the bowler's recent balls (`tactics::expected_swing`; balls watched from
  the non-striker's end count half). After a run of outswingers, an unread
  inswinger is played as an outswinger. This is how a set-up works.
- Observation errors (`err_len`, `err_line`, `err_height`, `err_time`) scale
  with skill (`vs_pace`/`vs_spin`) and with how long the batter has watched
  before committing. They commit about 220 ms before the ball reaches the
  crease (`COMMIT_LEAD = 0.22`).
- `quality` is roughly 0.4–2. `adjust_skill` (0..1) is the ability to correct
  after committing.
- A visuomotor delay of about 100 ms means a deviation in the last ~80 ms
  before contact cannot be corrected (`correctable fraction`).
- `length_eff()` = length × 1.4 against spin (pace-equivalent).
- The record (`PerceptionSummary`) stores `read_variation`,
  `believed_family` and `conditions` (the read; see
  [conditions-read.md](conditions-read.md)).

## 2. Footwork (`footwork.rs`)

**Premeditation** (`premeditate`) happens before release:
- An ordered plan (`FootPlan::Advance`, `Sweep` or `Ramp`) is tried with
  probability `clamp(base + 0.5·comfort, 0, 0.85)`, where base is 0.3, 0.3 or
  0.15. Without the shot it drops to `0.3·base`. A plan that does not fit
  the bowler (a ramp against spin) is ignored.
- Unordered, against spin: charge with
  `comfort(AdvanceLoft)·a²·0.45·(0.6+0.4·vs_spin)`; sweep with
  `max sweep comfort·(0.05 + 0.25·a)`. Against pace: ramp with
  `comfort(Scoop)·a³·0.1`. Here `a` is the effective aggression.
- Premeditation forces the feet: Advance → Advance, Sweep → Front,
  Ramp → Stay. A bowler may spot it
  ([tactics-ai.md](tactics-ai.md), `react_to_early_movement`).

**Front or back** (`commit`): compare the *perceived* pace-equivalent length
with the batter's boundary.
- `front_back_boundary = (6.4 pace | 6.6 spin) + (1.0 | 1.2)·(stride − 0.5) + 0.6·trigger + 1.0·(front_foot − back_foot)`.
- `FootPlan::Forward` adds +0.7 m and `Back` adds −0.7 m.
- **Caught on the crease:** with probability
  `clamp((1 − decisiveness)·0.4·unsure·spin_doubt, 0, 0.6)`, where
  `unsure = exp(−((len − boundary)/1.0)²)` and spin doubt is
  `1 + 0.5·(1 − vs_spin)`, the batter moves neither way.
- `allows(footwork, shot)` limits the shots: a batter who went back can cut,
  pull, punch or defend, but not drive.
- `wrong_foot`: back to a ball shorter than 5 m (true, pace-equivalent), or
  forward to a ball longer than 9 m.

Good length is good because it sits on most batters' boundary. A misjudged
length sends them back to a full ball (LBW) or forward to a short one (edges,
gloves).

## 3. Shot decision (`decision.rs::decide`)

- For every shot the feet allow, estimate the expected runs and the
  dismissal chance from learned [shot knowledge](shot-knowledge.md) (falling
  back to heuristics if the table is empty). Adjust for the batter's skill at
  that shot, the actual field and rope, and the shot's natural length.
- **The field the batter sees** (`FielderSpot`s, built in
  `sim/delivery.rs`) is the nine fielders plus, since physics-0.8, the
  wicketkeeper (up at 0.8 m, or back at 8–19 m by pace) and the bowler in
  the follow-through (14.5 m pace, 17 m spin). Before that the gap finder
  could not see them and aimed ground shots straight back at the bowler.
- **Aggression trades runs against risk. It never adds runs.**
  `effective_aggression(intent, batter)` blends in the batter's mental
  aggression.
- **Softmax** whose temperature falls with the `decisions` skill.
- **Repertoire acts as habit:** low comfort is a choice penalty and shots
  outside the game are never picked.
- **Plan leans** (temperature-scaled log-odds):
  - `area`: `+AREA_IN (1.0)·overlap − AREA_OUT (0.5)·(1 − overlap)`. The aim
    within the shot's arc is also pulled into the area.
  - `elevation`: `Ground` gives lofted shots −`GROUND_LOFT (1.2)`. `Air`
    gives lofted shots +`AIR_LOFT (1.3)`.
- Output `BatDecision`: the shot, `footwork`, `premeditated`,
  `caught_on_crease`, `wrong_foot`, the aim, and so on.

### `BattingIntent` / batting orders

`aggression` (0 = survive, 1 = maximum attack), plus optional `area`
(`ScoringArea`), `elevation` (`Ground`/`Air`) and `feet` (`FootPlan`).
`None` leaves the choice to the batter. The `running` intent (0..1) sets the
safety margin for runs.

| `ScoringArea` | Arc (batter frame, °) | Typical shots |
|---|---|---|
| ThirdMan | 115..180 | late and upper cuts, reverse sweeps |
| OffSide | 30..115 | drives, punches, cuts |
| Straight | −30..30 | the V |
| LegSide | −115..−30 | flicks, pulls, sweeps, slogs |
| FineLeg | −180..−115 | glances, hooks, ramps |

The leg glance's own arc is −155..−115° (physics-0.8; it was −165..−125,
which put the aim beside the batter's own stumps and the keeper).

## 4. Contact (`contact.rs::resolve`)

- The bat aims at the believed ball and corrects late towards the true ball
  where reaction time allows. What remains is (a) the uncorrectable part of
  late surprises (seam or bounce after pitching, late swing, misreads),
  (b) a small residue of observation error, and (c) execution noise in
  position and timing. The noise is larger for harder swings, faster balls,
  shots played to the wrong length or line, unfamiliar shots, and technique
  flaws.
- **Geometry against the true ball:**
  - Across the face: within `FACE_HALF = 0.05 m` the ball meets the face;
    out to `EDGE_LIMIT = 0.088 m` it is an edge (outside or inside for
    vertical bats, top or bottom for cross bats); beyond that it is a miss.
  - **Closed face:** a vertical-bat shot whose whole arc is on the leg side
    (Flick, OnDrive, Glance) that misses the ball on the off side takes the
    **leading edge**, not the outside edge. It goes to the off side in front
    of square (10–100°), launched 15–50°, at
    `(0.3·v_in + 0.35·v_bat)·(0.6 + 0.4·thin)`: caught at cover, point,
    mid-off or by the bowler.
  - Along the blade: below the toe (yorkers) is a miss; above the shoulder
    is the glove.
  - Timing: early closes the face (squarer on the leg side) and late opens
    it. Badly mistimed attacking shots miss.
- **Quality:**
  `exp(−(across/0.035)²)·exp(−(along/0.14)²)·exp(−(timing_ms/30)²)`.
  **The 0.035 width is the main scoring knob** (0.03 → mean 143,
  0.035 → 176, 0.04 → 196).
- **Exit:** `v_out ≈ 0.22·v_in + 1.22·v_bat`, degraded by quality and ball
  hardness. A high strike on a lofted shot balloons (skied), a low one skims.
- **Outside edges keep their pace:** speed `v_in·lerp(0.55, 0.9, thin) +
  0.15·v_bat` (times the hands factor), deflected `lerp(38°, 3°, thin)`.
  A glancing blow barely slows the ball, so edges off the quicks carry to
  slip (19 m) and gully. Before 2026-10-28 the factor was
  `lerp(0.35, 0.8)` and edges died 3–13 m from the bat, so slips almost
  never took a catch.
- `ContactKind`: Middle ("middled"), OutsideEdge, InsideEdge, LeadingEdge, TopEdge,
  BottomEdge, Glove ("off the glove"), Miss ("beaten"), NoShot.
  `ContactSummary` records the kind, `timing_ms`, `quality` and `flaw`.

## 5. Technique (`technique.rs`, `players::BattingTechnique`)

Ratings describe precision; technique describes what the body does. Most
traits have a cost as well as a benefit, and **no trait decides an outcome
directly**.

| Trait | Read in | Effect |
|---|---|---|
| `stride` | footwork, technique | Long strides meet the ball nearer the pitch (smothering spin) and push the front/back boundary back; short strides are crease-bound |
| `trigger` | same | Back and across (−) starts the batter on off stump, so the pads are in line more often; a forward press (+) is caught forward by the ball that gets big |
| `head_fall` | contact, technique | The bat comes across the line and the front pad goes across. A ball that moves in more than expected can't be followed: beaten on the inside, LBW (active above 0.4 when the ball came in more than 3 cm) |
| `gate` | technique | The gap between bat and front pad (`bat_pad_gap`). Above about 0.55, a ball that beats the inside edge goes through to the stumps |
| `hard_hands` | contact, decision | Edges carry further; the batter chases wide balls and leaves less |
| `decisiveness` | footwork | Less length-judgement noise; fewer "caught on the crease" |
| `short_ball` | contact | Above chest height a poor method loses precision and sometimes fends (`Glove`) |
| `backlift` | contact | Late on full, fast balls: timing error, and the bat comes down over the yorker |
| `repertoire` | decision, contact, footwork | Comfort per shot; shots outside it are never played |

`plane_x(footwork, vs_spin, technique)` places the contact plane, and
`stance_shift` and `pad(...)` place the pads. `TechniqueFlaw` (FallingOver,
Gate, ShortBall, Backlift, HardHands) is recorded in `ContactSummary.flaw`
when a flaw measurably shaped the ball.

### Line windows of the cross-bat leg-side shots

The Slog's comfortable line is `(-0.35, 0.15)` m (off positive): middle
and leg to just outside off stump. A ball wider than that has to be
dragged, and `stretch` adds execution error, so slogging it brings more
top edges, bottom edges and misses. Until 2026-10-28 the window was
`(-0.35, 0.35)`. The learned table then rated a slog at a good-length
ball outside off as the best shot (2.5 runs/ball, and *safer* than
slogging a straight ball), and batters slogged 23% of pace balls outside
off.

## Invariants and gotchas

- Shot choice uses perceived values. Never let decision code read the true
  ball.
- If you add or remove a shot, or change the band edges, the
  `shots.json` cell count changes. `ShotKnowledge::builtin()` then **silently
  falls back to an empty table** (heuristics). Re-learn immediately.
- Any change here changes outcomes. Re-learn the knowledge, update the
  hashes, and re-check calibration.

## Quick answers

- *Why don't batters slog everything outside off?* Dragging a wide ball
  across the line costs control (the Slog's line window), and a closed face
  that misses takes the leading edge. Both show up in the learned table.
  `sim-runner batch` prints the outside-off slog share and the share of
  contacts hit to leg.

- *Can the human force a sweep?* No. `FootPlan::Sweep` makes premeditation
  likely (up to 85%), but never certain, and only against spin.
- *Why was the batter LBW playing back to a full ball?* Perceived length
  error near their boundary sent them back (`wrong_foot` / footwork in the
  record).
