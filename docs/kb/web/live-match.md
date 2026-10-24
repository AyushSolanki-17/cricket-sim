---
id: web.live-match
title: Live match desk — ground, playback, scoreboard, commentary
area: web
kind: feature
summary: The /match/[id] full-screen desk — canvas ground renderer and camera, field overlay and drag editing on the ground, Ground/Pitch stage tabs, playback and simulation controls, scoreboard, This over strip, commentary feed, toss ceremony and keyboard shortcuts.
sources: [apps/web/src/components/match/match-desk.tsx, apps/web/src/components/match/match-stage.tsx, apps/web/src/components/ground/ground-view.tsx, apps/web/src/components/ground/draw-ground.ts, apps/web/src/components/ground/field-overlay.tsx, apps/web/src/components/match/playback-controls.tsx, apps/web/src/components/match/scoreboard.tsx, apps/web/src/components/match/this-over.tsx, apps/web/src/components/match/commentary-feed.tsx, apps/web/src/components/match/pitch-condition-card.tsx, apps/web/src/components/match/highlight-banner.tsx, apps/web/src/game/highlights.ts, apps/web/src/game/wicket.ts, apps/web/src/game/ground-geometry.ts]
related: [web.architecture, web.decision-panels, web.ball-tracking, engine.timeline-tracking, overview.coordinates]
updated: 2026-10-24
---

# Live match desk (`/match/[id]`)

## Layout (`MatchDesk`)

On desktop it is a full-screen, fitted desk. The ground stage takes about
60% of the width and never moves. The plan panel beside it holds every
decision. **Nothing scrolls except the commentary log.** This was audited at
1024×700 through 2560×1300 with no page scroll or overflow. Portrait tablets
and phones use a stacked, scrolling layout. The desk also has a full-screen
button (`fullscreen-button.tsx`). The toss ceremony dialog opens here for
human matches ([match-setup.md](match-setup.md)). When the match is complete,
the panel shows the result, the state hash (`data-testid="match-hash"`),
analysis and the export button.

## Ground stage (`match-stage.tsx`, `components/ground/*`)

- **Tabs:** *Ground view* (the canvas, field editor, boundary switch and
  playback) and *Pitch view* (the `PitchConditionCard` with the live profile,
  weather, recent landing marks and average measured off-pitch movement from
  the records, plus a pitch map of the latest intended vs actual track).
  Choosing a bowling plan switches back to Ground view so the field editor
  is available. The tabs have not been validated in a browser yet.
- **Renderer** (`draw-ground.ts`): Canvas 2D. It projects the engine's
  fixed ground frame (end B at the top, +y to the left) and draws the
  boundary polygon, the two-semicircle inner circle, the pitch strip,
  creases and stumps. The background is cached. A single RAF loop keeps
  React out of per-frame work, unchanged paused or static scenes are not
  redrawn, and hidden-tab time is excluded.
- **Camera:** the bowler's end is always at the bottom. When the striker is
  at end A, the camera turns 180° (`bowlerAtBottomFlip`). It is a rotation,
  not a mirror, so off and leg stay true and asymmetric grounds keep their
  shape. Only the end labels swap. They use the ground's real end names from
  `venue.ends`, for example "ANIL KUMBLE END · STRIKER" and "RAHUL DRAVID END ·
  BOWLER", and the canvas `aria-label` names the bowler's end the same way.
  The live pitch card heads its strip with the same names.
  `groundCamera` handles the transform and its inverse (tested).
- **Animation:** fielders, keeper, bowler and both batters follow the
  engine's tracks (`fielderAt`, `batterAt`). The ball height is shown with a
  shadow. Bounce and contact markers and the return throw come from the
  timeline. Reduced motion and Skip show the static trajectory of the
  resolved ball.
- **Field before every ball (field overlay).** Whenever a field is known, it
  is drawn on the main ground:
  - while you plan: **your** field, editable by dragging fielders (drags
    stay inside the rope) or with the arrow keys;
  - before an AI side's ball: the field it will set (`autoField`);
  - while a bowler is being chosen: the AI's field for the recommended
    bowler.

  Markers show player initials only; the position name is in the tooltip
  and accessible label, because positions move. During playback the engine's
  fielder tracks animate.
- **Boundary sizes switch:** draws rope distances from the striker's stumps
  every 45°, straight first (`boundaryMarks`). It is remembered per viewer.
- **Bar:** a one-line caption for the last ball, the *Ball tracking* dialog
  (the whole over, see [ball-tracking.md](ball-tracking.md)) and the switch.
- The old *Player positions* text list was removed from `ground-view.tsx`.
  The e2e test that expects it currently fails.

## Highlights: wickets and milestones (`highlight-banner.tsx`)

When a presented ball produces a **wicket**, a **batting milestone** (each
50: *Fifty*, *Hundred*, *150 up*, *Double hundred*) or a **five-wicket
haul**, a banner drops over the stage (Ground or Pitch view). It shows the
over and ball, the score, and then:

- wicket: the mode (*Bowled*, *Caught*, *LBW*, *Stumped*, *Run out*,
  *Hit wicket*), the batter's runs (balls) and scorecard notation
  ("c Fielder b Bowler", "lbw b Bowler", "c & b Bowler", "run out (Fielder)");
- milestone: the batter's runs (balls), fours and sixes;
- haul: the bowler's figures and overs.

One ball can carry several moments, for example the fifth wicket of a haul.
The first moment leads, and the others follow as extra lines. Each kind has
its own tone and icon: stumps whose bails fly off for a wicket, and a badge
("50", "5W") for a milestone. The kinds also differ in text, not colour
alone. The banner is `role="status"`. Esc or the × button dismisses it.

**Mechanism.** `game/highlights.ts::ballMoments(delivery, view)` reads the
rules decision and the committed scorecard, never physics. The striker's
card already includes the ball, so the runs before it are
`card.runs − adjudication.batter_runs` (this matches `rules/state.rs`, where
byes never reach the batter). A haul is the credited ball that brings the
bowler's `wickets` to exactly 5. `game/wicket.ts` holds `dismissalTitle` and
`dismissalLine`; the scorecard in `match-analysis.tsx` uses the same
notation.

**Hold.** `MatchController` sets `state.highlight` when the queue
finishes, then holds automatic stepping for `HIGHLIGHT_HOLD_MS` (2400 ms)
divided by the speed (at least 1; Skip and reduced motion count as 4, because
they resolve balls at once). Reduced motion shows a still banner. Anything that advances the match clears the
highlight: a submitted decision, `advance()`, `dismissHighlight()` or the
timer. Batch simulation never raises one. All of this is presentation only:
no engine call changes, and the determinism test still gets one hash.

## Playback and simulation (`playback-controls.tsx`)

`PlaybackControls` (under the stage) has pause/resume (**Space**, outside
interactive controls), speed 0.5×, 1×, 2×, 4× and Skip, and *Skip this
ball*. `SimulationControls` has *to my next decision*, *innings* and *to the
end*. The last two accept recommendations for the human side explicitly. See
`MatchController.simulate` ([architecture.md](architecture.md)).

## Scoreboard (`scoreboard.tsx`)

It shows `live.score` (or the last presented delivery's score): runs and
wickets, overs, run rate, target, required rate, the free-hit badge, the
phase, the current partnership, and the striker, non-striker and bowler
figures from `view.innings`. Overs, SR and economy are display formatting
only (`game/format.ts`).

## This over (`this-over.tsx`) and commentary (`commentary-feed.tsx`)

- The *This over* strip (`.`, `1`, `4`, `6`, `W`, `wd`, `nb`) comes from
  the **adjudication** (`delivery-label.ts`), never guessed from contact or
  flight.
- The feed shows the newest first, grouped by innings and over, with engine
  `over_completed` summaries. Wickets, boundaries and extras get shape and
  text cues, not colour alone. While the user is bowling, commentary has its
  own plan tab. Commentary fills the space left over and hides itself when
  less than 96 px remains.

## Decision UI

Decisions live in the plan panel. See
[decision-panels.md](decision-panels.md).

## Performance

A 120-frame sample in local headless Chromium averaged 16.67 ms (maximum
16.80 ms), including with 4× CPU throttling. A physical mid-range laptop has
not been tested.
