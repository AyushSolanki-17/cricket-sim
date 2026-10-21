---
id: web.decision-panels
title: Decision panels — bowling plan, field, batting, bowler/batter choice
area: web
kind: feature
summary: The human decision UI — BowlingPanel tabs (Delivery, Field, Length & line, Commentary), quick plans, release/effort/flight dials, length and line pickers with live engine preview and last-ball compare, the field book, batting intent and plans, bowler and batter pickers, Auto and Same again.
sources: [apps/web/src/components/panels/bowling-panel.tsx, apps/web/src/components/panels/delivery-controls.tsx, apps/web/src/components/panels/live-decisions.tsx, apps/web/src/components/panels/plan-tracking.tsx, apps/web/src/game/bowling-plan.ts, apps/web/src/game/dials.ts, apps/web/src/game/field-book.ts, apps/web/src/storage/matches.ts]
related: [engine.bowling, engine.batting, engine.fielding-running, api.session, web.ball-tracking, web.live-match]
updated: 2026-10-21
---

# Decision panels

**Rule:** every legal option, value and verdict comes from the engine:
`decision.options`, `options.menu`, `previewDelivery`, `previewField` and
typed command errors. **No metre value is hard-coded in the UI.**

## Common controls

- **Auto** submits `recommended(decision)`.
- **Same again** (Enter) resubmits `previous`.
- For `bowl`, both use the field shown on the ground. What is shown is
  always what is set.
- The header and the *Auto / Same again / Bowl this plan* bar never move,
  and the chosen tab persists from ball to ball.

## Bowler and batter choice (`live-decisions.tsx`)

`choose_bowler` lists `eligible` (name, style, figures, overs left) with the
recommendation highlighted. `choose_batter` defaults to `incoming`; any of
`candidates` may go in instead. Both use compact cards.

## Bowling panel (`bowling-panel.tsx`), tabs `PlanTab`

| Tab | Contents |
|---|---|
| **Delivery** | Quick plans (number keys select them; collapsed list) · delivery-type chips from `menu.families` (variations marked as disguised) · three dials (`delivery-controls.tsx`, geometry in `game/dials.ts`) · preview warnings · ball condition meters (shine, rough, moisture, from `live.ball`) · deliveries in the current spell as workload context |
| **Field** | *Keeper up*, field legality from `previewField` (with the engine's `problem` text), and the saved-field note. **There is no field picker; the field is set on the ground** |
| **Length & line** | Length picker beside the line picker and the predicted path |
| **Commentary** | The feed, while bowling |

### Dials (`ReleasePicker`, `EffortGauge`, `FlightPicker`)

- **Release:** a top-down view of the bowling crease. Drag along a lane from
  tight to wide, or cross the stumps to switch over/around. Named crease
  positions are ticks, with *natural* dashed. The preview's real release
  point is a ring, and which side counts as "over" is read from the preview,
  not derived in the UI.
- **Effort:** a gauge from 50% to full. The preview's speed is in the
  centre, and the named efforts are ticks and quick buttons.
- **Flight** (spinners): three side-on loops (a radiogroup).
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
