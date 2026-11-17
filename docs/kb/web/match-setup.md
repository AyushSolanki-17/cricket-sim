---
id: web.match-setup
title: Match setup — teams, playing XI, pitch preparation, toss
area: web
kind: feature
summary: The /new flow by format (IPL: match → pitch → toss → team sheet after the toss; fixed-XI formats: match → playing XI → pitch), the format choice, the team sheet dialog with substitutes, the PlayingXi drag/keyboard editor, the PitchWorkshop (presets, materials, brush patches, groundstaff actions, weather), squad cards, and the toss ceremony.
sources: [apps/web/src/components/panels/team-sheet-panel.tsx, apps/web/src/components/panels/match-setup.tsx, apps/web/src/components/panels/playing-xi.tsx, apps/web/src/components/panels/setup-toast.tsx, apps/web/src/components/panels/squad.tsx, apps/web/src/components/panels/pitch-workshop.tsx, apps/web/src/components/panels/toss-panel.tsx, apps/web/src/components/game-provider.tsx, apps/web/src/components/engine-lab.tsx, apps/web/src/game/config.ts, apps/web/src/game/pitch-material.ts, apps/web/src/app/globals.css]
related: [engine.formats, engine.impact-player, web.visual-design, engine.players-content, engine.pitch, engine.ball-weather-ground, web.architecture, data.content-files]
updated: 2026-11-12
---

# Match setup (`/new`)

**Since 2026-11-01 the flow depends on the format.** The match step starts
with a **Format** choice (radio cards from `Catalog.rules`: *IPL-style T20*
selected, *T20 International* disabled with "Coming soon"; the badge reads
"T20 · 20 OVERS · 11 A SIDE" from `formatLabel(rules)`).

- **IPL (`after_toss`)**: Match → Pitch → Toss → **Team sheet**. There is no
  pre-toss XI step; the main button reads *Prepare the wicket*, and
  `createConfig` sends each catalog squad untouched (its order fixes player
  ids). After the toss the match page opens the **team sheet dialog**
  (`team-sheet-panel.tsx`, below).
- **Fixed-XI formats (`before_toss`, T20I when enabled)**: the flow below
  (Match → Playing XI → Pitch → Toss) is unchanged.

## Flow for fixed-XI formats (`MatchSetup`, `setupStep: SetupStep`)

A `SetupProgress` step tracker (Match → Playing XI → Pitch → Toss, with
`aria-current="step"`) sits above the heading. See
[visual design](visual-design.md).

1. **Match:** your team, the opponent, who you control (`human`/`ai` for
   your side; the opponent is always AI, `controllers: [setup.controller, "ai"]`),
   ground, pitch preset, and seed (random by default via
   `crypto.getRandomValues`, editable for reproducibility). The **Resume**
   card for a stored match appears only on this step. Squad preview cards are
   not shown on `/new`; the full roster remains available in the XI or
   post-toss team-sheet editor. **A side can never play itself:** the Opponent list leaves out your
   team, and choosing the current opponent as your team swaps the sides.
   "Select playing XIs" asks the engine to validate the match with the
   catalog XIs (`checkMatch`), so seed and team problems show inline on this
   step.
2. **Playing XI** (`PlayingXi`): see below. **Every XI problem is shown on
   this page, in a `SetupToast`** (fixed at the bottom, `role="alert"`, with
   a dismiss button).
   - `checkXi` builds the config with `createConfig` and asks the engine
     (create a session, then dispose it). It uses seed `0`, the preset
     pitch and no weather, so only team-sheet problems can fail. The rules
     stay in the engine: overseas limit, keeper, bowling options, captain.
   - The check runs on every XI change. Problems pop up as soon as both XIs
     have 11. An incomplete XI ("select exactly 11 players (10 selected)")
     is reported when Continue is pressed.
   - Continue stays enabled but does not leave the page while there is a
     problem. It re-shows a dismissed toast.
   - Each team's legend shows its overseas count (`11 / 11 · 4 OS`). The
     limit itself is not repeated in the web.
3. **Preparation** (`PitchWorkshop`): pitch and weather. Submitting runs
   `checkXi` again; an XI problem returns the user to the XI page with the
   toast. It then builds `MatchConfig` with `createConfig` and calls
   `GameProvider.start`. Remaining engine config errors (pitch or weather)
   are **shown inline, not thrown**.

Before 2026-10-24 the XI rules were checked only when starting, so an XI
error (for example a fifth overseas player) appeared on the pitch step, and
the same team could be picked twice.

Step footers are **keyed** (`key="match"`, `key="xi"`, …) so one step's
button is never reused as the next step's submit button mid-click. Before
this, a click could start the match from the XI screen and skip preparation.
During preparation the main navigation, setup recap and squad cards are
hidden, and the workshop fills the viewport.

**Laptop heights (`min-width: 1024px` and `max-height: 1000px`; `<main>`
carries `setup-<step>`).** The match and XI steps lead with their controls:

- The heading shrinks to one line beside the step tracker, without the
  eyebrow or the T20 badge.
- On the match step, the whole form and *Select playing XIs* sit above the
  fold. The setup step contains no squad preview cards.
- On the XI step, each player is one line: name and role, then BAT, BWL and
  FLD side by side, then the controls, with ↑ and ↓ beside each other.
  Reserves are capped at 200 px. The footer (*← Match setup* and *Continue
  to preparation*) is sticky at the bottom of the window.
- At 1366×657, 9 of 11 players per side are visible (it was about 3), and
  the page height dropped from 1772 px to 1095 px.

## Playing XI (`components/panels/playing-xi.tsx`)

- Each team appears in a column: the XI in batting order, then the reserves.
  The roster is `players ∪ reserves` from the catalog `TeamSpec`. **XI
  order = batting order**, and it is passed as `Setup.lineups[short]` (11
  names) into `MatchConfig.teams[i].players`. The chosen captain is carried
  in `TeamSpec.captain`.
- **Captain and wicketkeeper** appear as `C` and `WK` badges beside the
  name, not as per-row controls. To change them, **right-click a player** in
  the XI, or use the row's ⋯ button (keyboard and touch). Either opens a
  small menu (`role="menu"`, arrow keys, Esc) with *Make captain*, *Make
  wicketkeeper* and *Remove from XI*. Focus starts on the first available
  choice.
- **Role inheritance** (`inheritRole`, unit-tested): a role holder keeps the
  role wherever they bat. A reserve who replaces the holder in the same
  batting slot (a swap onto a full XI) **inherits** the role. If the holder
  simply leaves, the role falls back: the keeper to the catalog keeper still
  in the XI, else the first player; the captain to the first player. Before
  2026-10-22 the roles were WK/C radios on every row, and a replacement
  never inherited a role.
- Drag and drop (`placePlayer`, unit-tested):
  - an XI player dropped on another row moves into that batting slot;
  - a reserve dropped on a row joins at that slot, or swaps with that player
    when the XI is full;
  - an XI player dropped on the reserves leaves the XI.

  Drags are confined to their own team.
- Keyboard path: up/down, remove and add buttons.
- BAT / BWL / FLD bars come from the authored `batting_tier`,
  `bowling.tier` and `fielding_tier` as `<meter min=0 max=100>` (the same
  scale as the squad cards; accessible name "… tier N out of 100"). BWL
  shows "—" for non-bowlers. Before 2026-10-21 these used a 1–5 scale and
  saturated. See [players-content.md](../engine/players-content.md).
- `createConfig` applies the chosen wicketkeeper flag to exactly one selected
  player and removes that player's bowling spec. A former catalog keeper
  becomes a part-time bowling option under the engine's existing default.
- `createConfig` also carries the chosen captain's name. The engine validates
  that the captain is in the XI and returns the captain player id in `TeamView`.
- The engine validates the XI (keeper, overseas count, bowling options,
  captain). The XI page reports its errors (see Flow). Two keepers may play,
  but only one keeps. For example, MI's Rickelton and de Kock are both
  overseas, so de Kock must replace another overseas player.

## Team sheet after the toss (`team-sheet-panel.tsx`, IPL)

A modal dialog ("AFTER THE TOSS · TEAM SHEET", "Name your XI. You bat/bowl
first.") opens on the match page for the `team_sheet` decision once the toss
ceremony is dismissed. It reuses `PlayingXi` for one team with the squad as
the engine built it, plus a **Substitutes** bench (`substitutes`,
`maxSubstitutes`, `onSubstitutesChange` props): up to 5, named from the
reserves with *S＋*, removed with ×. It starts from the AI's recommended
sheet.

- *Hand in the team sheet* converts names to squad ids (`sheetIds`) and
  submits `{type:"team_sheet"}`. Incomplete XIs and roles outside the XI are
  caught locally; engine rules (e.g. "5 overseas players in the XI") come
  back as an alert inside the dialog.
- *Use the suggested sheet* hands in the recommendation.
- The dialog stays mounted while a submitted sheet is checked
  (`match-desk.tsx` reads it from `view.waiting` whatever the status), so a
  rejected sheet keeps its edits.
- The other side's sheet is not visible until both are in; the copy says so.

## Squad cards (`squad.tsx`)

The squad preview cards are not rendered on `/new`. The component remains
available for other contexts; roster selection remains in `PlayingXi` and
the post-toss team-sheet dialog.

These show name, role, batting hand, bowling label and rating bars. The
owner chose bars, and each bar's accessible name exposes its value. The
original mapping was BAT = bat control, BWL = accuracy and FLD = catching:
real engine skills read from preview-session players, not invented
composites.

## Pitch workshop (`pitch-workshop.tsx`)

It edits the engine-owned `PitchProfile` and `Weather`. Everything ends up
as plain values in `MatchConfig`, so the match stays reproducible.

- **Strip editor:** the full 20.12 m strip, drawn vertically in true
  proportion. It takes the height left in its column (`minmax(0, 1fr)`,
  at most 430 px), so step 2 (*Set your brush*) is never cut off on a
  laptop. Before 2026-10-25 it was fixed at `min(50vh, 430px)`, which hid
  the brush panel at 1366×657. It has metre rulers from both ends.
  Pace and spin Yorker, Full, Good, Back of Length, Short and Bouncer
  distances (`LengthBand::metres`) are marked from both ends: pace labels on
  one side, spin labels on the other, and labels from opposite ends offset
  to avoid collisions. The two end label groups toggle independently and are named after the
  chosen ground's ends ("Anil Kumble End (A) labels"; `groundEnds()` in
  `game/ground-geometry.ts` falls back to End A and End B).
  Zoom goes from 1× to 2×, with "Pan along pitch" and "Center view".
- **Brush:** pick one of four named surface treatments (each with a short
  effect description), then shape (round, or oval with separate width),
  size, across-strip width and impact. Impact blends the patch towards the
  treatment, and the value is baked into the patch properties. Pointer drags
  lay overlapping, feathered stamps. The default centre is a 5–8 m
  good-length zone from End A. There are at most 240 treatments. "Clear
  marks" is disabled when there are none.
- **Groundstaff actions:** watering, sun drying, rolling, mowing and
  scarifying. They are successive direct adjustments to the base profile.
  Direct property sliders were removed.
- **Materials** (`game/pitch-material.ts`): stylised red-soil, black-clay,
  English clay-loam, South African hard-loam, Australian compacted-loam and
  blended starter recipes. They change the base profile and the strip's
  soil tone and grass texture. They are gameplay starting points, not claims
  about real pitches.
- **Weather:** presets plus collapsed fine tuning for temperature, pressure,
  humidity, cloud, wind speed and direction, and dew.
- At narrow widths, "Pitch & Brush" and "Groundstaff & Weather" become tabs.
- See [engine/pitch.md](../engine/pitch.md) for how patches affect the ball.

## Toss (`toss-panel.tsx` and the ceremony dialog)

A human match opens with a ceremony ("BEFORE THE FIRST BALL", "Call the
toss."). The player calls Heads or Tails, sees a coin flip, and gets an
explicit win or loss. **The engine's seeded winner is authoritative, and the
displayed coin face is aligned to it.** The API exposes no coin face, so the
call changes neither the outcome nor the hash. The winner then elects to bat
or bowl (`toss` decision; `recommended_bat_first` is highlighted). A player
who loses the toss sees the result before the AI's election. The e2e helper
is `e2e/toss.ts::callToss`. Under IPL rules the team sheet follows
(`e2e/toss.ts::walkOut`, `handInSheet`, `teamSheet`).

## Open gaps

There are no saveable named pitch templates. Drying time, forecasts, covers
and staff costs are not modelled, and rain is not an input.
