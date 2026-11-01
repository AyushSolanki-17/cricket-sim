---
id: overview.decisions
title: Decision log
area: overview
kind: decisions
summary: Chronological log of every significant product, architecture, engine and UI decision with its rationale and alternatives.
sources: [MASTER_SPEC.md, docs/engine.md, docs/api.md, docs/ui-handoff.md, docs/ui-development.md]
related: [overview.project, overview.architecture, overview.invariants, overview.status]
updated: 2026-10-27
---

# Decision log

Append new decisions at the bottom of the relevant section. Each entry lists
the date, the decision, the rationale and the alternatives rejected. If a
later decision replaces an entry, mark the entry *Superseded by …* instead
of deleting it.

## Product

| Date | Decision | Why / alternatives |
|---|---|---|
| 2026-10-18 | IPL-style T20 first; ODI and Test later | Shortest format to validate the engine; IPL rules are well defined |
| 2026-10-18 | Physics-first: arm, over/around, crease, release geometry, line/length, swing/seam/spin and bounce produce outcomes | Strategy must matter causally; outcome tables (the alternative) cannot explain wickets |
| 2026-10-18 | Personal project: ignore the licensing, provenance and real-IP sections of the spec | Owner's call; real IPL 2026 squads were later added with authored estimate ratings |
| 2026-10-18 | Humans set batting intent; the batter AI chooses the shot | Spec design, not a gap. Shot choice is a skill of the simulated player |
| 2026-10-24 | Grounds carry real end names (`end_a`, `end_b`, optional) shown on the ground, live pitch card and pitch preparation; end A is the pavilion end | Owner's request. Optional fields with an "End A"/"End B" fallback keep old saves loading. Rejected: renaming the engine's `End::A`/`End::B` (the end frame is geometry, not presentation) and putting names in the state hash (they never affect outcomes) |
| 2026-10-24 | Remove the fictional teams (MAR, DEC) and grounds (Harbour Oval, Garden Park). Ship RCB, MI and CSK with their home grounds Chinnaswamy, Wankhede and Chepauk, using radii taken from press pitch reports | Owner's request. Real venues give each ground its own character: small and fast Chinnaswamy, the largest ground Chepauk. No official dimensions exist, so the radii are rounded from reports, and the four-radius model cannot show short pockets. Keeping the fictional content as a fallback was rejected. `shots.json` was not re-learned |
| 2026-10-19 | Calibrate with mechanisms, not run-rate targets | Owner's philosophy: e.g. "batter realises the deck is flat → plays more shots". Gaps are reported as missing mechanisms |

## Architecture

| Date | Decision | Why / alternatives |
|---|---|---|
| 2026-10-18 | Engine in **Rust** | Over C++ (safety, tooling) and all-TypeScript (deterministic numerics, speed, one engine for the CLI and the browser) |
| 2026-10-18 | Frontend is a **Next.js app** in `apps/web`; no Tauri | Owner's direction |
| 2026-10-18 | `MatchSession` is the only game API; `sim::Match` exposes transitions and `ai_*` advisors used by both the AI and humans | Humans and the AI drive the same code path; "recommended" is exactly the AI's choice |
| 2026-10-18 | Event-sourced saves: config + accepted commands + `state_hash` | Tiny saves; exact replay; desync detection for a future online mode |
| 2026-10-18 | `model_fingerprint()` = `MODEL_VERSION` + hash of `shots.json`; saves from another fingerprint are rejected | Refusing a save is better than replaying it inaccurately |
| 2026-10-18 | TS types are generated from Rust with `ts-rs` and committed | Contract changes show up in review; `check:types` catches drift |
| 2026-10-18 | Engine runs in a **Web Worker**; the catalog is read through a worker `catalog` message | The main thread never loads wasm; simulation never blocks rendering |
| 2026-10-18 | Enums are internally tagged with `type`, fields are `snake_case`; errors are typed objects, never strings | One wire format in process, across the worker and over a network |
| 2026-10-18 | `step()` resolves **at most one ball** | AI-vs-AI can be animated ball by ball; `run(n)` batches |
| 2026-10-27 | **Match archive:** every completed match's `SavedMatch` is uploaded automatically (localStorage outbox → `POST /api/matches`), with no consent prompt; nothing identifying is sent (no account or install id) | Owner wants to learn from real play, and only engine data is collected. The save alone regenerates the match by replay. Rejected: an opt-in toggle or off-by-default sharing (owner), uploading the v2 export (about 14× larger and regenerable), an install id (unneeded; `match_id/state_hash` deduplicates). Invariant 13 amended: gameplay stays offline |
| 2026-10-27 | Archive storage is **Turso (libSQL)** behind a `MatchArchiveStore` interface; the adapter is picked from the `MATCH_ARCHIVE_URL` scheme; archive rules (`archiveMatch`) depend only on interfaces | Free tier fits (5 GB ≈ 500k matches), SQLite semantics, reachable from Vercel functions. Owner asked for database-agnostic code with business logic separate from the database. Rejected: Neon Postgres (owner: cost), a SQLite file on Vercel (temporary disks), Cloudflare D1 (Workers-first), an ORM (one table does not need one) |
| 2026-10-27 | **Reading the archive:** a token-protected `GET /api/matches` pages gzipped saves through `MatchArchiveStore.list`; `pnpm archive:fetch` writes one JSON file per match; `sim-runner ingest` replays them natively | Keeps every database detail behind the store interface (no DB driver in Rust or in the script) and lets native tools use the archive now that native and WASM agree. Rejected: reading Turso directly from Rust (a database dependency in the engine tools, and tied to one database), an unauthenticated read route, NDJSON downloads (one file per match makes fetching incremental) |
| 2026-10-27 | Fielder positions return as a collapsed *N fielders* chip beside *Key* | The canvas is one image, so screen-reader users had no list of fielders after it was removed; the failing e2e test was right. Rejected: deleting the test (drops the accessibility check), the old full-width footer list (covered by the Boundaries switch on the stage) |
| 2026-10-27 | The server **replays each upload in the browser's WASM** before storing it; only completed saves under the server's `model_fingerprint` are accepted | Stores only data the engine reproduces, which rejects corrupt or fabricated saves without duplicating game logic. Rejected: trusting the client, and native replay (native and WASM hashes differed in the last float bits until physics-0.4) |

## Engine

| Date | Decision | Why / alternatives |
|---|---|---|
| 2026-10-18 | Keyed RNG streams (xoshiro256++ via SplitMix64), one `Stream` per subsystem, keyed by innings/ball | A new draw in one stage never shifts others; a ball can be re-simulated alone |
| 2026-10-18 | All transcendentals through pure-Rust `libm` | Bit-identical results across platforms |
| 2026-10-27 | Native/WASM parity enforced: the remaining std float calls go through `math.rs` (`sq` for squares), clippy `disallowed-methods` denies the std versions in engine code, and a package test replays the native model guard in WASM; `MODEL_VERSION` → `physics-0.4` | Native and WASM hashes had diverged by last-bit float differences, which broke native verification of browser saves. Rejected: verifying in WASM only (native tools would stay unable to replay archive data), a source-grep test (clippy resolves methods by type), and comparing with a tolerance (hashes must be exact) |
| 2026-10-18 | Batters use **learned shot knowledge** (`sim-runner learn`), not hand-tuned run values | Expectations stay consistent with the physics automatically |
| 2026-10-23 | Ball tracking reports movement as broadcast-style angles (`swing_deg`: chord from release to bounce; `deviation_deg`: bounce to stumps against the pre-bounce line) plus plan-view curvature, alongside the metre values. The angles live on `BallTrack` only, not on `DeliveryRecord` | Viewers know swing and seam in degrees (Hawk-Eye/CricViz), and curvature does not depend on length, so it gives a fair comparison between balls. Kept out of the record so the state hash and saves do not change. Rejected: an angle to the tangent at bounce (twice the chord angle; analysts use the chord), the seam angle from bounce velocities alone (it disagrees with the cm deviation at the stumps), and the 0.0077 "swing coefficient" (its units are not published) |
| 2026-10-23 | The conditions read uses angles as evidence: swing over a standard 12 m flight (from the curvature), and seam or turn as the deviation angle. Commentary quotes movement in degrees with cm | Metres are length-biased (a full ball swings more cm, and a short ball deviates more cm at the stumps, for the same physics), so captains misread the conditions when a bowler changed length. The constants were converted with measured ratios so the share of each read carries over. Rejected: raw chord degrees (still length-biased), and keeping metres (not what analysts measure) |
| 2026-10-23 | Conventional swing gain 0.24 → 0.30; `MODEL_VERSION` physics-0.2; shot knowledge re-learned | Mehta's new-ball side-force coefficient is about 0.3, and the engine's swing was 3–5× below published degrees. Rejected for now: widening the seam-up ball's natural seam angle and bowling more swingers in the powerplay. They are tuning and tactics changes, and they need a white-ball target, which no public source gives |
| 2026-10-18 | The batter's *believed* ball is re-simulated separately from the true ball | Misreads (googly, slower ball) and late surprises (seam, uneven bounce) create edges naturally |
| 2026-10-18 | Ball tracking: every delivery carries `actual` and `intended` tracks; intended reuses `execute()`'s aim (`Release.planned`) | A separate aim solve per ball made matches 43% slower; reusing the aim is outcome-neutral (verified by byte-diff) |
| 2026-10-18 | `preview_delivery` flies a no-error plan; pure (about 0.1 ms in wasm) | Planning, replay and LBW projection all come from one model |
| 2026-10-18 | `auto_field` is read-only; shows an AI side's field before the ball | Field is visible before each ball without changing the hash |
| 2026-10-19 | Technique layer (`BattingTechnique`, `BowlingTechnique`) separate from skill ratings: ratings = precision, technique = what the body does | Gives batters distinctive weaknesses (gate, falling over, short ball, backlift) that bowlers can target |
| 2026-10-19 | Footwork is committed before the shot; shots are limited to what the feet allow | Good length works because it sits on the front/back boundary |
| 2026-10-19 | Conditions are read from the look of the pitch + observed movement (`ConditionsRead`); knowledge has a liveliness dimension | Batters trust shots on a flat deck and not on a green top, through behaviour |
| 2026-10-19 | Bowlers react to early batter movement; PP captains scout hitting arcs | Counter-play from the fielding side |
| 2026-10-19 | Heights by role; release height from shoulder (78%) + arm (44%) geometry | Player height matters for bouncers, beamers and the release point |
| 2026-10-19 | Pitch patches (`PitchPatch`) blended at impact by distance | Pitch preparation materially changes ball behaviour |
| — | Every non-keeper has a bowling profile (part-time medium if unauthored); the keeper can never bowl; a roster giving the keeper a bowling profile is rejected | Simple eligibility rules; IPL squads include part-timers |
| — | Batting plans (area, elevation, feet) are *leans*, never forced shots | Keeps the batter's judgement and the risk of forcing |
| — | AI captain changes the field between balls only when something happens, naming each change in the field name | Explainable, visible captaincy |

## UI

| Date | Decision | Why / alternatives |
|---|---|---|
| 2026-10-18 | Clean tactical-board look (handoff default); local system fonts; native CSS; no UI kit | Small, offline, accessible |
| 2026-10-18 | Ratings shown as bars (owner's choice); BAT = bat control, BWL = accuracy, FLD = catching; the XI screen shows the catalog's authored tiers, all on the 0–100 scale (2026-10-21 fix: it had used 1–5) | Real engine skills, not invented composites |
| 2026-10-18 | Next.js 16.3.8, React 19.3.0 pinned; **webpack** in dev and production; WASM copied to `public/` | Consistent worker bundling; stable wasm URL |
| 2026-10-18 | Captain's-language bowling controls (named lengths and lines from `options.menu`, no metres hard-coded); no free "place a marker" targeting | Owner's direction: modern and cricket-literate |
| 2026-10-18 | Ball tracking in SVG with a hand-written projection; no 3-D library | Small, fast, reduced-motion friendly |
| 2026-10-18 | Toss: the player calls heads/tails, but the engine's seeded winner is authoritative and the coin face is aligned to it | The API exposes no coin face; the call cannot change the hash |
| 2026-10-18 | Light palette by default | — (superseded 2026-10-22) |
| 2026-10-22 | Dark navy "night match" theme with colour tokens, system display/body/mono font stacks, and a setup step tracker; playing surfaces (turf, pitch, sky, tracking) keep natural colours | Owner asked for a blue, modern, engaging look. Rejected: a light blue palette (it looks like a generic SaaS app), Google Fonts (network, third party), a font package (dependency), recolouring the ground blue (it no longer reads as a cricket field). See [visual design](../web/visual-design.md) |
| 2026-10-23 | Light "day" theme plus a light/dark/system switch (dark default); tokens are `light-dark(day, night)` and `color-scheme` follows `data-theme`; the choice is saved in localStorage and applied by an inline `<head>` script before first paint | Owner asked for a light option. Rejected: duplicated token blocks (they drift), a cookie (it makes the root layout dynamic), a useEffect theme (it flashes), and a light ground (its labels and legend are drawn for the dark stadium) |
| 2026-10-23 | Themed dropdowns (`appearance: base-select` where supported, with a native fallback) and checkboxes; native sliders kept with `accent-color` | Native OS controls clashed with the theme. Rejected: a custom JS listbox (needs keyboard and screen-reader work that native `select` already does), and custom sliders (they lose the filled track in Chromium without JS) |
| 2026-10-18 | Full-screen match desk: ground 60% width (superseded 2026-10-25: sized to the ground's height), plan panel beside it, only commentary scrolls; the bowler's end is always at the bottom (camera rotation, not a mirror) | Fits the viewport; off/leg stay true |
| 2026-10-25 | **One screen per ball.** The bowling panel's four tabs became one board (aim, delivery, field state, readout, actions); quick plans became a menu; commentary moved to a stage view; the stage column is sized to the ground's height instead of 60% of the width; batting uses two columns; on laptop heights, setup headings are one line, XI rows are one line and the XI actions are pinned | Owner: players on ordinary laptops should not switch tabs or scroll to play a single delivery, yet keep in-depth control. At 1366×657 the old desk clipped Effort, footwork and the batting presets, and planning a ball took 2–3 tab switches. Rejected: keeping tabs with a better default tab (still a switch per ball for length vs. type), a scrolling panel (hides the action bar or the aim), hiding controls behind an "advanced" toggle (loses depth), and a fixed 60/40 split (wastes about 450 px beside the oval on 16:9 laptops) |
| 2026-10-25 | **Flight as labelled choices.** Spin flight is a strip of one choice per setting (its own loop icon, label and effect note), under the path and effort | Owner: the overlapping loops "all look the same and short". Separate tiles make each choice distinct and say what it does. Rejected: a taller loop drawing (costs board height at 1366×657) and a slider (the engine offers three named settings) |
| 2026-10-26 | **Change the bowler before the first ball.** The `bowl` decision lists `change_bowler`, and `choose_bowler` answers it until the over's first delivery (wides and no-balls count); the engine undoes the over start | Owner: a captain should be able to change their mind before the over starts, but not once it has. Rejected: a separate "undo" command (two steps for one intent) and allowing a change mid-over (the Laws require the over to be finished, apart from injury) |
| 2026-10-26 | **Wicketkeepers read the line** and take cleanly: they shuffle across to the delivery's line (3 m/s, at most 1.5 m) before takes and edges; glovework scales take difficulty; keeper catches get smaller low/dive/reflex penalties. `MODEL_VERSION` physics-0.3, shot knowledge relearned | Owner: keepers made far too many mistakes (27% of takes missed, 2.4 byes per innings, 47% of edges held). Rejected: only raising the clean-take constants (wide takes and dives would stay the cause). Scoring falls because more edges are held (see status) |
| 2026-10-18 | The field is set **on the ground only**, never in a picker; a field book remembers custom fields per bowler/batter/end | What is shown is what is set |
| 2026-10-19 | Match setup split into steps: match → playing XI → pitch preparation | Keeps each decision focused |
| 2026-10-21 | Dedicated playing-XI step; drag or up/down to order; XI order = batting order | Batting order is a real pre-match decision |
| 2026-10-22 | Playing XI lets the user choose one keeper and captain per team; captain is persisted in TeamSpec and TeamView, with no simulation modifier | A selected keeper can differ from the authored default; captain identity should survive saves and be inspectable. Rejected: inferring captain from batting order, and inventing a captaincy bonus without a model |
| 2026-10-21 | Completed-match exports via the File System Access API into `exports/`, with a download fallback | Durable match records for analysis and bug reports |
| 2026-10-24 | Export schema v2: drop the animation timeline and tracking paths, round decimals to 4 places, compact JSON, gzip via native `CompressionStream` (`.json.gz`, plain `.json` fallback) | v1 was ~14.5 MB per match; v2 is ~0.12 MB. The dropped data can be regenerated exactly by replaying the commands. Rejected: a compression dependency (the browser has gzip built in), downsampling paths (lossy and still large), and a full/compact toggle (no current use for full paths outside the app) |
| 2026-10-24 | Versioning for deployment: a model-guard test (a checked-in save must replay under the current fingerprint), a content-hashed wasm URL, and the build id (`version+commit`) in exports | User data is only useful for tuning if it can be tied to the exact model. Behaviour had changed without `MODEL_VERSION` bumps, and the fixed wasm URL allowed stale caches after a deploy. Rejected: hashing all engine source into the fingerprint (formatting or refactors would orphan saves), adding team/ground data to the fingerprint (configs already embed it), and a hashed wasm file name (`?v=` needs no change to the copy script or worker) |
| 2026-10-24 | Playing XI problems appear on the XI page as a toast, from an engine check of the XI (fixed seed, preset pitch); Continue does not leave while there is one; the opponent list excludes your team | Owner asked for XI errors on the XI page only. Before, an XI error (for example a fifth overseas player) surfaced only on the pitch step and read like a keeper rule. Rejected: re-implementing the XI rules in TypeScript (the engine owns them), a disabled Continue (it hides the reason), and an auto-hiding toast (a blocking problem must stay visible) |
| 2026-10-22 | Captain and wicketkeeper are badges, set by right-clicking a player (or the row's ⋯ menu); a reserve swapped in for a role holder inherits the role | 22 radio pairs per screen were noisy. The ⋯ button keeps the menu reachable by keyboard and touch, since right-click alone is not. Rejected: per-row radios (old UI) and a separate role picker |
| 2026-10-22 | Wickets, batting milestones (each 50) and five-wicket hauls show a banner, and the next ball is **held** (2.4 s at 1×, scaled by speed). The controller owns the hold; a decision or × dismisses it; batch simulation skips it | They are the big moments of a match, and a banner over a ball already in play would hide it. Rejected: a non-blocking overlay (it covers the next delivery), a React-owned timer (the controller already owns pacing), and inferring milestones from the delivery list (it would duplicate scoring; the engine's scorecard is used) |
