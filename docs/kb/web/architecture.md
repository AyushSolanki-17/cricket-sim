---
id: web.architecture
title: Web app architecture — routes, provider, controller, worker, playback
area: web
kind: concept
summary: How apps/web is wired — Next.js routes, client-only GameProvider (worker lifecycle, start/resume/leave, autosave), the framework-free MatchController state machine and event queue, the presentation clock, and styling.
sources: [apps/web/package.json, apps/web/src/app/layout.tsx, apps/web/src/components/client-game.tsx, apps/web/src/components/game-provider.tsx, apps/web/src/engine/controller.ts, apps/web/src/engine/connect.ts, apps/web/next.config.ts, apps/web/src/engine/engine.worker.ts, apps/web/src/game/playback.ts, apps/web/src/game/timeline.ts]
related: [api.wasm-ts-package, web.live-match, web.match-setup, web.analysis-saves-exports, overview.invariants, web.match-archive]
updated: 2026-11-01
---

# Web app architecture

## Stack

Next.js 16.3.8 (App Router, **webpack** in dev and build), React 19.3.0,
strict TypeScript 6.0.3, native CSS (`app/globals.css`, about 4.1k lines),
Vitest 5.0.3, Playwright 1.63.0 and ESLint 9. There is no UI kit and no 3-D
library. System fonts only, with light, dark and system themes (see [visual design](visual-design.md)), and no network after load except the
match-archive upload. `@libsql/client` 0.18.0 is the only server dependency.
All versions are pinned exactly.

## Routes (`src/app`)

| Route | Component | Purpose |
|---|---|---|
| `/` | redirect | → `/new` |
| `/new` | `MatchSetup` | Three-step setup ([match-setup.md](match-setup.md)) |
| `/match/[id]` | `MatchDesk` | Live match ([live-match.md](live-match.md)) |
| `/debug` | `EngineLab` | M0 check: AI vs AI with `run(1000)`; shows the result, state hash and the last 10 commentary lines |
| `POST /api/matches` | route handler (Node runtime) | The only server code: archives a completed match after replaying it ([match-archive.md](match-archive.md)) |

`layout.tsx` wraps the app in `ClientGame`, which loads `GameProvider` with
`dynamic(..., { ssr: false })`. **The engine never loads during SSR.**
`GameScreen` keeps an already-loaded client screen so a new match opens even
after the network has disconnected.

## Engine connection

- `engine/engine.worker.ts` is one line: `import "@cricket-sim/engine/worker"`.
- `engine/connect.ts::connectEngine()` creates a module worker and calls
  `EngineWorker.connect(worker, ENGINE_WASM_URL)` with a **20 s
  timeout**. On failure it terminates the worker and shows a recoverable
  error (e2e: "failed WASM loading shows a recoverable error").

- **Build identity (2026-10-24, `next.config.ts`):**
  - `ENGINE_WASM_URL` is `/cts_engine_bg.wasm?v=<sha256-12>`, hashed from
    `public/cts_engine_bg.wasm` at build time. The wasm is served from
    `public/` at a fixed path while the JS chunks are content-hashed, so
    without this a deploy could pair new worker code with a cached old
    engine. If `copy:wasm` has not run, the URL has no `?v`.
  - `NEXT_PUBLIC_APP_BUILD` is `<package version>+<12-char commit>[-dirty]`.
    It uses `VERCEL_GIT_COMMIT_SHA` when set, otherwise `git`, otherwise
    `unknown`. Match exports and archive uploads record it with the wasm
    hash (`game/build-info.ts::buildInfo()`).

## `GameProvider` (`components/game-provider.tsx`)

- On mount: connect, then `engine.catalog()`. It creates a preview session to
  resolve the squads' actual generated players (`TeamView`s), so the UI never
  duplicates Rust player generation, and disposes it straight away.
- Context: `{ runtime: {engine, catalog, squads}, active: {id, controller, stopAutosave}, savedMatch, start(config), resume(), leave() }`.
- `start(config)`: `engine.create`, wrap it in a `MatchController` with
  perspective `{type:"team", team: humanIndex}` (spectator if there is no
  human), apply the `prefers-reduced-motion` setting, run the first
  `advance()`, `leave()` any previous match, then assign
  `id = crypto.randomUUID()` and start the autosave.
- `resume()`: `readStoredMatch()` → `engine.load(saved)` → `restore()` →
  `history.pushState('/match/<id>')`. Reloading `/match/<id>` restores the
  match when the id matches the stored one.
- `leave()` stops the autosave and disposes the controller (which releases
  the wasm session). It runs automatically when the route leaves a match.
  The worker is **terminated when the provider unmounts**.
- Autosave (`watchAutosave`): after the controller's presented state
  changes, it writes `{id, saved: controller.save(), savedAt}` to
  localStorage ([analysis-saves-exports.md](analysis-saves-exports.md)).
  The first save after the match completes is queued for the match archive;
  the provider also flushes that outbox on mount and on `online`
  ([match-archive.md](match-archive.md)).

## `MatchController` (`engine/controller.ts`)

Framework-free and unit-tested with a fake client. It **serialises worker
calls and presents only already-resolved events.**

- `MatchState`: `status` (`idle | stepping | presenting | awaiting | complete`),
  `view`, `events`, `delivery` (the ball being shown), `error`, `speed`
  (0.5, 1, 2, 4 or "skip"), `paused`, `reducedMotion`, `summary`, `hash`
  (set at completion) and `highlight` (a wicket or milestone being shown;
  see [live-match.md](live-match.md)).
- `subscribe` / `getSnapshot` work with `useSyncExternalStore`. React is
  notified only at event boundaries, never every frame.
- `advance(command?)`: submit (if given) → `step()` → `view(perspective)`.
  It queues the step's events as a pending presentation, then `drain()`s
  them.
- `drain()`: non-delivery events apply immediately. At each `delivery` it
  resets the clock to `timeline.duration` and switches to `presenting`. With
  "skip" or reduced motion it finishes at once. The new view, score and
  status are committed only after the whole queue is presented. The next
  `step()` is requested only after presentation, and only if not paused and
  no highlight is showing (`schedule()` via a microtask). If the last
  presented ball has `ballMoments`, it sets `highlight` and a timer of
  `HIGHLIGHT_HOLD_MS / speed`. `dismissHighlight()`, `advance()`,
  `simulate()` and `dispose()` clear it.
- `frame(timestamp)` is called by the renderer's single
  `requestAnimationFrame`. It samples the `PlaybackClock` and finishes the
  ball when `t ≥ duration`. `suspend()` excludes time spent in a hidden tab.
- `skipCurrent`, `setSpeed`, `setPaused` and `setReducedMotion` change
  presentation only.
- `simulate("next" | "innings" | "end")`: batch mode. It skips the current
  ball, then `run(...)` without queuing animations, but keeps every event for
  the feed and shows a summary ("Simulated N deliveries. …").
  - "end" and "innings" explicitly submit the AI's choice for the human's
    pending decisions as they come up: its Impact Player swap first
    (`recommendedSubstitution`), then `recommended()`.
  - "innings" runs one delivery per call and stops on that innings'
    `innings_completed`.
  - It throws "The engine made no progress" if nothing happens.
- Errors are shown via `errorText` (`game/format.ts`). A rejected command is
  not consumed and reveals nothing about the opponent.
- Pure pass-throughs: `previewField`, `previewDelivery`, `autoField`,
  `fieldSpot`, `save`, `restore`.
- `dispose()` clears the listeners and disposes the worker session.

## Pure helpers (`src/game`, all unit-tested)

| Module | Provides |
|---|---|
| `timeline.ts` | `ballAt`, `fielderAt`, `batterAt`, `throwAt`: linear interpolation of engine timelines |
| `playback.ts` | `PlaybackClock` (presentation-only time; `reset`, `sample(ts, speed, paused)`, `finish`, `suspend`) |
| `format.ts` | `bowlingLabel` (mirrors `players.rs::bowling_label`), `resultText`, `errorText`, `overs`, `rate` |
| `config.ts` | `Setup`, `createConfig(catalog, setup)` (validates the seed as a non-negative safe integer and the lineups as 11 unique squad names), `randomSeed()` |
| `delivery-label.ts` | Labels from the **rules decision**. It never infers legality or dismissals from physics |
| `highlights.ts` | `ballMoments` (wicket, batting milestone every 50, five-wicket haul from the scorecard), `milestoneTitle` |
| `wicket.ts` | `dismissalTitle`, `dismissalLine` (scorecard notation, shared by the highlight banner and the scorecard) |
| `ground-geometry.ts`, `tracking.ts`, `bowling-plan.ts`, `dials.ts`, `field-book.ts`, `pitch-material.ts` | See the live-match, decision-panel and tracking pages |

## Invariants

Speed, skip, pause, reduced motion and batch mode must all end with the same
`stateHash()`. `determinism.test.ts` checks this with real wasm. See
[overview/invariants.md](../overview/invariants.md).
