---
id: overview.architecture
title: System architecture
area: overview
kind: overview
summary: The four layers (Rust engine → wasm binding → TS package → Next.js app), what each owns, and how a ball flows through them.
sources: [Cargo.toml, pnpm-workspace.yaml, package.json, engine/src/lib.rs, bindings/wasm/src/lib.rs, packages/engine/src/index.ts, apps/web/src/engine/controller.ts]
related: [overview.repository-map, api.session, api.wasm-ts-package, web.architecture, engine.delivery-pipeline, overview.invariants]
updated: 2026-10-21
---

# System architecture

## What it is

The system has four layers. Each layer owns one concern and talks only to
the layer next to it.

```
engine/            Rust crate cts-engine     simulation, rules, AI, legal options, the game API (session::MatchSession)
bindings/wasm/     Rust crate cts-wasm       thin wasm-bindgen wrapper: plain JS objects in/out
packages/engine/   @cricket-sim/engine       TS types generated from Rust; MatchClient (main thread), EngineWorker/WorkerMatchClient (worker)
apps/web/          @cricket-sim/web          Next.js 16 / React 19 presentation, playback, storage
tools/sim-runner/  Rust binary               CLI: play, batch calibration, probe, learn shot knowledge
data/              JSON                      squads, grounds, learned shot knowledge (embedded at compile time)
```

Workspaces: Cargo (`engine`, `bindings/wasm`, `tools/sim-runner`) and pnpm
(`packages/*`, `apps/*`).

## Ownership

| Layer | Owns | Must not |
|---|---|---|
| `engine/` | Physics, rules, legal options, AI advisors, outcomes, event records, timelines, tracking and the session API | Know about the UI |
| `bindings/wasm/` | Serialising the session API to JS (`serde-wasm-bindgen`) | Contain logic |
| `packages/engine/` | Typed clients, worker protocol and generated contract types | Hand-edit `src/generated/` |
| `apps/web/` | Presentation, animation, playback clock, local storage and exports | Compute legality, runs, outcomes or eligibility, or duplicate game logic |

## How a ball flows

1. The UI's `MatchController` (`apps/web/src/engine/controller.ts`) calls
   `step()` on a `WorkerMatchClient`.
2. The call is posted to the Web Worker (`packages/engine/src/worker.ts`).
   The worker holds the wasm `Session` objects.
3. `cts-wasm::Session::step` calls `MatchSession::step`
   (`engine/src/session/mod.rs`). It makes every AI decision that is due
   and resolves **at most one ball** through `Match::deliver`, which calls
   `sim::delivery::resolve_delivery`.
4. The engine returns a `Step { events, waiting, complete }`. A `delivery`
   event carries `record`, `timeline`, `tracking`, `commentary` and `score`.
5. The controller queues the events and animates each delivery from its
   `timeline` on a presentation clock. Only after that does it commit the
   score and view and request the next step.
6. Human decisions in `waiting` are answered with `submit(command)`. Bowling and
   batting orders are held until both sides have answered, so neither side sees
   the other's plan.

## Key contracts

- The **session API** ([api/session-api.md](../api/session-api.md)) is the
  only way to play a match. `sim::Match` exposes transitions and `ai_*`
  advisors that both the AI and the session use, so a human taking every
  recommendation plays exactly the AI's match (this is tested).
- **Types** are generated from Rust by `ts-rs` into
  `packages/engine/src/generated/` and committed.
  `pnpm engine:check-types` detects drift.
- **Determinism and saves** use event sourcing: a save is the config plus the
  commands. See [api/saves.md](../api/saves.md).

## Decisions

- **Rust for the engine** (2026-10-18), chosen over C++ and all-TypeScript.
  The reasons were deterministic numerics, performance, and one codebase for
  the native CLI and the browser.
- **WASM in a Web Worker.** Simulation never blocks rendering, and the main
  thread never loads the engine (the catalog is also read through the
  worker).
- **No Tauri.** The repository's frontend is the Next.js app only.

## Quick answers

- *Where does the "auto" choice come from?* From `recommended` on each
  decision. The engine computes it with the same `Match::ai_*` advisor the AI
  uses.
- *Can I add logic in TypeScript to work around an engine gap?* No. Add it to
  the Rust API, regenerate the types, and note it. See
  [overview/workflows.md](workflows.md).
