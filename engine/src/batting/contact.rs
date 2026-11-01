//! Bat meets (or misses) ball (MASTER_SPEC §8.4, §9.6).
//!
//! The bat tracks the true ball, except for (a) the part of any late
//! surprise the batter had no time to react to, (b) a small residue of
//! observation error, and (c) execution noise in position and timing. The
//! difference between bat and *true* ball then decides the outcome purely
//! geometrically:
//!
//! - **Across the face** (lateral for a vertical bat, vertical for a cross
//!   bat): within ~5 cm of the centre line the ball meets the face (quality
//!   falling away from the middle), out to ~8.8 cm it takes an edge
//!   (outside/inside for vertical bats, top/bottom for cross bats), beyond
//!   that it is missed.
//! - **Along the blade**: below the toe (yorkers) is a miss, above the
//!   shoulder is the gloves.
//! - **Timing**: early closes the face (ball goes squarer on the leg side),
//!   late opens it; badly mistimed attacking shots miss altogether.
//!
//! Exit speed uses an apparent bat–ball coefficient of restitution
//! `v_out ≈ 0.22·v_in + 1.22·v_bat`, degraded by contact quality.
//!
//! Technique bends this (see [`super::technique`]): the bat meets the ball at
//! the plane the committed feet put it; a shot played to a length it isn't
//! meant for is less precise; a head falling over can't follow the ball that
//! moves in; a poor short-ball method fends; a high backlift is late on the
//! yorker; hard hands make edges carry. Strikes high on the blade of a lofted
//! shot balloon (skied), low ones skim.

use super::decision::{power_factor, BatDecision};
use super::perception::Perception;
use super::technique::{plane_x, TechniqueFlaw};
use super::{outside, spec, BatPlane, Footwork, Shot};
use crate::ballistics::{DeliveryPath, PathSample};
use crate::geometry::{polar_to_world, y_to_off, Handedness};
use crate::math::{atan2, clamp, cos, deg, exp, lerp, pow, rad, sin, smoothstep, sq, Vec3};
use crate::players::{n, Player};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactKind {
    Middle,
    OutsideEdge,
    InsideEdge,
    /// A closed face playing to leg meets the ball on its off edge: it spoons to the off side.
    LeadingEdge,
    TopEdge,
    BottomEdge,
    Glove,
    Miss,
    NoShot,
}

impl ContactKind {
    pub fn touched_bat(self) -> bool {
        !matches!(self, ContactKind::Miss | ContactKind::NoShot)
    }
    pub fn name(self) -> &'static str {
        match self {
            ContactKind::Middle => "middled",
            ContactKind::OutsideEdge => "outside edge",
            ContactKind::InsideEdge => "inside edge",
            ContactKind::LeadingEdge => "leading edge",
            ContactKind::TopEdge => "top edge",
            ContactKind::BottomEdge => "bottom edge",
            ContactKind::Glove => "off the glove",
            ContactKind::Miss => "beaten",
            ContactKind::NoShot => "no shot",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exit {
    pub pos: Vec3,
    pub vel: Vec3,
    pub t: f64,
    /// Batter-frame direction, degrees.
    pub direction: f64,
    pub launch: f64,
    pub speed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactResult {
    pub kind: ContactKind,
    pub quality: f64,
    /// Bat arrival minus ball arrival, ms (positive = late).
    pub timing_ms: f64,
    /// Ball relative to the bat's sweet spot, metres.
    pub across: f64,
    pub along: f64,
    /// Fraction of the believed-vs-true discrepancy corrected after committing.
    pub late_correction: f64,
    pub plane_x: f64,
    pub ball_at_plane: Option<PathSample>,
    pub exit: Option<Exit>,
    /// Where the bat's centre line went at the plane, off positive.
    pub bat_line: Option<f64>,
    /// A technical weakness that shaped this contact.
    pub flaw: Option<TechniqueFlaw>,
}

/// Ball centre within this distance of the bat's centre line meets the face.
const FACE_HALF: f64 = 0.05;
/// Beyond this the ball misses the bat entirely (half blade width + ball radius).
const EDGE_LIMIT: f64 = 0.088;

pub struct ContactInput<'a> {
    pub decision: &'a BatDecision,
    pub perception: &'a Perception,
    pub true_path: &'a DeliveryPath,
    pub batter: &'a Player,
    pub ball_hardness: f64,
}

fn elevation_of(v: Vec3) -> f64 {
    deg(atan2(v.z, v.xy().len()))
}

fn exit_from(pos: Vec3, t: f64, dir: f64, launch: f64, speed: f64, hand: Handedness) -> Exit {
    let d = polar_to_world(dir, 1.0, hand).normalized();
    let (cl, sl) = (cos(rad(launch)), sin(rad(launch)));
    Exit {
        pos,
        vel: Vec3::new(d.x * cl * speed, d.y * cl * speed, sl * speed),
        t,
        direction: dir,
        launch,
        speed,
    }
}

pub fn resolve(inp: &ContactInput, rng: &mut Rng) -> ContactResult {
    let dec = inp.decision;
    let s = spec(dec.shot);
    let p = inp.perception;
    let b = &inp.batter.batting;
    let hand = inp.batter.bats;
    let tech = &inp.batter.technique;
    let x_c = plane_x(dec.footwork, p.vs_spin, tech);
    let tp = inp.true_path.at_x(x_c);
    let base = ContactResult {
        kind: ContactKind::NoShot,
        quality: 0.0,
        timing_ms: 0.0,
        across: 0.0,
        along: 0.0,
        late_correction: 0.0,
        plane_x: x_c,
        ball_at_plane: tp,
        exit: None,
        bat_line: None,
        flaw: None,
    };
    if s.plane == BatPlane::None {
        return base;
    }
    let Some(tp) = tp else {
        return ContactResult {
            kind: ContactKind::Miss,
            ..base
        };
    };

    let (t_off, t_z, t_t) = (y_to_off(tp.pos.y, hand), tp.pos.z, tp.t);
    let (b_off, b_z, b_t) = p.nominal_at(x_c).unwrap_or((t_off, t_z, t_t));
    // Surprises surface at the bounce; unexpected swing keeps developing until the ball arrives,
    // so for a ball met on the full the last ~120 ms of movement is effectively unseen.
    let surprise = inp
        .true_path
        .first_bounce()
        .filter(|bb| bb.t < t_t)
        .map(|bb| bb.t)
        .unwrap_or(t_t - 0.12);
    let mut alpha = p.late_correction(t_t, surprise);
    // Sweeps and slogs are committed early, head down and bat already swinging:
    // the bat goes where the ball was expected and barely follows it after that.
    let committed = match dec.shot {
        Shot::Sweep | Shot::SlogSweep | Shot::ReverseSweep | Shot::Scoop => 1.0,
        Shot::Slog => 0.3,
        _ => 0.0,
    };
    alpha *= 1.0 - 0.5 * committed;
    let mut flaw = None;
    // Falling over: with the head outside the line, a ball that moves in more
    // than expected can't be followed, and the bat comes across from the off side.
    let forward = matches!(dec.footwork, Footwork::Front | Footwork::Stay);
    let came_in = b_off - t_off;
    let mut lean = 0.0;
    if forward {
        lean = 0.025 * tech.head_fall;
        if came_in > 0.0 {
            alpha *= 1.0 - 0.6 * tech.head_fall;
            if tech.head_fall > 0.4 && came_in > 0.03 && s.plane == BatPlane::Vertical {
                flaw = Some(TechniqueFlaw::FallingOver);
            }
        }
    }
    // Fraction of random observation error still present at contact.
    let residual = 0.15 + 0.4 * committed;
    let aim_off = clamp(
        t_off + (1.0 - alpha) * (b_off - t_off) + residual * p.err_line + lean,
        s.line.0 - 0.4,
        s.line.1 + 0.4,
    );
    let stature = inp.batter.physical.height_m / 1.72;
    let shot_height = (s.height.0 * stature, s.height.1 * stature);
    let aim_z = clamp(
        t_z + (1.0 - alpha) * (b_z - t_z) + residual * p.err_height,
        shot_height.0 - 0.35,
        shot_height.1 + 0.45,
    );
    let aim_t = t_t + (1.0 - 0.7 * alpha) * (b_t - t_t) + 0.4 * p.err_time;

    // Execution error: worse when the true ball is outside the shot's comfortable
    // envelope — its line, its height, and the length the shot is meant for.
    let true_len = inp
        .true_path
        .first_bounce()
        .filter(|bb| bb.pos.x > 0.0)
        .map(|bb| bb.pos.x * if p.vs_spin { 1.4 } else { 1.0 })
        .unwrap_or(0.0);
    let stretch = 1.0
        + clamp(
            outside(t_off, s.line) / 0.08
                + outside(t_z, shot_height) / 0.10
                + outside(true_len, s.len) / 2.0,
            0.0,
            6.0,
        );
    // The bat travels on the shot's natural arc: a ball above it meets the bat higher up the
    // blade (vertical bat) or above the middle (cross bat), a ball below it lower down.
    let above = (t_z - shot_height.1).max(0.0);
    let below = (shot_height.0 - t_z).max(0.0);
    let arc_offset = 0.5 * above - 0.5 * below;
    let skill = n((s.skill)(b));
    // Speed–accuracy trade-off: the harder the swing, the less precise it is;
    // and the quicker the ball arrives, the less precise any shot is. Sweeping
    // is a shot for slow bowling: its error grows fastest with ball speed.
    let bat_speed = s.bat_speed * power_factor(b.power) * dec.effort;
    let v_ball = tp.vel.len();
    let sweep = matches!(dec.shot, Shot::Sweep | Shot::SlogSweep | Shot::ReverseSweep);
    let ball_factor = pow(v_ball / 28.0, if sweep { 1.8 } else { 0.7 });
    let speed_factor = if s.attacking {
        (bat_speed / 22.0).max(0.5)
    } else {
        0.7
    } * ball_factor;
    // An unfamiliar shot is a less grooved one.
    let comfort = tech.comfort(dec.shot);
    let difficulty = s.difficulty * (1.3 - 0.5 * comfort);
    let mut sigma_pos = (0.008 + 0.02 * (1.0 - n(b.bat_control)))
        * difficulty
        * stretch
        * (1.2 - 0.4 * skill)
        * speed_factor;
    let mut sigma_t =
        (0.006 + 0.012 * (1.0 - n(b.timing))) * difficulty * (1.15 - 0.3 * skill) * speed_factor;
    // Reaching for the wide one with hard hands.
    let reach = clamp((t_off - 0.25) / 0.2, 0.0, 1.5);
    sigma_pos *= 1.0 + 0.5 * tech.hard_hands * reach;
    // Short-ball method: rising towards the chest, a poor method loses the ball.
    let height = inp.batter.physical.height_m;
    let rel_h = t_z / height;
    let quick = v_ball > 30.0;
    if quick && rel_h > 0.72 {
        sigma_pos *= 1.0 + 2.0 * (1.0 - tech.short_ball) * clamp((rel_h - 0.72) / 0.2, 0.0, 1.5);
    }
    // A forward press is caught on the front foot by the ball that gets big.
    if quick && dec.footwork == Footwork::Back {
        sigma_pos *= 1.0 + 0.3 * tech.trigger.max(0.0);
    }
    // High backlift against a full, fast ball: the bat is late coming down.
    let yorked = quick && t_z < 0.2 && s.plane == BatPlane::Vertical;
    let mut drop = 0.0;
    if yorked {
        sigma_t *= 1.0 + 1.0 * tech.backlift;
        drop = 0.03 * tech.backlift;
    }
    let bat_off = aim_off + rng.gauss(0.0, sigma_pos);
    let bat_z = aim_z + rng.gauss(0.0, 1.2 * sigma_pos) + drop;
    let mut e_t = aim_t + rng.gauss(0.0, sigma_t) - t_t;
    if !s.attacking {
        // A defensive bat is placed, not swung: timing matters much less.
        e_t *= 0.35;
    }
    let e_ms = e_t * 1000.0;
    let d_off = t_off - bat_off;
    let d_z = t_z - bat_z + arc_offset;
    // A cross bat travels on a descending arc: mistiming it moves the bat up or down.
    let (across, along) = match s.plane {
        BatPlane::Vertical => (d_off, d_z),
        _ => (d_z + 0.0006 * e_ms, d_off),
    };

    let missed_by_length = match s.plane {
        BatPlane::Vertical => along < -0.17,
        _ => along.abs() > 0.38,
    };
    // Fending: eyes off the ball as it climbs at the body, bat and gloves up in front.
    let fend = quick
        && rel_h > 0.82
        && rng.chance((1.0 - tech.short_ball) * 0.4 * smoothstep(0.82, 1.0, rel_h))
        && across.abs() < 0.25;
    let kind = if fend {
        flaw = Some(TechniqueFlaw::ShortBall);
        ContactKind::Glove
    } else if missed_by_length || (s.attacking && e_ms.abs() > 65.0) || across.abs() > EDGE_LIMIT {
        ContactKind::Miss
    } else if s.plane == BatPlane::Vertical && along > 0.42 {
        ContactKind::Glove
    } else if across.abs() <= FACE_HALF {
        ContactKind::Middle
    } else {
        // A shot aimed wholly to leg is played with the face closed.
        let closed_face = s.arc.1 < 0.0;
        match (s.plane, across > 0.0) {
            (BatPlane::Vertical, true) if closed_face => ContactKind::LeadingEdge,
            (BatPlane::Vertical, true) => ContactKind::OutsideEdge,
            (BatPlane::Vertical, false) => ContactKind::InsideEdge,
            (_, true) => ContactKind::TopEdge,
            (_, false) => ContactKind::BottomEdge,
        }
    };
    if yorked && kind == ContactKind::Miss && tech.backlift > 0.55 && along < -0.1 {
        flaw = Some(TechniqueFlaw::Backlift);
    }
    let beaten_inside =
        kind == ContactKind::InsideEdge || kind == ContactKind::Miss && across <= -EDGE_LIMIT;
    if flaw == Some(TechniqueFlaw::FallingOver) && !beaten_inside {
        // Falling over only counts when it is what beat the bat.
        flaw = None;
    }
    // A blade twists little for a ball a couple of centimetres off its centre line.
    let quality =
        exp(-sq(across / 0.035)) * exp(-sq(along / 0.14)) * exp(-sq(e_ms / 30.0));
    let mut out = ContactResult {
        kind,
        quality,
        timing_ms: e_ms,
        across,
        along,
        late_correction: alpha,
        bat_line: Some(bat_off),
        flaw,
        ..base
    };
    if !kind.touched_bat() {
        return out;
    }
    // Hard hands push edges on; soft defensive hands let them die.
    let hands = (0.8 + 0.4 * tech.hard_hands) * if s.attacking { 1.0 } else { 0.8 };
    if matches!(
        kind,
        ContactKind::OutsideEdge | ContactKind::InsideEdge | ContactKind::LeadingEdge
    ) && tech.hard_hands > 0.55
        && out.flaw.is_none()
    {
        out.flaw = Some(TechniqueFlaw::HardHands);
    }

    let v_in = tp.vel.len();
    let incoming_elev = elevation_of(tp.vel);
    let thin = clamp(
        (across.abs() - FACE_HALF) / (EDGE_LIMIT - FACE_HALF),
        0.0,
        1.0,
    );
    let side_of = |dir: f64| if dir < 0.0 { -1.0 } else { 1.0 };
    let (dir, launch, speed) = match kind {
        ContactKind::Middle => {
            let defensive = !s.attacking && dec.shot != Shot::Glance;
            let dir = if defensive {
                rng.gauss(0.0, 30.0)
            } else {
                dec.direction
                    + s.timing_sign * 1.2 * clamp(e_ms, -45.0, 45.0)
                    + rng.gauss(0.0, 7.0 + 13.0 * (1.0 - n(b.placement)))
            };
            // Lofted strikes high on the blade balloon; low ones skim.
            let blade = if s.lofted && s.plane == BatPlane::Vertical {
                70.0 * along
            } else {
                0.0
            };
            let timing_lift = if s.plane == BatPlane::Vertical {
                -0.45 * e_ms + 40.0 * above + blade
            } else {
                220.0 * across
            };
            let launch = s.launch + timing_lift + rng.gauss(0.0, 2.5 + 10.0 * (1.0 - quality));
            // Soft hands in defence: the bat gives with the ball.
            let front = if defensive {
                0.08 * v_in + 0.5 * bat_speed
            } else {
                0.22 * v_in + 1.22 * bat_speed
            };
            let deflect = v_in * (0.45 + 0.35 * quality) + 0.5 * bat_speed;
            let w = smoothstep(100.0, 150.0, dir.abs());
            (
                dir,
                launch,
                lerp(front, deflect, w) * (0.45 + 0.55 * quality) * (0.9 + 0.1 * inp.ball_hardness),
            )
        }
        ContactKind::OutsideEdge => {
            // Most edges barely change the ball's course: to the keeper and slips.
            // A glancing blow keeps most of the ball's pace, so they carry to the cordon.
            let delta = lerp(38.0, 3.0, thin) + rng.gauss(0.0, 4.0);
            let launch = incoming_elev * lerp(0.6, 1.0, thin) + 4.0 + rng.gauss(0.0, 3.0);
            (
                180.0 - delta,
                launch,
                (v_in * lerp(0.55, 0.9, thin) + 0.15 * bat_speed) * hands,
            )
        }
        // Off the closed face's off edge: spooned into the off-side ring, in front of square.
        ContactKind::LeadingEdge => (
            rng.uniform(10.0, 100.0),
            rng.uniform(15.0, 50.0),
            (0.3 * v_in + 0.35 * bat_speed) * (0.6 + 0.4 * thin) * hands,
        ),
        ContactKind::InsideEdge => {
            let delta = lerp(70.0, 3.0, thin) + rng.gauss(0.0, 5.0);
            let launch = 0.5 * incoming_elev - 5.0 + rng.gauss(0.0, 4.0);
            (
                -(180.0 - delta),
                launch,
                (v_in * lerp(0.3, 0.75, thin) + 0.15 * bat_speed) * hands,
            )
        }
        ContactKind::TopEdge => {
            let dir = dec.direction + side_of(dec.direction) * rng.uniform(30.0, 80.0);
            (
                dir,
                rng.uniform(45.0, 75.0),
                0.35 * v_in + 0.4 * bat_speed * quality.max(0.3),
            )
        }
        ContactKind::BottomEdge => {
            let dir = dec.direction + side_of(dec.direction) * rng.uniform(40.0, 90.0);
            (dir, rng.uniform(-25.0, -5.0), 0.5 * v_in)
        }
        // A fend pops up in front, square either side; a glove down the leg side runs fine.
        ContactKind::Glove if fend => (
            rng.uniform(-120.0, 140.0),
            rng.uniform(15.0, 50.0),
            0.25 * v_in,
        ),
        ContactKind::Glove => (
            -(160.0 + rng.gauss(0.0, 15.0)),
            rng.uniform(10.0, 45.0),
            0.3 * v_in,
        ),
        ContactKind::Miss | ContactKind::NoShot => unreachable!(),
    };
    out.exit = Some(exit_from(tp.pos, t_t, dir, launch, speed.max(1.0), hand));
    out
}
