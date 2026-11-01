---
id: engine.tactics-ai
title: AI captain — toss, bowler choice, fields, delivery plans, batting intent
area: engine
kind: feature
summary: The explainable heuristic AI policies in tactics/mod.rs and Match::ai_* — phases and pressure, bowler eligibility and selection, field presets and in-over changes, scouting, delivery planning with craft/set-ups/conditions, reacting to early movement, and batting intent.
sources: [engine/src/tactics/selection.rs, engine/src/tactics/mod.rs, engine/src/sim/mod.rs, engine/src/session/mod.rs]
related: [engine.impact-player, engine.conditions-read, engine.bowling, engine.batting, engine.fielding-running, api.session]
updated: 2026-11-01
---

# AI captain

## What it is

Heuristic, explainable policies that issue **the same commands a human
would**: a toss election, a bowler, a field, a delivery intent and a batting
intent. They see only what the role may see: player attributes, the
scoreboard, the conditions read and recent balls. They never see the pitch's
hidden local state or future random draws. `Match::ai_*` wraps them, and the
session's `recommended` values come from the same calls, so a human who
accepts every recommendation plays exactly the AI's match.

| Advisor | Policy | RNG |
|---|---|---|
| `ai_toss_choice()` | Bat first with probability `0.3 − 0.2·dew`; captains prefer to chase under lights | `Toss [1]` |
| `ai_bowler()` | `tactics::choose_bowler` | `Tactics [innings, over, 0]` |
| `ai_field()` / `ai_field_for(bowler)` | `tactics::choose_field` with the striker's scoring zones and an `OverWatch` | none |
| `ai_delivery()` | `tactics::plan_delivery` | `Tactics` |
| `ai_batting()` | `tactics::batting_intent` (+ running) | none |

## Team sheet and Impact Player (`tactics/selection.rs`)

- `team_sheet(rules, provisional team, bat_first)`: keeps the suggested XI;
  names 5 substitutes from the bench — batting first, the 3 best bowlers
  (`bowling_value` = `general_skill`) then the 2 best batters
  (`batting_quality`); chasing, the reverse. Overseas players who could not
  come on (the XI already has 4) are not named.
- `impact_player(..)`: only at the start of the second innings. Defending:
  the best bowling sub replaces the weakest bowler. Chasing: the best batting
  sub replaces the weakest batter still to bat and bats above the first
  weaker batter. Never the captain or keeper; only when the sub is ≥ 8 points
  better. No randomness. Details on [impact-player.md](impact-player.md).

## Situation, phase and pressure

- `Phase::of`: Powerplay for overs before `powerplay_overs` (1–6); Death for
  the last 4 overs (17–20); Middle otherwise.
- `Situation` holds the phase, over, wickets, balls left, target and
  required rate, and the free-hit flag.
- `pressure() = clamp(0.15 + 0.5·chase + 0.3·wickets + late)`, where
  chase = `(RRR − 8)/8` clamped to 0..1, wickets = `(wkts − 3)/6` clamped
  to 0..1, and late = 0.3 when fewer than 18 balls are left. Pressure feeds
  the bowler's execution error (scaled by temperament).

## Bowler eligibility and choice

- `eligible_bowlers(rules, inn, team, barred)`: the bowler has quota left
  for the balls left in the over (quotas count **balls**, so a bowler who
  finished part of an over cannot overrun), did not bowl the previous over,
  is not `barred` (the Impact Player during the rest of an interrupted over),
  **and** the remaining overs stay coverable afterwards (`feasible`: each
  bowler is capped at ⌈overs/2⌉, or ⌊overs/2⌋ for the one who just bowled).
  The session exposes this as `ChooseBowler.eligible`. With whole overs the
  result is the same as the old over-based count (hashes unchanged).
- `choose_bowler` utility = general skill + phase fit:
  - powerplay pace: `+6 + 0.1·swing`;
  - powerplay spin: −6;
  - middle spin: +8;
  - death: death skill (pace = mean of yorker, slower ball and accuracy) − general + 6.

  Then:
  - −12 to save the best death bowler's overs (quota ≤ 2) before the death;
  - +3 for spin turning **away** from the striker's bat;
  - +0.3 per wicket in the spell;
  - −0.4 per rpo above 8 (tired or expensive bowlers are rested);
  - noise `N(0, 2)`.

## Fields

- **Presets** (`field_presets()`; each is legal or not depending on the
  phase and the batter): "new-ball attack", "powerplay pace", "powerplay
  spin", "middle overs pace", "middle overs spin", "death pace" and "death
  spin". Each is nine named positions plus `keeper_up`.
- `choose_field` picks the template for the phase and style. If the template
  doesn't fit the restrictions, it falls back, and the captain's changes
  still apply.
- **Scoring zones:** the runs a batter has scored in each 45° sector
  (`sector_of`, sector 0 starting at −180°/fine leg). `adapt_field`: if the
  hottest sector has ≥ 8 runs and is uncovered (or ≥ 16 even if covered),
  move a fielder from the quietest sector there (on the rope if ≥ 12 runs).
  Slips are never the donor. The field must stay legal.
- **Scouting** (`protect_hitting_arcs`, powerplay): with only two allowed
  out, put them where *this batter* hits in the air, from their repertoire
  (`hitting_arcs`): cow corner for a slogger, deep cover for an inside-out
  player.
- **In-over changes** (`OverWatch`: boundaries by the striker this over,
  their balls faced, balls this over, striker and partner batting quality).
  The field set at the start of the over stays put unless:
  - a new batter arrives (a catcher comes in);
  - a boundary goes through an empty region (a man goes to the rope there);
  - a tailender is on strike with a batter at the other end (the field comes
    up, except off the last ball of the over);
  - the end of a chase arrives (one to win off the last two balls: everyone
    in; or boundary riders go on the batter's hitting arcs).

  Each change is appended to the field's name, so both sides can see it,
  e.g. `"middle overs pace: slip for the new batter"` (also in
  `record.field`).
- `auto_field()` (session) previews this before the ball. See
  [api/session-api.md](../api/session-api.md).

## Delivery planning (`plan_delivery`)

A weighted mix of `Plan { w, family, len, line, label }` for the phase,
adjusted for:

- **The bowler's strengths and repertoire.** Only families they have, plus
  the stock ball.
- **The batter's hand and height.** `bouncer_factor = clamp(1 + (1.72 − height)·0.7, 0.75, 1.3)`.
- **The conditions read** ([conditions-read.md](conditions-read.md)). Pace
  pitches it up only when it swings, hits the deck when it seams, and goes to
  variations and hard lengths when nothing happens. Spin gives air on a
  turner, and bowls flatter, quicker and wider when it isn't turning.
- **Craft vs technique** (`technique_bonus`). Inswingers at a head that
  falls over, bouncers at a poor short-ball method, yorkers at a high
  backlift. Against crease-bound batters, skid it on straight. Against big
  strides, hold it back and bowl flatter.
- **Set-ups.** After a run of ≥ 2 balls swinging the same way (≥ 3 cm), the
  weight of the ball going the other way is multiplied by
  `1 + 2.5·craft·(min(run, 4) − 1)/3`. After a string of stock balls, the
  wrong'un gets more weight.
- `expected_swing(recent)` is what the batter has come to expect, from the
  current bowler's recent balls (balls watched from the other end count
  half).

### Reacting to early movement (`react_to_early_movement`)

A premeditated charge, sweep or ramp starts in the bowler's delivery stride.
A bowler spots it 15–60% of the time, depending on craft, and changes the
ball:
- against a charge: drag it wide and shorter (stumping chances);
- against a sweep: fire it in flat;
- against a ramp: a wide yorker.

`record.intent` is then what was actually bowled and `bowler_reacted = true`.

## Batting intent (`batting_intent`)

- Base aggression: PP 0.62, Middle 0.50, Death 0.86.
- −0.04 per wicket beyond 3; −0.12 when the batter has faced fewer than 6
  balls.
- Chasing: `+clamp((RRR − 8.5)·0.06, −0.25, 0.4)`. Batting first at the
  death with ≤ 5 down: +0.06.
- At least 0.8 in the last 6 balls; +0.3 on a free hit.
- `+0.1·(0.5 − liveliness)`.
- Clamped to 0.05–1.

It returns `BattingIntent::natural` (aggression only). The AI sets no area,
elevation or feet plan.

## Open gaps

- The Impact Player is used only at the innings break; no in-play swap
  after a collapse, and the AI does not reshape its XI around the extra
  batter it can bring on (so first-innings scores did not rise).

Batters do not counter-adapt to the field (shuffling, backing away,
targeting gaps or the short boundary). There is no learning across the match
beyond the conditions read. See [overview/status.md](../overview/status.md).
