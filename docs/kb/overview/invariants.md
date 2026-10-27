---
id: overview.invariants
title: Invariants and hard rules
area: overview
kind: concept
summary: The non-negotiable rules — engine authority, determinism, hidden information, presentation neutrality, generated files — and how each is enforced.
sources: [AGENTS.md, docs/ui-handoff.md, engine/src/rng.rs, engine/src/math.rs, engine/src/session/mod.rs, apps/web/src/engine/determinism.test.ts]
related: [engine.determinism, api.saves, overview.workflows, api.session]
updated: 2026-10-27
---

# Invariants and hard rules

Breaking any rule on this page is a bug, even if every other test passes.

| # | Rule | Why | Enforced by |
|---|---|---|---|
| 1 | **Only the engine decides.** The UI never computes runs, wickets, legality, eligibility or outcomes. It asks the engine through `pending()` options, `previewField`, `previewDelivery` and typed command errors | One authority keeps the UI and simulation consistent and makes replays exact | Review; UI labels read engine values (for example, `delivery-label.ts` shows the rules decision and never infers legality) |
| 2 | **Determinism.** The same config, seed and commands produce the same match on every platform | Saves, replays, desync detection and reproducible bugs | Keyed RNG streams (`rng.rs`), `libm` transcendentals (`math.rs`), `serde_json` `float_roundtrip`, `same_seed_reproduces_the_match_exactly`, the web `determinism.test.ts` hash |
| 3 | **Presentation never changes outcomes.** Animation, speed, skip, reduced motion, previews and `autoField` must not affect results or `state_hash` | Players must not gain anything from watching or skipping | Previews and tracking draw no random numbers; tests across 0.5×/1×/2×/4×, skip and batch compare one final hash |
| 4 | **Presentation-only engine additions must not draw RNG or change `execute()`'s draw order** | Any extra draw shifts every later number in that stream | Byte-diff `sim-runner play --json` against the previous commit; check the seed-7 hash |
| 5 | **Hidden information.** A human sees only their side's pending decisions (`view({type:"team"})`). The opponent's orders for the coming ball are never shown. After a ball, the full record is fair game | Fair play and spec §13 | `views_hide_the_other_sides_decisions...` test; `previewDelivery` only for a human bowling side that is due to plan (`not_human_controlled` / `not_expected`) |
| 6 | **AI sees only what its role may see**: attributes and the scoreboard, never the pitch's hidden local state or future draws | The AI must be beatable for the same reasons humans are | Tactics read `ConditionsRead` (evidence-based), not `PitchSurface` cells |
| 7 | **Keyed RNG streams** are preserved. Each subsystem draws from `(seed, stream, key)` | A change in one stage does not reshuffle another | `rng.rs`; never reuse a `Stream` for a new purpose |
| 8 | **Do not change rules or simulation behaviour to make a UI test pass** | Tests must follow behaviour, not the reverse | AGENTS.md |
| 9 | **Never hand-edit `packages/engine/src/generated/`**; never edit `data/knowledge/shots.json` as part of UI work | Both are generated, and edits silently break the contract or the fingerprint | `pnpm engine:check-types`; `model_fingerprint()` |
| 10 | **Outcomes never come from tables.** No stage picks "runs" or "out" directly. Every wicket is the end of a physical sequence | Core product promise | Code review and design |
| 11 | **Match control and timeline interpolation stay independent of React** | Unit-testable and deterministic playback | `controller.ts` and `game/timeline.ts` are framework-free and tested |
| 12 | **Lifecycle:** dispose match sessions when leaving the page; terminate the worker when the app unmounts | Leaks of wasm sessions or workers | `GameProvider`, `MatchController.dispose` |
| 13 | **Offline:** nothing in gameplay requires the network after the page has loaded. No telemetry, credentials or remote fonts. The one remote call is the automatic upload of completed matches to the match archive, which queues offline and never blocks play (owner decision, 2026-10-27) | Offline gameplay requirement | e2e full match with the network disconnected, which then reconnects and checks the upload |
| 14 | **Dependencies:** pinned exact versions, released at least two weeks before use, kept small | Supply-chain safety and reproducibility | AGENTS.md, `docs/ui-handoff.md` |

## When you change engine behaviour

Behaviour changes (as opposed to presentation changes) are allowed, but they
cascade: re-learn the shot knowledge, rebuild, update pinned hashes and
results, and check the fingerprint. See [overview/workflows.md](workflows.md).
