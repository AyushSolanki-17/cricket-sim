---
id: web.analysis-saves-exports
title: Scorecards and analysis, browser saves, match exports
area: web
kind: feature
summary: The analysis dialog (batting/bowling cards, FoW, wagon wheel, pitch map, ball inspector), localStorage autosave/resume of SavedMatch, the field book key, and compact gzipped completed-match JSON exports via the File System Access API with replay verification.
sources: [apps/web/src/components/match/match-analysis.tsx, apps/web/src/storage/matches.ts, apps/web/src/storage/exports.ts, apps/web/src/components/match/match-export-button.tsx, apps/web/src/game/match-export.ts, apps/web/src/game/match-export.test.ts, apps/web/src/components/game-provider.tsx]
related: [api.saves, web.architecture, web.ball-tracking, engine.records-commentary, web.match-archive]
updated: 2026-11-13
---

# Scorecards and analysis, browser saves, match exports

## Analysis (`match-analysis.tsx`, `MatchAnalysis`)

A dialog titled "Scorecards & ball analysis". It renders **on demand**,
because rendering it on every delivery caused a reduced-motion timeout in
e2e.

- **Innings tabs** (`role="tablist"`, arrow keys move between them), one
  pill per innings with short name, score and overs. The latest innings is
  shown until the user picks one. The header gives the team, the score,
  overs of the ruleset's total, run rate (hidden before the first ball) and
  the target in a chase.
- **Batting card:** batter and dismissal, R, B, 4s, 6s, SR, in
  `innings.order`, for **batters with a `BatterCard` only** (they have come
  to the crease). Unbeaten batters get `*` and "not out"; while the innings
  is live the striker and non-striker show "batting" instead. Everyone else
  in the order is listed once under **Did not bat** (complete innings) or
  **Yet to bat** (live innings), never as "not out" with zeroes. The
  Impact Player is marked **↑ IP** and the player they replaced **↓** on
  batting, bowling and did-not-bat lists (`substitutionRole`); names
  resolve through the bench (`findPlayer`). Overs use the ruleset's balls
  per over. Dismissals use `game/wicket.ts::dismissalLine`
  ("c Fielder b Bowler", "lbw b Bowler", "c & b Bowler"), the same notation
  as the live highlight banner.
- **Extras** as one row ("Extras N (wd, nb, b, lb[, pen])") and a **Total**
  row with overs and run rate.
- **Fall of wickets** as chips (`runs-wickets batter, overs ov`).
- **Bowling card:** O, M, R, W, Econ, 0s, Wd, NB (from `BowlerCard`); the
  current bowler is tagged "bowling" while the innings is live; "No overs
  bowled yet" before the first over.
- Tables scroll horizontally inside their block on narrow screens, use
  tabular figures and at least 12 px text.
- **Wagon wheel** (`hit.region_angle`, `distance`) and **pitch map**
  (`flight.pitched_at`, `pitched_line`) over all recorded deliveries.
- **Ball inspector:** pick any recorded delivery (`I{innings} {over}.{ball}`)
  to see the complete engine record and its tracking.
- All values come from `view.innings` and the records. The engine guarantees
  that the cards add up.

**Open (M4):** per-player filters, separate maps per batting hand,
worm/Manhattan over charts.

## Browser saves (`storage/matches.ts`)

| Key | Value |
|---|---|
| `cricket-sim.active-match.v1` | `StoredMatch { id, saved: SavedMatch, savedAt }`. Only the single active match is kept |
| `cricket-sim.field-book.v1` | `{ matchId, book }`. Another match's book reads as empty |
| `cricket-sim.match-outbox.v1` | Completed matches waiting for the archive upload ([match-archive.md](match-archive.md)) |

- Every access is wrapped in try/catch. Disabled or full storage leaves the
  in-memory match playable.
- Autosave runs after each presented ball (`GameProvider.watchAutosave`).
- **Resume** from the setup card or by reloading `/match/<id>`:
  `engine.load(saved)` replays and validates, then the controller's
  `restore()` returns to the current view and pending decision.
- **Not restored:** historic events, playback tracks, commentary and bowler
  history marks. The save holds commands and state, not event history.
- Error UX per the handoff: `incompatible_version` means "older engine,
  start fresh"; `replay_diverged` means "corrupt".
- Import of a save file is not implemented.

## Completed-match exports (`match-export-button.tsx`, `storage/exports.ts`)

**Uncommitted as of 2026-10-21, and not validated in a browser.**

- After the match, the export button writes JSON containing the engine's
  `SavedMatch` (config, commands and final hash), the result, teams, venue,
  toss, scorecards and **all presented engine events**, including every
  delivery's record, tracking summary and commentary.
- **Schema v2 (2026-10-24), built in `game/match-export.ts`:**
  - Leaves out `delivery.timeline` and `delivery.tracking.{actual,intended}.path`,
    which are animation data. The export lists them in `omitted`.
    Replaying `config` + `commands` under the same `model_fingerprint`
    regenerates them exactly.
  - Writes compact JSON (no indentation). Non-integer numbers are rounded to
    `number_decimals` = 4 places (0.1 mm for metres). Integers (ids, runs,
    seq) are untouched.
  - Gzips with the native `CompressionStream` and writes `.json.gz`. Browsers
    without it get plain `.json`.
  - Measured on a 224-delivery match: v1 was 14.56 MB, v2 is 0.97 MB of JSON
    and 0.12 MB gzipped. The scorecards still reconcile with the deliveries.
  - `build: { app, wasm }` records the web build and the engine wasm hash
    (`game/build-info.ts`, shared with archive uploads; see [architecture](architecture.md)). With `engine.model_fingerprint`,
    this ties every export to the exact code that produced it.
  - v1 exports (`export_schema_version: 1`) were pretty-printed and kept
    everything.
- File name: `match-<match-id>-<local-timestamp>.json.gz` (or `.json`), written into the
  workspace `exports/` folder chosen through `showDirectoryPicker` (File
  System Access API, read-write permission). The directory handle is
  remembered in IndexedDB (database `cricket-sim-export-settings`, store
  `directories`, key `match-exports`). The picker or permission request
  starts before the first await so the user gesture is preserved.
- If the in-memory events are missing (a restored match), the export
  **replays the saved commands** in a fresh session and checks that the
  final state hash matches before writing ("The saved match replay did not
  reproduce its final hash" otherwise).
- Browsers without the API **download** the same file instead. The return
  value of `writeMatchExport` is `"exports" | "download"`.

The untracked `match-analysis-*.json/.md`, `match-commentary-*.txt` and
`match-delivery-analysis-*.csv` files in the repository root are ad-hoc
analysis artefacts of one match, not product output.
