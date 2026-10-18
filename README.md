# cricket-sim

Cricket Tactics Simulator — a strategy-first cricket game built on a
physics-driven, ball-by-ball match engine. See `MASTER_SPEC.md` for the full
product specification and `docs/engine.md` for how the engine works.

```sh
cargo run --release -p sim-runner -- play --seed 7    # play an IPL-style T20 with commentary
cargo test --release
```

Layout:

- `engine/` — authoritative match engine (Rust crate `cts-engine`)
- `tools/sim-runner/` — CLI to play, inspect, calibrate and learn
- `data/` — squads, grounds, learned shot knowledge
- `docs/` — engineering documentation
