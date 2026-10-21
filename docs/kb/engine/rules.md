---
id: engine.rules
title: Rules, adjudication and innings state
area: engine
kind: feature
summary: The IPL Ruleset values, how physical DeliveryFacts become an Adjudication (no-balls, wides, extras, dismissals that stand, free hits, strike), and Innings state/scorecards with their invariants.
sources: [engine/src/rules/mod.rs, engine/src/rules/state.rs, engine/src/sim/delivery.rs, engine/src/scorecard.rs]
related: [engine.delivery-pipeline, engine.fielding-running, engine.match-state, engine.records-commentary]
updated: 2026-10-21
---

# Rules, adjudication and innings state

## What it is

The simulation establishes **physical facts**: where the front foot landed,
whether the ball touched the bat, how many runs were completed and who caught
it. The rules engine alone (`rules::adjudicate`) turns them into legality,
runs, extras and dismissals. Playing conditions can therefore change by
competition without touching the physics.

## `Ruleset::ipl()` (`MatchConfig.rules` defaults to this)

| Field | Value |
|---|---|
| `name` / `version` | "IPL-style T20" / "ipl-t20-1" |
| `overs`, `balls_per_over` | 20, 6 |
| `max_overs_per_bowler` | 4 |
| `powerplay_overs` | 6 |
| `max_outside_circle_powerplay` / `max_outside_circle` | 2 / 5 |
| `max_behind_square_leg` | 2 |
| `wide_runs`, `no_ball_runs` | 1, 1 |
| `free_hit` | true |
| `bouncers_per_over` | 2 (above the shoulder) |
| `above_head` | `Wide` (alternative `NoBall`) |
| `off_side_wide_line` | 0.89 m from middle stump |
| `strict_leg_side_wides` | true (anything passing outside leg untouched) |
| `max_overseas` | 4 |

The comment in the code says: "check values against the current edition
before relying on them".

## Facts → adjudication (`adjudicate(rules, facts, free_hit, bouncers_this_over)`)

`DeliveryFacts` are `front_foot_no_ball`, `back_foot_no_ball`, `beamer`
(full toss above waist height), `short_pitched` (above the shoulder after
pitching), `above_head`, `wide_line`, `bat_contact`, `hit_person`,
`shot_attempted`, `runs_completed`, `boundary` (4 or 6) and `dismissal`.

1. **No-ball** precedence: FrontFoot → BackFoot → Beamer → AboveHead (only
   when `above_head = NoBall`) → BouncerLimit (a bouncer when the over's
   allowance is used up). A short-pitched ball counts as a bouncer unless
   it is also above the head.
2. **Wide** (only if there is no no-ball and no touch of bat or person):
   OverHead (when `above_head = Wide`), else the line verdict (OffSide or
   DownLeg). DownLeg is ignored if `strict_leg_side_wides` is false.
3. **Dismissals that stand:**
   - Off a no-ball or a free hit: only RunOut.
   - Off a wide: Stumped, RunOut or HitWicket.
   - Otherwise any dismissal stands.

   A disallowed dismissal becomes a `reprieve` (for example, caught off a
   no-ball). Every dismissal except a run out kills the ball, so no runs
   count. Every dismissal except a run out is credited to the bowler.
4. **Runs:** a wide gives `wide_runs + runs from play` as wides. Otherwise a
   no-ball adds `no_ball_runs`. Bat contact gives the batter the runs. A ball
   that hit the person without bat contact gives leg byes **only if a shot
   was attempted**. Anything else gives byes. Bowler runs = batter runs +
   wides + no-balls (no byes or leg byes).
5. **Strike:** it swaps on an odd number of runs from play, never on a
   boundary, and not when the ball hit the person with no shot.
6. **Free hit next:** after any no-ball, and it carries over a free hit that
   was not a legal ball.

`DismissalKind`: Bowled, Caught, Lbw, Stumped, RunOut, HitWicket.
`NoBallReason`: FrontFoot, BackFoot, Beamer, AboveHead, BouncerLimit.
`WideReason`: OffSide, DownLeg, OverHead.

## Innings state (`rules/state.rs::Innings`)

`batting`, `bowling`, `order`, `runs`, `wickets`, `legal_balls`, `extras`,
`batters: [BatterCard]`, `bowlers: [BowlerCard]`, `striker`, `non_striker`,
`bowler`, `last_over_bowler`, `over_legal`, `over_bouncers`, `free_hit`,
`target`, `fall: [FallOfWicket]`, `partnership_runs` / `partnership_balls`,
and `complete`.

- **Every score change goes through `Innings::apply(adjudication)`.**
  Invariants (the score never decreases, legal balls advance the over, the
  innings ends only on a terminal condition) are checked in debug builds and
  by `matches_obey_the_laws_and_add_up`.
- Helpers: `over_index`, `overs_str`, `balls_remaining`, `runs_needed`,
  `yet_to_bat`, `incoming`, `replace_incoming(batter)` (a human batting side
  may change the incoming batter), `start_over(bowler)` and
  `overs_bowled_by`.
- `MatchView.innings` exposes the full `Innings`, and the web scorecards
  read it directly. The engine guarantees the cards add up.
- `scorecard.rs::innings_card` renders text scorecards for the CLI
  ("c X b Y", "lbw b Y", "st", "run out", "hit wicket b Y").

## Not modelled

Hit wicket is never produced by the physics. Obstructing the field, penalty
runs (the field exists, always 0), super over, DRS reviews and DLS are also
not modelled.
