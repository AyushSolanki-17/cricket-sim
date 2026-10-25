# UI development

## First increment: M0 and M1

### IPL 2026 roster and XI selection

The bundled catalog includes full 2026 squads for Royal Challengers Bengaluru,
Mumbai Indians and Chennai Super Kings. Team specs keep the default XI in
`players` and the remaining squad members in `reserves`; setup exposes a
selectable 11 for each side and passes that order into `MatchConfig`. The engine
continues to simulate exactly 11 players, applying the existing keeper,
overseas-player and bowling-option validation to the chosen XI. Skill ratings
for these real players are authored simulation estimates, not official player
statistics. Batting hands and authored specialist bowling arms were checked
against 2026 player profiles; they are stored separately. Squad membership
reflects the 2026 roster announcements and can change for replacements during a
season.

**Objective:** make the browser engine verifiable and let a player configure a
human-vs-AI T20 and make the toss decision. This follows `ui-handoff.md`,
`api.md` and `MASTER_SPEC.md` sections 17, 23 and 26.

**Scope:** `apps/web`, root workspace scripts, and the TypeScript worker
protocol. The live captain's desk is a minimal continuation screen so setup
leads to a playable session using Auto. M2–M6 remain scheduled milestones;
animated ground rendering, advanced decisions, analysis and saves are not
claimed by this increment.

**Contracts:** generated engine types remain authoritative. The additive
`EngineWorker.catalog(): Promise<Catalog>` request reads bundled content in the
worker. Preview sessions resolve squad players and their actual skills, rather
than duplicating Rust player generation. The framework-independent
`MatchController` serializes commands and steps, exposes immutable snapshots,
reads the human team's view, and reports typed error reasons inline.
Starting the match uses Next.js's native-history integration and an already
loaded client screen so the transition works after disconnecting the network.

**Invariants:** Rust, WASM bindings, generated contracts and content data are
unchanged. Engine outcomes are never calculated in the UI. Seeds are safe,
non-negative integers; team eligibility and duplicate-team validation remain
with the engine. Every temporary session is disposed; the active session is
disposed when leaving its route, and the worker terminates on provider unmount.

**Design decisions:** clean tactical-board direction (the handoff default),
local system fonts, small native controls, dark green surfaces and warm lime
accents. The owner selected rating bars. Their accessible names expose the
underlying value. BAT means bat control, BWL accuracy, and FLD catching; these
are specific engine skills, not invented composite ratings. Bowling labels
mirror `players.rs::bowling_label` thresholds.

**Dependencies:** generated with stable `create-next-app`, then pinned to
releases available at least two weeks before 18 October 2026. Next.js 16.3.8 and
React 19.3.0 are pinned. Webpack is used in both dev and production. A build
step copies WASM to a stable public URL. The engine package marks its worker
entry as side-effectful so bundlers preserve its message listener.

## Acceptance and verification

### Dedicated playing XI step

Match setup now proceeds through a dedicated XI screen before pitch preparation.
Each team's ordered XI is displayed vertically in side-by-side columns. Players
can be reordered by dragging or with accessible up/down buttons; the same order
is passed through `Setup.lineups` to `MatchConfig` as the batting order. Squad
reserves can be added and selected players removed here. BAT, BWL and FLD bars
show the catalog's authored 0–100 tiers (`batting_tier`, `bowling.tier`,
`fielding_tier`, on the same scale as the squad cards; BWL is omitted as a
value for non-bowlers), rather than claiming to be generated match ratings.

**Objective:** make XI choice and batting order a clear pre-match decision.
**Scope:** setup presentation and this document; engine contracts and gameplay
rules are unchanged. **Acceptance:** both XIs must contain 11 players to
continue; reordering updates the eventual config; drag and keyboard controls
are available. Validation for this addition is recorded with the change.

The XI step is its own screen: squad previews and the resume card show only on
the match step. `PlayingXi` (`components/panels/playing-xi.tsx`) lists each
team's XI in batting order above its reserves, both with BAT/BWL/FLD bars.
Dragging an XI player onto another row moves it into that batting slot; a
reserve dropped on a row joins at that slot, or swaps with that player when
the XI is full; an XI player dropped on the reserves leaves the XI. Drags are
confined to their own team. Up/down, remove and add buttons remain the
keyboard path. Step footers are keyed so a step's button is never reused as
the next step's submit button mid-click, which had started the match from the
XI screen and skipped pitch preparation.

Verified 21 October 2026: `pnpm web:check` passed (72 unit tests, including
`placePlayer`). The XI rating meters were later corrected from a 1–5 scale,
which saturated for the 0–100 tiers, to 0–100; Playwright `match`, `bowling-plan` and `live-match` specs pass
except the pre-existing "accessible fielder list" test, which expects a
"Player positions" label no longer present in the live match UI.

M0 and M1 are complete. Verified on 18 October 2026:

- `pnpm install --frozen-lockfile`: passed.
- `pnpm web:build`: passed, including the automatic engine build and WASM copy.
- `pnpm web:check`: clean ESLint and TypeScript; 14 unit tests passed.
- `pnpm web:test:e2e`: 7 browser tests passed against `next dev`.
- `PLAYWRIGHT_BASE_URL=http://localhost:3001 pnpm web:test:e2e`: the same
  7 tests passed against `next build && next start`.
- `pnpm engine:test`: 9 tests passed, including the new worker catalog request.
- `cargo test --release`: 45 Rust tests passed.
- `pnpm engine:check-types`: all 102 generated contracts are current.
- Desktop (1440 px) and tablet (768 px) setup screenshots reviewed.

M0 requires `/debug` to complete the real AI match using `run(1000)`, display
the result and last ten deliveries, and load WASM in development and production
without SSR errors. A repeat run must have the same state hash.

M1 requires engine-provided catalog choices, both squads with roles, batting
hands, bowling labels and rating bars, a human match starting through the toss,
and engine configuration failures shown inline. Browser tests use seed 7 and
accept recommendations through a full match, checking the exact result.
That full-match test disconnects the network before starting. Separate tests
exercise both toss choices and recovery from a failed WASM request.

Run `pnpm web:check`, `pnpm web:test:e2e` against development and production,
`pnpm engine:test`, and `cargo test --release`. Review desktop and tablet
screenshots as well as the automated overflow check. Run instructions are in
`apps/web/README.md`.

## Second increment: M2

### Toss presentation update (18 October 2026)

After the engine reports its seeded toss winner, a team-controlled player calls
heads or tails, sees a coin flip, and gets an explicit win/loss result before
continuing. The existing engine remains authoritative for the winner and its
50/50 odds; the displayed coin face is aligned with that result because the
current API does not expose an independent coin face or accept a call. The call
therefore changes neither the outcome nor the state hash. A toss winner then
makes the existing bat/bowl election; a player who loses sees the result before
the opponent's election is applied.

**Objective:** make live matches watchable ball by ball while keeping the engine
as the only authority. Scope is `apps/web` presentation, its controller and tests;
no Rust, worker protocol, generated contracts or content changes were needed.
The first increment's setup and toss checks remain part of the browser suite.

**Architecture:** the framework-independent controller queues a step's events,
pauses the queue for each delivery, and commits its score, commentary, trailing
over events and team-scoped view after playback. The next worker step is only
requested after that presentation finishes and playback is not paused. Speed
and reduced-motion settings control a separate presentation clock. Simulation
uses `run(1000)`, skips the animation queue, retains recorded events for the feed,
and shows a batch summary. Simulate-to-end explicitly accepts the human side's
recommendations as it encounters decisions. Simulate-innings accepts the same
recommendations, runs one delivery per worker call and stops on the engine's
innings-completed event. Errors do not consume a rejected command or reveal the
opponent's next orders.

**Ground:** a Canvas renderer projects the engine's fixed ground coordinates;
end B remains at the top, +y to the left. The venue's boundary polygon, pitch
length, popping creases and two-semicircle inner circle determine the ground
geometry. Cached background drawing and a single RAF loop keep React out of
per-frame updates. Unchanged paused/static scenes are not redrawn. Hidden-tab
time is excluded on visibility changes. Fielders, keeper, bowler and both batters
use the engine's tracks; ball height, bounce/contact markers and return throws
use its timeline. Player initials and shapes have an accompanying text roster.
Reduced motion and Skip retain the static trajectory of the resolved delivery.

**Match information:** the compact scoreboard uses `live.score` or the last
presented delivery score, plus exact batting/bowling cards and partnership data
from the view. Overs, strike rate and economy are display formatting. The feed
is newest-first and grouped by innings/over, with engine over summaries and
shape/text cues for wickets, boundaries and extras. The "This over" strip uses
adjudication rather than guessing from contact or flight. Playback provides
Space to pause/resume outside interactive controls, 0.5×/1×/2×/4× and Skip,
Skip-this-ball, next-decision, innings and full-match simulation.

**Acceptance checks:** pure interpolation tests cover ends, midpoints, empty
tracks, gaps, run legs, instant moves, bounce positions, ground orientation and
throws. Fake-client tests cover queued events, rejection, pause/speed/skip,
completion and disposal. Full real-WASM matches test every speed, Skip and
batch mode for both human-vs-AI and AI-vs-AI; every animated ball is presented
and all final state hashes equal `f769ac343044d941` for seed 7 (superseded:
since the 19 October engine changes the pinned seed-7 hash is
`1a11e9be84ef496f`). Browser tests
exercise the real worker, visible playback controls, scoreboard/commentary,
reduced motion, offline completion, field rosters and tablet overflow.

**Performance:** desktop and tablet screenshots reviewed. A 120-frame sample
in local headless Chromium averaged 16.67 ms, with a maximum of 16.80 ms, both
normally and with 4× CPU throttling in production. These are local measurements;
a physical mid-range laptop has not been tested.

**Verification on 18 October 2026:** `pnpm web:check` passed with clean lint,
TypeScript and 38 unit/integration tests. All 10 Playwright checks passed in
both development and the production build. `pnpm web:build`, the 9 engine
package tests, and all 45 Rust tests passed. Desktop and tablet layouts were
reviewed in development and production. M2 is implemented; the remaining
performance validation is a physical mid-range device check.

## Remaining milestone work

M0–M2 are implemented and verified as documented above. M3 now has bowler and
batter selection, editable delivery plans with a pitch map, batting intent
sliders, legal field presets, and a draggable field editor backed by engine
preview checks. Named custom field storage and direct fielder assignment still
remain.

M4 now has batting and bowling cards, extras, dismissals, fall of wickets,
recorded pitch and hit maps, and a full-record ball inspector. Per-player chart
filters and over charts remain. M5 autosaves replay-validated matches and can
resume them from setup or the match URL; event history and playback tracks are
not restored yet, and import/export is not implemented. M6 uses a light palette
and supports reduced motion, focus-visible controls and keyboard-operable
pitch/field editors. A theme switch and cricket glossary remain. Hot-seat,
seasons, online play and sound stay outside this handoff's scope.

## Human decisions and analysis update

The live screen now exposes human decisions instead of requiring Auto for the
whole match. A player can select an eligible bowler or incoming batter, set
batting aggression and running intent, and submit a bowling family, side,
effort, flight and pitch-map target. Bowling uses only engine-provided legal
field presets. The field editor drags the nine editable placements, converts
ground coordinates through `fieldSpot`, and checks every change with
`previewField`; an illegal preview disables submission and displays the engine
reason. Auto remains available for each decision, and Same again resubmits the
previous plan. The shot itself remains engine-selected from the ball and the
player's intent. Batting also has Defend, Rotate, Attack and Go big quick
presets alongside the two sliders.

**Bowling panel update (19 October 2026):** commentary has its own plan tab
while the player is bowling. Delivery uses a collapsed quick-plan list, grouped
delivery and release controls, and an engine-backed live estimate beside the
ball condition. Effort and crease position use sliders, with side and crease
grouped under release angle. The panel displays
the engine's live ball shine, roughness and moisture values. It also shows
deliveries in the current bowler's spell as workload context; the API does not
expose a numeric fatigue value, seam angle or editable ball condition, so
fatigue, swing, seam and turn remain engine-resolved.

Match analysis includes batting and bowling cards, extras, fall of wickets,
recorded hit and pitch maps, and a per-delivery inspector that displays the
complete engine record. Browser saves keep the engine's replay-validated
`SavedMatch` plus the match id in local storage after each presented ball.
Reloading the match URL or using Resume from setup loads the saved session and
returns to its current view and pending decision. Historic playback tracks and
commentary are not restored after reload; the engine save stores commands and
state, not event history.

The interface uses a light palette by default, preserves reduced-motion
behavior, and exposes native labelled controls and keyboard-focusable pitch and
field editors. The full milestone polish still has open work: named custom
field storage, batter/bowler filters and over charts, restoring event history
for resumed matches, a theme switch, and an in-product glossary. Current
analysis charts summarize all delivered balls but do not yet offer per-player
filters. M0–M2 remain as previously verified.

**Verification on 18 October 2026:** `pnpm web:check` passed (38 tests).
`pnpm web:test:e2e` passed all 10 tests after the analysis panel was changed to
render on demand; the first run exposed a reduced-motion timeout while rendering
the full analysis DOM on every delivery. Browser inspection confirmed custom
human batting intent, bowler choice, delivery submission, pitch target controls,
light appearance, and score preservation plus the same pending decision after
reload. A manual fielder drag changed the engine preview from one to two
fielders outside the circle, remained legal, and the custom delivery was
accepted. The latest `pnpm web:build` passed. The dev server remains available
at `http://localhost:3000`.

## Bowling plan and ball tracking

**Objective:** replace the click-anywhere pitch-map marker and the crease and
effort sliders with captain's-language controls. Give bowlers a trajectory view
from stumps to stumps, so they can adjust their line and length. The spec is
in `ui-handoff.md`: the M3 bowling panel and §5a.

**Engine contract (additive, API version 1):**
- `options.menu` on every `bowl` decision: named deliveries, lengths, lines, crease positions, efforts and flights, with the values the engine uses;
- `previewDelivery(team, intent)`: pure, about 0.1 ms;
- `delivery.tracking`, with `actual` and `intended` tracks in the delivery frame.

Outcomes are unchanged. Engine match logs are byte-identical to the previous
commit, and the seed-7 state hash is still `f769ac343044d941` (true on
18 October; superseded by `1a11e9be84ef496f` after the 19 October engine
changes).

**Bowling panel** (`components/panels/bowling-panel.tsx`):
- **Choices:** quick plans with number keys, and Delivery and Field tabs. Delivery, side of the wicket, crease, effort and flight are named segmented buttons. A crease diagram shows the planned release point.
- **Targets:** length is a radiogroup of zones on a pitch map. The bands are this bowler's lengths, and each boundary sits halfway between neighbouring bands. Line is a radiogroup of corridors on a front-on view of the stumps, mirrored for left-handers. Fine-tune nudges length by 0.25 m and line by 5 cm.
- **Live preview:** the engine preview redraws on every change. It shows the planned path on the pitch map, a crossing marker on the stumps view, behind-the-bowler and side-on drawings, a readout, and warning text.
- **History:** marks show this bowler's earlier balls in the match. Bold marks are balls to this batter and faint marks are balls to others. Shapes show the outcome: ✕ wicket, ■ boundary.
- **Layout:** the sidebar widens while planning (see *Match cockpit layout*). At tablet width the panel takes the full width.

**Ball tracking** (`components/tracking/ball-tracking.tsx`):
- **Views:** pitch map, side-on, and a perspective camera high behind the bowler's arm. All are SVG with no 3-D library.
- **Lines:** the actual ball is solid, the intended ball dotted, and the projection after a pad or bat interception dashed.
- **Replay:** an animated slow-motion ball, which is off under reduced motion.
- **Words:** the aimed-vs-bowled summary describes movement relative to the batter ("away" or "in"), for example "0.6 m fuller, 14 cm further to the off side".
- **Pad and body impacts:** review panels for pitching, impact and wickets, plus the rules decision.
- **Where it appears:** after every presented ball, in the *Ball tracking* tab of the match feed, and in the ball inspector. The ball currently being animated is never shown early.

**Pure modules (unit-tested):**
- `game/tracking.ts`: projections, zones, splitting the path at the interception, the delivery text;
- `game/bowling-plan.ts`: menu choices ↔ `DeliveryIntent`, labels, quick plans.

**Verification on 18 October 2026:**
- `pnpm web:check`: clean lint and types; 51 unit tests.
- `pnpm web:test:e2e`: 12 tests, including the new `bowling-plan.spec.ts`, against both `next dev` and `next build && next start`.
- `cargo test --release`: 47 tests.
- `pnpm engine:test`: 10 tests.
- `pnpm engine:check-types`: current.
- Reviewed screenshots: desktop at 1440 px, tablet at 768 px (no horizontal overflow), and an LBW replay (seed 3, in the inspector).

**Not done:**
- A batting-side equivalent, such as showing the batter the tracking of balls they faced.
- History after a reload: resumed matches don't restore earlier events, so their marks are missing.
- A colour-blind review of the track palette. Shape and dash cues are already in place.

## Match desk layout

**Objective:** a full-screen match that fits the viewport on desktop. The ground holds 60% of the width and never moves. The plan panel beside it holds every decision. Nothing scrolls except the commentary log.

**Ground** (`components/match/match-stage.tsx`, `components/ground/`):
- **Orientation:** the bowler's end is always at the bottom. The camera turns 180° when the striker is at end A (`bowlerAtBottomFlip`). It is a rotation, not a mirror, so off and leg stay true and an asymmetric ground keeps its real shape; only the end labels swap (`END A · STRIKER`, `END B · BOWLER`).
- **The field is set on the ground only.** Before every ball where a field is known, it is drawn on the main ground:
  - while you plan a ball, your field, which you edit by dragging fielders or with the arrow keys; drags stay inside the rope;
  - before an AI side's ball, the field it will set;
  - while a bowler is chosen (start of the match and of each over), the field the AI suggests for the recommended bowler.

  During playback, the engine's fielder tracks animate as before. The *Player positions* list appears once a ball has been bowled.
- **No position names on the ground.** Positions move, so markers show only player initials when known. The position name is in each marker's tooltip and accessible label.
- **Boundary sizes:** a switch draws rope distances from the striker's stumps every 45°, straight first (`boundaryMarks`). The switch is remembered per viewer.
- **Bar:** a one-line last-ball caption, *Ball tracking* (a dialog), and the switch. Playback controls sit under the ground.

**Plan panel** (`components/panels/bowling-panel.tsx`):
- **Tabs:**
  - *Delivery*: quick plans; delivery, side, effort and crease.
  - *Field*: *Keeper up*, the field's legality, and the saved-field note. There is no field picker; the field is set on the ground.
  - *Delivery*: quick plans, delivery type chips, and three dials (`components/panels/delivery-controls.tsx`, geometry in `game/dials.ts`):
    - **Release:** a top-down view of the bowling crease. Drag along a lane from tight to wide, or cross the stumps to switch over/around. Named crease positions are ticks, with *natural* dashed. The engine preview's real release point is a ring, and which side is "over" is read from that preview rather than derived.
    - **Effort:** a gauge from 50% to full, with the preview's speed at its centre and named efforts as ticks and quick buttons.
    - **Flight (spinners):** three side-on loops.

    Release and effort are `role="slider"` (arrow keys, Home/End); flight is a radiogroup. The preview's warnings show under the dials, and ball condition is one strip of meters. In the fitted desk the dials take the tab's spare height.
  - *Length & line*: the length picker beside the line picker and the predicted path.
    - **Compare last ball** (on by default) overlays this bowler's last ball on the plan: the plan in purple, the last ball's aim dotted blue, its actual path red.
    - It prefers a ball to this batter, otherwise the bowler's last ball to anyone.
    - A one-line read follows, for example "Against the plan: 0.3 m fuller, 2 cm further to the off side". The *Ball tracking* dialog still shows the last ball in full for everyone. Both pickers draw at the size of their card (`useElementSize`). The length picker is zoomed to where balls pitch (about 0–13 m), not the whole pitch. The line picker is stretched across its card (`stumpsProjector(..., stretch)`), so each corridor is wider. The predicted path keeps true proportions and is only scaled, so swing, turn and bounce are not distorted.
- **Fixed parts:** the header and the *Auto / Same again / Bowl this plan* bar never move. The chosen tab is kept from ball to ball.
- **One field for every order:** *Auto* bowls the AI's delivery, and *Same again* the previous delivery, both with the field on the ground. What is shown is always what is set.
- **Field book** (`game/field-book.ts`, stored per match in `localStorage`): a field you change is saved when you bowl with it, for that bowler, batter and end. The next time they meet, the field returns. The lookup falls back to the same bowler and batter from either end, then the bowler from this end, then the bowler's latest field. A saved field that is illegal now (for example after the powerplay) is skipped in favour of the AI suggestion, then the presets. Untouched AI suggestions are not saved, so they keep adapting to the situation.
- **Batting and selection decisions:** these use compact cards; commentary fills the space left over and hides itself when that is under 96 px.

**Engine addition:**
- `MatchSession::auto_field` (wasm `autoField`, TS `MatchApi.autoField`) is read-only. Before an AI side's ball it returns the field that side will set. While a bowler is being chosen, it returns the AI's field for the recommended bowler (`Match::ai_field_for`). It returns `null` when a human side is about to plan, or after a wicket before the new batter is in.
- It is covered by a Rust test: over 100 AI balls start from the previewed field, the state hash is unchanged, and a human side gets `null`. A package test covers it too.
- No rules or simulation changed. The seed-7 match still ends "Deccan Thunder won 5 wickets (12 balls left)", and the AI-playback hash `f769ac343044d941` still matches. (Superseded: since the 19 October engine changes the pinned result is "Deccan Thunder won 6 wickets (3 balls left)" and the hash is `1a11e9be84ef496f`.)

**Verification on 18 October 2026:**
- **Rust and engine package:** `cargo test --release` passes 48 tests. `pnpm engine:test` passes 11. `pnpm engine:check-types` is up to date.
- **Web unit tests and checks:** `pnpm lint` and `pnpm check:types` are clean, and 58 unit tests pass. New tests cover ground geometry, the field book, and the camera turn with its inverse.
- **Layout audit:** six states (choose bowler; plan on each of its three tabs; ball in play; batting) at 1024×700, 1280×680, 1366×657, 1440×780, 1536×730, 1680×940, 1920×960 and 2560×1300. In every case there is no page scroll, no horizontal overflow and nothing off-screen.
- **E2E:** `bowling-plan.spec.ts` (2 tests, including field saving) passes three times in a row. A full match played by accepting every decision ends with the same result.

**Not done / known:**
- E2E tests call the coin through `e2e/toss.ts` (`callToss`), which also checks that the toss ceremony opens a human match. The full suite (13 tests) passes.
- Portrait tablets and phones use the stacked, scrolling layout.
- The production build is not checked.


## Over-by-over tracking and the full-window predicted path (19 October 2026)

**Objective.** Make it easy to compare balls and correct the next one: see the
planned ball against every ball of the over (or spell) in one large picture,
and replay a whole over's tracking rather than only the last ball.

**What exists.**
- *Full window* on the Predicted path card (`panels/plan-tracking.tsx`): a
  full-window dialog with all three views at once (behind the bowler, pitch
  map, side-on). The plan is drawn in purple over this bowler's balls from
  *This over* or *This spell*, numbered at the pitching point and coloured by
  outcome. Choosing a ball draws it bowled against aimed and says how the plan
  differs ("This plan against ball 2 as bowled: pitches 0.4 m fuller, passes
  the stumps 6 cm wider of off"). Fuller / Shorter / Wider / Towards leg and
  *Bowl this plan* sit alongside, and the drawing re-plans live.
- *Ball tracking* (match stage) now opens the whole over
  (`tracking/over-tracking.tsx`, `OverReplay`): every ball of the over
  overlaid, ‹ › to step through the innings' overs, a ball strip to focus one
  (bowled vs aimed, what it did, the LBW review panels), or *All*.
- Balls to left- and right-handers share one drawing on the same physical
  pitch: tracks are converted into the reference batter's frame with
  `trackForHand` (a mirror of the off-positive coordinates; the ball itself is
  unchanged). The strip marks balls to the other hand.

**Interfaces.** `TrackLayer` gained `tag` and `tone`, and `TrackKind` gained
`ball` (a faint, numbered comparison track). Pure helpers in `game/tracking.ts`:
`ballsOfOver`, `spellBalls`, `comparePlan`, `trackForHand`. Layout is sized to
the window (`.tracking-full`, `.over-tracking-views`) and stacks on narrow
screens. The tracking dialogs' header no longer sits above the dialog's top
edge (it was written for padded analysis sections).

**Tests.** Unit tests for the four helpers (`game/tracking.test.ts`). The
bowling-plan e2e opens the full window, focuses a ball, nudges the plan and
checks the comparison, then checks the over replay. Screenshots verified at
1440×900 and 420×900.

**Also changed.** Engine changes made earlier the same day moved seed-7
outcomes: the pinned result, hash and first ball in `live-match.spec.ts` and
`match.spec.ts` are updated; the bowling-plan e2e now digs the bouncer in
until it passes the (now taller) striker's shoulder before expecting the
bouncer warning. The dev server only copies the WASM at start: after
`pnpm engine:build`, run `pnpm --filter @cricket-sim/web copy:wasm` or restart it.

**Remaining.** `live-match.spec.ts` › "accessible fielder list" fails because
the *Player positions* list was removed from `ground-view.tsx` in separate,
uncommitted web work; that test needs updating with that change.

### Keeper's view, release point and show/hide (19 October 2026)

- **Release point follows the bowler.** Every track starts at the engine's
  `release` point, whose height comes from the bowler's height and arm action
  (`docs/engine.md`, *Bodies and actions*). Each track now marks it (◇), and
  the side-on and keeper's views label it ("release 2.31 m": the plan's, else
  the focused ball's, so labels never stack). The plan readout states it too.
- **Keeper's view** (`keeperProjector`, `KeeperSurface`): a level camera just
  behind the striker's stumps at a crouching keeper's eye height, looking at
  the bowler, with 1.5 / 2.0 / 2.5 m guides at the bowler's popping crease.
  Release height and the bounce read directly; the off side is on the
  opposite screen side to the bowler's-end views. Available on the predicted
  path card, in the replay, and as the main view in the full windows.
- **Declutter.** In both full windows each ball has a show/hide checkbox, with
  *Show all* / *Hide all*; the predicted path has a *New plan* checkbox.
  Focusing a hidden ball shows it. *Overview* clears the focus.
- **Compact card header.** The predicted-path card uses short view names
  (Bowler / Keeper / Side, full names as accessible labels) and an icon
  button for the full window, so the drawing keeps its height in the desk.
- Tests: `keeperProjector` unit tests (height ordering, perspective, mirrored
  off side, both hands); the bowling-plan e2e toggles the plan and the balls,
  switches to the keeper's view and checks the release label.

### Pitch workshop and authored surface patches (19 October 2026)

**Objective.** Make match preparation materially affect ball behaviour, with a
visual pitch map that can author local surface treatments. The workshop is on
the match setup screen and submits the resulting profile and weather in the
normal `MatchConfig`.

**Scope and interfaces.** `PitchWorkshop` edits the engine-owned
`PitchProfile`: base hardness, grass, moisture, abrasiveness, unevenness and
wear rate; stylised red-soil, black-clay, English clay-loam, South African
hard-loam, Australian compacted-loam and blended starter recipes; and local
soft-edged oval `PitchPatch` treatments placed on a true-proportion strip in
fixed ground coordinates. The wide strip has metre rulers counting from both
ends and marks each 5–8 m good-length area. Treatments have a selectable
along-strip length and across-strip width; pointer drags lay overlapping,
feathered stamps for continuous groundstaff treatments. The default centre is
at a common 5–8 m good-length zone from End A, rather than mid-pitch. Pitch
character and weather presets provide quick choices, with detailed sliders
under fine tuning; all choices update the engine input profile. Material palettes change the strip's
soil tone and grass texture. Roll,
water and mow actions change base profile values. `PitchSurface::props_at`
blends a patch's physical properties by distance at each impact, so roughness
changes friction/turn and uneven bounce, moisture/hardness change restitution,
and grass/moisture affect seam response. Normal ball-impact wear continues to
accumulate on top of these initial treatments. Weather settings submit
temperature, pressure, humidity, cloud, wind, direction and dew through
`MatchConfig`; those values feed the existing ballistics and wet ball/outfield
models.

**Tests and validation.** Rust tests check that a painted rough region has
higher friction and unevenness and lower restitution than adjacent untreated
surface, and that spin deliveries landing in the painted zone turn more than
the same deliveries on an untreated profile. The setup e2e paints a patch,
changes dew, starts a match and reaches the toss. `cargo test --release`, `pnpm engine:build`,
`pnpm engine:test`, `pnpm web:check` and `pnpm web:build` pass.

**Assumptions and limits.** Material recipes are editable gameplay starting
profiles, not fixed claims about national pitches. The live match shows the
transferred profile and weather, recent landing marks, and average measured
off-pitch movement from engine delivery records. The workshop prepares a
single T20 match; the current engine does not model a time-varying rain forecast,
covering operations, groundstaff labour or multi-day weather progression.
Rain itself is not an editable weather input yet. Local treatments are capped
at 240 and do not yet have saveable named pitch templates.

### Match preparation flow and pitch brush controls (19 October 2026)

The match setup now separates team/ground/pitch selection from pitch and
weather preparation into two steps. The workshop brush supports round and oval
stamps, continuous size and across-strip width controls, and an impact control
that blends each painted patch toward the selected treatment. The impact value
is captured in the patch properties when painting, so it remains part of the
normal engine profile and reproducible match configuration. Weather controls
remain configurable separately.

The editor now presents the full 20.12 m strip vertically at near viewport
height. It marks the engine's pace and spin Yorker, Full, Good, Back of Length,
Short and Bouncer target distances from both ends, using the values in
`LengthBand::metres`. Round brush preview and paint geometry use equal along
pitch and across-pitch radii; oval keeps separate width control. Preparation
actions now model watering, sun drying, rolling, mowing and scarifying as
successive changes to the engine pitch profile. Direct pitch-property sliders
have been removed.

Map zoom ranges from 1× to 2× and keeps paint placement in pitch coordinates.
When zoomed in, the clearly labelled Pan along pitch control moves the view
from End A to End B; Center view restores the full-length midpoint.
End A and End B label groups can be toggled independently. At narrow viewport
widths, Pitch & Brush and Groundstaff & Weather use tabs to prevent the two
panels from colliding.

Pitch painting controls are grouped as a two-step workflow: select one of four
named surface treatments with a short effect description, then adjust brush
shape, size, width and impact. Clear marks stays beside the selected treatment
and is disabled when the pitch has no local marks. Pace labels sit on one side
of the strip and spin labels on the other; labels from opposing ends offset
from their exact marker lines to reduce collisions.

While preparing the pitch, the main navigation, setup recap, and squad cards
are hidden. The workshop fills the viewport without page scrolling; the pitch,
brush controls, preparation actions, material choice, weather presets and match
actions remain visible together. Weather fine tuning stays collapsed by default.

**Remaining design work:** the engine currently treats these preparation
actions as direct profile adjustments; it does not model elapsed drying time,
weather forecasts, covers, staff or action costs. Pitch materials remain a
selectable base recipe.
No engine changes were made in this step.

## Match stage Ground and Pitch tabs

**Objective:** give the live match stage separate Ground view and Pitch view tabs
so the tactical field and close delivery view are reachable without stacking
pitch detail beneath the full ground canvas.

**Scope:** `MatchStage` presentation only. Ground view retains the field canvas,
field editor, boundary toggle and playback. Pitch view contains the live pitch
condition card and a pitch map comparing the latest intended and actual ball
tracks. Selecting a bowling plan returns to Ground view so the field editor
remains available. The engine and match state are unchanged.

**Validation:** not run for this change. The pitch map uses the existing
`TrackDrawing` component and engine delivery tracking data. Browser layout,
keyboard navigation and responsive behavior remain to be checked.

## Completed match exports

**Objective:** let a player save a complete, timestamped match record into the
workspace `exports/` folder after the match finishes, and retain separate files
as more matches are played.

**Scope and interfaces:** the completed-match panel serializes the engine's
`SavedMatch` (config, accepted commands and final state hash), result, teams,
venue, toss, scorecards and all presented engine events, including every
delivery's record, tracking and timeline. The browser File System Access API
writes `match-<match-id>-<local-timestamp>.json` files directly into the chosen
`exports` directory. The directory handle is kept in IndexedDB for later
exports. If a completed match was restored and its in-memory events are absent,
the export replays the saved commands and verifies the final state hash before
writing the events. The `exports/` directory is present in the workspace.
Browsers without the File System Access API download the same JSON export
instead.

**Validation:** not run for this change. The first export requires selecting
this workspace's `exports/` folder and granting write access. Browser support,
permission persistence and export contents still need a manual check in the
target browser.

## One screen per ball on laptop screens (25 October 2026)

**Objective:** a player on an ordinary laptop plays a whole ball, batting or
bowling, without switching tabs or scrolling, and keeps every in-depth
control.

**Audit before the change** (Playwright, viewports equal to laptop screens
less the browser's bars: 1280×680, 1366×657, 1440×790, 1536×730, 1920×960).
The desk never page-scrolled, but:

- Bowling took 2–3 tab switches: type, release and effort were on
  *Delivery*, length and line on *Length & line*, keeper-up alone on
  *Field*, and commentary on a fourth tab.
- At 1366×657 the panel clipped content: Effort's last preset was cut off
  and the gauge overlapped the ball strip. The batting panel hid its footwork
  plans and the Defend/Rotate/Attack/Go big presets under the action bar.
- The stage took 60% of the width while the oval's width is set by the
  height, which left about 450 px empty beside it at 1366.
- Setup: *Match* was 2.7 screens tall. *Playing XI* was 2.7 screens and
  showed about 3 players per side. *Pitch* cut off step 2 (*Set your brush*).
- At ≤500 px the bowling panel collapsed to 0 px wide (an inline-size
  container in a shrink-to-fit flex column), and a portrait tablet got a
  270 px plan column.

**Scope:**

- **Live desk:** the stage column is sized to the ground's height.
- **Bowling:** one board with no tabs (see
  [kb/web/decision-panels.md](kb/web/decision-panels.md)). Quick plans are a
  menu. Keeper-up and field legality are in the action bar.
- **Commentary** is a stage view.
- **Batting** uses two columns.
- **Stage:** the boundary switch and the symbol key are chips on the ground.
  Playback stays on one row on a narrow stage.
- **Setup at laptop heights:** a one-line heading beside the step tracker,
  one-line XI rows and a sticky XI footer. The pitch map flexes to the height
  available.
- **Below 1024 px:** the plan sits full width under the ground.

Presentation only: no engine call, command or state hash changes.

**Interfaces:** `PlanTab` and the `planTab`, `onPlanTab` and
`commentaryEvents` props were removed. `BowlingPanel` no longer renders the
commentary. `MatchStage`'s view is `"ground" | "pitch" | "commentary"`.
`<main>` on `/new` carries `setup-<step>`.

**Validation:**

- After the change, every live screen at all five sizes shows no page
  scroll and no overflow in the board: bowling pace and spin, quick-plan
  menu, commentary view, batting, bowler choice, toss and complete.
- XI at 1366×657: 9 of 11 per side are in view, with Continue pinned. The
  page dropped from 1772 px to 1095 px.
- Pitch: the brush panel is in view at all sizes.
- 820×1100 and 390×844: no horizontal scroll.
- `pnpm web:check` passes (one pre-existing lint warning in
  `match-export-button.tsx`).
- e2e: `bowling-plan.spec.ts` was updated for the board. It has a new test,
  *a whole ball is planned on one screen of a small laptop* (1366×657), and
  all 3 pass.
- The full suite has 18 passing tests and 1 failure. The failure is the
  known *fits a tablet … accessible fielder list* test, which expects the
  removed "Player positions" list.

**Remaining:**

- No check on a physical laptop, and no check at browser zoom levels above
  100%.
- The line view stays short (about 50–60 px drawn) at 1366×657. The full
  window (⤢) is the large view.
- The setup *Match* step still scrolls to show the optional squad previews.
