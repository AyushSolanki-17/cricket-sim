---
id: data.content-files
title: Data files — teams, grounds, shot knowledge
area: data
kind: reference
summary: What lives in data/ (3 IPL 2026 team JSONs RCB/MI/CSK, 3 real ground JSONs Chinnaswamy/Wankhede/Chepauk, learned shots.json), their schemas, how they are embedded, and rules for editing them.
sources: [data/teams/rcb.json, data/teams/mi.json, data/teams/csk.json, data/grounds/chinnaswamy.json, data/grounds/wankhede.json, data/grounds/chepauk.json, data/knowledge/shots.json, engine/src/content.rs]
related: [engine.players-content, engine.ball-weather-ground, engine.shot-knowledge, web.match-setup]
updated: 2026-11-01
---

# Data files (`data/`)

All of these are embedded at **compile time** with `include_str!`
(`content::catalog()` and `ShotKnowledge::builtin()`). Editing a file has no
effect until you rebuild (`cargo build`, or `pnpm engine:build` for the
browser).

## Teams (`data/teams/*.json`, schema `TeamSpec`)

| File | Name | Short | XI | Reserves |
|---|---|---|---|---|
| `rcb.json` | Royal Challengers Bengaluru (IPL 2026) | RCB | 11 | 14 |
| `mi.json` | Mumbai Indians (IPL 2026) | MI | 11 | 14 |
| `csk.json` | Chennai Super Kings (IPL 2026) | CSK | 11 | 14 |

- `Catalog.rules` lists the playing-condition presets (IPL playable, T20I
  disabled; see [engine/formats.md](../engine/formats.md)). They live in code
  (`rules/presets.rs`), not in `data/`.
- Catalog order is RCB, MI, CSK, so the default setup is RCB vs MI. The
  fictional Arabian Sea Mariners (MAR) and Deccan Thunder (DEC) were removed
  on 2026-10-24.
- `players` is the default XI **in batting order**. `reserves` holds the
  other contracted squad members, available in setup.
- Player fields: `name`, `bats` ("Right"/"Left"), `overseas?`, `keeper?`,
  `batting` (snake_case `BatArchetype`), `batting_tier` (0–100),
  `fielding_tier` (default 65), `bowling? { arm, archetype (snake_case BowlArchetype), tier, natural_swing?, craft? }`,
  `technique? {stride?, trigger?, head_fall?, gate?, hard_hands?, decisiveness?, short_ball?, backlift?, avoids: [Shot]}`,
  and `height_m?`.
- Tested rules (`content.rs` tests):
  - the IPL teams have 25-player squads with valid default XIs;
  - in squads and reserves, `keeper == (bowling is None)`: every non-keeper
    has an authored bowling style;
  - spot checks: Ruturaj Gaikwad RHB with right-arm part-time spin; Naman
    Dhir and Tilak Varma right-arm part-time spin; Mitchell Santner left-arm
    finger spin.
- IPL ratings are authored simulation estimates. Batting hands and
  specialist bowling arms were checked against 2026 profiles. Squads follow
  the 2026 announcements and can change with replacements.

## Grounds (`data/grounds/*.json`, schema `GroundSpec`)

Three real IPL venues, in catalog order: M. Chinnaswamy Stadium, Bengaluru
(`chinnaswamy.json`, the default), Wankhede Stadium, Mumbai (`wankhede.json`)
and M. A. Chidambaram Stadium, Chennai (`chepauk.json`). The fictional Harbour
Oval and Garden Park were removed on 2026-10-24. Dimensions and sources are in
[engine/ball-weather-ground.md](../engine/ball-weather-ground.md).

## Shot knowledge (`data/knowledge/shots.json`)

`{ model_version, cells: [{n, runs, outs}] }` with 3,960 cells. It is
**generated** by `sim-runner learn` and must never be edited by hand. Its
hash is part of `model_fingerprint()`. See
[engine/shot-knowledge.md](../engine/shot-knowledge.md).

## When you change data

- Team or ground edits change matches. Update the pinned seed-7 values if a
  default team or ground changes (the tests use RCB and MI on the first
  ground).
- Adding a team: add the `include_str!` to `content::catalog()` and update
  the content tests and this page.
- Physics changes require re-learning `shots.json` ([overview/workflows.md](../overview/workflows.md)).
