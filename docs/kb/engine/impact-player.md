---
id: engine.impact-player
title: Team sheets after the toss and the IPL Impact Player
area: engine
kind: feature
summary: The IPL's post-toss team sheet (XI + 5 substitutes, hidden until both are in) and the Impact Player substitution — windows, eligibility, overseas cap, batting-order and bowling effects, the interrupted over, the AI's sheet and swap policy, and their API.
sources: [engine/src/rules/substitution.rs, engine/src/content.rs, engine/src/sim/mod.rs, engine/src/rules/state.rs, engine/src/tactics/selection.rs, engine/src/tactics/mod.rs, engine/src/session/mod.rs, engine/src/session/types.rs, engine/src/session/tests.rs, apps/web/src/components/panels/team-sheet-panel.tsx, apps/web/src/components/panels/impact-player.tsx]
related: [engine.formats, engine.rules, engine.match-state, engine.tactics-ai, api.session, web.match-setup, web.decision-panels]
updated: 2026-11-01
---

# Team sheets after the toss and the IPL Impact Player

## What it is

Under IPL rules (`squad.team_sheet = after_toss`) each side names its XI and
up to five substitutes **after the toss**, knowing whether it bats first. One
substitute per side may later replace any member of the XI as the **Impact
Player**: the player who leaves takes no further part, and the substitute can
bat and bowl a full quota. Formats with `before_toss` (T20I) keep the
configured XI and have neither.

## How it works

### Squads and team sheets (`content.rs`)

- `TeamSpec::squad(team)` lists `players ++ reserves` (a reserve also named
  in `players` counts once), with id `team·100 + index + 1`. Ratings are
  drawn from the id, so the squad order fixes them; the catalog's default XI
  keeps the ids it always had.
- `TeamSpec::build(team, rules)` is the provisional side (the suggested XI);
  under `after_toss` the reserves sit on `Team.bench`.
- `TeamSheet { players (batting order), substitutes, captain, keeper }`
  (squad ids). `TeamSpec::build_sheet` checks it: ids in the squad, nobody
  twice, ≤ `squad.substitutes` subs, captain and keeper in the XI, then the
  usual XI rules (`validate_xi`). The chosen keeper is built without bowling;
  another keeper in the XI becomes a part-time bowler (same as the web did).
- `Team { players (the XI on the field), bench, substitutes, captain, keeper }`.
  `player(id)` searches the bench too, so scorecards resolve replaced players;
  `bowlers()` excludes the keeper.

### Match flow (`sim/mod.rs`)

`Next::Toss` → `Next::TeamSheets` (innings empty after `elect`) →
`submit_sheets([sheet; 2])` builds both teams and starts innings 1.
`ai_team_sheet(team)` uses `tactics::selection::team_sheet`.
`Match.sheets` and `Match.substitutions` are part of the state hash
(substitutions hashed in `(innings, legal_balls, team)` order, because an AI
side substitutes before a human side is asked at the same moment).

### Windows (`Match::substitution_window(team)`)

Open only when `rules.impact_player()` is in force (≥ 10 overs a side), the
side has substitutes and has not used its swap:

| Window | When |
|---|---|
| `innings_start` | no ball yet in this innings (either side) |
| `over_end` | between overs, or an over started with no delivery yet |
| `wicket` | the last ball of this innings took a wicket; until the next delivery |

Retirements are not modelled, so that real window does not exist.

### `Match::substitute(team, SubstitutionRequest { out, player_in, captain?, bat_at? })`

Checks, in order: window open; `player_in` is a named substitute; `out` is
playing; **overseas cap** (`may_come_on`: an overseas sub only if the sheet's
XI had fewer than `max_overseas` overseas players); the keeper can only be
replaced by a wicketkeeper; a new captain is required when the captain
leaves (and not allowed otherwise); a batter at the crease cannot leave
unless it is `innings_start` or they are the incoming batter who has not
faced; the fielding side must still be able to bowl its overs.

Effects:

- **Batting side** (`Innings::substitute`): `out` still to bat → the sub takes
  the place `bat_at` (0 = next in) or `out`'s place; `out` unfaced at the
  crease → the sub takes their place; `out` already batted → the sub joins
  those to bat. At most 11 bat, because the innings ends at `side_size − 1`
  wickets.
- **Future innings**: the sub takes `out`'s slot in the XI order
  (`Team::replace`), so their batting order follows from it.
- **Fielding side**: `out` leaves the field; their bowling card stays.
  Replacing the bowler of an over that has started but had no delivery undoes
  the over start (as a bowling change does). Replacing the bowler **mid-over**
  (only possible in the `wicket` window) **interrupts the over**.

### The interrupted over

`Innings::interrupt_over` clears the bowler; `Next::Bowler` asks for someone
to finish it (`ChooseBowler.resuming = true`). Eligibility is
`tactics::eligible_bowlers(.., barred = [Impact Player])`: not the previous
over's bowler, not the substitute, enough **balls** of quota left
(`balls_left_in_over`). `start_over` detects the interruption and calls
`Innings::resume_over`, which keeps the over's count, bouncers and runs.
Nobody gets a maiden for a shared over, and the finisher becomes
`last_over_bowler`, so they cannot bowl the next over. Its rhythm is drawn
from `Execution` keyed `[innings, over, 0x5248, bowler]`.

### AI (`tactics/selection.rs`)

- **Sheet**: keeps the suggested XI; substitutes are the 5 bench players
  most useful in the second innings — batting first, the 3 best bowlers then
  the 2 best batters; chasing, the reverse. Overseas players who could not
  come on are left out.
- **Swap**: only at the start of the second innings, never the captain or the
  keeper. Defending: best bowling sub for the worst bowler. Chasing: best
  batting sub for the worst batter still to bat, batting above the first
  weaker batter. Only when the sub is ≥ 8 points better (`MIN_GAIN`). No
  randomness.
- `Match::ai_substitutions([0, 1])` runs at the top of every Bowler/Delivery
  step for AI sides (`Match::play` and `MatchSession::step` alike).

## Key values

| | Value |
|---|---|
| Substitutes on a sheet | ≤ 5 (`squad.substitutes`) |
| Swaps per side | 1 (`impact_player.per_team`) |
| Minimum overs a side | 10 (`impact_player.min_overs_per_side`) |
| AI minimum gain | 8 skill points |
| Calibration (200 matches, seed 3) | 2nd innings 137.9 → 142.0 runs; chasing side wins 50% → 56%; 1st innings unchanged (159.7) |

## Decisions

- **Sheets after the toss, IPL only** (owner, 2026-10-28). Both sheets are
  held until both are in, like bowl and bat orders, so neither side sees the
  other's XI first.
- **The fielding side may replace its bowler mid-over at a wicket**, as the
  real rule allows (owner, 2026-10-28); someone else finishes the over.
- **A keeper can only be replaced by a keeper** (2026-11-01). Keeping skill
  is built into a keeper player; rebuilding a mid-match keeper was rejected.
- **Substitutions are offered on existing decisions, not as a new blocking
  decision**, so no extra prompt appears every over. The swap must be made
  before answering that decision.
- **Auto takes the AI's swap too** (web, 2026-11-01): pressing Auto every time
  reproduces the AI's match (same state hash).

## Invariants and gotchas

- Replay is positional: a `substitute` command applies at the first pending
  decision that offers the Impact Player after the previous command. Do not
  offer it on decisions in a different order without checking saves.
- `a_human_taking_every_recommendation_plays_the_same_match_as_the_ai`
  compares records **and** state hashes for human, mixed and AI sides.
- Held bowl orders are dropped when the fielding side substitutes (they may
  name the player who left); an incoming batter who is replaced is replaced
  in `awaiting_batter`.
- Tests that change built players (`engine/tests/technique.rs`) use
  `common::setup_fixed_xi`: sheets rebuild the teams from the squads.

## When you change this

- Any change to the AI sheet or swap policy changes outcomes: bump
  `MODEL_VERSION`, regenerate the model guard, update the pinned hash in
  `apps/web/src/engine/determinism.test.ts`, `e2e/live-match.spec.ts` and the
  seed-7 result in `e2e/match.spec.ts`.
- New command or decision fields: regenerate TS types, update `docs/api.md`,
  [api/session-api.md](../api/session-api.md), and `tools/sim-runner/src/ingest.rs`.

## Open gaps

- First-innings scores do not rise with the Impact Player (real IPL scores
  rose about 10–15 runs in both innings). Missing mechanism: batters in a
  deeper batting side should take more risk; the AI XI is also not reshaped
  for the extra batter.
- No in-play AI swap (collapse, injury); no retirements, so no retirement
  window; concussion substitutes not modelled.
- Not verified against the official 2026 IPL playing-conditions text: the
  10-over minimum. A 14th-over deadline is believed to be the domestic trial
  rule only.

## Quick answers

- *Can the Impact Player bowl four overs?* Yes, whatever the replaced player
  bowled.
- *Can a team end up with 12 batters?* No: the innings ends at 10 wickets.
- *Why did the AI not use its Impact Player?* No sub was ≥ 8 points better,
  or the window was not the second-innings start.
