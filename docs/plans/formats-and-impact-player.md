# Plan: modular match formats and the IPL Impact Player

Status: **implemented 2026-11-01** (phases 1–6) on branch
`feat/formats-impact-player`. The behaviour is documented in
`docs/kb/engine/formats.md` and `docs/kb/engine/impact-player.md`, and the
decisions are in `docs/kb/overview/decisions.md`; the KB is the reference
from here on. This file is kept as the plan of record.

Where the build departed from this plan:

- `Ruleset` was not nested into `overs`/`deliveries` groups: delivery fields
  stay flat, `squad` is nested, and `overs`/`max_overs_per_bowler` stay
  `u32` until Test cricket needs an unlimited innings.
- No `phase1_compat` switch was needed: Phase 1 kept outcomes identical on
  its own (verified against the old guard save and batch output).
- Player ratings stay seeded from the id; ids now follow the squad order, so
  the catalog's default XI keeps its old ids.
- One KB page covers team sheets and the Impact Player
  (`engine/impact-player.md`) instead of two.
- Added during the work: a keeper can only be replaced by a keeper; the
  state hash sorts simultaneous substitutions; Auto and simulate take the
  AI's swap; the bowling plan shows the Impact Player as a compact chip.
- Phase 4's in-play emergency swap was not built (the AI swaps only at the
  innings break); recorded as an open gap.

## Objective

Make formats a first-class, data-driven part of the engine (T20 now, ODI
and Test later) and implement the IPL's playing conditions in full,
including the post-toss team sheet and the Impact Player. Only the IPL
preset is playable; a T20I preset exists but is disabled.

## Decisions (owner, 2026-10-28)

| Decision | Chosen | Rejected |
|---|---|---|
| Team sheet timing | IPL: XI + 5 substitutes submitted **after the toss**. Other formats: XI fixed before the toss | Pre-toss sheets for IPL (simpler, but not the real rule) |
| Fielding-side Impact Player at a fall of wicket mid-over | **Allowed**, as in the real rule. If it replaces the current bowler, another bowler finishes the over and the Impact Player cannot bowl the rest of it | Restricting the fielding side to between overs |
| Formats | `ipl()` playable; `t20i()` present but **disabled**. ODI and Test exist only as `MatchFormat` variants, with no presets | Making T20I playable now |
| Format structure | A plain `MatchFormat` enum with `match` dispatch | A `trait Format` (harder to serialise; easier to miss a case) |

## The rules being modelled

**IPL Impact Player** (rule kept for 2026 and extended to 2027):

- The team sheet names an XI plus 5 substitutes and is handed in after the
  toss.
- Each team may make one Impact Player swap, replacing any member of the
  XI. Using it is optional.
- A swap may be made before an innings, at the end of an over, at the fall
  of a wicket, or when a batter retires. Retirements are not modelled, so
  that window does not exist yet.
- If the fielding side swaps mid-over, the Impact Player cannot bowl the
  rest of that over.
- The replaced player takes no further part in the match, not even as a
  substitute fielder.
- The Impact Player can bat, and can bowl a full quota of 4 overs. At most
  11 players bat; the 10-wicket all-out rule already enforces this.
- If the XI has 4 overseas players, the Impact Player must be Indian. In
  other words, the XI and the Impact Player together hold at most 4
  overseas players.
- **To verify against the current IPL playing conditions** before Phase 3:
  whether the swap is barred when a match is reduced to fewer than 10
  overs a side, and whether there is a deadline over. A 14th-over deadline
  is believed to be the domestic (SMAT) trial rule, not the IPL's.

**T20I compared with the IPL:** one bouncer per over instead of two, no
overseas limit, no Impact Player, and the XI is fixed before the toss.
Everything else in today's `Ruleset::ipl()` matches.

## Code that assumes T20 today (all in scope for Phase 1)

| Place | Assumption |
|---|---|
| `engine/src/rules/mod.rs` `Ruleset` | Flat struct with a single powerplay; no format, squad or substitution rules |
| `engine/src/rules/state.rs:132,136,177` | `/ 6` and `% 6` instead of `balls_per_over` |
| `engine/src/rules/state.rs:336,375` | `wickets < 10` and `>= 10`: all out after 10 wickets |
| `engine/src/sim/mod.rs:446-466` | `start_innings`: exactly two innings, alternating |
| `engine/src/sim/mod.rs:640-690` | Innings transition and `compute_result`: two innings; `10 - wickets` in the margin |
| `engine/src/tactics/mod.rs:32-35` | `Phase::of`: the death overs are the last 4 |
| `engine/src/tactics/mod.rs:123-145` | `eligible_bowlers`: whole-over quotas; uses `team.bowlers()` (the whole XI) |
| `engine/src/content.rs:151-196` | `TeamSpec::build`: hard-codes 11 players, 4 overseas ("IPL limit"), and "five bowlers to cover 20 overs" |
| `engine/src/content.rs:186,204,326` | **Player ids are `team*100 + XI position`, and player ratings and technique are seeded from the id.** Moving a player in the batting order changes their ratings. A post-toss XI picked from a squad needs stable ids |
| `engine/src/session/mod.rs:76-81` | Second overseas check, against `rules.max_overseas` |
| `apps/web/src/game/format.ts:44`, `components/match/match-analysis.tsx:65,71` | `/ 6` when showing overs |
| `apps/web/src/components/panels/match-setup.tsx:135,296`, `match/match-desk.tsx:174`, `app/layout.tsx:12,44` | "T20 · 20 OVERS" text |

---

## Phase 1: Format layer and `Ruleset` restructure (no change in outcomes)

**Goal:** formats are data, and nothing changes in play. The proof is that
the model guard and every pinned state hash stay identical.

### Engine

1. **Add `engine/src/format/mod.rs`** and register it in `engine/src/lib.rs`.
   - `enum MatchFormat { T20, Odi, Test }`, serialised with a `type` tag.
   - `fn innings_sequence(format, batting_first) -> Vec<(batting, bowling)>`.
     It returns two innings for limited overs. Test returns an error until
     Phase 9 of MASTER_SPEC.
   - `fn result(rules, innings) -> MatchResult`: move `compute_result`
     here from `sim/mod.rs:667`. The margin uses `side_size - 1 - wickets`
     instead of `10 - wickets`.
2. **Restructure `Ruleset` in `engine/src/rules/mod.rs`:**

   ```rust
   pub struct Ruleset {
       pub name: String,
       pub version: String,            // ipl-t20-2, t20i-2
       pub format: MatchFormat,
       pub playable: bool,             // checked by MatchSession::new
       pub overs: OversRules,          // balls_per_over, per_side: Option<u32>, per_bowler: Option<u32>
       pub fielding_phases: Vec<FieldingPhase>,  // { from_over, to_over, max_outside_circle }
       pub max_behind_square_leg: usize,
       pub tactical_phases: TacticalPhases,      // powerplay_end, death_start
       pub deliveries: DeliveryRules,  // wide_runs, no_ball_runs, free_hit, bouncers_per_over,
                                       // above_head, off_side_wide_line, strict_leg_side_wides
       pub squad: SquadRules,          // side_size: 11, max_overseas: Option<usize>,
                                       // sheet_timing: BeforeToss|AfterToss, substitutes: u32,
                                       // impact_player: Option<ImpactPlayerRules>, min_bowling_options
   }
   ```

   - `max_outside_circle_at(over)` reads `fielding_phases`, so ODI's three
     phases fit later.
   - In Phase 1, `squad.impact_player` exists in the type but is ignored.
3. **Add `engine/src/rules/presets.rs`:**
   - `ipl()` keeps today's values: `sheet_timing: AfterToss`, 5
     substitutes, impact player on.
   - `t20i()`: `playable: false`, 1 bouncer per over, `max_overseas: None`,
     `BeforeToss`, no substitutes.
   - `presets() -> Vec<Ruleset>` lists both.
   - **Phase 1 runs IPL as before** (`BeforeToss`, impact player ignored)
     behind a `phase1_compat` switch inside the engine. The switch is
     removed in Phase 2. It is not a field on the wire.
4. **Read every value from the rules instead of hard-coding it:**
   - `rules/state.rs`: `over_index`, `overs_str` and `overs_bowled_by` take
     `balls_per_over`. Store it on `Innings` at creation, so callers don't
     all need `rules`. `all_out` uses `side_size - 1`.
   - `sim/mod.rs`: `start_innings` and the innings transition use
     `format::innings_sequence`; the result uses `format::result`.
   - `tactics/mod.rs`: `Phase::of` uses `tactical_phases`.
     `eligible_bowlers` and `choose_bowler` handle `per_bowler: None`
     (unlimited).
   - `content.rs` `TeamSpec::build(team_index, &SquadRules)`: the side size,
     overseas limit and minimum bowling options come from the rules. The
     message "to cover 20 overs" is built from the rules.
   - `session/mod.rs::new`: remove the duplicate overseas check, since
     `build` owns it. Reject `playable: false` with `invalid_config`
     ("T20I is not available yet").
5. **Version bumps:** the wire shape of `Ruleset` changes, so bump
   `API_VERSION` to 2 in `session/types.rs`. Keep `MODEL_VERSION`
   unchanged.

### Bindings, TypeScript, tools

- Run `pnpm engine:build`; this regenerates `packages/engine/src/generated/`.
  Never hand-edit those files.
- Add a `presets()` export to `bindings/wasm` and to the worker protocol
  (`packages/engine/src/protocol.ts`, `worker.ts`, `worker-client.ts`,
  `index.ts`), so the web can list formats.
- `tools/sim-runner/src/main.rs:93`: add a `--format ipl|t20i` flag; T20I
  runs natively for calibration even though the web can't play it.

### Web

- `apps/web/src/game/format.ts`: `oversString(legalBalls, ballsPerOver)`.
  Replace the inline `/ 6` in `match-analysis.tsx` and `bowling-panel.tsx`
  with it.
- `game/config.ts::createConfig`: always send `rules` explicitly, taken
  from the selected preset.
- `panels/match-setup.tsx`: a format choice (IPL selected, T20I disabled
  with "Coming soon" and an accessible reason). Build the "T20 · 20 OVERS"
  badge from the rules. Do the same in `match-desk.tsx`.

### Tests

- `engine/src/rules/state.rs` tests: `balls_per_over` other than 6 (a
  synthetic ruleset) still adds up.
- New `engine/src/format/tests`: results and margins.
- `session/tests.rs`: T20I is rejected as not playable; `presets()`
  round-trips through JSON.
- **Regenerate the model guard** for the new wire shape and assert its
  `state_hash` is unchanged from the old guard. This is the "no behaviour
  change" proof. Also run `cargo test --release`, `pnpm engine:test`,
  `pnpm engine:check-types` and `pnpm web:check`.

### KB

- Pages to update: `engine/rules.md` (new `Ruleset` table), `api/session-api.md`
  (`MatchConfig.rules`, `API_VERSION`), `api/saves.md`, `web/match-setup.md`,
  `overview/project.md` (formats question).
- New page `engine/formats.md`.
- Add the decisions to `overview/decisions.md`.

---

## Phase 2: IPL team sheet after the toss

**Goal:** the IPL match flow is toss → elect → both team sheets → first
ball.

### Engine

1. **Stable player ids, `engine/src/content.rs`.**
   - A player's id becomes `team*100 + squad index + 1`, where the squad
     is `players ++ reserves`.
   - Ratings and technique are seeded from **name and team**, not the id.
     This also fixes ratings changing with batting order.
   - Behaviour changes, so bump `MODEL_VERSION` (to `physics-0.5`).
2. **`Team` gets the full squad.**
   - `Team { squad: Vec<Player>, sheet: Option<TeamSheet>, active: Vec<PlayerId>, keeper, captain }`.
   - `players()` returns the active XI, so every caller that reads
     `team.players` today reads the XI. Those callers are
     `sim/delivery.rs:122-135` (fielders), `tactics::bowlers()`,
     `session/mod.rs:394,683` and `sim-runner:702`.
   - `keeper()` reads the stored keeper id instead of searching
     `is_keeper`, so the sheet can name the keeper.
3. **New `engine/src/rules/team_sheet.rs`:**
   - `TeamSheet { xi: Vec<PlayerId> (in batting order), substitutes: Vec<PlayerId>, captain, keeper }`.
   - `validate(rules, team) -> Result<(), String>`, which absorbs the XI
     checks now in `TeamSpec::build`: side size, one keeper who doesn't
     bowl, minimum bowling options, overseas limit, number of substitutes,
     no player both in the XI and on the bench.
4. **`sim::Match` (`sim/mod.rs`):**
   - New `Next::TeamSheets` after `elect` when `sheet_timing == AfterToss`.
   - `submit_sheet(team, sheet)` stores the sheet; `start_innings` runs
     once both sheets are in.
   - `BeforeToss` builds the sheet from the config XI at `Match::new`, as
     today.
5. **AI sheet, new `engine/src/tactics/selection.rs`:**
   - `ai_team_sheet(rules, team, bat_first) -> TeamSheet`, with no
     randomness.
   - The XI is the strongest legal XI. Batting first, the 5 substitutes
     are weighted towards bowlers; chasing, towards batters.
   - The suggested XI from the config is the starting point, so the
     catalog sides stay recognisable.

### Session API (`session/types.rs`, `session/mod.rs`)

- `Decision::TeamSheet { team, bat_first, squad: [PlayerId], recommended: TeamSheet }`.
- `Command::TeamSheet { team, sheet }`. It is checked by
  `team_sheet::validate`; a failure is
  `CommandError::InvalidTeamSheet { reason }`.
- **Both sheets are held until both are in**, like bowl and bat orders.
  `view(Team)` never shows the other side's sheet before that.
- `Event::TeamSheets { sheets: [TeamSheet; 2] }`, sent when both are in.
- `TeamView` gains `squad`, `substitutes` and `active`.
- `MatchConfig.teams[i]` is the squad. For `AfterToss` formats, `players`
  is only the suggested XI and need not be 11.
- `packages/engine/src/index.ts::recommended()` gets a `team_sheet` case.

### Web

- **Setup flow:** for IPL, the "Playing XI" step leaves the pre-match
  setup. Setup becomes Match → Pitch, then "Walk out for the toss".
  `checkXi` only runs for `BeforeToss` formats.
- **New panel `components/panels/team-sheet-panel.tsx`.** It reuses
  `playing-xi.tsx` (drag, keyboard, captain/keeper menu, role inheritance)
  and adds a 5-slot substitutes bench. It opens from the `team_sheet`
  decision in `live-decisions.tsx`, after `toss-panel.tsx`, and is filled
  from `recommended`. Show the toss result and the choice to bat or bowl.
- `game-provider.tsx` and the e2e helper `e2e/toss.ts` gain the sheet
  step.

### Tests

- `session/tests.rs`:
  - both sheets are held until both are in, and are hidden from the
    opponent;
  - an invalid sheet is rejected;
  - accepting the recommended sheet reproduces an AI-vs-AI match;
  - save and load with sheet commands.
- `content.rs`: a player's ratings no longer depend on batting position.
- Regenerate the model guard (`UPDATE_MODEL_GUARD=1`); update the e2e
  specs for the new step.

### KB

- Update `engine/players-content.md` (ids and seeding), `engine/match-state.md`
  (`Next::TeamSheets`), `api/session-api.md`, `api/saves.md` (model bump),
  `web/match-setup.md` and `overview/status.md`.
- New page `engine/team-sheets.md`.

---

## Phase 3: The Impact Player

### Engine

1. **New `engine/src/rules/substitution.rs`:**
   - `Substitution { team, out, in_player, innings, legal_balls, window, keeper?, captain? }`.
   - `Window`: `InningsStart`, `OverEnd` or `Wicket`.
   - `validate(rules, match, sub)` checks:
     - it is an IPL preset and the team hasn't swapped yet;
     - `in_player` is one of the team's substitutes, and `out` is in the
       active XI;
     - `out` is not batting at the crease;
     - the overseas cap: XI plus Impact Player hold at most 4;
     - a new keeper or captain is named when the replaced player held that
       role;
     - the window is open.
2. **Windows: `Match::substitution_window(team) -> Option<Window>`.**
   - The **batting side** may swap before the over's first ball, or after
     a wicket before the new batter faces.
   - The **fielding side** may swap between overs, at the innings start,
     or after a wicket mid-over (owner decision).
3. **`Match::substitute(sub)`.** It swaps `active`, appends to
   `Match.substitutions` (included in `state_hash`), and updates the
   innings:
   - `rules/state.rs::Innings::substitute(out, in)`. If `out` is yet to
     bat, `in` takes that batting slot. If `out` has batted, `in` goes to
     the end of the order. The `side_size - 1` all-out rule still caps the
     innings at 11 batters.
   - The replaced player's cards stay on the scorecard. They can't bowl or
     field again: `eligible_bowlers` and the fielder pool read `active`.
4. **The interrupted over** (only when `out` is the current bowler
   mid-over):
   - `Next::Bowler` with `over_legal > 0` asks for someone to **finish**
     the over. They can't be the previous over's bowler, the replaced
     bowler, or the Impact Player.
   - `Innings` gets `over_bowlers: Vec<PlayerId>`. A maiden is credited
     only if one bowler bowled all 6 balls.
   - `last_over_bowler` becomes the bowler who finished the over. The
     Laws bar them from the next over, and they are already excluded
     because they bowled the last over.
   - Quotas count balls, not whole overs: `per_bowler * balls_per_over`.
     `eligible_bowlers`' "can the rest of the innings be covered" check
     (`feasible`) works in balls.
   - This extends `Match::change_bowler`'s undo logic. Don't duplicate it;
     generalise `OverUndo`.

### Session API

- `ImpactOptions { window, out_candidates, in_candidates, needs_keeper, needs_captain }`.
  It is attached as `impact_player: Option<ImpactOptions>` to
  `ChooseBowler`, `Bowl`, `Bat` and `ChooseBatter` when that side's window
  is open. There is no new blocking decision.
- `Command::Substitute { team, out, in_player, keeper?, captain? }`. It
  applies immediately and is logged. A bad swap gives
  `CommandError::InvalidSubstitution { reason }`.
- `Event::Substitution { ... }` and `Event::OverInterrupted { bowler_out, finisher }`.
- `LiveView` gains `impact_used: [bool; 2]`. A substitution is public as
  soon as it is made.

### Tests

New `session/tests.rs` cases:

- each window opens and closes at the right moment;
- one swap per team; the overseas cap;
- a replaced player can't bowl or field;
- the Impact Player gets a full quota;
- a replaced batter who already batted, then the Impact Player bats, and
  all out is still 11 batters;
- keeper and captain handover;
- an interrupted over: split cards, no maiden, finisher rules;
- save and replay with a swap;
- a property test that scorecards add up under random legal swaps
  (`engine/tests/match_invariants.rs`).

### KB

- New page `engine/substitutions.md`.
- Update `engine/rules.md`, `engine/match-state.md`, `api/session-api.md`
  and `overview/status.md` ("not modelled" list).

---

## Phase 4: AI Impact Player policy and calibration

- **New `engine/src/tactics/impact.rs`:** `ai_substitution(match, team) -> Option<Substitution>`.
  The session's step loop calls it at every window for an AI side, the way
  it calls `ai_bowler`.
  - **Defending a total, at the innings break:** swap out the lowest-rated
    bowler among players who have batted for the best bowling substitute.
  - **Chasing:** swap out a bowler who has bowled out their quota (or the
    worst batter) for the best batting substitute, at the start of the
    chase.
  - **In-play emergency:** a batting substitute when 4 or more wickets fall
    in the powerplay; a bowling substitute when the attack can't cover the
    remaining overs.
- No randomness. If it ever needs any, add `Stream::Selection = 12` in
  `rng.rs` and leave the existing values alone.
- Behaviour changes again, so bump `MODEL_VERSION` and regenerate the
  model guard.
- **Calibration:** `sim-runner batch` compares IPL scores with impact on
  and off; real scores rose by about 10–15 runs per innings. Report a gap
  as a missing mechanism, not by tuning toward a run rate. Record the
  numbers in `overview/status.md` and `overview/testing.md`.

## Phase 5: Web for the Impact Player

- **New `components/panels/impact-player.tsx`:** a compact control shown
  in `live-decisions.tsx` and `bowling-panel.tsx` whenever a decision
  carries `impact_player`.
  - Pick who goes out and who comes in, with role, overseas and quota
    information.
  - A keeper or captain picker appears when needed.
  - It submits `Command::Substitute`.
- **Interrupted over:** a "finish the over" bowler picker reuses the
  `choose_bowler` UI with explanatory copy.
- **Showing the swap:**
  - `commentary-feed.tsx` and `scoreboard.tsx`: a swap line, and an
    "Impact" badge.
  - `match-analysis.tsx`: mark the replaced player as "replaced" and the
    Impact Player with a ↑ sign.
  - `game/highlights.ts`: add the swap as a highlight.
- `e2e/match.spec.ts`: a human makes a swap. Unit tests for the panel's
  option logic.
- Update the KB pages `web/decision-panels.md`, `web/live-match.md` and
  `web/analysis-saves-exports.md`.

## Phase 6: Close out

- Check every phase's KB edits with `pnpm kb:build && pnpm kb:check`.
- Move the decisions above into `docs/kb/overview/decisions.md` and update
  `docs/api.md`.
- Old saves and archived matches are refused as "another model" after the
  version bumps. That is existing behaviour: the UI already handles
  `incompatible_version`, and the archive answers `outdated_model`.

## Risks

- **Changing player ids (Phase 2) changes every player's ratings.**
  Calibration must be rerun at that point, separately from the Impact
  Player, so the two effects are not mixed.
- **The interrupted over touches spell, fatigue and rhythm state.**
  Generalise `OverUndo` and `start_over`; don't add a parallel path.
- **Hidden information.** Sheets must be held like orders. Add a view test
  before any web work.
- **Rule details still to verify** (reduced-match bar, any deadline over)
  must be checked before Phase 3, and recorded with their source.
