# UI handoff: Next.js app

This is the brief for building the game's web UI. The engine, the game API and the TypeScript package are finished and tested. What's missing is the Next.js app in `apps/web` that lets a person play an IPL-style T20 against the AI.

> **Revision, 18 October 2026: bowling controls and ball tracking.** The
> click-anywhere pitch-map marker and the crease/effort sliders are replaced by
> named targets, a live trajectory preview and a ball-tracking replay. The
> engine now provides:
> - `options.menu` on every `bowl` decision: named lengths, lines, crease
>   positions, efforts, flights and delivery names for that bowler;
> - `previewDelivery(team, intent)`: the planned ball, release to stumps;
> - `delivery.tracking` on every ball: the actual and the intended path.
>
> **Status:** built and verified. See "Bowling plan and ball tracking" in
> `docs/ui-development.md`. The specs below describe what exists; extend them
> rather than rebuilding.

Read these before starting:
- `docs/api.md` — the game API: decisions, commands, events, timelines, saves, Next.js setup. **Required.**
- `docs/engine.md` — what the simulation does. Skim it.
- `packages/engine/src/index.ts` and `packages/engine/src/worker-client.ts` — the clients you will call.
- `packages/engine/src/generated/*.ts` — every type, generated from Rust, with doc comments.
- `MASTER_SPEC.md` §17 (UI/UX) and §23 (presentation) — the product intent.

---

## 1. Rules

1. **The engine is the only authority.** The UI never computes runs, wickets, legality, eligibility or outcomes. It renders what the engine reports and sends commands. To know whether something is allowed, ask the engine:
   - `pending()` lists the legal options for each decision.
   - `previewField()` checks a field.
   - Rejected commands come back as typed errors.
2. **Animation only visualises results that already exist.** Each ball is resolved before its `delivery` event arrives. Playback speed, skipping or reduced motion must never change anything.
3. **Don't modify `engine/`, `bindings/` or `data/`** unless an API gap blocks you. If you must:
   - Add to the Rust API; don't work around it in TypeScript.
   - Regenerate the types with `pnpm --filter @cricket-sim/engine build:types`.
   - Run `cargo test --release` and `pnpm engine:test`.
   - Note it in the PR.
   - Never edit `packages/engine/src/generated/` by hand.
   - Never edit `data/knowledge/shots.json`.
4. **Respect hidden information.** A human only sees their own side's pending decisions; use `view({ type: "team", team })`. The opponent's orders for the coming ball are never shown. After a ball, the full `record` (including what the bowler intended and what the batter perceived) is fair game to show.
5. **No server needed.** The whole match runs in the browser (WebAssembly in a Web Worker). Nothing should require network access after the page has loaded.

---

## 2. Environment and setup

- Toolchain: Node 26, pnpm 10.18.3 (pinned in the root `package.json`), Rust via rustup, wasm-pack 0.15.
  - If `cargo` isn't found, run `source ~/.cargo/env`.
- The workspace is pnpm (`pnpm-workspace.yaml` covers `packages/*` and `apps/*`).
- `packages/engine/dist` and `packages/engine/wasm` are **gitignored build outputs**. Build them before running the app:
  ```sh
  pnpm install
  pnpm engine:build   # Rust → TS types, Rust → wasm, TS → dist
  pnpm engine:test    # 8 end-to-end tests against the real wasm build
  ```

**Creating the app.** Create `apps/web` with the current stable `create-next-app`: TypeScript, App Router, ESLint, `src/` directory. Pin exact versions in `package.json` and pick releases at least two weeks old. Then:
- Add `"@cricket-sim/engine": "workspace:*"` to its dependencies.
- Add `"predev": "pnpm --filter @cricket-sim/engine build"` (and the same for `prebuild`), so a fresh checkout works.
- Add root scripts `web:dev` and `web:build`.
- Styling is your choice: CSS Modules or Tailwind. Keep it small, with no heavy UI kit unless it earns its place.

**Engine in a worker.** This setup is required:
```ts
// apps/web/src/engine/engine.worker.ts
import "@cricket-sim/engine/worker";
```
```ts
// apps/web/src/engine/connect.ts  ("use client" callers only)
import { EngineWorker } from "@cricket-sim/engine/worker-client";
export async function connectEngine() {
  const worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
  return EngineWorker.connect(worker); // pass a URL as 2nd arg if the .wasm is served from /public
}
```
- **Client only.** All engine code runs in client components or the worker. Never import the engine in server components or during server rendering.
- **First thing to verify:** that the `.wasm` file loads in both `next dev` and `next build && next start`. By default the wasm-bindgen glue finds it with `new URL("cts_engine_bg.wasm", import.meta.url)`. If the bundler doesn't emit it:
  - add a copy step for `packages/engine/wasm/cts_engine_bg.wasm` into `apps/web/public/`;
  - call `EngineWorker.connect(worker, "/cts_engine_bg.wasm")`.
- **Bundled content.** `getCatalog()` / `catalogConfig()` provide three IPL 2026 teams (`RCB`, `MI`, `CSK`), three grounds (M. Chinnaswamy Stadium, Wankhede Stadium, M. A. Chidambaram Stadium) and four pitches (`flat`, `turner`, `green`, `bouncy`). Those helpers need the engine loaded on the main thread too: either call `initEngine()` there as well, or add a `catalog` message to the worker protocol (`packages/engine/src/protocol.ts`). Prefer the worker message, so the main thread never loads the engine.

---

## 3. The game loop

```ts
const engine = await connectEngine();
const match = await engine.create(config);      // WorkerMatchClient
for (;;) {
  const step = await match.step();               // AI decisions + at most ONE ball
  await present(step.events);                    // animate, update scoreboard, commentary
  if (step.complete) break;
  for (const d of step.waiting) {                // decisions owed by the human side
    await match.submit(await askPlayer(d));      // rejects with CommandRejected (typed)
  }
}
```

Put this in a small, framework-independent controller: a state machine plus an event queue. Use a reducer or a store such as Zustand; don't spread it across components. Its states:
- `idle` → `presenting` (playing a ball's animation) → `awaiting` (showing decision UI) → back to stepping.
- `complete` at the end.

The controller also handles:
- **Speed:** 0.5×, 1×, 2×, 4×, and **skip** (no animation; apply the events immediately).
- **"Simulate to my next decision"** with `match.run(n)`, and **"simulate to the end"**. When skipping many balls, render a summary, not every animation.
- **Errors:** show `CommandRejected.error` inline. For `illegal_field`, show `error.reason`. Don't advance the match.
- **Lifecycle:** dispose the match (`match.dispose()`) when leaving the page; terminate the worker when the app unmounts.

### Decisions to build UI for (§5 has the details)

| `decision.type` | UI | Command |
|---|---|---|
| `toss` | Bat or bowl; highlight `recommended_bat_first` | `{type:"toss", team, bat_first}` |
| `choose_bowler` | List of `eligible` (name, style, overs/runs/wickets, overs left); highlight `recommended` | `{type:"choose_bowler", team, bowler}` |
| `choose_batter` | `incoming` (default) or anyone in `candidates` | `{type:"choose_batter", team, batter}` |
| `bowl` | Bowling panel (delivery) + field panel | `{type:"bowl", team, orders:{field, delivery}}` |
| `bat` | Batting panel (aggression, running) | `{type:"bat", team, orders:{aggression?, running?}}` |

Every decision has a one-click **"Auto"** that submits `recommended(decision)` (exported from `@cricket-sim/engine`). `bowl` and `bat` decisions also carry `previous`; offer **"Same again"** (Enter key).

---

## 4. Coordinates (read carefully)

- **Ground frame** (venue, timelines, field previews):
  - metres, origin at the centre of the pitch;
  - `+x` points towards end **B**, and the stumps sit at x = ±10.06;
  - `+y` is to the left when looking from end A towards end B;
  - `+z` is up;
  - time `t` is seconds from the bowler's release.
- **The ground never flips.** Draw it once. Each over's `striker_end` (`"A"` or `"B"`, on `over_started` and on every timeline) says which end the striker is at. Flip the camera if you want the batter always at the bottom, but keep the data untouched.
- **`venue` gives you:**
  - `boundary`: the rope polygon, counter-clockwise;
  - `pitch_length` (20.12) and `popping_crease` (1.22 in front of each set of stumps);
  - `inner_circle_radius` (27.43). The 30-yard circle is **two semicircles centred on each middle stump, joined by straight lines**, not a single circle.
- **Batter frame** (field placements and delivery targets):
  - `angle` in degrees from straight down the ground, with the **off side positive** (keeper ≈ ±180);
  - `dist` in metres from the striker's stumps; `dist <= 0` means "on the rope";
  - it mirrors automatically for left-handers. Never convert it yourself — use `previewField`, `fieldSpot(x, y)` and `spotToGround(spot)`.
- **Delivery targets:**
  - `length_m`: metres from the striker's stumps where the ball should pitch;
  - `line_m`: lateral position as the ball passes the stumps, off side positive; middle stump = 0, off stump ≈ 0.11.
- **Delivery frame** (ball tracking: `TrackPoint`, `BallTrack`, `DeliveryPreview`). It is the same for every ball and both ends:
  - `x`: metres from the striker's stumps towards the bowler; the popping crease is at 1.22 and the bowler's stumps at 20.12;
  - `off`: metres from middle stump, with the striker's off side positive. Stumps span ±0.114, plus the ball's radius 0.036 for "clipping";
  - `z`: height. Stumps are 0.711 high; bails top 0.724;
  - `t`: seconds since release.

  To draw it the way broadcasters do (from behind the bowler, striker's stumps at the far end), the off side is on the left for a right-hander: `screenX = centreX + scale * off * (striker_hand === "Right" ? -1 : 1)`. Mirror nothing else; the engine already reports everything relative to the striker.
- **Record fields for charts** (batter frame):
  - pitch maps: `record.flight.pitched_at` and `pitched_line`;
  - wagon wheels: `record.hit.region_angle` and `distance`.

---

## 5. Screens and milestones

Build in this order. Each milestone should be usable on its own and have its acceptance checks passing before you move on.

### M0 — Wiring (half a day)
- [ ] `apps/web` scaffolded and running in the workspace; the engine loads in the worker.
- [ ] A temporary `/debug` page: start an AI-vs-AI match, call `run(1000)`, print the result and the last 10 commentary lines.
- **Accept:** works in `next dev` and in a production build; the `.wasm` loads; no server-rendering import errors.

### M1 — Match setup
- [ ] Choose your team and the opponent from the catalog, which side you control (`human`/`ai`), ground, pitch and seed (random by default, editable for reproducibility).
- [ ] Show the squads: name, role, batting hand, bowling label (`player.bowling_label` isn't exported, so derive it from `bowling.arm`/`style`/`skills.pace_kmh` the same way `players.rs::bowling_label` does), and key ratings.
- [x] Include full 2026 RCB, MI and CSK rosters, with a selectable playing XI for both sides in setup. Only the selected 11 enter `MatchConfig`; the engine continues to validate XI eligibility.
- [ ] Start → toss result → toss decision if the human won it (`toss` decision).
- **Accept:** a human-vs-AI match starts from the UI. `invalid_config` errors (e.g. the same team twice) are shown, not thrown.

### M2 — Live match screen (the core)
Layout: a large top-down **ground view**, a compact **scoreboard header**, a **side panel** (decision UI, or "This over", when it isn't your turn), and a **commentary feed**. Make it responsive, and usable down to tablet width.
- [ ] **Ground view** (SVG or Canvas):
  - Draw: boundary, 30-yard circle, pitch strip, creases, stumps at both ends.
  - Fielders: dots labelled with initials, keeper and bowler distinct.
  - Batters: striker and non-striker.
  - The ball, with a shadow (height shown via shadow offset or scale).
  - Light up the bounce markers and the contact point.
- [ ] **Timeline playback** (pure function + tests):
  - `ballAt(timeline, t)`: linearly interpolate `timeline.ball` keyframes.
  - `fielderAt(track, t)`: start position, then each move interpolated between `t0` and `t1`.
  - `batterAt(track, t)`: likewise, for run legs.
  - `requestAnimationFrame` drives `t` from 0 to `timeline.duration` × speed.
  - Draw the throw from `timeline.throw`.
- [ ] **Scoreboard:** from `delivery.score`, or `view().live.score` — runs/wickets, overs, run rate, target, required rate, free-hit badge, phase (powerplay/middle/death), current partnership, and the striker/non-striker/bowler figures from `view().innings`.
- [ ] **Commentary feed:** `delivery.commentary` lines, newest first, grouped by over; plus `over_completed` summaries, wickets highlighted.
- [ ] **This over:** a ball-by-ball strip (`.`, `1`, `4`, `6`, `W`, `wd`, `nb`) built from the delivery records.
- [ ] Speed controls, skip, "to my next decision", "to the end".
- **Accept:**
  - an AI-vs-AI match plays with every ball animated;
  - the ball visibly bounces where `bounces` says and goes to the fielder who caught or fielded it;
  - results don't change with speed or skip (compare the final `stateHash()` across speeds);
  - 60 fps on a mid-range laptop.

### M3 — Human decisions
- [ ] **Toss, choose bowler, choose batter:** modal or side panel; keyboard navigable; Auto highlighted.
- [ ] **Bowling panel** (`bowl` decision). It should read like a captain's instruction, not an arcade target. The engine names every choice in `options.menu`, so **no metre values are hard-coded in the UI**:
  - **Delivery:** segmented buttons from `menu.families`, using each `label` ("off-cutter", "googly", "carrom ball"). Mark `variation: true` ones as disguised.
  - **Angle:** Over / Around the wicket, and crease position from `menu.creases` ("close to the stumps", "natural", "wide of the crease"). Show the effect with a small diagram of the bowling crease that marks the release point from the preview (`track.release.off`), not a slider. Show the `back_foot_risk` and `back_foot_no_ball` warnings here.
  - **Length:** a **pitch map with labelled zones**, drawn to scale from the striker's stumps to the bowler's stumps. Each `menu.lengths` entry is a horizontal band at its `length_m` (a spinner's bands sit fuller than a quick's), with boundaries halfway between neighbouring bands. Click or arrow-key to pick a band; the band's name is the label.
  - **Line:** a **front-on view of the striker's stumps** (a "beehive" strip) with the `menu.lines` corridors: wide outside off, outside off, fourth stump, off, middle, leg stump, at the pads. Mirror it for a left-hander. `line_m` means *where the ball passes the stumps*, which decides bowled, LBW and whether the batter must play. Where it pitches depends on the angle, swing and spin; the preview shows that point.
  - **Effort** (pace) or **flight** (spin): segmented from `menu.efforts` / `menu.flights`.
  - **Fine-tune** (collapsed by default): nudge length ±0.25 m and line ±0.05 m from the chosen band, within the engine's ranges.
  - **Quick plans:** one-click buttons ("Yorker at the stumps", "Wide yorker", "Hard length in the channel", "Bouncer", "Slower ball", "Wrong'un") that **fill in the controls above** from menu values, so the player sees what each one means. Number keys select them.
  - **Live preview** (§5a): call `previewDelivery(team, intent)` on every change; it's pure and takes about 0.1 ms. Draw the planned path. Show `preview.length`, `preview.line`, the stumps verdict and every `warnings` entry as plain-language badges:
    - `wide`: "Wide: outside the guideline";
    - `beamer`: "No-ball: full toss above the waist";
    - `uses_bouncer`: "Uses a bouncer (N left this over)";
    - `bouncer_limit`: "No-ball: no bouncers left";
    - `back_foot_no_ball` / `back_foot_risk`;
    - `above_head`: "Wide: over the batter's head";
    - `full_toss`.
    Caption it "Planned. The actual ball depends on the bowler's control, the pitch and the ball."
  - **History:** faint marks on the pitch map and beehive for this bowler's earlier balls to this batter, from stored delivery events (`tracking.actual.pitched`, `tracking.actual.stumps`). Shape and colour show the outcome (dot, runs, boundary, wicket). This is how a bowler adjusts.
  - The submitted `intent.label` is the plain summary, e.g. "off-cutter, good length, fourth stump, wide of the crease".
  - Show `options.bouncers_left` and a `free_hit` warning. Auto and Same again stay.
- [ ] **Field panel:**
  - Preset list from `options.presets`, which only contains fields legal now. Default to the recommendation.
  - Drag-and-drop editor on the ground view: dragging a fielder calls `fieldSpot(x, y)` to get the batter-frame spot, updates the `Placement`, then calls `previewField(field)` to show legality live (`legal`, `problem`, `outside_circle` against `options.max_outside_circle`).
  - Optionally assign which player stands where (`Placement.player`); the keeper and bowler can't be placed.
  - "Keeper up/back" toggle.
  - Save named custom fields locally.
- [ ] **Batting panel** (`bat` decision): aggression slider (0–1, labelled from "Defend" to "Slog") and running slider (0–1, "Safe" to "Aggressive"), defaulting to `recommended`. Leaving a value unset (`null`/omitted) means "AI decides". Quick buttons: Defend / Rotate / Attack / Go big.
- [ ] Keyboard: Enter = same again or recommended; number keys = presets; Space = play/pause.
- **Accept:**
  - a human can bowl a full innings with custom plans and fields, and bat a full innings;
  - illegal fields are blocked with the engine's reason;
  - the human never sees the AI's pending orders.

### 5a. Ball tracking (part of M3, reused in M4)

One component, `BallTracking`, draws a `BallTrack` (or two: actual plus intended) in the delivery frame. It has three views, sharing one scale and the same legend:
- **Pitch view** (top-down): the pitch strip from the bowler's crease to the striker's stumps. Show:
  - the path;
  - the release point;
  - the pitching point, with its distance from the stumps;
  - the path's line through the stumps;
  - the length bands, as faint labelled zones.
- **Side view:** height against `x`, with the stumps and bails drawn to scale. It shows bounce height and whether the ball would go over the stumps.
- **Behind the bowler (3-D):** a perspective camera behind the bowler's arm (about `x = 24`, `z = 2.4`, looking at the striker's stumps). Draw:
  - the pitch, creases and stumps;
  - the path as a tube whose width scales with depth;
  - the ball's shadow on the pitch (`z = 0`);
  - an animated ball moving along `path` by `t`.

  A hand-written projection on Canvas 2D is enough (no three.js is needed). If you use a 3-D library, lazy-load it and keep the 2-D views as the fallback for reduced motion and low-end devices.

Where it appears:
- **Before the ball:** the `previewDelivery` track, live in the bowling panel. Use the pitch and side views; the 3-D view is optional there.
- **After every ball:** a ball-tracking replay of `delivery.tracking`, shown after the ground animation. It lasts a few seconds, is skippable, and is always available from the feed. Draw the actual ball solid and the intended ball as a ghost or dashed line, then state the difference in words from the two tracks:

  > Aimed: good length, fourth stump. Bowled: 0.4 m fuller, 6 cm wider. Swung 4 cm away, seamed 2 cm back.

  Use `swing` and `deviation` (off positive, so say "away"/"in" relative to the batter), and `speed_kmh`.
- **Pad and body impacts** (`actual.stopped.by` is `pad` or `body`): DRS-style panels:
  - **Pitching:** `pitched_line` (in line, outside off, outside leg);
  - **Impact:** `stopped.line`;
  - **Wickets:** `stumps.verdict` — hitting, clipping ("umpire's call") or missing.

  Draw the path solid up to `stopped.at` and **dashed after it**, since `stumps.projected` means "where it was going".
- **Bat contact:** stop the path at `stopped.at`. Show the projection after it only on request.

Accept:
- the preview's pitching point is on the chosen band for pace and spin bowlers, for both hands and both sides of the wicket;
- every view mirrors correctly for left-handers;
- an LBW shows "hitting" or "clipping" with a dashed projection;
- reduced motion shows static views with no animation;
- previews never change `stateHash()`.

### M4 — Scorecards and analysis
- [ ] **Full scorecard** from `view().innings` for each innings:
  - batting: how out, R, B, 4s, 6s, SR;
  - extras, fall of wickets;
  - bowling: O, M, R, W, Econ, dots, wides, no-balls.
  `Wicket.kind` and `fielder` give "c X b Y", "lbw", "st", "run out".
- [ ] **Wagon wheel** per batter, from records: `hit.region_angle`/`distance`, coloured by runs.
- [ ] **Pitch map** per bowler: `tracking.actual.pitched` (or `flight.pitched_at` and `pitched_line` from the record), coloured by outcome; separate views for right- and left-handers. Add a beehive of `tracking.actual.stumps`.
- [ ] **Worm or Manhattan chart:** runs per over for both innings.
- [ ] **Ball inspector:** click any ball in the feed for the full `record`:
  - intended vs actual (speed, release, where it pitched, swing, seam/turn): the `BallTracking` component with `tracking.actual` and `tracking.intended`;
  - what the batter perceived (`perception.read_variation`, `believed_family`);
  - the shot and contact (`contact.kind`, `timing_ms`, `quality`);
  - fielding events and running;
  - the rules decision;
  - replay its timeline.
  This is the "explainability" pillar of the spec, and the most distinctive feature of the game. Make it good.
- **Accept:** scorecards match `view().innings` exactly (the engine guarantees they add up); charts render for a full match.

### M5 — Saves
- [ ] Autosave after every ball: `match.save()` → IndexedDB or localStorage (wrap access in try/catch; keep a small list of saves with team names, score and date).
- [ ] Resume: `engine.load(saved)`.
  - `SessionFailed` with `incompatible_version`: tell the user the save is from an older engine version and offer to start fresh.
  - `replay_diverged`: report the save as corrupt.
- [ ] Export/import a save as a JSON file (useful for bug reports — the save fully reproduces the match).
- **Accept:** reload mid-over → resume at exactly the same point (same `stateHash()`), with the same pending decision.

### M6 — Polish and accessibility
- [ ] Dark and light themes; colour-independent cues (shapes and labels, not only colour, for wickets and boundaries).
- [ ] Reduced-motion mode: no ball animation, just the outcome and a static trajectory.
- [ ] Every control reachable by keyboard; ARIA labels on decision panels; score updates announced in an `aria-live` region.
- [ ] Tooltips and a glossary for cricket terms (yorker, googly, powerplay, free hit, …).
- [ ] An empty or loading state while the wasm loads; an error state if it fails.

### Later (not in scope now)
- Hot-seat human vs human (the engine already supports it; it needs a "pass the device" screen that hides the other side's decision).
- Tournament or season mode, online play, sound.

---

## 6. Suggested structure

```
apps/web/src/
  app/                  routes: / (home), /new (setup), /match/[id] (live), /match/[id]/scorecard, /debug
  engine/               engine.worker.ts, connect.ts, controller.ts (state machine + event queue)
  game/                 timeline playback (pure, unit-tested), formatting (overs, SR, econ), how-out strings
  components/ground/    GroundView, FieldEditor, PitchMap, BallLayer
  components/tracking/  BallTracking (pitch, side and 3-D views), Beehive, LengthZones, delivery-frame maths (pure, unit-tested)
  components/panels/    TossPanel, BowlerPicker, BatterPicker, BowlingPanel, FieldPanel, BattingPanel
  components/match/     Scoreboard, CommentaryFeed, ThisOver, BallInspector
  components/charts/    WagonWheel, Worm, Manhattan
  storage/              saves
```

Keep the engine controller and the timeline maths free of React, so they can be unit-tested.

---

## 7. Testing

- **Unit (Vitest):**
  - timeline interpolation (`ballAt`, `fielderAt`, `batterAt`) at the ends, between keys and past `duration`;
  - delivery-frame projection: the off side on the correct screen side for each hand, 3-D projection of known points, length-zone boundaries from a menu;
  - formatting helpers;
  - the controller's state machine with a fake client.
- **End-to-end (Playwright):**
  - set up a human-vs-AI match with a fixed seed, press Auto on every decision with animation skipped, reach "match complete", and check the result text;
  - reload mid-match and check it resumes;
  - drag a fielder to make the field illegal and check that bowling is blocked with the engine's reason.
- Run `pnpm engine:test` and `cargo test --release` if you touched anything outside `apps/`.

---

## 8. Known engine limitations the UI must handle

- **Ties** end as `{type:"tie"}`; there's no super over yet. Show "Match tied".
- **Calibration is still in progress.** Scores average about 167 per innings, with too many runs in the powerplay and too few in the middle overs. Don't "fix" numbers in the UI.
- **Not modelled yet:** DRS reviews, Impact Player, rain, injuries. Don't add UI for them.
- **Bowling plans don't adapt** to the batter yet, though fields do. No UI impact.
- **Batters choose the shot;** humans set intent only. That's the spec's design, not a gap.

## 9. Open questions to raise with the owner, not decide alone

- Visual style: realistic grass-and-stadium look, or a clean tactical-board look? (Default if unanswered: a clean tactical board.)
- Whether the batting UI should also offer preferred scoring zones. That needs a small engine API addition (`BattingOrders`), so ask first.
- Whether to show player ratings as numbers, bars or descriptive words.
