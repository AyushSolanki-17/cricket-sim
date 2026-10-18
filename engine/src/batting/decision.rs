//! Shot selection against the believed ball (MASTER_SPEC §8.1–8.2).
//!
//! For each shot the batter estimates, from the *perceived* ball, the runs it
//! should bring and the chance of getting out. Those expectations come from
//! learned [`ShotKnowledge`] (falling back to hand-set heuristics when no
//! table is available), adjusted for the batter's own skill at that shot and
//! the actual field and rope. Aggression changes how runs and risk are traded
//! off — it never adds runs directly. The choice is a softmax whose
//! temperature falls with decision-making skill, so poor decision makers pick
//! the wrong shot more often.

use super::knowledge::ShotKnowledge;
use super::perception::Perception;
use super::{outside, spec, BatPlane, Footwork, Shot, SHOTS};
use crate::geometry::{BALL_RADIUS, WICKET_HALF_WIDTH};
use crate::math::{clamp, exp, logistic};
use crate::players::{n, Player};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BattingIntent {
    /// 0 = survive at all costs, 1 = maximum attack.
    pub aggression: f64,
}

/// A fielder as the batter sees the field: batter-frame angle (deg) and distance (m).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FielderSpot {
    pub angle: f64,
    pub dist: f64,
}

pub struct DecisionInput<'a> {
    pub perception: &'a Perception,
    pub batter: &'a Player,
    pub intent: BattingIntent,
    pub field: &'a [FielderSpot],
    /// Distance from the striker to the rope at a batter-frame angle.
    pub rope: &'a dyn Fn(f64) -> f64,
    pub knowledge: &'a ShotKnowledge,
    /// Pick shots uniformly at random (used to generate shot knowledge).
    pub explore: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatDecision {
    pub shot: Shot,
    pub footwork: Footwork,
    /// Intended direction, batter frame degrees.
    pub direction: f64,
    /// Fraction of full bat speed.
    pub effort: f64,
    pub fit: f64,
    pub utility: f64,
    /// Perceived chance the ball would hit the stumps if left alone.
    pub threat: f64,
}

/// Bat speed multiplier from the power rating.
pub fn power_factor(power: f64) -> f64 {
    0.8 + 0.3 * n(power)
}

fn angle_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs() % 360.0;
    if d > 180.0 {
        d = 360.0 - d;
    }
    d
}

/// Best direction within an arc for a ground shot, and its gap quality 0..1.
fn best_ground_gap(arc: (f64, f64), field: &[FielderSpot]) -> (f64, f64) {
    let mut best = (0.5 * (arc.0 + arc.1), -1.0);
    let centre = 0.5 * (arc.0 + arc.1);
    let mut th = arc.0;
    while th <= arc.1 + 1e-9 {
        let mut gap = 60.0_f64;
        for f in field.iter().filter(|f| f.dist < 45.0) {
            // A fielder covers more angle the closer they are.
            let cover = 5.0 + 120.0 / f.dist.max(5.0);
            gap = gap.min((angle_diff(th, f.angle) - cover).max(0.0));
        }
        let q = clamp(gap / 15.0, 0.0, 1.0);
        let score = q - (th - centre).abs() / 300.0;
        if score > best.1 {
            best = (th, score);
        }
        th += 4.0;
    }
    (best.0, clamp(best.1, 0.0, 1.0))
}

/// Best direction for a lofted shot: short rope, nobody deep. Returns (dir, rope, deep fielder nearby).
fn best_loft(arc: (f64, f64), field: &[FielderSpot], rope: &dyn Fn(f64) -> f64) -> (f64, f64, bool) {
    let mut best = (0.5 * (arc.0 + arc.1), f64::INFINITY, false, f64::INFINITY);
    let mut th = arc.0;
    while th <= arc.1 + 1e-9 {
        let r = rope(th);
        let deep = field.iter().any(|f| f.dist > 45.0 && angle_diff(th, f.angle) < 12.0);
        let score = r + if deep { 25.0 } else { 0.0 };
        if score < best.3 {
            best = (th, r, deep, score);
        }
        th += 4.0;
    }
    (best.0, best.1, best.2)
}

pub fn decide(inp: &DecisionInput, rng: &mut Rng) -> BatDecision {
    let p = inp.perception;
    let b = &inp.batter.batting;
    let aggr = clamp(0.75 * inp.intent.aggression + 0.25 * n(inp.batter.mental.aggression), 0.0, 1.0);
    let wicket_cost = 4.0 + 22.0 * (1.0 - aggr);
    let len = p.length_eff();
    let pace_ms = p.pace_kmh / 3.6;

    // Would the perceived ball hit the stumps? Judgement of the off-stump line sharpens with the leave skill.
    let stump_edge = WICKET_HALF_WIDTH + BALL_RADIUS;
    let judgement = 0.012 + 0.03 * (1.0 - n(b.leave));
    let threat = logistic((stump_edge - p.line_at_stumps.abs()) / judgement) * logistic((0.78 - p.height_at_stumps) / 0.05);

    let learned = !inp.knowledge.is_empty();
    let mut options: Vec<(Shot, f64, f64, f64)> = Vec::new(); // (shot, utility, direction, fit)
    for s in SHOTS {
        if s.spin_only && !p.vs_spin {
            continue;
        }
        if inp.explore {
            let dir = if s.lofted { best_loft(s.arc, inp.field, inp.rope).0 } else if s.attacking { best_ground_gap(s.arc, inp.field).0 } else { 0.0 };
            options.push((s.shot, 0.0, dir, 1.0));
            continue;
        }
        if s.shot == Shot::Leave {
            let u = if learned {
                let e = inp.knowledge.estimate(p.vs_spin, len, p.line_at_stumps, Shot::Leave);
                let judge = 1.0 + 0.8 * (0.65 - n(b.leave));
                e.runs * (0.35 + 1.3 * aggr) - e.out * judge * wicket_cost
            } else {
                0.9 * logistic((p.line_at_stumps - 0.9) / 0.04) - 0.85 * threat * wicket_cost
            };
            options.push((Shot::Leave, u, 0.0, 1.0));
            continue;
        }
        let x_c = s.footwork.contact_x(p.vs_spin);
        let Some((line_c, h_c, _)) = p.believed_at(x_c) else { continue };
        let mut fit = exp(-(outside(len, s.len) / 1.2).powi(2)) * exp(-(outside(line_c, s.line) / 0.12).powi(2)) * exp(-(outside(h_c, s.height) / 0.15).powi(2));
        if matches!(s.shot, Shot::Sweep | Shot::SlogSweep | Shot::ReverseSweep) && !p.vs_spin {
            fit *= clamp(1.0 - (p.pace_kmh - 115.0) / 30.0, 0.15, 1.0);
        }
        let foot = match s.footwork {
            Footwork::Front => b.front_foot,
            Footwork::Back => b.back_foot,
            Footwork::Advance => 0.5 * (b.front_foot + b.vs_spin),
            Footwork::Stay => 0.5 * (b.front_foot + b.back_foot),
        };
        let p_good = fit * (0.45 + 0.55 * n((s.skill)(b))) * (0.8 + 0.2 * n(foot));
        let miss_threat = threat * (1.0 - p_good);

        let (ev, risk, dir) = if !s.attacking {
            match s.shot {
                Shot::Glance => {
                    let (dir, gap) = best_ground_gap(s.arc, inp.field);
                    (p_good * (0.4 + 1.6 * gap), (1.0 - p_good) * 0.08 + miss_threat * 0.45, dir)
                }
                _ => (0.25 * p_good, (1.0 - p_good) * 0.08 + miss_threat * 0.35, 0.0),
            }
        } else if s.lofted {
            let (dir, rope, deep) = best_loft(s.arc, inp.field, inp.rope);
            let exit = 0.22 * pace_ms + 1.22 * s.bat_speed * power_factor(b.power);
            let carry = 2.1 * exit - 5.0;
            let p_clear = logistic((carry - rope) / 6.0);
            let catch_risk = if deep { 0.35 } else { 0.08 };
            let ev = p_good * (6.0 * p_clear + 1.5 * (1.0 - p_clear));
            let risk = (1.0 - p_good) * 0.30 + p_good * (1.0 - p_clear) * catch_risk + miss_threat * 0.4;
            (ev, risk, dir)
        } else {
            let (dir, gap) = best_ground_gap(s.arc, inp.field);
            let speed = s.bat_speed * power_factor(b.power) / 25.0;
            let ev = p_good * (0.6 + 3.0 * gap * speed);
            let edge_risk = if s.plane == BatPlane::Horizontal { 0.16 } else { 0.10 };
            (ev, (1.0 - p_good) * edge_risk + miss_threat * 0.4, dir)
        };
        let (ev, risk) = if learned {
            let e = inp.knowledge.estimate(p.vs_spin, len, p.line_at_stumps, s.shot);
            // Relative to the average batter the knowledge was learned from.
            let rel = n((s.skill)(b)) - 0.65;
            let mut runs = e.runs * (1.0 + 0.8 * rel);
            let mut out = e.out * (1.0 - 1.2 * rel).max(0.3);
            if s.lofted {
                let (_, rope, deep) = best_loft(s.arc, inp.field, inp.rope);
                runs *= clamp(78.0 / rope, 0.8, 1.25);
                if deep {
                    runs *= 0.85;
                    out += 0.03;
                }
            } else if s.attacking {
                runs *= 0.75 + 0.5 * best_ground_gap(s.arc, inp.field).1;
            }
            (runs, out)
        } else {
            (ev, risk)
        };
        let utility = ev * (0.35 + 1.3 * aggr) - risk * wicket_cost;
        options.push((s.shot, utility, dir, fit));
    }

    let temp = 0.35 + 1.2 * (1.0 - n(inp.batter.mental.decisions));
    let max_u = options.iter().map(|o| o.1).fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = options.iter().map(|o| exp((o.1 - max_u) / temp)).collect();
    let (shot, utility, direction, fit) = options[rng.weighted(&weights)];
    BatDecision { shot, footwork: spec(shot).footwork, direction, effort: 0.85 + 0.15 * aggr, fit, utility, threat }
}
