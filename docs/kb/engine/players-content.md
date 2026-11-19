---
id: engine.players-content
title: Players, archetypes and squad content
area: engine
kind: feature
summary: Player attribute model (0–100 skills, technique tendencies, physical, bowling profile), how content.rs generates players from archetype + tier specs, heights and release height, part-time bowlers, roles, XI validation and the catalog.
sources: [engine/src/players.rs, engine/src/content.rs, data/teams/rcb.json, data/teams/mi.json, data/teams/csk.json, data/teams/pbks.json, data/teams/gt.json, data/teams/kkr.json, data/teams/dc.json, data/teams/lsg.json, data/teams/rr.json, data/teams/srh.json]
related: [data.content-files, engine.bowling, engine.batting, web.match-setup, engine.tactics-ai]
updated: 2026-11-19
---

# Players, archetypes and squad content

## Rating scale

Skills are 0–100. 50 is a competent domestic professional, 70 a solid IPL
regular, 85+ elite. `players::n(r)` maps a rating to 0..1. Each rating feeds
specific model parameters where it is read. **No rating is a universal
multiplier.**

## `Player`

| Part | Fields |
|---|---|
| Identity | `id` (`team_index·100 + squad index + 1`, squad = `players ++ reserves`), `name`, `role` (Batter, WicketKeeper, AllRounder, Bowler), `overseas`, `bats` (Right/Left) |
| `physical` | `height_m`, `sprint_ms`, `accel_ms2` |
| `batting: BattingSkills` | `vs_pace`, `vs_spin` (perception and late adjustment), `front_foot`, `back_foot`, `defence`, `drive`, `cut_pull`, `sweep`, `lofted`, `bat_control` (across-the-face error), `timing`, `power` (bat speed), `running`, `leave`, `reading` (variations out of the hand), `placement` |
| `technique: BattingTechnique` | 0..1 tendencies (trigger −1..1): `stride`, `trigger`, `head_fall`, `gate`, `hard_hands`, `decisiveness`, `short_ball`, `backlift`, `repertoire: [ShotComfort{shot, comfort}]`. See [batting.md](batting.md) |
| `bowling: Option<BowlingProfile>` | `arm`, `style` (Pace, FingerSpin, WristSpin), `action` (`release_height_m`, `arm_offset_m`, `natural_crease`, `front_foot_margin_m`), `skills` (`pace_kmh`, `accuracy`, `consistency`, `swing`, `seam`, `spin_rpm`, `spin_control`, `flight`, `yorker`, `slower_ball`, `bouncer`, `cutters`, `disguise`, `stamina`, `reverse_swing`), `repertoire: [DeliveryFamily]`, `technique` (`natural_swing` −1..1, `craft` 0..1) |
| `fielding` | `reaction`, `catching`, `ground`, `throw_power`, `throw_accuracy`, `anticipation`, `keeping` |
| `mental` | `temperament` (damps pressure variance), `decisions` (lower softmax temperature), `aggression` (intent baseline) |

`bowling_label()` returns "RA/LA" plus a kind. Pace kinds: express ≥145 km/h,
fast ≥136, fast-medium ≥128, else medium. Spin kinds: off-spin, orthodox,
leg-spin, wrist-spin. A player with no bowling gets "does not bowl". The web
`game/format.ts::bowlingLabel` mirrors these thresholds.

## Authoring (`content.rs`)

A player is authored as a `PlayerSpec`: `name`, `bats`, `overseas`, `keeper`,
`batting` (a `BatArchetype`), `batting_tier`, optional `bowling: BowlSpec`
(`arm`, `archetype`, `tier`, optional `natural_swing` and `craft`
overrides), `fielding_tier` (default 65), an optional `technique:
TechniqueSpec` (any trait plus `avoids: [Shot]`), and an optional `height_m`.
**Tiers use the same 0–100 scale as skills** (for example
`"batting_tier": 80`).

- `BatArchetype`: anchor, aggressive_opener, power_hitter, finisher,
  accumulator, all_rounder, tailender.
- `BowlArchetype`: express_pace, swing_new_ball, death_specialist,
  medium_cutters, finger_spinner, wrist_spinner, part_time_spin,
  part_time_medium.
- `build_player(spec, id)`: the archetype fixes the *shape* of the skill
  profile and the tier its level. Deterministic per-name jitter
  (`N(0, 3)`, clamped to 5..99) comes from a hash of the name and the id, so
  two players with the same archetype differ and the match seed has no
  effect. Technique uses separate generators, so it never shifts the
  ratings.
- **Role:** keeper → WicketKeeper; a tailender with bowling → Bowler; a
  bowling tier ≥ 60 → AllRounder; otherwise Batter.
- **Technique:** generated from the batting archetype with jitter, plus
  **one notable weakness** per batter. Its size is
  `0.3·clamp01(1 − (batting_tier − 50)/60) + 0.1`, so better players have
  smaller weaknesses. The weakness is picked at random from head fall, gate,
  short ball, backlift, hard hands and decisiveness. Authored traits
  override the generated values.
- **Repertoire:** base comfort per shot (Hook 0.4, Sweep 0.5, SlogSweep 0.45,
  ReverseSweep 0.25, LoftedDrive 0.55, InsideOut 0.45, Slog 0.5, Scoop 0.12,
  UpperCut 0.25, AdvanceLoft 0.4, LateCut 0.4, others 0.6), shaped by the
  archetype. `avoids` removes shots, and **removed shots are never played**.

## Bodies and actions

- **Height** comes from the bowling archetype unless authored: express
  1.88 m, swing 1.84, death 1.81, medium-cutters 1.80, others 1.76. The
  spread is 6.5 cm (normal clamped to −2.2..+2.5 σ), and the result is
  clamped to 1.5–2.15 m.
- **Release height** = shoulder (`0.78·height`) + √(arm² − arm_offset²) +
  noise, where `arm = 0.44·height` (×0.88 for spinners' bent, front-on
  actions). A tall high-arm quick releases at about 2.3 m; a slinger or a
  spinner at about 1.9–2.0 m.
- **Arm offset and natural crease** by archetype: death 0.40/0.35, express
  0.24/0.20, swing 0.18/0.15, medium and part-time medium 0.22/0.25,
  finger and part-time spin 0.18/0.20, wrist 0.24/0.25. The offset gets
  noise of 0.05, clamped to 0.08–0.55.
- **Front-foot margin:** spin 0.14 m; pace `0.10 + 0.02·consistency/100`.
- **Repertoires:** express [SeamUp, Outswinger, Inswinger, OffCutter,
  BackOfHand]; swing [SeamUp, Out, In, WobbleSeam, OffCutter, KnuckleBall];
  death [SeamUp, Inswinger, OffCutter, LegCutter, KnuckleBall, BackOfHand];
  medium and part-time medium [SeamUp, WobbleSeam, OffCutter, LegCutter,
  KnuckleBall]; finger [StockSpin, Quicker, Slider, TopSpinner, WrongUn];
  wrist [StockSpin, WrongUn, TopSpinner, Slider, Flipper, Quicker]; part-time
  spin [StockSpin, Quicker, Slider].
- **Bowling technique:** natural swing (pace only) is drawn with an
  archetype σ (swing 0.5, express 0.3, death and medium 0.25). Craft has an
  archetype base (death 0.65, swing 0.6, medium 0.6, wrist 0.6, finger 0.55,
  express 0.45, part-time 0.3), plus `(tier − 60)/150`, plus noise.

## Bowling eligibility

- **Every non-keeper has a bowling profile.** A missing spec becomes a
  genuine part-time option: right-arm `PartTimeMedium`, tier 38, materially
  weaker than specialists.
- **The wicketkeeper can never bowl.** A spec that gives the keeper bowling
  is rejected.

## Team validation (`TeamSpec::build`, `TeamSpec::build_sheet`, `MatchSession::new`)

An XI is checked against the ruleset's `squad` rules (`content.rs::validate_xi`):
`side_size` players (11), at most `max_overseas` overseas (4 in the IPL, no
limit for internationals), exactly one keeper, a keeper who does not bowl,
and at least `min_bowling_options` non-keepers (5). Both teams must have
different names. Errors are returned as `SessionError::InvalidConfig { reason }`,
or `invalid_team_sheet` for a sheet named after the toss.

**Squad ids (2026-11-01).** `TeamSpec::squad(team)` numbers `players ++
reserves` (a reserve also listed in `players` counts once). Ratings are drawn
from the id, so the squad order fixes them; the catalog's default XI keeps
the ids it had when ids were XI positions. `build_sheet` builds the XI a team
sheet picks from the squad: the chosen keeper is built without bowling,
another keeper in the XI as a part-time bowler.

`Team { name, short, captain, keeper, players (the XI on the field), bench,
substitutes }`. `player(id)` also finds bench players (replaced players keep
their scorecards). See [impact-player.md](impact-player.md).

`TeamSpec { name, short, captain?, players (the default XI in batting order), reserves }`.
`captain` is the selected XI player's name; it defaults to the first player
when reading older configs. `Team` stores the resolved captain `PlayerId`,
and `TeamView` exposes it. This designation is metadata and does not alter
simulation behavior.
Under `before_toss` rules only the selected 11 go into
`MatchConfig.teams[i].players` (the web assembles them from `players ∪
reserves` in `game/config.ts::createConfig`). Under IPL rules the web sends
the catalog squad untouched and the XI is named on the team sheet after the
toss.

## Catalog (`content::catalog()`)

Embedded at compile time with `include_str!`. Teams are rcb (RCB), mi (MI),
csk (CSK), pbks (PBKS), gt (GT), kkr (KKR), dc (DC), lsg (LSG), rr (RR) and
srh (SRH). The first five 2026 default XIs and batting orders match each
side's latest 2026 IPL appearance. Captains and wicketkeepers are authored
for those XIs; the GT XI has four overseas players. The KKR, DC, LSG, RR and
SRH squads are provisional (December 2025 lists, estimated ratings and
handedness); their XIs are picks, not 2026 XIs. Each team has 11 default
players and 14 reserves. See
[data/content-files.md](../data/content-files.md).
Grounds are Chinnaswamy, Wankhede and Chepauk. Pitches are the four presets.

## Invariants and gotchas

- Changing archetype tables, jitter or generators changes every player and
  therefore every outcome. Re-learn the knowledge and update the hashes.
- IPL ratings are authored estimates, not statistics. Hands and specialist
  arms were checked against 2026 profiles.
- UI rating bars (`squad.tsx`, `playing-xi.tsx`) use `<meter min=0 max=100>`
  to match the tier scale. The XI screen used 1–5 until 2026-10-21, which
  made every bar show as full. Keep any new rating display on 0–100.
