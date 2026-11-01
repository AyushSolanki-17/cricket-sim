---
id: engine.records-commentary
title: Delivery records, commentary and scorecards
area: engine
kind: reference
summary: The DeliveryRecord (every fact about a ball), its sub-summaries, dismissal stories from commentary::dismissal_mode, the fact-only commentary line, and text scorecards.
sources: [engine/src/events.rs, engine/src/commentary.rs, engine/src/scorecard.rs, engine/src/tracking.rs]
related: [engine.delivery-pipeline, api.session, web.analysis-saves-exports, engine.timeline-tracking]
updated: 2026-10-28
---

# Delivery records, commentary and scorecards

## `DeliveryRecord` (`events.rs`)

This is everything that commentary, analytics and replays need. **Nothing
downstream may invent facts the simulation did not record.**

| Field | Contents |
|---|---|
| `innings`, `seq`, `over` (0-based), `ball` (legal-ball number attempted, 1-based) | Position |
| `bowler`, `striker`, `non_striker`, `striker_end` | Who and where |
| `field` | The field name, including the captain's in-over changes |
| `intent` | What the bowler actually tried (after any reaction) |
| `bowler_reacted` | The bowler saw early movement and changed the ball |
| `release: ReleaseSummary` | `speed_kmh`, `spin_rpm`, `pos`, `front_heel_margin`, `seam_deg`, `wobble`, `reverse_grip`, `extreme_error`, … |
| `flight: FlightSummary` | `pitched_at`, `pitched_line` (batter frame, for pitch maps), `air_movement`, `pitch_movement`, `line_at_stumps`, `height_at_stumps`, `would_hit_stumps`, `speed_at_bat_kmh`, … |
| `perception: PerceptionSummary` | `believed_family`, `read_variation`, `length_error`, `line_error`, `decision_time`, `quality`, `conditions` (the `ConditionsRead`) |
| `decision: BatDecision` | The shot, `footwork`, `premeditated`, `caught_on_crease`, `wrong_foot` |
| `contact: ContactSummary` | `kind`, `quality`, `timing_ms`, `across_cm`, `late_correction`, `exit_speed_kmh`, `direction`, `launch`, `flaw` |
| `hit: Option<HitSummary>` | `carry`, `max_height`, `reached_rope`, `on_the_full`, `region_angle`, `distance` (wagon wheel, batter frame) |
| `fielding: [FieldingEvent]` | Caught, Dropped, Fielded, Misfield, DiveStop, KeeperTake, KeeperMiss |
| `running: RunResult` | Runs completed, run out |
| `facts: DeliveryFacts` / `adjudication: Adjudication` | See [rules.md](rules.md) |
| `free_hit` | This ball was a free hit |
| `score_after` | (runs, wickets, legal balls) |

`DeliveryRecord::standard_swing_deg()` and `deviation_deg()` give the
movement as angles, computed from `release.pos`, `pitched_at` and the metre
values. See [movement angles](timeline-tracking.md#movement-angles). The
conditions read uses them as evidence. They are methods, not stored fields,
so the record and the state hash do not carry them.

The session wraps the record in a `DeliveryEvent { record, timeline, tracking, commentary, score }`.

## Commentary (`commentary.rs`)

- `line_for(record, batting, bowling)` builds a template line **strictly
  from recorded facts** (spec §17.4). It describes the footwork too.
  Movement is quoted the way ball tracking quotes it, as an angle with its
  distance: "swinging away 0.62° (13 cm) in the air, seaming in 0.71° (5 cm)".
  It is mentioned only above 8 cm of swing or 6 cm off the pitch.
- `dismissal_mode(record) -> Option<&str>` turns the contact, flaw, footwork
  and catcher into a dismissal story: "edged, caught behind", "edged to the cordon", "leading edge, caught", "lbw, falling
  over", "bowled through the gate", "mistimed, caught in the ring", "hit
  wicket", and so on.
- Wicket headlines include "HIT WICKET!" and similar.

`sim-runner batch` aggregates these stories. See
[tools/sim-runner.md](../tools/sim-runner.md).

## Scorecards (`scorecard.rs`)

`innings_card(inn, batting, bowling)` renders text cards for the CLI. Dismissals
read "c X b Y", "lbw b Y", "st X b Y", "run out (X)", "hit wicket b Y". The
web builds its own cards from `MatchView.innings` and never recomputes the
totals.
