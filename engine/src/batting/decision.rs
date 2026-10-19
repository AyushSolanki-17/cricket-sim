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
//!
//! The feet are already committed ([`super::footwork`]): only shots playable
//! from them are considered, judged at the plane those feet put the bat. The
//! batter's repertoire acts as habit — a shot they are uncomfortable with is
//! picked less often than its expected value alone suggests, and one outside
//! their game is never picked.
//!
//! The batting orders can also name a [`ScoringArea`] and an [`Elevation`].
//! These are leans weighed like habit: they tilt close calls and the aim
//! within a shot's arc, but a ball that does not suit the shot is still
//! played on its merits, and forcing a shot carries its usual risk.

use super::footwork::{allows, FootPlan, FootworkChoice, Premeditation};
use super::knowledge::ShotKnowledge;
use super::perception::Perception;
use super::technique::plane_x;
use super::{outside, BatPlane, Footwork, Shot, ShotSpec, SHOTS};
use crate::conditions::Liveliness;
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
    /// Where to look for runs; `None` plays the field as it comes.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub area: Option<ScoringArea>,
    /// Along the ground or in the air; `None` is the batter's natural game.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub elevation: Option<Elevation>,
    /// Footwork plan; `None` leaves premeditation to the batter's instincts.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub feet: Option<FootPlan>,
}

impl BattingIntent {
    /// Aggression only: everything else left to the batter.
    pub fn natural(aggression: f64) -> BattingIntent {
        BattingIntent {
            aggression,
            area: None,
            elevation: None,
            feet: None,
        }
    }
}

/// A region of the field a batter can target, in the batter frame (so it
/// mirrors for a left-hander).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoringArea {
    /// Behind point: late and upper cuts, reverse sweeps.
    ThirdMan,
    /// Point to extra cover: drives, punches and cuts.
    OffSide,
    /// The V between mid-off and mid-on.
    Straight,
    /// Midwicket to square leg: flicks, pulls, sweeps and slogs.
    LegSide,
    /// Behind square on the leg side: glances, hooks and ramps.
    FineLeg,
}

impl ScoringArea {
    pub const ALL: [ScoringArea; 5] = [
        ScoringArea::ThirdMan,
        ScoringArea::OffSide,
        ScoringArea::Straight,
        ScoringArea::LegSide,
        ScoringArea::FineLeg,
    ];

    /// Batter-frame arc, degrees (0 = straight, off positive).
    pub fn arc(self) -> (f64, f64) {
        match self {
            ScoringArea::ThirdMan => (115.0, 180.0),
            ScoringArea::OffSide => (30.0, 115.0),
            ScoringArea::Straight => (-30.0, 30.0),
            ScoringArea::LegSide => (-115.0, -30.0),
            ScoringArea::FineLeg => (-180.0, -115.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ScoringArea::ThirdMan => "third man",
            ScoringArea::OffSide => "off side",
            ScoringArea::Straight => "straight",
            ScoringArea::LegSide => "leg side",
            ScoringArea::FineLeg => "fine leg",
        }
    }

    pub fn contains(self, angle: f64) -> bool {
        let (lo, hi) = self.arc();
        (lo..=hi).contains(&angle)
    }

    /// Share of a shot's natural arc that lies in this area.
    pub fn overlap(self, arc: (f64, f64)) -> f64 {
        let (lo, hi) = self.arc();
        let width = arc.1 - arc.0;
        if width <= 0.0 {
            return if self.contains(arc.0) { 1.0 } else { 0.0 };
        }
        clamp((arc.1.min(hi) - arc.0.max(lo)) / width, 0.0, 1.0)
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Elevation {
    /// Keep it on the ground: lofted shots only to the ball that begs for it.
    Ground,
    /// Take the aerial route over the infield.
    Air,
}

impl Elevation {
    pub const ALL: [Elevation; 2] = [Elevation::Ground, Elevation::Air];

    pub fn label(self) -> &'static str {
        match self {
            Elevation::Ground => "keep it on the ground",
            Elevation::Air => "go over the top",
        }
    }
}

/// How strongly an order tilts the choice, in units of the decision
/// temperature (so e^x is the odds multiplier between otherwise equal shots).
const AREA_IN: f64 = 1.0;
const AREA_OUT: f64 = 0.5;
const GROUND_LOFT: f64 = 1.2;
const AIR_LOFT: f64 = 1.3;

/// The orders' tilt towards a scoring shot, before scaling by temperature.
fn order_lean(intent: &BattingIntent, s: &ShotSpec) -> f64 {
    let mut lean = 0.0;
    if let Some(area) = intent.area {
        if s.attacking || s.shot == Shot::Glance {
            let o = area.overlap(s.arc);
            lean += AREA_IN * o - AREA_OUT * (1.0 - o);
        }
    }
    match intent.elevation {
        Some(Elevation::Ground) if s.lofted => lean -= GROUND_LOFT,
        Some(Elevation::Air) if s.lofted => lean += AIR_LOFT,
        _ => {}
    }
    lean
}

/// A fielder as the batter sees the field: batter-frame angle (deg) and distance (m).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FielderSpot {
    pub angle: f64,
    pub dist: f64,
}

pub struct DecisionInput<'a> {
    pub perception: &'a Perception,
    pub footwork: &'a FootworkChoice,
    pub batter: &'a Player,
    pub intent: BattingIntent,
    pub field: &'a [FielderSpot],
    /// Distance from the striker to the rope at a batter-frame angle.
    pub rope: &'a dyn Fn(f64) -> f64,
    pub knowledge: &'a ShotKnowledge,
    /// How lively the batter reads the conditions for this type of bowling.
    pub conditions: Liveliness,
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
    /// Decided before the ball was bowled.
    #[serde(default)]
    pub premeditated: Option<Premeditation>,
    /// Neither forward nor back: stuck on the crease.
    #[serde(default)]
    pub caught_on_crease: bool,
    /// Back to a full ball or forward to a short one (judged on the true length).
    #[serde(default)]
    pub wrong_foot: bool,
}

/// The batter's own attacking intent blended with their natural aggression.
pub fn effective_aggression(intent: f64, batter: &Player) -> f64 {
    clamp(0.75 * intent + 0.25 * n(batter.mental.aggression), 0.0, 1.0)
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
/// A targeted area pulls the aim into it where the arc reaches it.
fn best_ground_gap(
    arc: (f64, f64),
    field: &[FielderSpot],
    target: Option<ScoringArea>,
) -> (f64, f64) {
    let mut best = (0.5 * (arc.0 + arc.1), -1.0, f64::NEG_INFINITY);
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
        let aim = score
            + if target.is_some_and(|a| a.contains(th)) {
                0.3
            } else {
                0.0
            };
        if aim > best.2 {
            best = (th, score, aim);
        }
        th += 4.0;
    }
    (best.0, clamp(best.1, 0.0, 1.0))
}

/// Best direction for a lofted shot: short rope, nobody deep, in the targeted
/// area if the arc reaches it. Returns (dir, rope, deep fielder nearby).
fn best_loft(
    arc: (f64, f64),
    field: &[FielderSpot],
    rope: &dyn Fn(f64) -> f64,
    target: Option<ScoringArea>,
) -> (f64, f64, bool) {
    let mut best = (0.5 * (arc.0 + arc.1), f64::INFINITY, false, f64::INFINITY);
    let mut th = arc.0;
    while th <= arc.1 + 1e-9 {
        let r = rope(th);
        let deep = field
            .iter()
            .any(|f| f.dist > 45.0 && angle_diff(th, f.angle) < 12.0);
        let score = r + if deep { 25.0 } else { 0.0 }
            - if target.is_some_and(|a| a.contains(th)) {
                15.0
            } else {
                0.0
            };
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
    let aggr = effective_aggression(inp.intent.aggression, inp.batter);
    let tech = &inp.batter.technique;
    let fw = inp.footwork;
    let temp = 0.35 + 1.2 * (1.0 - n(inp.batter.mental.decisions));
    let wicket_cost = 4.0 + 22.0 * (1.0 - aggr);
    let len = p.length_eff();
    let pace_ms = p.pace_kmh / 3.6;

    // Would the perceived ball hit the stumps? Judgement of the off-stump line sharpens with the leave skill.
    let stump_edge = WICKET_HALF_WIDTH + BALL_RADIUS;
    let judgement = 0.012 + 0.03 * (1.0 - n(b.leave));
    // Vertical threat follows the batter's stature: 0.78 m is the reference
    // contact height for a 1.72 m batter, not a fixed height for every player.
    let contact_height = 0.78 * (inp.batter.physical.height_m / 1.72);
    let threat = logistic((stump_edge - p.line_at_stumps.abs()) / judgement)
        * logistic((contact_height - p.height_at_stumps) / 0.05);

    let learned = !inp.knowledge.is_empty();
    let target = inp.intent.area;
    let mut options: Vec<(Shot, f64, f64, f64)> = Vec::new(); // (shot, utility, direction, fit)
    let x_c = plane_x(fw.footwork, p.vs_spin, tech);
    for s in SHOTS {
        let comfort = tech.comfort(s.shot);
        if s.spin_only && !p.vs_spin || !allows(fw, s.shot) || comfort <= 0.0 {
            continue;
        }
        if inp.explore {
            let dir = if s.lofted {
                best_loft(s.arc, inp.field, inp.rope, target).0
            } else if s.attacking {
                best_ground_gap(s.arc, inp.field, target).0
            } else {
                0.0
            };
            options.push((s.shot, 0.0, dir, 1.0));
            continue;
        }
        if s.shot == Shot::Leave {
            let u = if learned {
                let e = inp.knowledge.estimate(
                    p.vs_spin,
                    inp.conditions,
                    len,
                    p.line_at_stumps,
                    Shot::Leave,
                );
                let judge = 1.0 + 0.8 * (0.65 - n(b.leave));
                e.runs * (0.35 + 1.3 * aggr) - e.out * judge * wicket_cost
            } else {
                0.9 * logistic((p.line_at_stumps - 0.9) / 0.04) - 0.85 * threat * wicket_cost
            };
            // Hard hands go looking for the ball outside off.
            let u = u - 0.4 * tech.hard_hands * aggr;
            options.push((Shot::Leave, u, 0.0, 1.0));
            continue;
        }
        let Some((line_c, h_c, _)) = p.believed_at(x_c) else {
            continue;
        };
        let stature = inp.batter.physical.height_m / 1.72;
        let shot_height = (s.height.0 * stature, s.height.1 * stature);
        let mut fit = exp(-(outside(len, s.len) / 1.2).powi(2))
            * exp(-(outside(line_c, s.line) / 0.12).powi(2))
            * exp(-(outside(h_c, shot_height) / 0.15).powi(2));
        if matches!(s.shot, Shot::Sweep | Shot::SlogSweep | Shot::ReverseSweep) && !p.vs_spin {
            fit *= clamp(1.0 - (p.pace_kmh - 115.0) / 30.0, 0.15, 1.0);
        }
        let foot = match fw.footwork {
            Footwork::Front => b.front_foot,
            Footwork::Back => b.back_foot,
            Footwork::Advance => 0.5 * (b.front_foot + b.vs_spin),
            Footwork::Stay => 0.5 * (b.front_foot + b.back_foot),
        };
        let p_good =
            fit * (0.45 + 0.55 * n((s.skill)(b))) * (0.8 + 0.2 * n(foot)) * (0.7 + 0.5 * comfort);
        let miss_threat = threat * (1.0 - p_good);

        let (ev, risk, dir) = if !s.attacking {
            match s.shot {
                Shot::Glance => {
                    let (dir, gap) = best_ground_gap(s.arc, inp.field, target);
                    (
                        p_good * (0.4 + 1.6 * gap),
                        (1.0 - p_good) * 0.08 + miss_threat * 0.45,
                        dir,
                    )
                }
                _ => (
                    0.25 * p_good,
                    (1.0 - p_good) * 0.08 + miss_threat * 0.35,
                    0.0,
                ),
            }
        } else if s.lofted {
            let (dir, rope, deep) = best_loft(s.arc, inp.field, inp.rope, target);
            let exit = 0.22 * pace_ms + 1.22 * s.bat_speed * power_factor(b.power);
            let carry = 2.1 * exit - 5.0;
            let p_clear = logistic((carry - rope) / 6.0);
            let catch_risk = if deep { 0.35 } else { 0.08 };
            let ev = p_good * (6.0 * p_clear + 1.5 * (1.0 - p_clear));
            let risk =
                (1.0 - p_good) * 0.30 + p_good * (1.0 - p_clear) * catch_risk + miss_threat * 0.4;
            (ev, risk, dir)
        } else {
            let (dir, gap) = best_ground_gap(s.arc, inp.field, target);
            let speed = s.bat_speed * power_factor(b.power) / 25.0;
            let ev = p_good * (0.6 + 3.0 * gap * speed);
            let edge_risk = if s.plane == BatPlane::Horizontal {
                0.16
            } else {
                0.10
            };
            (ev, (1.0 - p_good) * edge_risk + miss_threat * 0.4, dir)
        };
        let (ev, risk) = if learned {
            let e =
                inp.knowledge
                    .estimate(p.vs_spin, inp.conditions, len, p.line_at_stumps, s.shot);
            // Relative to the average batter the knowledge was learned from.
            let rel = n((s.skill)(b)) - 0.65 + 0.3 * (comfort - 0.5);
            let mut runs = e.runs * (1.0 + 0.8 * rel);
            let mut out = e.out * (1.0 - 1.2 * rel).max(0.3);
            if s.lofted {
                let (_, rope, deep) = best_loft(s.arc, inp.field, inp.rope, target);
                runs *= clamp(78.0 / rope, 0.8, 1.25);
                if deep {
                    runs *= 0.85;
                    out += 0.03;
                }
            } else if s.attacking {
                runs *= 0.75 + 0.5 * best_ground_gap(s.arc, inp.field, target).1;
            }
            (runs, out)
        } else {
            (ev, risk)
        };
        // Habit: comfortable shots come out more readily than their value alone suggests.
        let habit = temp * (comfort / 0.5).ln();
        // A premeditated batter bails out of the plan only reluctantly.
        let bail = if fw.premeditated.is_some() && !s.attacking {
            -1.0
        } else {
            0.0
        };
        let lean = temp * order_lean(&inp.intent, s);
        let utility = ev * (0.35 + 1.3 * aggr) - risk * wicket_cost + habit + bail + lean;
        options.push((s.shot, utility, dir, fit));
    }

    if options.is_empty() {
        // Nothing playable from these feet at this ball: let it go.
        options.push((Shot::Leave, 0.0, 0.0, 1.0));
    }
    let max_u = options
        .iter()
        .map(|o| o.1)
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = options.iter().map(|o| exp((o.1 - max_u) / temp)).collect();
    let (shot, utility, direction, fit) = options[rng.weighted(&weights)];
    BatDecision {
        shot,
        footwork: fw.footwork,
        direction,
        effort: 0.85 + 0.15 * aggr,
        fit,
        utility,
        threat,
        premeditated: fw.premeditated,
        caught_on_crease: fw.caught_on_crease,
        wrong_foot: false,
    }
}
