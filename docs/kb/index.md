# Knowledge base index

Start here. Each page covers one topic and has frontmatter (`id`,
`summary`, `sources`, `related`). The machine-readable catalog is
[kb.json](kb.json). Format and maintenance rules are in
[README.md](README.md).

**Finding the right page:** search `kb.json` for a source path you are
about to change (`"sources"`), or for a concept in `summary`. Pages answer
"what, how, why, and what else must change".

## Overview

- [Project overview](overview/project.md): what the game is, scope, principles, owner context
- [System architecture](overview/architecture.md): four layers, ownership, how a ball flows
- [Repository map](overview/repository-map.md): every directory and file → KB page
- [Invariants and hard rules](overview/invariants.md): engine authority, determinism, hidden info, generated files
- [Coordinate frames](overview/coordinates.md): world, ground, batter-polar and delivery frames; pitch constants
- [Build, test and change workflows](overview/workflows.md): commands, and the follow-on steps for each kind of change
- [Tests and verification](overview/testing.md): every suite, pinned values, how to run
- [Decision log](overview/decisions.md): product, architecture, engine and UI decisions, with the reasons
- [Status, calibration and gaps](overview/status.md): milestones, calibration vs IPL, known gaps and failures
- [Glossary](overview/glossary.md): cricket and engine terms → code identifiers

## Engine (`engine/`, crate `cts-engine`)

- [The causal chain of one delivery](engine/delivery-pipeline.md): the 15 stages, modules and RNG streams
- [Determinism and keyed randomness](engine/determinism.md): streams, libm, reproducibility
- [Ball physics](engine/physics.md): drag, Magnus, swing and reverse, bounce, hit ball
- [Pitch profile, patches and wear](engine/pitch.md): presets, surface formulas, wear grid, painted patches
- [Ball condition, weather and grounds](engine/ball-weather-ground.md): ball ageing, weather defaults, boundary geometry
- [Bowling](engine/bowling.md): intent, families, length and line bands, menu, execution error
- [Players and content](engine/players-content.md): attributes, archetypes, heights, part-timers, XI validation
- [Batting](engine/batting.md): perception, footwork, shot decision, contact, technique
- [Learned shot knowledge](engine/shot-knowledge.md): the learned table, shrinkage, learn workflow, fingerprint
- [Reading the conditions](engine/conditions-read.md): evidence-based beliefs about swing, seam and turn
- [Fields, fielding and running](engine/fielding-running.md): positions, legality, interception race, run-outs
- [Rules and adjudication](engine/rules.md): IPL ruleset, facts → no-balls, wides, extras, dismissals
- [Match formats and presets](engine/formats.md): MatchFormat (T20/ODI/Test), playing-condition presets (IPL playable, T20I disabled), how a preset becomes playable
- [Team sheets and the Impact Player](engine/impact-player.md): XI + substitutes after the toss (IPL), substitution windows and rules, the interrupted over, AI selection
- [AI captain](engine/tactics-ai.md): toss, bowler choice, fields, delivery plans, batting intent
- [Match state machine](engine/match-state.md): `sim::Match` transitions, spells, fatigue, results
- [Records, commentary, scorecards](engine/records-commentary.md): `DeliveryRecord` fields, dismissal stories
- [Timelines, tracking, previews](engine/timeline-tracking.md): animation data, actual and intended tracks, plan warnings

## API

- [Game API (MatchSession)](api/session-api.md): config, loop, decisions, commands, events, views, errors
- [Saves and the state hash](api/saves.md): event-sourced saves, load and verify, fingerprint
- [WASM binding and TS package](api/wasm-ts-package.md): exports, worker protocol, generated types, wasm loading

## Web app (`apps/web/`)

- [Web architecture](web/architecture.md): routes, GameProvider, MatchController, playback clock
- [Match setup](web/match-setup.md): match → playing XI → pitch preparation; toss ceremony
- [Live match desk](web/live-match.md): ground renderer, camera, field on ground, playback, scoreboard, feed
- [Decision panels](web/decision-panels.md): bowling plan, dials, length and line, field book, batting intent
- [Ball tracking UI](web/ball-tracking.md): views, layers, over replay, LBW review, comparisons
- [Analysis, saves, exports](web/analysis-saves-exports.md): scorecards, localStorage resume, JSON exports
- [Match archive](web/match-archive.md): automatic upload of completed saves, server replay check, database-agnostic store (Turso/libSQL)
- [Visual design](web/visual-design.md): dark and light themes and their switch, light-dark() colour tokens, font stacks, step tracker

## Tools and data

- [sim-runner CLI](tools/sim-runner.md): play, batch, probe, learn
- [Data files](data/content-files.md): teams (incl. IPL 2026 squads), grounds, shots.json

## AI and ML research (`ml/`)

- [AI and ML opportunities](ml/opportunities.md): research backlog (win probability, learned shot policy, search/RL captain, opponent modelling) and the constraints any model must respect; nothing built yet
