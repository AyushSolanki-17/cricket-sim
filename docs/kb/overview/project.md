---
id: overview.project
title: Project overview
area: overview
kind: overview
summary: What Cricket Tactics Simulator is, who it is for, its scope today and its guiding principles.
sources: [MASTER_SPEC.md, README.md, AGENTS.md]
related: [engine.formats, overview.architecture, overview.decisions, overview.status, overview.repository-map]
updated: 2026-11-01
---

# Project overview

## What it is

**Cricket Tactics Simulator** (`cricket-sim`, engine crate `cts-engine`) is a
strategy-first cricket game. A human captains one side, or watches AI against AI.
A physics-driven engine simulates every ball. The player makes a captain's
decisions: toss, bowler, field, delivery plan, batting intent and batting
order. **Runs and wickets emerge from physics and player behaviour; they are
never rolled from outcome tables.** A wicket ends a causal chain. For
example, a misread variation takes the edge, the edge carries to a fielder and
the fielder holds the catch.

The product specification is `MASTER_SPEC.md` (2,354 lines). Sections 17
(UI/UX), 23 (presentation) and 26 (process) govern presentation work.

## Scope today

- **Format:** modular since 2026-11-01 ([formats](../engine/formats.md)):
  `MatchFormat` (T20, ODI, Test) plus competition presets. Only IPL-style T20
  (`Ruleset::ipl()`) is playable, with its post-toss team sheet and the
  Impact Player; a T20I preset exists but is disabled. ODI and Test are later.
- **Content:** three real IPL 2026 squads (`RCB`, `MI`, `CSK`) with 25
  players each, and their three home grounds (M. Chinnaswamy Stadium, Wankhede
  Stadium, M. A. Chidambaram Stadium). There are also four pitch presets (`flat`, `turner`, `green` and `bouncy`).
- **Play modes:** human vs AI and AI vs AI. The engine also supports
  human vs human (hot-seat), but no UI exists for it.
- **Runtime:** a Rust engine compiled to WebAssembly runs in a Web Worker
  inside a Next.js app. It is fully offline after the page loads, with no
  server.
- **Tooling:** the `sim-runner` CLI plays, batch-calibrates, probes bowling
  and learns shot knowledge.

## Guiding principles

1. **Physics first, no dice.** Each stage of a delivery is physical or
   behavioural. See [engine/delivery-pipeline.md](../engine/delivery-pipeline.md).
2. **Engine is the only authority.** The UI never computes legality, runs,
   eligibility or outcomes. See [overview/invariants.md](invariants.md).
3. **Determinism.** The same config, seed and commands produce the same match on
   every platform. See [engine/determinism.md](../engine/determinism.md).
4. **Explainability.** Every ball has a full record: the intent, the actual
   release, what the batter perceived, the shot, the contact, fielding,
   running and the rules decision. Commentary uses only recorded facts.
5. **Calibrate with mechanisms, not targets.** Scoring gaps are closed by adding
   cricket mechanisms, not by tuning toward runs-per-over targets. For example,
   batters who see a flat deck play more shots. Remaining gaps are reported as
   missing mechanisms. This is the owner's calibration philosophy (2026-10-19).
6. **Hidden information.** Players see only what their role may see. The
   pitch's hidden state, future random draws and the opponent's pending
   orders are never exposed.

## Owner context

- This is a personal project for now. Licensing, data provenance and
  real-competition IP concerns in the spec are deliberately out of scope
  (decided 2026-10-18).
- Real player ratings are authored simulation estimates, not official
  statistics.
- More than one agent works in this repository. Codex has built much of
  `apps/web` from `docs/ui-handoff.md`, and Claude works on the engine and
  sometimes the UI. Expect concurrent edits to `apps/web` and `docs`.

## Quick answers

- *Is there a server?* No. Everything runs in the browser, and the native CLI
  is for tooling.
- *Can a human choose the shot?* No, by design. Humans set intent
  (aggression, running, scoring area, elevation and footwork plan), and the
  batter picks the shot.
- *Which formats exist?* IPL-style T20 is playable, with the Impact Player
  ([impact-player](../engine/impact-player.md)); T20I exists but is
  disabled; ODI and Test are format stubs. There is no super over, DLS or DRS
  yet ([overview/status.md](status.md)).
