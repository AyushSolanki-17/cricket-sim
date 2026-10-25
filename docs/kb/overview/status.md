---
id: overview.status
title: Status, calibration and known gaps
area: overview
kind: status
summary: What is built, milestone status (M0–M6), latest calibration statistics vs IPL, known engine gaps, not-modelled features and known failing tests.
sources: [docs/engine.md, docs/ui-development.md, docs/ui-handoff.md, apps/web/e2e/live-match.spec.ts]
related: [overview.project, overview.decisions, overview.testing, tools.sim-runner]
updated: 2026-10-25
---

# Status, calibration and known gaps

Keep this page current. It is the first place to answer "is X done?".

## UI milestones (`docs/ui-handoff.md`)

| Milestone | Status |
|---|---|
| M0 wiring (`/debug`, wasm in dev and production) | Done, verified 2026-10-18 |
| M1 match setup (catalog, squads, toss, inline config errors) | Done. Now has a 3-step flow and IPL 2026 squads with XI selection |
| M2 live match (animated ground, scoreboard, commentary, playback, simulation) | Done, verified 2026-10-18. Physical mid-range-laptop 60 fps check not done |
| M3 human decisions | Mostly done: bowler and batter pick, bowling panel with menu and preview, batting intent plus plans, field set on the ground with engine legality. **Open:** named custom field storage (the field book is automatic, not named), direct fielder-to-position assignment |
| M4 scorecards and analysis | Partly done: batting and bowling cards, extras, FoW, pitch and hit maps, ball inspector, tracking replays. **Open:** per-player filters, worm/Manhattan over charts |
| M5 saves | Partly done: autosave of `SavedMatch` to localStorage after each ball, resume from setup or URL, completed-match export (compact gzipped JSON, schema v2). **Open:** restoring event history and tracks after reload, importing a save |
| M6 polish/a11y | Partly done: dark navy and light themes with a light/dark/system switch (2026-10-23), reduced motion, focus-visible, keyboard-operable editors. One-screen laptop layout (2026-10-25): no tabs or scrolling to play a ball at 1280×680 to 1920×960; the match and XI setup steps lead with their controls. **Open:** glossary, colour-blind review of the track palette |
| Later | Hot-seat human vs human, seasons, online, sound: out of scope |

## Calibration (300 matches, flat pitch, Harbour Oval, MAR vs DEC, 2026-10-19)

These numbers were measured on the fictional teams and ground that were removed
on 2026-10-24, and have not been re-run on RCB vs MI at Chinnaswamy. A 60-match
`sim-runner batch` there on 2026-10-24 gave a 1st-innings mean of 167.8 (sd
43.9), 7.42 wickets per innings and 13.7 rpo in the powerplay.

| Statistic | Engine | IPL reference (approx.) |
|---|---|---|
| 1st-innings mean / sd (flat) | 140 / 51 | 170–190 / about 30 |
| Wickets per innings (flat) | 7.6 | about 6.5 |
| Fours / sixes per innings | 13.4 / 5.5 | about 15 / about 9 |
| Dot balls | 44% | about 33–35% |
| Run rate PP / middle / death | 11.9 / 5.7 / 7.4 | about 8.5 / 8 / 10.5 |
| Caught / bowled / LBW / run out / stumped | 71 / 15 / 10.5 / 3 / 0.6% | about 62 / 15 / 7 / 6 / 3% |
| Caught behind or in the cordon | 7% of wickets | about 10–15% |
| Pace release speed | 136 km/h | 130–150 |
| Mean swing (pace) / spin turn | 6 cm / 13 cm | — |
| Pace swing angle (powerplay / later) | 0.27–0.31° / 0.14–0.20°; dedicated swingers about 0.6° | Tests, red ball: 0.8–1.8° match averages (Anderson career 1.18°); white ball lower, no published T20 figure |
| Pace seam angle | flat 0.2–0.3°, green 0.5–0.8° | Anderson career 0.63°; 0.89° combined swing+seam is the lowest England Test day since 2006 |
| Spin turn angle | flat 1.7–2.1°, turner 2.5–3.0° | a few degrees; about 20 cm of deviation at the stumps |

Measured 2026-10-23 after the swing gain change (0.24 → 0.30) and the
angle-based conditions read, with shot knowledge re-learned, 150 matches
per pitch. **Gap:** pace swing is still about 3× below the red-ball Test
averages, and probably below white-ball powerplay swing. Only about 12% of
pace balls are dedicated swingers (about 0.6° each), and the seam-up ball
(32% of pace balls) swings about 0.15°. Possible next levers: the natural
seam angle of the seam-up ball, and how often captains bowl swingers with
a new ball. Seam and turn are in range.

**Flat-deck scoring was already about 143, not 153, before this change:**
HEAD `e0f1a64`, re-measured with 150 matches. The 153 figure was out of date.

By surface (150 matches each, 2026-10-23): flat 140, bouncy 128, turner 126
(17% bowled, 15% LBW), green 109 (18% bowled, 21% LBW).

**Main scoring knob:** the across-the-face width of contact quality in
`batting/contact.rs` (0.03 → mean 143, 0.035 → 176, 0.04 → 196, measured
before the conditions read and the scouted fields).

The UI handoff's older figure ("about 167 per innings") predates the later
changes. The table above is the current reference.

## Known engine gaps (to close with mechanisms, in priority order)

1. **The batting side doesn't counter-adapt.** Batters don't manipulate the
   field (shuffle, back away, target the short boundary or the gaps in a
   scouted field) and don't use the depth of the crease against spin.
   Middle-overs spin (5 rpo) and the death overs show this.
2. **Powerplay pace is the easiest phase** (12 rpo). Ground shots that beat
   the ring run away when only two fielders are out.
3. **Dismissal mix.** Too many top edges and mistimed catches; too few
   caught-behind, stumpings (0.6%) and run outs (the running model is too
   conservative).
4. **Variance.** Collapses are too common, so totals are spread widely.
5. **No learning across the match** beyond the conditions read. A
   bowler-side knowledge table is the next step.

## Not modelled yet

Super over (a tie ends as `{type:"tie"}`, shown as "Match tied"), Impact
Player, DRS reviews as a limited resource, hit wicket (the enum exists but
nothing produces it), obstructing the field, injuries, weather changes during
the match, rain/DLS, ODI and Test formats, multi-day pitch evolution,
covers/groundstaff costs, elapsed drying time, rain as a weather input, and
saveable named pitch templates.

## Known test state (2026-10-24)

- Pinned seed-7 values (since 2026-10-24, RCB vs MI at Chinnaswamy, flat
  pitch): the web AI-playback hash is `cd4b2db75fc53358`, and
  `live-match.spec.ts` and `match.spec.ts` expect "Mumbai Indians won 9
  wickets (20 balls left)". The first ball is "Trent Boult to Rajat Patidar
  … Lofted drive connects, wide of mid-on. 2 runs. [2/0]". The values before
  that (MAR vs DEC at Harbour Oval) were `857d4bdc59183a15` with "Arabian Sea
  Mariners won 4 runs", and before that `1a11e9be84ef496f` with "Deccan
  Thunder won 6 wickets (3 balls left)".
  `docs/ui-development.md` still contains the older `f769ac343044d941` and
  "won 5 wickets (12 balls left)" in its dated 18 October verification
  records. They are annotated as superseded there and predate the 2026-10-19
  engine changes.
- `live-match.spec.ts` › "accessible fielder list" fails because it expects a
  "Player positions" label that was removed from the live UI. The test needs
  updating.
- Last full e2e run (2026-10-24): 17 of 18 pass; the only failure is the
  fielder-list test above. The `/debug` wasm test and the failed-wasm test
  had broken when the wasm URL gained `?v=<hash>`; they now match by path.
- Last recorded counts (2026-10-24): 89 web unit tests, 61 Rust lib tests,
  12 engine-package tests. Counts change, so re-run to confirm.
- Not verified: the Ground/Pitch tabs on the match stage, and
  completed-match exports (they need a manual browser check of the File
  System Access permission flow).

## Uncommitted work on `feat/ipl-2026-squads-lineups-bowling` (2026-10-21)

Match-setup step changes, the playing-XI tests, the match export button and
`storage/exports.ts`, and doc updates are in the working tree. Check
`git status` before assuming they are merged.
