---
id: web.decision-panels
title: Decision panels — bowling plan, field, batting, bowler/batter choice
area: web
kind: feature
summary: The human decision UI — the one-screen BowlingPanel board (no tabs), quick-plan menu, release/effort/flight dials, length and line pickers with live engine preview and last-ball compare, the field book, batting intent and plans, bowler and batter pickers, Auto and Same again.
sources: [apps/web/src/components/panels/impact-player.tsx, apps/web/src/components/panels/bowling-panel.tsx, apps/web/src/components/panels/delivery-controls.tsx, apps/web/src/components/panels/live-decisions.tsx, apps/web/src/components/panels/plan-tracking.tsx, apps/web/src/game/bowling-plan.ts, apps/web/src/game/dials.ts, apps/web/src/game/field-book.ts, apps/web/src/storage/matches.ts]
related: [engine.impact-player, engine.bowling, engine.batting, engine.fielding-running, api.session, web.ball-tracking, web.live-match]
updated: 2026-11-01
---

# Decision panels

**Rule:** every legal option, value and verdict comes from the engine:
`decision.options`, `options.menu`, `previewDelivery`, `previewField` and
typed command errors. **No metre value is hard-coded in the UI.**

## Common controls

- **Auto** submits the AI captain's whole choice: its Impact Player swap
  first when it would make one (`recommendedSubstitution`), otherwise
  `recommended(decision)`. Pressing Auto every time reproduces the AI's
  match and state hash.
- **Same again** (Enter) resubmits `previous`.
- For `bowl`, both use the field shown on the ground. What is shown is
  always what is set.
- The header and the *Auto / Same again / Bowl this plan* bar never move.
- **No tabs.** Every control for one ball is on screen at once, on laptop
  screens from 1280×680 up (see the layout audit in
  [live-match.md](live-match.md)).

## Bowler and batter choice (`live-decisions.tsx`)

`choose_bowler` lists `eligible` (name, style, figures, overs left) with the
recommendation highlighted. When `resuming` is true the heading is *Who
finishes the over?* with the rule spelled out (not the last over's bowler,
cannot bowl the next). `choose_batter` defaults to `incoming`; any of
`candidates` may go in instead. Both use compact cards.

## Impact Player (`impact-player.tsx`, 2026-11-01)

When a decision carries `impact_player`, `ImpactPlayerControl` appears: a
collapsed `<details>` above the decision ("IP Impact Player available before
the innings / between overs / after the wicket"), or, in the bowling plan, a
compact **IP chip** in the plan heading that opens over the board so the
plan still fits a 1366×657 screen.

- *Leaves the match* (the side's eligible players; (c) and (wk) marked) and
  *Comes on* (named substitutes who may come on, with role, bowling and
  overseas). Defaults: the AI's suggestion, else the last player who is
  neither captain nor keeper, and a bowler for a fielding side / a batter for
  a batting side.
- *New captain* appears when the captain leaves.
- A live consequence line: taking the batting slot, joining the field with a
  full quota, "leaves mid-over: you choose who finishes it; X cannot bowl
  the rest of this over", or that only a keeper can replace the keeper (the
  button is then disabled).
- *Use suggestion* sends the AI's request; *Bring on X* sends
  `{type:"substitute"}`. Engine errors show in the panel's alert.

## Bowling panel (`bowling-panel.tsx`): one board

Until 2026-10-25 the panel had four tabs: Delivery, Field, Length & line and
Commentary. Planning one ball took two or three tab switches. It is now a
single board:

```
Plan the ball · bowler to batter (RHB) · bouncers left · [Ball: shine, rough, moisture] [Quick plans ▾ 1–8]
Delivery type: [seam-up] [outswinger] … [off-cutter VARIATION]
┌ Length ──┐┌ Line at the stumps ──┐┌ Release (over/around, crease) ┐
│ zones    ││ corridors · nudges   │└───────────────────────────────┘
│ + path   │├ Predicted path ──────┤┌ Effort (presets, gauge) ──────┐
│ nudges   ││ view · ⤢ · compare   │└───────────────────────────────┘
│          │├ Flight (spinners): [⌒ flat and quick] [⌒ stock] [⌒ tossed up] ┤
└──────────┘└──────────────────────────────────────────────────────┘
Readout: km/h · release · pitches · line · verdict · swing/seam (+ warnings)
Plan label / field name · legality · "drag fielders on the ground"  [Keeper up] [Auto] [Same again] [Bowl this plan]
```

- **Change bowler** (`ChangeBowlerMenu`): until the first ball of the
  over, the bowler's name in the heading is a menu (dashed outline, ▾) of
  `decision.change_bowler`, with style, overs left and figures. Picking one
  sends `choose_bowler`; the panel remounts for the new bowler (it is keyed
  by bowler and striker). Once a ball has been bowled the list is empty and
  the name is plain text again.
- **Quick plans** are a `<details>` menu (`QuickPlanMenu`) that opens over
  the board, so it never pushes the controls down. Number keys 1–n still
  pick them, and choosing one closes the menu.
- **Delivery type**: one line of chips from `menu.families`. Variations
  carry an inline *VARIATION* tag.
- **Board grid** (`.plan-board`): length | line above the predicted path |
  release above effort; for spinners a flight strip spans the path and
  effort columns underneath. Dial surfaces take the
  height that is free. When the panel is under 700 px wide (container
  `plan`), the delivery dials move under the aim. Below 1024×600 the board
  stacks and the page scrolls.
- **Ball condition** meters sit in the heading. The ball's age is in the
  tooltip when the panel is under 900 px wide.
- **Field:** *Keeper up* sits in the action bar. The summary line under the
  plan label shows the field's name, *(saved)* when the field book supplied
  it, and the legality from `previewField`: "legal, n of max outside the
  circle", or the engine's `problem` in the warning colour. **There is no
  field picker; the field is set on the ground.**
- **Readout and warnings** sit under the board, once, for every view.
- On short panels (container `plan` under 560 px tall), the release and
  fatigue hints are hidden first. The history note and the track legend are
  hidden when the predicted-path card is short (container `path`).

### Dials (`ReleasePicker`, `EffortGauge`, `FlightPicker`)

- **Release:** a top-down view of the bowling crease. Drag along a lane from
  tight to wide, or cross the stumps to switch over/around. Named crease
  positions are ticks, with *natural* dashed. The preview's real release
  point is a ring, and which side counts as "over" is read from the preview,
  not derived in the UI.
- **Effort:** a gauge from 50% to full. The preview's speed is in the
  centre, and the named efforts are ticks and quick buttons.
- **Flight** (spinners): one choice per engine setting (`menu.flights`,
  ordered by value), in a native radio group. Each choice has its own small
  side-on loop, higher for more flight, plus the label and a one-line note
  on what it does: *flat and quick* "quicker, skids on", *stock* "natural
  loop", *tossed up* "slower, dips, more revs". The notes describe the
  engine's effect (speed × (1 − 0.08·flight), revs × (1 + 0.1·flight)); the
  preview readout shows the actual speed. Before 2026-10-25 the three loops
  were drawn on top of each other in one short SVG, so at laptop heights
  they looked the same and their labels overlapped.
- Release and effort are `role="slider"` (arrow keys, Home/End).

### Length & line

- **Length:** a radiogroup of zones on a pitch map, using this bowler's
  `menu.lengths` bands. Boundaries sit halfway between neighbouring bands.
  The map is zoomed to where balls pitch (about 0–13 m).
- **Line:** corridors from `menu.lines` on a front-on stumps view, mirrored
  for a left-hander and stretched across the card (`stumpsProjector(..., stretch)`).
- **Fine tune:** ±0.25 m length (`LENGTH_NUDGE`) and ±5 cm line
  (`LINE_NUDGE`).
- **Live preview:** `previewDelivery` runs on every change (pure, about
  0.1 ms). It draws the planned path, the stumps crossing, the readout and
  warning badges.
- **Compare last ball** (on by default) overlays this bowler's last ball on
  the plan. It prefers a ball to this batter, otherwise their last ball to
  anyone. The plan is drawn in purple, the last ball's aim dotted blue and
  its actual path red. A one-line read follows, e.g. "Against the plan:
  0.3 m fuller, 2 cm further to the off side".
- **History marks:** this bowler's earlier balls. Bold marks are balls to
  this batter; faint marks are balls to others. Shapes show the outcome:
  ✕ wicket, ■ boundary.
- **Full window** (`plan-tracking.tsx`, `PlanTrackingDialog`): all views
  (behind the bowler, keeper, pitch map, side-on), with the plan over this
  bowler's balls from *This over* or *This spell*, numbered and coloured by
  outcome. Choosing a ball shows a comparison ("This plan against ball 2 as
  bowled: pitches 0.4 m fuller, …"). Fuller, Shorter, Wider and Towards leg
  nudges and *Bowl this plan* re-plan live. There are show/hide checkboxes
  per ball, a *New plan* checkbox and *Overview*.

### `game/bowling-plan.ts`

`BowlingPlan` is a plan in the captain's terms (names from the menu).
`defaultPlan`, `planFromIntent` and `intentFromPlan` convert to and from the
engine's `DeliveryIntent`. `planLabel` produces e.g. "off-cutter, good
length, fourth stump, wide of the crease". `quickPlans(menu)` fills the
controls from menu values: a stock good length on off stump, each
variation's good length, a slower ball into the pitch (back of a length),
and yorker, bouncer and similar plans where the bowler has them.

## Field editing and the field book

- Drag the nine editable fielders on the ground. Each drop calls
  `fieldSpot(x, y)` to get a batter-polar spot, then `previewField`. An
  illegal preview disables bowling and shows the engine's reason.
- **Field book** (`game/field-book.ts`, stored per match in localStorage
  under `cricket-sim.field-book.v1`): a field you change is saved **when you
  bowl with it**, for that bowler, batter and end. Lookup order
  (`savedFields`):
  1. this bowler to this batter from this end;
  2. the same pair from either end;
  3. this bowler from this end to anyone;
  4. this bowler's latest field.

  A saved field that is now illegal (for example after the powerplay) falls
  back to the AI suggestion, then the presets. Untouched AI suggestions are
  not saved, so they keep adapting. Placements are batter-relative, so they
  mirror for left-handers.

## Batting panel (`LiveDecisionPanel` for `bat`)

One heading line, then two columns (`.batting-board`, `auto-fit`, 260 px
minimum): risk at the left (sliders and the presets, which show
`aria-pressed` when the sliders match them) and plans at the right. The
full explanation is in the heading's tooltip. The batting decision and the
commentary below it fit together at 1280×680 and up.

- **Aggression** slider (Defend → Attack) and **running** slider (Safe →
  Aggressive). Both default to recommended or previous. Unset means "AI
  decides".
- Presets (aggression / running): Defend 0.15/0.15, Rotate 0.35/0.65,
  Attack 0.75/0.55, Go big 1.0/0.85.
- Plans from `options`: *Scoring area* (anywhere or the engine's areas),
  *Shots in the air* (natural, Ground or Air) and footwork (natural or the
  plans that fit this bowler).
- The shot itself is always chosen by the engine.

## Open gaps (M3)

Named custom field storage (the field book is automatic, not named), direct
assignment of players to positions (`Placement.player`), and a batting-side
view of the tracking of balls faced.
