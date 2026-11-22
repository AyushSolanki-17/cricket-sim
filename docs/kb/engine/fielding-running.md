---
id: engine.fielding-running
title: Fields, fielding and running between the wickets
area: engine
kind: feature
summary: Field placements (27 named positions, batter-polar), field legality checks, the interception race, catch/pickup/throw/direct-hit formulas, keeper and bowler specifics, and the run-decision race model.
sources: [engine/src/fielding/mod.rs, engine/src/running.rs, engine/src/sim/delivery.rs, engine/src/rules/mod.rs]
related: [engine.tactics-ai, engine.rules, overview.coordinates, web.decision-panels, engine.delivery-pipeline]
updated: 2026-11-22
---

# Fields, fielding and running

## Field placements (`fielding/mod.rs`)

- `Placement { name, angle, dist, player? }` is batter-polar (off positive).
  `dist <= 0` means **on the rope**, resolved to `rope(angle) − 3.5 m`.
  `player` is an optional assignment; unassigned spots are filled
  automatically.
- `FieldSetting { name, keeper_up, fielders: [9 Placement] }` holds the nine
  fielders other than the bowler and the keeper.
- `position(name)` knows 27 named spots:

| Ring/close | angle°, dist m | Deep (on rope) | angle° |
|---|---|---|---|
| slip | 167, 19 | third man | 145 |
| second slip | 161, 20 | deep point | 100 |
| gully | 140, 19 | deep cover | 62 |
| point | 100, 24 | long-off | 12 |
| backward point | 118, 24 | long-on | −12 |
| cover | 65, 26 | cow corner | −38 |
| extra cover | 42, 27 | deep midwicket | −60 |
| mid-off | 14, 26 | deep square | −95 |
| mid-on | −14, 26 | deep backward square | −122 |
| midwicket | −55, 25 | fine leg | −155 |
| square leg | −95, 23 | | |
| backward square | −118, 24 | | |
| short fine leg | −150, 16 | | |
| short third | 140, 32 | | |
| short leg | −80, 6.5 | | |
| silly point | 80, 6.5 | | |
| leg slip | −165, 17 | | |

An unknown name panics. `nearest_position(angle, deep)` and
`positions_near` name an arbitrary spot.

### Legality (`FieldSetting::check`, `Match::check_field`)

The checks are: exactly 9 fielders; finite points within 200 m; not closer
than 3 m to the striker; outside-circle count ≤ `max_outside_circle_at(over)`
(2 in the powerplay, 5 after); and at most `max_behind_square_leg = 2` behind
square on the leg side (behind the popping crease, negative angle). Each
failure returns a human-readable reason, which reaches the UI as
`illegal_field { reason }` or `FieldPreview.problem`.

Presets live in `tactics::field_presets()`. See [tactics-ai.md](tactics-ai.md).

### Naming a fielder (`fielding::label_for`, 2026-11-18)

A fielder's name (`FielderTrack.position`, the `at <spot>` in commentary
such as "Dropped by X at cover!") comes from where they stand, not from the
placement name. A fielder within 3 m (`STAND_TOLERANCE_M`) of their own
placement's spot keeps that name. One the captain has dragged further away
takes the name of the nearest standard spot, so a man dragged to long-off is
no longer called "cover". Spots come from `named_spots`, which covers all 27
names in `position()` (`LABELLED`), not the 24-name `NAMED` list the AI
picks from. Labels are strings only: they do not change any outcome, but they
are stored in the record, so the state hash of a ball with a dragged fielder
changes. Rejected: renaming in the web app (it has no named-spot list, and
the engine must not duplicate it), and naming every fielder by the nearest
spot (AI fields sit a little off their names, so it changed names the AI
tests rely on).

## Fielding a ball (the interception race)

Every fielder races the **actual** ball trajectory
(`find_interception`). Each reacts, accelerates and runs to points on the
ball's path. The first one who can get there in time, standing or diving
(reach depends on ball height), makes the play.

| Quantity | Formula |
|---|---|
| Reaction time | `0.30 − 0.12·reaction − 0.05·anticipation + delay` s |
| Time to cover d | constant acceleration up to `vmax` (`time_to_cover`), using `physical.accel_ms2` and `sprint_ms` |
| Diving (physics-0.8) | Reach beyond standing reach costs launch time: `time_to_cover(d − r_dive) + DIVE_TIME·stretch`, where `stretch = (d − r_stand)/(r_dive − r_stand)` clamped 0..1. `DIVE_TIME` = 0.2 s, `KEEPER_DIVE_TIME` = 0.04 s (crouched and already moving). Before physics-0.8 a full-length dive was instant once the fielder had reacted, so a keeper standing up caught middled glances going to fine leg (one dismissal in eight glances against spin) |
| Catch probability | `(0.975 − 0.05(1−skill))·(1 − difficulty·(1.05 − 0.55·skill))`, clamped 0.02–0.99. Difficulty = `0.25·speed + 0.2·run + height (0.25 if the ball is below 0.35 m or above 2.1 m) + tight (0.45 for a dive, else up to 0.2 from the margin) + rope (0.15) + reflex (chances inside the reaction time) + follow-through (bowler: 0.1 + 0.4·speed)`. The keeper uses `keeping`, others use `catching`. **Keeper (2026-10-26):** a low chance adds 0.1 (not 0.25), a dive 0.1 (not 0.45), and reflex is ×0.3, since the keeper is crouched, gloved and watching the edge |
| Clean pickup | `0.995 − (0.02 + 0.15·speed + 0.3 if diving)·(1.1 − 0.7·skill)`, clamped 0.2–0.998 |
| Throw time | release `0.42 − 0.18·power − 0.05·anticipation` + distance / speed, where speed = `(22 + 12·power)` m/s, reduced by up to 35% for long throws |
| Direct hit | `(0.12 + 0.35·throw_accuracy)·exp(−dist/22)` |

- Drops and fumbles re-launch the ball (`spill_velocity`: 5–20% of the
  incoming speed, 0.5–5 m/s).
- Ring fielders walk in 1.5 m as the ball is bowled. The bowler gets no head
  start (still in the follow-through) but has moved down the pitch by
  contact.
- Recorded as `FieldingEvent` kinds: Caught, Dropped, Fielded, Misfield,
  DiveStop, KeeperTake, KeeperMiss. In the timeline, fielder `MoveAction`s
  are chase, catch, drop, field, dive, misfield and gather.
- The keeper is slot 9 and the bowler slot 10 in fielding arrays.
  `keeper_up` matters for stumpings.

### Wicketkeeping (`sim/delivery.rs`)

- **Reading the line (2026-10-26).** From their reaction time after
  release, the keeper shuffles across towards where the delivery will reach
  them, at `KEEPER_SHUFFLE_MS = 3.0` m/s and at most `KEEPER_SHUFFLE_MAX =
  1.5` m. Takes and edges both start from that spot, and the timeline shows
  the shuffle as a `gather` move.
- **Takes** (the ball passes the bat untouched): reachable when the ball is
  within 1.6 m of the keeper sideways and below 2.3 m. Difficulty =
  `0.01 + 0.25·(more than 0.6 m away) + 0.12·surprise (seam kick, +0.4 when
  standing up to spin) + 0.1·(below 0.15 m)`, and `p_clean = 1 −
  difficulty·(1.2 − keeping)`, clamped 0.1–0.998. A miss is a `KeeperMiss`
  and can run for byes.
- Before 2026-10-26 the keeper stood still until the ball arrived and
  `p_clean` was `(0.985 − penalties)·(0.75 + 0.25·keeping)`: 41% of balls
  arrived more than 0.6 m away, so keepers missed 27% of takes (2.4 byes
  per innings) and held only 47% of edges. Now: about 2% of takes missed,
  78% of edges held, caught behind 12.7% of wickets (flat, 150 matches).
  Rejected: simply raising the clean-take constants (it would not explain
  why wide takes fail, and edges would still need a dive).

## Running (`running.rs::resolve`)

A run is a race. Both batters' arrival times (start delay, acceleration,
turning, `BAT_REACH = 0.9 m`) run against the ball's return (pickup time,
throw, gather and break).

- Batters decide each run when it can start, using a **noisy estimate** of
  the return until the ball has actually been picked up. Their required
  safety margin shrinks with the `running` intent (0..1, `BattingOrders.running`).
- The fielder throws to the end where the batter in the current run is
  furthest from home, and may go for a direct hit. Overthrows can happen.
- Run outs fall out of the timings (`RunOut`). `RunResult` holds the runs
  completed and the run out, if any.

## Open gaps

The running model is too conservative: run outs are 3% of dismissals against
about 6% in the IPL. Stumpings are rare (0.6%). See
[overview/status.md](../overview/status.md).
