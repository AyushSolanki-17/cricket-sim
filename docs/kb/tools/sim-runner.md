---
id: tools.sim-runner
title: sim-runner CLI — play, batch, probe, learn, ingest, bench
area: tools
kind: reference
summary: The native Rust CLI for playing commented matches, batch calibration statistics, probing bowling execution, learning shot knowledge, replaying archived matches, and benchmarking the AI against the owner's recorded bowling; flags, outputs and typical calibration workflow.
sources: [tools/sim-runner/src/main.rs, tools/sim-runner/src/ingest.rs, tools/sim-runner/src/bench.rs, data/bench/human/, data/knowledge/shots.json]
related: [engine.shot-knowledge, overview.status, overview.workflows, engine.determinism]
updated: 2026-11-22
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
| `bench` | The AI's batting against the owner's own bowling | For each fixture in `--dir` (default `data/bench/human/`), plays `--n` seeds (default 200; 20 is enough to compare changes) twice: once with the human side bowling its recorded plans and fields, once AI v AI on the same config. Prints, per fixture and overall: the AI's mean total, wickets and balls, the other side's total, AI win rate, and for middled shots runs, boundary share and the share fielded by the bowler or keeper. Without `--quiet` it also prints the AI's shots (balls, runs/ball, outs/ball, split pace/spin) and its most common dismissals (shot, contact, how out, fielder, 15° direction bucket) |

Every command except `bench` plays RCB (`data/teams/rcb.json`) against MI (`mi.json`). `probe` bowls the RCB attack (Hazlewood, Bhuvneshwar, Shepherd, Suyash Sharma, Krunal Pandya).

**Flags:** `--seed N`, `--n N`, `--pitch flat|turner|green|bouncy`,
`--ground chinnaswamy|wankhede|chepauk` (default `chinnaswamy`), `--rules ipl|t20i`
(any preset, playable or not; default `ipl`), `--fixed-xi` (keep the catalog
XIs: no team sheets, no Impact Player — for A/B calibration), `--json FILE`,
`--data DIR` (the data folder), `--quiet`, `--explore`, `--dir DIR` (ingest, bench),
`--short-ball` (`play` and `batch`).

**`--short-ball`** is the exploit probe for the plan that beat the AI in
human play (2026-11-13). In the second innings every pace ball is pitched
10 m at middle stump at full effort (`short_ball_plan`); spinners and both
fields stay AI. `batch` then prints a `short-ball plan:` block: balls,
runs/ball, outs/ball and balls per wicket, the same split by the chase's
required rate before the ball (<8, 8–11, 11–14, 14+), and the top
shot × rate rows. `learn`, `batch --short-ball` and `play --short-ball`
share `play_with`, a copy of `Match::play` whose bowling is a closure.

**`bench` fixtures** (`data/bench/human/<match id prefix>.json`) are web
exports of human-v-AI matches cut down to `{label, config, human, toss_bat_first,
sheet, plans: [{over, bowler, orders}]}`. Each human `bowl` command is
paired, in order, with the export's delivery records of the AI's innings, so
every order carries the over and bowler it was given for. That keeps a
fixture usable after model changes, when replaying its commands would
diverge. In a bench match the human side's toss, team sheet and bowler for
each over follow the fixture where still legal (otherwise the AI captain's
recommendation). Each ball uses the human's order for that bowler nearest
that over, cycling through that over's balls; then any bowler of the same
kind (pace/spin). If the order is illegal now (usually the field under a
different phase restriction), it retries with the AI field and the human's
delivery, then falls back to the AI entirely ("balls with no usable human
plan"). The human side bats with the AI's recommended orders. Fixtures
(2026-11-22): six games from 1–20 Nov 2026 (MI v RCB ×2, MI v LSG, RCB v GT,
MI v CSK, MI v GT). The PBKS game was left out because its commands and
deliveries do not pair up.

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
cargo run --release -p sim-runner -- bench --n 20                        # ~10 s: AI batting v the owner's bowling
```

A match takes about 70 ms natively. After calibration runs, update
[overview/status.md](../overview/status.md) and `docs/engine.md`.
