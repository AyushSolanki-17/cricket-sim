---
id: api.session
title: Game API — MatchSession, decisions, commands, events, views, previews
area: api
kind: reference
summary: The complete session contract — MatchConfig, the step/run loop, the five decisions with options/recommended/previous, commands and validation, events, team-scoped views, field and delivery previews, autoField, and typed errors.
sources: [engine/src/session/mod.rs, engine/src/session/types.rs, engine/src/content.rs, docs/api.md]
related: [overview.architecture, api.saves, api.wasm-ts-package, engine.match-state, engine.tactics-ai, engine.timeline-tracking, web.architecture]
updated: 2026-10-26
---

# Game API (`cts_engine::session`)

## What it is

`MatchSession` is **the** way to play a match from a UI, a server or a test.
Every type is plain data: serde, plus TypeScript via `ts-rs`. Enums are
internally tagged with `type`, and fields are `snake_case`.
`API_VERSION = 1` (in `session/types.rs`).

## `MatchConfig`

| Field | Notes |
|---|---|
| `seed: u32` | Same seed + config + commands ⇒ same match |
| `teams: [TeamSpec; 2]` | Each with exactly the 11 selected `players` (in batting order), optional `captain` name (defaults to the first player), and `reserves` ignored by the engine |
| `controllers: [Controller; 2]` | `"human"` or `"ai"` |
| `ground: GroundSpec`, `pitch: PitchProfile` | |
| `weather?: Weather` | Default: warm subcontinental evening ([ball-weather-ground](../engine/ball-weather-ground.md)) |
| `rules?: Ruleset` | Default: `Ruleset::ipl()` |

`MatchSession::new(config)` validates the config. It rejects two teams with
the same name, invalid XIs (see [players-content](../engine/players-content.md))
and too many overseas players, returning `SessionError::InvalidConfig { reason }`.

## The loop

```ts
const match = await engine.create(config);
for (;;) {
  const step = await match.step();        // automatic decisions + at most ONE ball
  render(step.events);
  if (step.complete) break;
  for (const d of step.waiting) await match.submit(await askPlayer(d));
}
```

- `step()` makes the AI decisions until a human is needed, and bowls at most
  one ball. It emits `toss_won` first, the first time it is called.
- `run(n)` repeats `step` until a human decision is needed, the match ends,
  `n` balls have been bowled, or no progress is made.
- `pending()` returns the same list as `step().waiting`.

## Decisions (`Decision`, tagged `type`)

| `type` | Who / when | Carries | Answer (`Command`) |
|---|---|---|---|
| `toss` | Toss winner, at the start | `recommended_bat_first` | `{type:"toss", team, bat_first}` |
| `choose_bowler` | Fielding side, start of each over | `eligible: [BowlerOption]` (quota, not the previous over's bowler, rest of the innings coverable; name, style, figures, overs left), `recommended` | `{type:"choose_bowler", team, bowler}` |
| `choose_batter` | Batting side, after a wicket | `incoming` (next in order), `candidates` | `{type:"choose_batter", team, batter}` |
| `bowl` | Fielding side, every ball | `bowler`, `striker`, `striker_hand`, `options: BowlingOptions` (legal `presets` for now, `max_outside_circle`, `max_behind_square_leg`, `repertoire`, `bouncers_left`, `free_hit`, `menu` — see [bowling](../engine/bowling.md)), `recommended`, `previous`, `change_bowler: [BowlerOption]` (who could take this over instead; empty once a ball of the over has been bowled) | `{type:"bowl", team, orders:{field, delivery}}`, or `{type:"choose_bowler", team, bowler}` with one of `change_bowler` |
| `bat` | Batting side, every ball | `striker`, `options: BattingOptions` (`bowler`, `vs_spin`, `areas` with `from_deg`/`to_deg`, `elevations`, `feet` plans that fit this bowler), `recommended`, `previous` | `{type:"bat", team, orders:{aggression?, running?, area?, elevation?, feet?}}` |

- `field` is `{type:"auto"}` or `{type:"set", field: FieldSetting}`.
  `delivery` is `{type:"auto"}` or `{type:"plan", intent: DeliveryIntent}`.
- Batting orders: `aggression` and `running` are 0..1, and `null` means "AI
  decides". `area`, `elevation` and `feet` are leans
  ([batting](../engine/batting.md)). A plan that doesn't fit the bowler is
  ignored.
- **Bowl and bat orders are held until both sides have answered**, then the
  ball is bowled. Neither side ever sees the other's plan. Toss, bowler and
  batter commands apply immediately.
- **Changing the bowler (2026-10-26).** Until the first delivery of an
  over (a wide or no-ball counts), the fielding side may answer `bowl` with
  `choose_bowler` instead. `Match::change_bowler` undoes the over start
  (spell, an empty bowler card it created, the drawn rhythm) and starts the
  over with the new bowler; held bowl orders are dropped, and a new
  `over_started` event names the new bowler. Eligibility is the same as at
  the start of the over (quota, not last over's bowler, remaining overs
  coverable), minus the current bowler. After the first delivery the
  command is `not_expected`, as the Laws require the over to be finished.
  The command is logged, so saves replay the change.
- Submitting `recommended` reproduces the AI's choice exactly. TS
  `recommended(decision)` builds that command. `previous` enables "Same
  again".

## Command validation (`submit`)

The checks run in this order:
1. match complete → `match_complete`;
2. team > 1 → `unknown_team`;
3. AI side → `not_human_controlled`;
4. no pending decision answered by this kind → `not_expected { expected }`;
5. per kind: bowler ineligible → `ineligible_bowler { bowler, reason }`;
   bad batter → `invalid_batter`; illegal field → `illegal_field { reason }`;
   delivery of the wrong style or out of repertoire → `invalid_delivery { reason }`;
   values out of range → `invalid_value { field, reason }` (ranges in
   [bowling](../engine/bowling.md); batting values 0..1; label ≤ 80 chars).

The TS layer adds `invalid_input { what, reason }` when a payload has the
wrong shape. A rejected command is never applied and never logged.

## Events (`Event`, tagged `type`)

`toss_won {team}`, `elected {team, bat_first}`, `innings_started`,
`over_started` (includes `striker_end`), `batter_in` (`replaced` is set if
the order was changed), `delivery {delivery: DeliveryEvent}`,
`over_completed` (runs and wickets), `innings_completed {innings}`,
`match_completed {result, summary}`.

`DeliveryEvent { record, timeline, tracking, commentary, score: ScoreLine }`.
`ScoreLine` has `innings`, `runs`, `wickets`, `legal_balls`, `overs`,
`target`, `run_rate` and `required_rate`. See
[records](../engine/records-commentary.md) and
[timeline/tracking](../engine/timeline-tracking.md).

## Views (`view(perspective)`)

`{type:"team", team}` shows only that side's pending decisions.
`{type:"spectator"}` (the default) shows everything public plus all pending
decisions.

`MatchView` contains `api_version`, `perspective`, `teams: [TeamView]` (the
players with full attributes, controller and captain player id), `venue: VenueView`
(ground name, `ends: [end A name, end B name]`, boundary polygon, `pitch_length`, `popping_crease`, `inner_circle_radius`,
`pitch`, `weather`), `toss: {winner, bat_first?}`, `innings: [Innings]`,
`live?: LiveView`, `result?` and `waiting`.

`LiveView` contains `innings`, `batting`, `bowling`, `over`,
`balls_this_over`, `phase`, `striker`, `non_striker`, `bowler`,
`striker_end`, `free_hit`, `bouncers_this_over`, `partnership_runs` and
`partnership_balls`, `score`, and `ball: {legal_deliveries, shine, rough, wetness}`.

## Read-only helpers (pure: no state change, no RNG, no hash change)

| Method | Returns |
|---|---|
| `preview_delivery(team, intent)` | `DeliveryPreview`. Human bowling side only, while it is due to plan. See [timeline-tracking](../engine/timeline-tracking.md) |
| `preview_field(field)` | `FieldPreview { legal, problem?, outside_circle, positions: [FielderPosition{name, player?, angle, dist, ground, inside_circle}] }`, or `null` when no ball is pending |
| `auto_field()` | The `FieldSetting` an **AI** bowling side will set for the next ball. While a bowler is being chosen, it is the AI field for the recommended bowler (`ai_field_for`). `null` when a human side is about to plan, or after a wicket before the new batter is in |
| `field_spot(x, y)` | Ground point → batter-polar `FieldSpot {angle, dist}` (for drag editors) |
| `spot_to_ground(spot)` | The inverse |
| `state_hash()`, `save()`, `is_complete()` | See [saves](saves.md) |

Ring fielders walk in 1.5 m as the ball is bowled, so a timeline starts
slightly inside the previewed field.

## Errors

`CommandError` (TS: thrown as `CommandRejected`): `match_complete`,
`unknown_team`, `not_human_controlled`, `not_expected`, `ineligible_bowler`,
`invalid_batter`, `illegal_field`, `invalid_delivery`, `invalid_value`, and
`invalid_input` (TS only). `SessionError` (TS: `SessionFailed`):
`invalid_config`, `incompatible_version`, `replay_failed`, `replay_diverged`.
Errors are typed objects, never strings, so code should switch on
`error.type`.

## When you change this

Any change to these types means regenerating TS
(`pnpm --filter @cricket-sim/engine build:types`) and committing
`generated/`. Bump `API_VERSION` if the change is breaking. Update
`docs/api.md`, this page and the web consumers.
