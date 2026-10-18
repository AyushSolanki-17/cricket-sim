# cricket-sim

Cricket Tactics Simulator — a strategy-first cricket game built on a
physics-driven, ball-by-ball match engine. See `MASTER_SPEC.md` for the full
product specification.

- `docs/engine.md` — how the simulation works (physics, batting, fielding, calibration)
- `docs/api.md` — the game API: playing a match from a UI, events, timelines, saves, Next.js setup
- `docs/ui-development.md` — web UI milestone scope, architecture and validation

Layout:

- `engine/` — authoritative match engine and game API (Rust crate `cts-engine`)
- `bindings/wasm/` — WebAssembly binding of the game API
- `packages/engine/` — `@cricket-sim/engine`: typed TypeScript clients (main thread and Web Worker)
- `apps/web/` — Next.js app: match setup, animated live ground, playback controls and engine lab
- `tools/sim-runner/` — CLI to play, inspect, calibrate and learn
- `data/` — squads, grounds, learned shot knowledge

```sh
cargo run --release -p sim-runner -- play --seed 7   # an IPL-style T20 with commentary
cargo test --release                                  # engine
pnpm install && pnpm engine:build && pnpm engine:test # wasm + TypeScript package
pnpm web:dev                                           # http://localhost:3000
pnpm web:build                                         # production build, including engine
pnpm web:check                                         # lint, types and web unit tests
```

See `apps/web/README.md` for browser testing and production preview commands.
The UI implements M0–M2 from `docs/ui-handoff.md`: setup, toss and the animated
live match. Custom tactics, analysis and persistent saves follow in M3–M6.
