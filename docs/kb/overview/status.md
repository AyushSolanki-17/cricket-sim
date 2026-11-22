---
id: overview.status
title: Status, calibration and known gaps
area: overview
kind: status
summary: What is built, milestone status (M0–M6), latest calibration statistics vs IPL, known engine gaps, not-modelled features and known failing tests.
sources: [docs/engine.md, docs/ui-development.md, docs/ui-handoff.md, apps/web/e2e/live-match.spec.ts]
related: [overview.project, overview.decisions, overview.testing, tools.sim-runner]
updated: 2026-11-22
---

# Status, calibration and known gaps

Keep this page current. It is the first place to answer "is X done?".

## UI milestones (`docs/ui-handoff.md`)

| Milestone | Status |
|---|---|
| M0 wiring (`/debug`, wasm in dev and production) | Done, verified 2026-10-18 |
| M1 match setup (catalog, squads, toss, inline config errors) | Done. IPL 2026 squads; format choice (IPL playable, T20I disabled); IPL flow is Match → Pitch → Toss → team sheet (XI + 5 substitutes) after the toss (2026-11-01) |
| M2 live match (animated ground, scoreboard, commentary, playback, simulation) | Done, verified 2026-10-18. Physical mid-range-laptop 60 fps check not done |
| M3 human decisions | Mostly done: bowler and batter pick, bowling panel with menu and preview, batting intent plus plans, field set on the ground with engine legality. **Open:** named custom field storage (the field book is automatic, not named), direct fielder-to-position assignment |
| M4 scorecards and analysis | Partly done: batting and bowling cards, extras, FoW, pitch and hit maps, ball inspector, tracking replays. **Open:** per-player filters, worm/Manhattan over charts |
| M5 saves | Partly done: autosave of `SavedMatch` to localStorage after each ball, resume from setup or URL, completed-match export (compact gzipped JSON, schema v2). **Open:** restoring event history and tracks after reload, importing a save |
| M6 polish/a11y | Partly done: dark navy and light themes with a light/dark/system switch (2026-10-23), reduced motion, focus-visible, keyboard-operable editors. One-screen laptop layout (2026-10-25): no tabs or scrolling to play a ball at 1280×680 to 1920×960; the match and XI setup steps lead with their controls. **Open:** glossary, colour-blind review of the track palette |
| Later | Hot-seat human vs human, seasons, online, sound: out of scope |

## AI strength, step 1 (physics-0.8, 2026-11-22)

The owner had won all 15 exported human-v-AI matches, with the AI often all
out for under 100 (52, 93 and 19 in the three physics-0.7 games).
`sim-runner bench` now replays the owner's recorded bowling plans and fields
(six fixtures, `data/bench/human/`) against the AI, beside the same configs
played AI v AI. Findings:

- Most of the gap was not the human's plans: on these fixtures the AI also
  collapsed against its own captain (103 v 92 runs). The owner picks hard
  custom pitches (a Chepauk turner with abrasiveness and unevenness at 1, a
  green seamer at full grass and moisture) and stronger teams.
- **Middled shots went straight back to the bowler or keeper** (18% of them):
  the batter's gap finder could not see either. Fixed: both are in the
  batter's field view.
- **Keepers standing up dive-caught middled glances** going to fine leg
  (1 in 8 glances against spin was out): a full-length dive was instant once
  the fielder had reacted. Fixed: dives cost launch time (0.2 s at full
  stretch, keepers 0.04 s). The glance's arc moved from −165..−125° to
  −155..−115°.
- No effect: weighting the field more in shot value, or lower aggression
  (at −0.3 the AI still lost 8.4 wickets in 101 balls).

| Statistic | physics-0.7 | physics-0.8 |
|---|---|---|
| `bench --n 20`: AI total v the human's plans | 88.9 (9.4 wkts) | 110.7 (8.7 wkts) |
| `bench --n 20`: AI total v the AI captain, same fixtures | 103.3 | 115.5 |
| `bench`: AI wins v the human's plans | 16% | 18% (the human side also scores more) |
| Spin glance out-rate (bench, AI captain) | 12.2% | about 5% |
| `batch --n 300` flat: 1st innings mean (sd) | 154.3 (48.8) | 175.3 (46.8) |
| Flat 2nd innings, chase wins | 133.5, 55% | 151.1, 54% |
| Flat wickets per innings | 7.38 | 6.93 |
| Flat run rate PP / middle / death | — | 13.1 / 7.1 / 9.6 |
| Caught behind (flat) | 7.2% | 7.1% |
| Green 1st innings mean | 117.5 | 137.7 |

Flat scoring is now inside the IPL range (170–190; wickets about 6.5).
Next steps (not built): a batter that simulates candidate shots against
the visible field, a bandit AI captain for bowling plans and fields with
in-match adaptation ([plan](../../plans/in-match-adaptation.md)),
self-play relearning, and a difficulty setting.

## Short balls and shot knowledge (physics-0.7, 2026-11-13)

Two human (MI) v AI games were won by 123 and 227 runs. The human bowled
pace short (10 m) at middle stump at full effort, and the AI scored 36 off
69 such balls for 12 wickets. Findings, from replaying the saves and from
`batch --short-ball`:

- The shot table had almost no experience of that length: 0.2% of pace
  samples, so sparse cells fell back to good-length numbers. Fixed by
  bowling exploration in `learn` and neighbour shrinkage in `estimate`
  ([shot knowledge](../engine/shot-knowledge.md)).
- In simulation the plan is **not** a general exploit: the AI scores about
  2 runs a ball against it. The collapse came from a combination: the
  human's field (it cut the AI's runs off these balls from 1.57 to 1.08 a
  ball on a green Wankhede pitch), steep chases (at a required rate of 14+
  the AI slogs about a third of short balls), elite bowlers in swinging
  conditions, and luck on 69 balls.
- Open: AI batters do not adapt within a match
  ([plan](../../plans/in-match-adaptation.md)), and the AI's field for its
  own short-ball plan leaks runs.

`batch --n 300` (Chinnaswamy), before → after:

| Statistic | physics-0.6 | physics-0.7 |
|---|---|---|
| Flat 1st innings mean | 153.2 (sd 45.6) | 154.3 (sd 48.8) |
| Flat 2nd innings mean, chase wins | 128.9, 52% | 133.5, 55% |
| Flat wickets per innings | 7.54 | 7.38 |
| Flat death run rate | 8.31 | 8.87 |
| Green 1st innings mean | 113.0 | 117.5 |
| `--short-ball`: runs/ball, outs/ball | 1.87, 0.070 | 2.01, 0.062 |
| `--short-ball` at required rate 14+: runs/ball, outs/ball | 1.19, 0.106 | 1.32, 0.078 |

## Formats and the Impact Player (physics-0.6, 2026-11-01)

Built: the format layer (`MatchFormat`, `Ruleset` presets; IPL playable,
T20I disabled), IPL team sheets after the toss, and the Impact Player with
the full real windows (including the fielding side replacing its bowler
mid-over at a wicket). See [formats](../engine/formats.md) and
[impact-player](../engine/impact-player.md).

`sim-runner batch --n 200 --seed 3` (mixed pitches and grounds), with and
without the Impact Player (`--fixed-xi`):

| Statistic | Fixed XIs | IPL with Impact Player |
|---|---|---|
| 1st-innings mean (sd) | 159.7 (47.0) | 159.7 (47.0) |
| 2nd-innings mean | 137.9 | 142.0 |
| Chasing side won | 50% | 56% |
| Substitutions per match | 0 | 2.00 (both sides, at the innings break) |

**Gap (missing mechanism):** real IPL totals rose about 10–15 runs in
**both** innings once the rule came in. Here only the chase gains, because
the AI does not bat more aggressively with deeper batting, and does not pick
an extra batter in the XI knowing a bowler can come on later.

## Off-side batting and edges (physics-0.5, 2026-10-28)

`sim-runner batch --n 300 --pitch flat` (RCB vs MI at Chinnaswamy) after
edges that carry, leading edges and the Slog's narrower line window, with
the shot knowledge re-learned. Before → after:

| Statistic | physics-0.4 | physics-0.5 |
|---|---|---|
| Pace balls outside off slogged | 22.7% | 9.7% |
| Contacts on them hit to the leg side | 41% | 32% |
| "Edged to the cordon" (share of wickets) | 1.8% | 3.5% |
| "Edged, caught behind" | 10.1% | 8.3% |
| Leading edges (share of balls) | — | 0.8% |
| 1st-innings mean (sd) | 170.7 (45.7) | 162.9 (46.2) |
| Wickets per innings | 7.61 | 7.32 |
| 4s / 6s per innings | 18.5 / 6.2 | 18.7 / 4.8 |
| Run rate PP / middle / death | 13.8 / 6.1 / 9.1 | 13.1 / 6.0 / 8.4 |

The physics-0.4 outside-off shares were measured on 12 exported seed
matches, before the batch line existed. Behind the wicket (keeper plus
cordon) is still about 12% of wickets: more edges now carry past the
keeper to the slips. **Still open:** 32% of contacts outside off going to
leg is high (pulls from short balls outside off are legitimate), and
sweeping pace still happens (the seed-7 first ball is a sweep for four
off a 139 km/h ball outside off). Scoring is about 8 runs lower.

## Wicketkeeping and current scoring (physics-0.3, 2026-10-26; physics-0.4 identical)

`sim-runner batch --n 300 --pitch flat` (RCB vs MI at Chinnaswamy), after
the keeper change and relearning the shot knowledge: 1st-innings mean 170.7
(sd 45.7), 7.61 wickets per innings, 40.1% dots, 13.8 / 6.1 / 9.1 rpo by
phase. Keepers miss 2.1% of takes, concede 0.03 byes per innings, hold 79%
of edges (1.8 per innings); caught behind is 11.0% of wickets (IPL about
10–15%), stumpings 0.5%. Re-run under physics-0.4 (2026-10-27, after the
parity fix and relearning): the same to one decimal (170.7, sd 45.7, 7.61
wickets, 13.75 / 6.07 / 9.14 rpo, 11.0% caught behind). Before the change (physics-0.2, 150 matches): 27%
of takes missed, 2.4 byes per innings, 47% of keeper chances held, caught
behind 6%. **Byes may now be too rare**: IPL innings usually have a few byes,
mostly from wides down the leg side.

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
   stumpings (0.5%) and run outs (the running model is too conservative).
   Caught behind is now in range (11%, since the 2026-10-26 keeper change).
4. **Variance.** Collapses are too common, so totals are spread widely.
5. **No learning across the match** beyond the conditions read. A
   bowler-side knowledge table is the next step.

## Not modelled yet

Super over (a tie ends as `{type:"tie"}`, shown as "Match tied"), DRS
reviews as a limited resource, retirements (so no retirement window for the
Impact Player), concussion substitutes, in-play AI Impact Player swaps, hit wicket (the enum exists but
nothing produces it), obstructing the field, injuries, weather changes during
the match, rain/DLS, ODI and Test formats, multi-day pitch evolution,
covers/groundstaff costs, elapsed drying time, rain as a weather input, and
saveable named pitch templates.

## Known test state (2026-11-22)

- Pinned seed-7 values for the current catalog defaults (RCB vs MI at
  Chinnaswamy, flat pitch), physics-0.8 (2026-11-22): the web AI-playback
  hash is `c94b28188c706a95`; `live-match.spec.ts` and `match.spec.ts` expect
  "Mumbai Indians won 4 wickets (10 balls left)" (RCB 177/8, MI 178/6). The
  first ball is now a wicket: an inside-out loft, 0/1 (`live-match.spec.ts`
  checks "W", "0/1" and "inside-out loft"). Model guard: fingerprint
  `physics-0.8+beaf65f8`, hash `c94b28188c706a95`. Under physics-0.7
  (2026-11-13 to 2026-11-22) they were `715a31416993caad`, "Mumbai Indians
  won 7 wickets (27 balls left)" and a first-ball lofted drive for 2. Under physics-0.6
  (2026-11-01 to 2026-11-13) they were `39ce456317c7cb90` and "Royal
  Challengers Bengaluru won 26 runs" (guard `2c0c00f334964073`). From
  2026-10-28 to 2026-11-01 (physics-0.5) they were
  `02c32622cb815dfc` and "Royal Challengers Bengaluru won 69 runs". From 2026-10-26 to
  2026-10-28 (physics-0.3 and 0.4) they were `d390c3d565ccc9b4`, "Mumbai
  Indians won 5 wickets (5 balls left)" and a first-ball lofted drive for 2. From
  2026-10-24 to 2026-10-26 (physics-0.2) they were `cd4b2db75fc53358` and
  "Mumbai Indians won 9 wickets (20 balls left)". The values before
  that (MAR vs DEC at Harbour Oval) were `857d4bdc59183a15` with "Arabian Sea
  Mariners won 4 runs", and before that `1a11e9be84ef496f` with "Deccan
  Thunder won 6 wickets (3 balls left)".
  `docs/ui-development.md` still contains the older `f769ac343044d941` and
  "won 5 wickets (12 balls left)" in its dated 18 October verification
  records. They are annotated as superseded there and predate the 2026-10-19
  engine changes.
- **Native and WASM agree** (fixed 2026-10-27, physics-0.4). Under
  physics-0.3 the model-guard save diverged in WASM by last-bit float
  differences. See [engine/determinism.md](../engine/determinism.md).
- **Run of 2026-11-13** (physics-0.7, dev server, working tree including the
  uncommitted GT/PBKS catalog and default-XI changes): `cargo test --release`
  all pass (83 engine unit tests); `pnpm web:check` 118 of 118. e2e: 18 of 21
  pass. The 3 failures come from the uncommitted catalog/setup work, not
  from physics-0.7: "squads show rating bars" and "failed WASM loading"
  wait for the *Squad previews* heading that the 2026-11-12 change removed,
  and "team sheet problems" expects "4 OS" where the current default MI XI
  gives "3 OS". `pnpm engine:test` fails 2 tests that expect a 3-team catalog
  (it now has 5: PBKS and GT added).
- **Run of 2026-11-22** (physics-0.8, dev server): `cargo test --release`
  all pass (85 engine unit tests, including the new dive-time test);
  `pnpm engine:test` 15 of 15 (WASM model guard included);
  `pnpm engine:check-types` up to date; `pnpm web:check` 118 of 118. e2e: 18
  of 21 pass. The 3 failures predate physics-0.8 and come from the setup
  change: "squads show rating bars" and "failed WASM loading" wait for the
  removed *Squad previews* heading, and "team sheet problems" expects
  "4 OS" where the default MI XI gives "3 OS".
- **2026-11-19:** the catalog grows to all 10 IPL franchises (KKR, DC, LSG,
  RR, SRH added with provisional squads, see
  [data/content-files.md](../data/content-files.md)). `cargo test --release`
  passes (84 engine unit tests). `pnpm engine:build` and `pnpm engine:test`
  pass (15 of 15), including the WASM model guard. `pnpm web:check` passes
  (118 of 118). The e2e suite was not run.
- Last full e2e run (2026-10-27, production build with
  `MATCH_ARCHIVE_URL=file:…`): **19 of 19 pass**, including the offline match
  that checks the archive upload and the tablet fielder-list test.
- The "accessible fielder list" test passes again (2026-10-27): the fielder
  list is back as an *11 fielders* chip beside *Key*.
- Earlier run (2026-10-26, physics-0.3): 18 of 19 passed; the failure was the
  fielder-list test. "A wicket stops play with a
  highlight banner" failed once under parallel load (it waits up to 45 s for
  the first wicket at skip speed) and passed on two re-runs. The `/debug` wasm test and the failed-wasm test
  had broken when the wasm URL gained `?v=<hash>`; they now match by path.
- Last recorded counts (2026-10-27): 109 web unit tests, 77 Rust tests
  (all targets), 13 engine-package tests. Counts change, so re-run to confirm.
- Not verified: the Ground/Pitch tabs on the match stage, and
  completed-match exports (they need a manual browser check of the File
  System Access permission flow).

## Uncommitted work on `feat/ipl-2026-squads-lineups-bowling` (2026-10-21)

Match-setup step changes, the playing-XI tests, the match export button and
`storage/exports.ts`, and doc updates are in the working tree. Check
`git status` before assuming they are merged.
