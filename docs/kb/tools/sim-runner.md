---
id: tools.sim-runner
title: sim-runner CLI — play, batch, probe, learn
area: tools
kind: reference
summary: The native Rust CLI for playing commented matches, batch calibration statistics, probing bowling execution, and learning shot knowledge; flags, outputs and typical calibration workflow.
sources: [tools/sim-runner/src/main.rs, tools/sim-runner/src/ingest.rs, data/knowledge/shots.json]
related: [engine.shot-knowledge, overview.status, overview.workflows, engine.determinism]
updated: 2026-11-13
---

# `sim-runner` CLI (`tools/sim-runner`)

Run `cargo run --release -p sim-runner -- <command> [flags]`. Run
`source ~/.cargo/env` first if `cargo` is missing.

| Command | Purpose | Output |
|---|---|---|
| `play` (the default) | One AI-vs-AI IPL-style T20 | Ball-by-ball commentary and scorecards; the result ("X won by …" or "Match tied (super over not yet modelled)"); `--json FILE` writes the full event log |
| `batch` | Calibration over `--n` matches | Totals (mean and sd), wickets, 4s and 6s, dots, run rate by phase (1 powerplay 1–6, 2 middle 7–16, 3 death 17–20), dismissal mix and **dismissal stories**, contact mix (middled, edged, leading edge, gloved, missed), footwork shares and their dismissal rates (including how often the bowler saw early movement), technique flaws per innings, the conditions read, shot-by-length, **pace balls outside off** (share slogged, share of contacts hit to the leg side), economy by phase for pace and spin, chase wins and ties, caught/dropped chances, **wicketkeeping** (takes missed, byes, keeper catches held, stumpings per innings), and the physics block: release speed, mean swing and seam in cm, and **movement angles** (mean \|swing°\|, \|seam or turn°\| and \|curvature\| in 1/km, by pace/spin × phase) |
| `probe` | Bowling execution only (`--n` deliveries) | Execution accuracy and movement statistics |
| `learn` | Generates shot knowledge | Plays `--n` matches with `--explore` (uniform random shots; 40% of deliveries at a random length and line, see [shot knowledge](../engine/shot-knowledge.md)), cycling pitches flat/turner/green/bouncy and grounds chinnaswamy/wankhede/chepauk, and writes `data/knowledge/shots.json`. Then prints "Rebuild to embed the new table: cargo build --release" |
| `ingest` | Replays archived matches natively and verifies them | Reads `--dir` (default `exports/archive`, the files from `pnpm archive:fetch`). Matches from another `model_fingerprint` or API version are counted and skipped (replay them at that model's commit). Each other save is replayed command by command and must reach its `state_hash`. Prints verified/other/failed counts, results, and for each human decision kind how often it took the AI captain's recommendation. `--json FILE` writes NDJSON, one verified match per line: ids, build, teams, which side was human, result, `decisions: [{kind, followed}]` and every `DeliveryRecord`. Exits 1 if any save fails |

Every command plays RCB (`data/teams/rcb.json`) against MI (`mi.json`). `probe` bowls the RCB attack (Hazlewood, Bhuvneshwar, Shepherd, Suyash Sharma, Krunal Pandya).

**Flags:** `--seed N`, `--n N`, `--pitch flat|turner|green|bouncy`,
`--ground chinnaswamy|wankhede|chepauk` (default `chinnaswamy`), `--rules ipl|t20i`
(any preset, playable or not; default `ipl`), `--fixed-xi` (keep the catalog
XIs: no team sheets, no Impact Player — for A/B calibration), `--json FILE`,
`--data DIR` (the data folder), `--quiet`, `--explore`, `--dir DIR` (ingest),
`--short-ball` (`play` and `batch`).

**`--short-ball`** is the exploit probe for the plan that beat the AI in
human play (2026-11-13). In the second innings every pace ball is pitched
10 m at middle stump at full effort (`short_ball_plan`); spinners and both
fields stay AI. `batch` then prints a `short-ball plan:` block: balls,
runs/ball, outs/ball and balls per wicket, the same split by the chase's
required rate before the ball (<8, 8–11, 11–14, 14+), and the top
shot × rate rows. `learn`, `batch --short-ball` and `play --short-ball`
share `play_with`, a copy of `Match::play` whose bowling is a closure.

`batch` also prints Impact Player substitutions per match and how many the
chasing side made. `ingest` counts a `substitute` command as its own decision
kind, matching each command to the decision it answers.

## Typical uses

```sh
cargo run --release -p sim-runner -- play  --seed 7 --pitch turner
cargo run --release -p sim-runner -- play  --seed 7 --json /tmp/m.json   # byte-diff across commits to prove neutrality
cargo run --release -p sim-runner -- batch --n 300 --pitch flat         # calibration table in docs/engine.md
cargo run --release -p sim-runner -- batch --n 150                      # ~12 s, for one-change ablations
cargo run --release -p sim-runner -- batch --n 300 --short-ball         # how the AI copes with the short-ball plan
cargo run --release -p sim-runner -- probe --n 400
cargo run --release -p sim-runner -- learn --n 5000 && cargo build --release
cargo run --release -p sim-runner -- ingest --json /tmp/archive.ndjson   # after pnpm archive:fetch
```

A match takes about 70 ms natively. After calibration runs, update
[overview/status.md](../overview/status.md) and `docs/engine.md`.
