---
id: overview.glossary
title: Glossary
area: overview
kind: reference
summary: Cricket terms and engine-specific terms used across code and docs, with the code identifier each maps to.
sources: [engine/src/delivery/mod.rs, engine/src/batting/mod.rs, engine/src/rules/mod.rs, engine/src/tactics/mod.rs, engine/src/conditions.rs]
related: [engine.bowling, engine.batting, engine.rules, overview.coordinates]
updated: 2026-11-01
---

# Glossary

## Engine terms

| Term | Meaning | Code |
|---|---|---|
| Intent | What the bowler tries to bowl: family, side, crease, length, line, effort, flight, label | `DeliveryIntent` |
| Release | The actual release after execution error, including no-ball facts and `planned` | `execution::Release` |
| Planned / intended track | The aim flown with no error on the expected pitch | `Release.planned`, `tracking.intended` |
| Believed ball | The ball the batter perceives, re-simulated from what they read | `batting::perception::Perception` |
| Premeditation | Advance, Sweep or Ramp decided before release | `footwork::Premeditation` |
| Foot plan | Batting-order footwork lean: OnMerit, Forward, Back, Advance, Sweep, Ramp | `FootPlan` |
| Caught on the crease | An indecisive batter moves neither forward nor back | `BatDecision.caught_on_crease` |
| Technique flaw | FallingOver, Gate, ShortBall, Backlift, HardHands | `TechniqueFlaw` |
| Liveliness | The conditions read as Benign ("doing nothing"), Moderate ("a bit") or Lively ("plenty") | `conditions::Liveliness` |
| Conditions read | What players believe swing, seam and turn are, from the look of the pitch plus evidence | `ConditionsRead` |
| Shot knowledge | Learned table of runs and out-rate per (pace/spin × length × line × liveliness × shot) | `batting::knowledge::ShotKnowledge`, `data/knowledge/shots.json` |
| Model fingerprint | `MODEL_VERSION` + hash of `shots.json`; saves must match it | `model_fingerprint()` |
| State hash | Hash of innings, record count, ball, toss and result, plus a rolling digest of every delivery record | `MatchSession::state_hash` |
| Decision / command | What the engine waits for / how a human answers | `session::types::{Decision, Command}` |
| Recommended | The AI's answer to a decision | `Decision.recommended`, TS `recommended()` |
| Step | AI decisions plus at most one ball | `MatchSession::step` |
| Timeline | Animation data for one ball in the ground frame | `timeline::Timeline` |
| Ground / world / delivery frame | See [coordinates.md](coordinates.md) | `geometry.rs`, `tracking.rs` |
| Rhythm | Per-over release-angle bias | `execution::Rhythm` |
| Phase | Powerplay (overs 1–6), Middle (7–16), Death (17–20) | `tactics::Phase::of` |
| Pressure | 0..1 from the required rate, wickets down and balls left | `Situation::pressure` |
| Field book | Web-only memory of custom fields per bowler/batter/end | `apps/web/src/game/field-book.ts` |
| Patch | A painted local pitch treatment, a soft-edged oval in ground coordinates | `PitchPatch` |

## Cricket terms (as modelled)

| Term | Meaning here |
|---|---|
| Format | The shape of a match: innings, order, result (T20, ODI, Test) (`format::MatchFormat`) |
| Preset / playing conditions | One competition's rules; `playable` says whether it can be played (`rules::presets`, `Ruleset`) |
| Team sheet | XI in batting order, substitutes, captain and keeper, named after the toss (IPL) (`content::TeamSheet`, `Decision::TeamSheet`) |
| Impact Player | One named substitute who replaces a member of the XI; can bat and bowl in full; the replaced player takes no further part (`rules::substitution`, `Match::substitute`, `Command::Substitute`) |
| Substitution window | When a swap is allowed: innings start, between overs, after a wicket (`SubstitutionWindow`) |
| Interrupted over | An over whose bowler left mid-over; another bowler finishes it (`Innings::interrupt_over`, `resume_over`, `ChooseBowler.resuming`) |
| Length bands | Yorker, Full, Good, BackOfLength, Short, Bouncer, in metres from the striker's stumps (spin bands are fuller). See [engine/bowling.md](../engine/bowling.md) |
| Line bands | Wide outside off (0.72), outside off (0.40), fourth stump (0.24), off stump (0.11), middle (0), leg stump (−0.11), pads (−0.22), in metres off-positive at the stumps |
| Families (pace) | SeamUp, Outswinger, Inswinger, WobbleSeam, OffCutter, LegCutter, KnuckleBall, BackOfHand |
| Families (spin) | StockSpin, Quicker, TopSpinner, Slider (arm ball/slider), WrongUn (googly/doosra/carrom), Flipper |
| Over / around the wicket | `SideOfWicket::{Over, Around}` |
| Crease position | 0 = tight to the stumps, 1 = wide on the return crease |
| Free hit | After a no-ball; only run out stands (`Ruleset.free_hit`) |
| Umpire's call | `StumpsVerdict::Clipping`: only part of the ball hits the stumps |
| Inner circle | 30 yards (27.43 m), two semicircles joined by straight lines |
| Powerplay | First 6 overs; at most 2 fielders outside the circle (5 afterwards) |
| Overseas limit | At most 4 in an XI |
