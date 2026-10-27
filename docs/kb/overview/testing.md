---
id: overview.testing
title: Tests and verification
area: overview
kind: reference
summary: Every test suite (Rust unit/integration/session, engine package, web unit, Playwright e2e), what each covers, pinned values, and how to run them.
sources: [engine/tests/delivery_physics.rs, engine/tests/match_invariants.rs, engine/tests/technique.rs, engine/src/session/tests.rs, packages/engine/test/session.test.mjs, packages/engine/test/worker.test.mjs, apps/web/src/engine/determinism.test.ts, apps/web/e2e/match.spec.ts, apps/web/e2e/live-match.spec.ts, apps/web/e2e/bowling-plan.spec.ts, apps/web/playwright.config.ts, engine/tests/fixtures/model-guard.json, apps/web/src/game/match-export.test.ts]
related: [overview.workflows, overview.status, overview.invariants]
updated: 2026-10-27
---

# Tests and verification

## Rust (`cargo test --release`)

| Suite | Covers |
|---|---|
| Unit tests in modules (`rng`, `geometry`, `environment`, `ground`, `pitch`, `conditions`, `content`, `tactics`, `tracking`, …) | Stream independence and normal moments; polar and ground round trips; inner-circle shape; air density; oval geometry; patches only change their own area; a green top looks lively; evidence overrides the look; every catalog player bats and every non-keeper bowls; IPL squads are 25 players with valid default XIs; a keeper with a bowling spec is rejected; crafty bowlers follow away-swingers with the inswinger; swing and seam angles follow the chord (8 cm over 12 m ≈ 0.38°) and curvature does not depend on length |
| `engine/tests/delivery_physics.rs` | Release side follows arm and side of the wicket; left-arm over angles across a right-hander; spin turns the right way for each variety; a turner turns more than a flat deck; the outswinger swings away and the inswinger in; yorker skill shows in execution; overstepping bowlers bowl no-balls; a painted rough zone adds turn |
| `engine/tests/match_invariants.rs` | The same seed reproduces the match exactly; matches obey the laws and add up |
| `engine/tests/technique.rs` | A head that falls over gets trapped LBW; a wide gate is bowled through; a poor short-ball method fends; batters never play shots outside their game |
| `engine/src/session/tests.rs` | AI vs AI session equals the headless engine; a human taking every recommendation plays the AI's match; `step` bowls at most one ball; commands are validated; save/load round trip mid-match; tampered saves rejected; views hide the other side's decisions and timelines are sane; humans can change the batting order and set custom fields; **the bowler can be changed until the first ball of the over** (new `over_started`, no empty card left, refused after a ball, replayed from a save); every delivery is tracked release→stumps (with movement angles that agree in sign with the movement and stay small); delivery previews are pure and private; the AI field is previewed and then set (100+ balls, hash unchanged, human gets `null`); batting plans lean the batter without forcing every ball; **model guard**: the `tests/fixtures/model-guard.json` save replays under the current fingerprint (see [saves](../api/saves.md)) |

`cargo test` with the `ts` feature (via `gen-types.mjs`) also exports the
TypeScript bindings.

## Engine package (`pnpm engine:test`)

Includes the native/WASM parity check: the natively written
`engine/tests/fixtures/model-guard.json` must replay in WASM to its own hash.

`packages/engine/test/session.test.mjs` and `worker.test.mjs` run Node tests
against the real wasm: full matches, the worker protocol (including the
`catalog` request), `autoField`, previews, lineups and errors.

## Web unit (`pnpm web:check` → Vitest)

Pure modules each have a `*.test.ts`: `game/timeline` (ends, midpoints, gaps,
run legs, instant moves, throws), `playback`, `tracking` (projections, zones,
`splitAtStop`, `ballsOfOver`, `spellBalls`, `comparePlan`, `trackForHand`,
`keeperProjector`), `bowling-plan`, `dials`, `field-book`, `format`,
`ground-geometry` (camera turn and its inverse), `delivery-label`,
`highlights` (milestones cross each 50, hauls only on the credited fifth
wicket), `wicket` (dismissal notation),
`components/ground/draw-ground`, `components/panels/playing-xi`
(`placePlayer`, `inheritRole`), `engine/controller` (fake client: queued events,
rejection, pause/speed/skip, completion, disposal, the highlight hold
after a wicket, dismissal, none in batch) and
`engine/determinism.test.ts` (real wasm, human-vs-AI and AI-vs-AI, at every
speed, skip and batch → one hash),
`server/match-archive/archive-match.test.ts` (real wasm replay: stored then
duplicate, gzipped save round-trips; tampered hash, other fingerprint,
unfinished match, malformed envelopes and an unconfigured store are
rejected; the libSQL adapter on `:memory:`; `storeFromEnv` scheme selection)
`server/match-archive/read-archive.test.ts` (paging by cursor with a tied timestamp, model filter and gzipped save, on both the memory and libSQL stores; bad limits and cursors; `hasReadToken`) and `storage/match-outbox.test.ts` (dedupe and limit, settled vs retried
statuses, network failure keeps the queue, a flush after an empty flush
still sends).

**Pinned:** `determinism.test.ts` expects the hash `d390c3d565ccc9b4` for
seed 7.

## Playwright e2e (`pnpm web:test:e2e`, Chromium, `testDir: ./e2e`)

| Spec | Tests |
|---|---|
| `match.spec.ts` | A real worker completes a deterministic AI match (`/debug`, repeated hash; the wasm is matched by path because its URL carries `?v=<hash>`); squads show rating bars, the opponent list excludes your team (picking it swaps the sides) and an invalid seed shows inline on the match step; XI problems show as a toast on the XI page (MI + de Kock = 5 overseas, Continue stays; dropping Will Jacks fixes it); an XI of 10 toasts on Continue; the playing XI screen sets the XI and order by drag and drop; captain and keeper are set from the right-click and ⋯ menu and pass to a reserve swapped in; a human can accept every decision through to the result (network disconnected; the finished match waits in the archive outbox, and reconnecting gets a 201 and empties it); setup fits a tablet; pitch preparation changes the engine profile and conditions are visible; a human toss winner can choose bat or bowl; failed WASM loading shows a recoverable error |
| `live-match.spec.ts` | Simulate innings stops after the innings; AI playback pauses, resumes, skips, then batch (pins the first ball "Lofted drive" with 2 at 2/0, "Mumbai Indians won 5 wickets (5 balls left)" and hash `d390c3d565ccc9b4`); reduced motion renders static trajectories (45 s wait, since highlights hold play); a wicket raises the highlight banner and Esc dismisses it; a tablet fit with an accessible fielder list (opens the *11 fielders* chip; 11 entries including wicketkeeper and bowler) |
| `bowling-plan.spec.ts` | A human bowls from named targets with a live path and tracking (no tabs; quick-plan menu; full window, focus a ball, nudge, compare, over replay, keeper's view); a field the captain moves is saved and returns for the same bowler and batter; **a whole ball is planned on one screen at 1366×657** (XI Continue and the brush panel in view, every bowling control fully in the viewport, no page or board overflow) |
| `e2e/toss.ts` | `callToss(page, call)` helper for the toss ceremony that opens every human match |

Run against dev (:3000) and production (`pnpm web:build`, `start --port 3001`,
`PLAYWRIGHT_BASE_URL=http://localhost:3001`). Production needs
`MATCH_ARCHIVE_URL` (for example `file:/tmp/e2e.db`), or the archive answers
503 and the offline full-match test times out waiting for its 201.

## When you add a feature

Add the narrowest test that proves the behaviour (Rust test for engine
behaviour, Vitest for pure TS, Playwright for flows). Record what you ran in
`docs/ui-development.md` (UI) and update this page and
[status.md](status.md) if counts or known failures change.
