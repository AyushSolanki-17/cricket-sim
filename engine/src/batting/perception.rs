//! What the batter thinks is coming (MASTER_SPEC §8.3).
//!
//! The engine keeps the true ball and the batter's *believed* ball apart. The
//! believed ball is re-simulated from the actual release using what the
//! batter reads out of the hand: if a variation is not picked, they assume the
//! bowler's stock spin and (for slower balls) something close to stock pace,
//! so a misread slower ball dips shorter and arrives later than they expect,
//! and a misread googly turns the other way. They also imagine a nominal
//! pitch, so footmarks, cracks and seam movement are surprises.
//!
//! On top of that come observation errors whose size depends on skill and on
//! how long the batter has watched the ball before committing to footwork and
//! a shot (~220 ms before it reaches the crease). Those errors drive shot
//! *choice*; the bat itself keeps tracking the ball until ~100 ms before
//! contact, so most random error is gone by then. What cannot be corrected is
//! a surprise that happens too late — seam movement or uneven bounce off a
//! good length, a misread variation — which is why good lengths take edges.
//!
//! Batters also carry an expectation from the bowler's recent balls. The part
//! of the swing they don't read out of the hand they fill in from what the
//! last few did, so after a run of outswingers an unread inswinger is played
//! for the outswinger: that is how a set-up works.

use crate::ball::BallCondition;
use crate::ballistics::{simulate_delivery, Atmosphere, DeliveryPath, Surface};
use crate::delivery::execution::{bounce_ball, spin_vector, Release};
use crate::delivery::DeliveryFamily;
use crate::geometry::{y_to_off, Handedness, POPPING_CREASE};
use crate::math::{atan2, clamp, kmh_to_ms, logistic, ms_to_kmh, rpm_to_rads, smoothstep};
use crate::pitch::SurfaceProps;
use crate::players::{n, BowlingProfile, Player};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Time before the ball reaches the crease at which the batter commits.
pub const COMMIT_LEAD: f64 = 0.22;

pub struct PerceptionInput<'a> {
    pub release: &'a Release,
    pub true_path: &'a DeliveryPath,
    pub bowler: &'a BowlingProfile,
    pub effort: f64,
    pub batter: &'a Player,
    pub ball: &'a BallCondition,
    pub atm: &'a Atmosphere,
    pub expected_surface: SurfaceProps,
    /// 0..1 match pressure on the batter.
    pub pressure: f64,
    /// 0..1 how settled the batter is (balls faced, familiarity with the bowler).
    pub settled: f64,
    /// Swing the batter expects from this bowler's recent balls, batter frame
    /// (off positive), metres of air movement.
    pub expected_swing: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Perception {
    pub hand: Handedness,
    pub vs_spin: bool,
    pub believed_family: DeliveryFamily,
    pub read_variation: bool,
    /// Time after release when the batter commits to a shot.
    pub decision_time: f64,
    /// Overall perception quality (≈0.4–2).
    pub quality: f64,
    /// Perceived pitching distance from the stumps.
    pub length: f64,
    /// Perceived line passing the stumps, off positive.
    pub line_at_stumps: f64,
    pub height_at_stumps: f64,
    pub pace_kmh: f64,
    pub err_len: f64,
    pub err_line: f64,
    pub err_height: f64,
    pub err_time: f64,
    /// Ability to correct the bat after committing, 0..1.
    pub adjust_skill: f64,
    /// Swing filled in from expectation, at the stumps (off positive).
    pub swing_bias: f64,
    pub release_x: f64,
    #[serde(skip)]
    pub believed: DeliveryPath,
}

impl Perception {
    /// The believed ball at the plane `x`: (off-positive lateral, height, time).
    pub fn believed_at(&self, x: f64) -> Option<(f64, f64, f64)> {
        let s = self.believed.at_x(x)?;
        Some((
            y_to_off(s.pos.y, self.hand) + self.bias_at(x) + self.err_line,
            (s.pos.z + self.err_height).max(0.0),
            s.t + self.err_time,
        ))
    }

    /// Expected-but-absent swing at the plane `x`: grows with distance travelled.
    fn bias_at(&self, x: f64) -> f64 {
        let f = clamp((self.release_x - x) / self.release_x.max(1.0), 0.0, 1.0);
        self.swing_bias * f * f
    }

    /// The believed ball at `x` without random observation error: only the
    /// systematic misbelief (misread variation, unexpected pitch behaviour).
    pub fn nominal_at(&self, x: f64) -> Option<(f64, f64, f64)> {
        let s = self.believed.at_x(x)?;
        Some((y_to_off(s.pos.y, self.hand) + self.bias_at(x), s.pos.z, s.t))
    }

    /// Perceived length in pace-equivalent metres (spinners' lengths are shorter).
    pub fn length_eff(&self) -> f64 {
        if self.vs_spin {
            self.length * 1.4
        } else {
            self.length
        }
    }

    /// Fraction of a *surprise* (believed-vs-true discrepancy that appears at
    /// `t_surprise`, usually the bounce) the batter can still correct before
    /// the bat reaches the ball at `t_contact`. Visuomotor delay is ~100 ms, so
    /// a deviation in the last ~80 ms is uncorrectable.
    pub fn late_correction(&self, t_contact: f64, t_surprise: f64) -> f64 {
        self.adjust_skill * smoothstep(0.08, 0.24, t_contact - t_surprise)
    }
}

pub fn perceive(inp: &PerceptionInput, rng: &mut Rng) -> Perception {
    let b = &inp.batter;
    let vs_spin = inp.bowler.style.is_spin();
    let skill = if vs_spin {
        b.batting.vs_spin
    } else {
        b.batting.vs_pace
    };
    let rel = inp.release;

    // Reading the variation out of the hand.
    let read = if rel.family.is_variation() {
        let p = logistic(
            4.0 * (n(b.batting.reading) - n(inp.bowler.skills.disguise)) + 0.9 + 0.8 * inp.settled,
        );
        rng.chance(p)
    } else {
        true
    };
    let believed_family = if read {
        rel.family
    } else {
        DeliveryFamily::stock_for(inp.bowler.style)
    };

    // Believed release: same hand position and direction, believed pace and spin.
    let actual_speed = rel.vel.len();
    let believed_speed = if read || !rel.family.is_slower_ball() && rel.family.pace_factor() > 0.95
    {
        actual_speed
    } else {
        let stock = kmh_to_ms(inp.bowler.skills.pace_kmh * (0.9 + 0.1 * inp.effort));
        stock + (actual_speed - stock) * (0.3 + 0.4 * n(b.batting.reading))
    };
    let dir = rel.vel.normalized();
    let az = atan2(rel.vel.y, -rel.vel.x);
    let spin = if read {
        rel.spin
    } else {
        spin_vector(believed_family, inp.bowler, az, rpm_to_rads(rel.spin_rpm)).0
    };
    // The batter anticipates swing from the seam position they read in the hand: partly right.
    let seam_read = 0.55 + 0.4 * n(skill);
    let seam = crate::ballistics::SeamState {
        azimuth: rel.seam.azimuth * seam_read + rng.gauss(0.0, crate::math::rad(3.0)),
        wobble: rel.seam.wobble,
    };
    let release_view = Release {
        spin,
        seam,
        ..rel.clone()
    };
    // Unread swing is filled in from what the last few balls did.
    let swing_bias = if vs_spin {
        0.0
    } else {
        (1.0 - seam_read) * inp.expected_swing * (1.0 - 0.5 * n(b.batting.reading))
    };
    let aero = release_view.aero(inp.ball, inp.atm.cloud);
    let believed = simulate_delivery(
        rel.pos,
        dir * believed_speed,
        aero,
        inp.atm,
        bounce_ball(inp.ball),
        &mut Surface::Expected(inp.expected_surface),
        -1.5,
        0.002,
    );

    let t_crease = believed
        .at_x(POPPING_CREASE)
        .map(|s| s.t)
        .unwrap_or(believed.last().t);
    let decision_time = (t_crease - COMMIT_LEAD).max(0.12);
    let quality = (0.55 + 0.9 * n(skill))
        * clamp(decision_time / 0.30, 0.5, 1.8)
        * (1.0 - 0.25 * inp.pressure * (1.0 - n(b.mental.temperament)))
        * (0.85 + 0.15 * inp.settled);

    let err_len = rng.gauss(0.0, 0.35 / quality);
    let err_line = rng.gauss(0.0, 0.045 / quality);
    let err_height = rng.gauss(0.0, 0.06 / quality);
    let err_time = rng.gauss(0.0, 0.010 / quality);

    let pitch = believed.first_bounce().map(|bb| bb.pos.x).unwrap_or(-1.0);
    let at_stumps = believed.at_x(0.0).unwrap_or(believed.last());
    Perception {
        hand: b.bats,
        vs_spin,
        believed_family,
        read_variation: read,
        decision_time,
        quality,
        length: pitch + err_len,
        line_at_stumps: y_to_off(at_stumps.pos.y, b.bats) + swing_bias + err_line,
        height_at_stumps: (at_stumps.pos.z + err_height).max(0.0),
        pace_kmh: ms_to_kmh(believed_speed),
        err_len,
        err_line,
        err_height,
        err_time,
        adjust_skill: 0.7 + 0.25 * n(skill),
        swing_bias,
        release_x: rel.pos.x,
        believed,
    }
}

/// Convenience for tests and analysis: lateral, height and time of a path at a plane.
pub fn path_point(path: &DeliveryPath, x: f64, hand: Handedness) -> Option<(f64, f64, f64)> {
    path.at_x(x)
        .map(|s| (y_to_off(s.pos.y, hand), s.pos.z, s.t))
}
