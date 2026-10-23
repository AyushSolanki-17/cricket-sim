---
id: web.ball-tracking
title: Ball tracking UI — views, replays, over tracking, comparisons
area: web
kind: feature
summary: The SVG ball-tracking component (pitch, side-on, behind-bowler and keeper views), track layers and line styles, LBW review panels, the over replay dialog, plan-vs-ball comparison text, and the pure projection/zone helpers in game/tracking.ts.
sources: [apps/web/src/components/tracking/ball-tracking.tsx, apps/web/src/components/tracking/over-tracking.tsx, apps/web/src/game/tracking.ts, apps/web/src/components/panels/plan-tracking.tsx, apps/web/src/components/panels/bowling-panel.tsx]
related: [engine.timeline-tracking, overview.coordinates, web.decision-panels, web.analysis-saves-exports]
updated: 2026-10-23
---

# Ball tracking UI

## What it is

`BallTracking` (`components/tracking/ball-tracking.tsx`) draws one or more
`BallTrack`s in the **delivery frame**. Everything is SVG with hand-written
projections. There is no 3-D library.

## Views (`TrackView`)

| View | Projector (`game/tracking.ts`) | Notes |
|---|---|---|
| Pitch map (top-down) | `pitchProjector` | Length zones as faint labelled bands (`zones`) |
| Side-on | `sideProjector` | Height against x, stumps and bails to scale |
| Behind the bowler | `behindBowlerProjector` | A perspective camera high behind the bowler's arm (about x = 24, z = 2.4) |
| Keeper's view | `keeperProjector` (`KeeperSurface`) | A level camera just behind the striker's stumps at crouching eye height, looking at the bowler. Guides at 1.5, 2.0 and 2.5 m at the bowler's popping crease. The off side is on the opposite screen side to the bowler's-end views |
| Stumps (beehive) | `stumpsProjector(..., stretch)` | Used by the line picker |

The off side is on screen left for a right-hander in the behind-the-bowler
views (`offSign`). Compact card headers use the short names Bowler, Keeper and
Side, with full names as the accessible labels.

## Layers and styles (`TrackLayer { kind, tag?, tone? }`)

- **Actual** ball: solid.
- **Intended** (aimed) ball: dotted.
- **Projection** after a bat or pad interception: dashed (`splitAtStop`).
- **Plan:** purple.
- **Ball** (`TrackKind` "ball"): a faint, numbered comparison track.
- The release point is marked ◇, and the side-on and keeper's views label
  it ("release 2.31 m"). They use the plan's release, else the focused
  ball's, so labels never stack.
- A legend accompanies the drawing (`TrackLegend`). Shapes and dashes are
  colour-independent cues. A colour-blind review of the palette is still
  open.

## Where tracking appears

- **Before the ball:** the `previewDelivery` track in the bowling panel's
  *Length & line* tab and its full window
  ([decision-panels.md](decision-panels.md)).
- **After every presented ball:** the *Ball tracking* dialog on the stage
  bar opens the **whole over** (`OverReplay` in `over-tracking.tsx`). Every
  ball of the over is overlaid. ‹ › step through the innings' overs, a ball
  strip focuses one ball (bowled vs aimed, what it did, the LBW panels), or
  *All*. Each ball has a show/hide checkbox, plus *Show all* / *Hide all*.
- **In the ball inspector** (analysis).
- **Never early:** the ball currently being animated is never shown before
  its animation ends.
- **Replay:** an animated slow-motion ball, disabled under reduced motion
  (`usePrefersReducedMotion`).

## Words (`describeDelivery`, `comparePlan`)

- Aimed vs bowled is described relative to the batter ("away" / "in"), e.g.
  "0.6 m fuller, 14 cm further to the off side". It uses `swing`,
  `deviation` (off positive) and `speed_kmh`.
- Movement is given as an angle with its distance, as broadcasters quote
  it: "Swung 0.38° away (8 cm), seamed 0.6° in (4 cm)". `movementText` and
  `degrees` (two decimals under 1°, one above) build these phrases. The bowling
  plan readout uses the same phrases ("swings 0.21° away (5 cm)").
  `trackForHand` mirrors `swing_deg`, `deviation_deg` and `swing_curvature`
  along with the metre values. Curvature is not shown in the UI.
- Plan vs a ball: "This plan against ball 2 as bowled: pitches 0.4 m fuller,
  passes the stumps 6 cm wider of off".

## LBW review (`LbwPanel`, `reviewDecision`)

For `stopped.by = pad | body`, the panel shows pitching (`pitched_line`),
impact (`stopped.line`) and wickets (`stumps.verdict`: hitting, clipping =
"umpire's call", or missing), plus the rules decision. The path is solid up
to `stopped.at` and dashed after it. LBW decisions use exactly this
projection.

## Pure helpers (`game/tracking.ts`, unit-tested)

Constants (`PITCH_LENGTH`, `POPPING_CREASE`, `RETURN_CREASE`,
`PITCH_HALF_WIDTH`, `STUMP_HALF_WIDTH`, `STUMP_HEIGHT`, `KEEPER_EYE`); the
projectors; `zones(menu)` and `nearest`; `polyline`; `splitAtStop`;
`verdictText` and `stumpLineText`; `describeDelivery`; `ballsOfOver` and
`spellBalls` (numbered balls); `comparePlan`; and `trackForHand`, which
mirrors the off-positive coordinates so balls to left- and right-handers
share one drawing of the same physical pitch. The strip marks balls to the
other hand.

## Open gaps

A batting-side tracking view, history marks after a reload (resumed matches
don't restore earlier events), and a colour-blind palette review.
