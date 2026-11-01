---
id: engine.formats
title: Match formats and playing-condition presets
area: engine
kind: feature
summary: How formats (T20, ODI, Test) and competition presets (IPL playable, T20I disabled) are modelled — MatchFormat for innings order and results, Ruleset presets for overs, fielding phases, bouncers and squad rules, and how a preset is made playable.
sources: [engine/src/format/mod.rs, engine/src/rules/presets.rs, engine/src/rules/mod.rs, engine/src/content.rs, tools/sim-runner/src/main.rs, apps/web/src/game/config.ts, apps/web/src/components/panels/match-setup.tsx]
related: [engine.rules, engine.impact-player, engine.match-state, api.session, web.match-setup, overview.decisions]
updated: 2026-11-01
---

# Match formats and playing-condition presets

## What it is

Two layers separate the shape of a match from a competition's regulations
(MASTER_SPEC §4):

- **`format::MatchFormat`** (`T20`, `Odi`, `Test`) decides how many innings
  there are, in what order, what each side chases and how the result is read.
- **`rules::Ruleset`** holds one competition's playing conditions: overs,
  quotas, fielding phases, bouncers, wides, and squad rules (team-sheet timing,
  overseas limit, substitutes, the Impact Player). Each ruleset names its
  format.

Presets live in `rules/presets.rs`. Only the IPL preset is **playable**;
T20I exists but is disabled. ODI and Test exist only as format variants.

## How it works

1. `MatchConfig.rules` (default `Ruleset::ipl()`) carries the whole ruleset,
   so every save holds its own copy.
2. `MatchSession::new` refuses `playable: false` with `invalid_config`
   ("T20 International is not available yet"). `Match::new` refuses a format
   whose `MatchFormat::supported()` is false (Test).
3. `TeamSpec::build(team, rules)` validates the XI against `rules.squad`:
   side size, `max_overseas` (none for internationals), one keeper who does
   not bowl, `min_bowling_options`.
4. `Innings::new(.., rules)` keeps `balls_per_over` and the all-out wicket
   count (`side_size − 1`). Both are `#[serde(skip)]`: they are not on the
   wire or in the state hash.
5. When an innings ends, `format::next_innings(rules, played)` returns the
   next `(batting side, target)` or `None`, and `format::result` reads the
   result. For limited overs: two innings, the second chases first + 1, the
   margin counts wickets in hand (`side_size − 1 − wickets`) and balls left.
6. `Phase::of` uses `powerplay_overs` and `death_overs`.
   `max_outside_circle_at(over)` reads `fielding_phases` (the last phase's
   limit applies after it), so ODI's three phases fit without code changes.
7. `content::catalog()` lists every preset in `Catalog.rules`. The web's
   format choice reads it and greys out unplayable presets ("Coming soon").
8. `sim-runner --rules ipl|t20i` simulates any preset, playable or not.

## Key values

| Field | IPL (`ipl`, `ipl-t20-2`) | T20I (`t20i`, `t20i-1`) |
|---|---|---|
| `format`, `playable` | T20, **true** | T20, **false** |
| `overs`, `balls_per_over`, `max_overs_per_bowler` | 20, 6, 4 | same |
| `powerplay_overs`, `death_overs` | 6, 4 | same |
| `fielding_phases` | 0–6: 2 out; 6–20: 5 out | same |
| `max_behind_square_leg` | 2 | same |
| `bouncers_per_over` | **2** | **1** |
| `free_hit`, `wide_runs`, `no_ball_runs` | true, 1, 1 | same |
| `squad.side_size`, `min_bowling_options` | 11, 5 | same |
| `squad.max_overseas` | **4** | **none** |
| `squad.team_sheet` | **after_toss** | **before_toss** |
| `squad.substitutes` | **5** | 0 |
| `squad.impact_player` | `{per_team: 1, min_overs_per_side: 10}` | none |

Not modelled anywhere yet: ODI/Test presets, two new balls, DLS, super over,
concussion substitutes.

## Decisions

- **2026-10-28/11-01: format and competition are separate.** `MatchFormat`
  is a plain enum with `match` dispatch (serde-friendly, exhaustive); a
  `trait Format` was rejected as harder to serialise and easier to leave a
  case unhandled. Competition details stay data in `Ruleset`.
- **Only IPL playable; T20I present but disabled** (owner decision). Its
  values are kept so the format layer is exercised and `sim-runner` can
  calibrate it.
- **`overs` and `max_overs_per_bowler` stay `u32`.** Test cricket needs an
  unlimited innings; that change waits for the Test phase rather than making
  every caller handle `Option` now.
- **Phase 1 changed no outcomes.** The old model-guard save, converted to the
  new rules shape, replayed to the same state hash, and 40-match batch output
  was byte-identical. `API_VERSION` became 2 for the new wire shape.

## Invariants and gotchas

- A new preset must have `playable: false` until it has its own calibration,
  scenarios and UI review (MASTER_SPEC Phase 9 exit criteria).
- Don't read `20`, `6`, `10` or `4` as literals: use `rules.overs`,
  `rules.balls_per_over`, `rules.wickets_per_innings()`, `rules.death_overs`.
  The web still shows overs with 6 balls in a few places (`overs()` defaults
  to 6); all presets use 6.
- `format::next_innings` and `format::result` are `unreachable!` for Test;
  `Match::new` must keep rejecting unsupported formats.

## When you change this

- Changing a preset's values changes outcomes: bump `MODEL_VERSION`, bump the
  preset `version`, regenerate the model guard, rerun calibration.
- Ruleset shape changes: regenerate TS types, bump `API_VERSION`, update
  [api/session-api.md](../api/session-api.md) and `docs/api.md`.
- Making a preset playable: web format choice text, calibration in
  [status](../overview/status.md), e2e coverage.

## Open gaps

- ODI and Test presets and rules (declarations, follow-on, sessions, two new
  balls, DLS) — MASTER_SPEC Phase 9.
- T20I is uncalibrated.

## Quick answers

- *Which formats can I play?* IPL-style T20 only.
- *Where do I add a competition?* `rules/presets.rs::all()`, with
  `playable: false` first.
- *How do I simulate T20I?* `cargo run --release -p sim-runner -- batch --rules t20i`.
