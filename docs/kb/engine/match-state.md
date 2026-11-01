---
id: engine.match-state
title: Match state machine (sim::Match)
area: engine
kind: concept
summary: The authoritative Match struct — setup, Next states, transitions (elect, team sheets, start_over, substitute, deliver, swap_incoming), spells/fatigue/rhythm, toss, results, digest — that the session layer drives.
sources: [engine/src/sim/mod.rs, engine/src/rules/state.rs, engine/src/session/mod.rs, engine/src/format/mod.rs]
related: [engine.delivery-pipeline, api.session, engine.tactics-ai, engine.rules, api.saves, engine.formats, engine.impact-player]
updated: 2026-11-01
---

# Match state machine (`sim::Match`)

## What it is

`Match` owns the authoritative state and exposes explicit **transitions**
plus **advisors** (`ai_*`). Humans and the AI drive exactly the same code
path, and `session::MatchSession` layers turn-taking, validation and
persistence on top. `Match::play()` runs a whole match with the AI making
every decision (used by `sim-runner`).

## Setup

`MatchSetup { seed: u64, rules, teams: [Team; 2], ground, pitch, weather, batting_policy, squads }`.
Build it with `MatchSetup::new(seed, rules, [TeamSpec; 2], ground, pitch, weather)`:
it builds the provisional teams and, when the rules pick the XI after the
toss, keeps the specs in `squads`. `Match::new` rejects formats the engine
cannot run (Test).
`BattingPolicy::Learned` (the default) chooses shots from shot knowledge.
`Explore` chooses uniformly at random; `learn` uses it.

## What comes next (`Match::next() -> Next`)

`Toss` (the toss winner must elect) → `TeamSheets` (IPL only: both sides
name XI and substitutes) → `Bowler` (the fielding side picks a bowler for
the next over, or someone to finish an interrupted one) → `Delivery` (orders
for the next ball) … → `Complete`.

## Transitions

| Method | Effect / errors |
|---|---|
| `elect(bat_first)` | Starts innings 1, or waits for team sheets under `after_toss` rules. Error: "the toss has already been decided" |
| `submit_sheets([TeamSheet; 2])` | Builds both sides from their squads and starts innings 1. `check_sheet(team, sheet)` validates one without applying it |
| `substitute(team, request)` | The Impact Player comes on. See [impact-player.md](impact-player.md) |
| `start_over(bowler)` | Errors: "not waiting for a bowler", "player X cannot bowl the next over". Updates spells; draws the over's `Rhythm` (`Execution` stream); sets fatigue and the striker's end. After an interruption it **resumes** the over instead (no undo) |
| `deliver(field, intent, batting, running) -> Resolved` | Increments `seq`, resolves the ball ([delivery-pipeline.md](delivery-pipeline.md)), applies the adjudication, ages the ball, wears the pitch, updates the conditions read, scoring zones, digest and records |
| `swap_incoming(batter)` | A human batting side changes the next batter before they face |

`Resolved { record, timeline, tracking, new_batter, over_complete, innings_complete, match_complete }`.

Innings follow `format::next_innings`, and the result comes from
`format::result` ([formats.md](formats.md)). `Match::play` makes the AI's
sheets and substitutions too (`ai_team_sheet`, `ai_substitutions`).

**Eligible bowlers** (`tactics::eligible_bowlers(rules, inn, team, barred)`)
count quotas in **balls**: a bowler needs room for the balls left in the
over, may not have bowled the previous over, is not `barred` (the Impact
Player for the rest of an interrupted over), and the remaining overs must
still be coverable.

## Spells, fatigue and rhythm

- A spell continues when the bowler bowled two overs earlier
  (`last_over + 2 == over`).
- Fatigue = `clamp((0.06·(spell_overs − 1)⁺ + 0.02·total_overs)·(1.3 − stamina))`.
  It raises execution error and lowers speed (`×(1 − 0.05·fatigue)`).
- `Rhythm` is a per-over release-angle bias ([bowling.md](bowling.md)).

## Toss and result

- The toss winner is `seed.rng(Toss, []).below(2)`. The AI's election comes
  from `ai_toss_choice` ([tactics-ai.md](tactics-ai.md)).
- `MatchResult`: `{type:"won", winner, margin}` (for example "6 wickets
  (3 balls left)") or `{type:"tie"}`. There is no super over yet. Wickets in
  hand are `side_size − 1 − wickets`.

## Other readers

`current()`, `situation()`, `striker_end()`, `batting_team()`,
`bowling_team()`, `rope(angle)`, `eligible_bowlers()`, `check_field(field)`,
`conditions_read()`, `recent_balls()`,
`preview_delivery(intent) -> Option<DeliveryPreview>`, `records`,
`innings`, `ball` and `digest`.

## Digest

`digest: u64` is a rolling FNV-style hash over the serialised bytes of every
delivery record. It feeds `MatchSession::state_hash` ([api/saves.md](../api/saves.md)).
Anything that changes a record changes the hash.

## Ends

The striker's end flips each over (the bowler changes ends). The world frame
is re-derived from it, and the ground frame stays fixed
([coordinates.md](../overview/coordinates.md)).
