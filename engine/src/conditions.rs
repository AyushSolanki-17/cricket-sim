//! What the players believe the conditions are doing (MASTER_SPEC §8.3, §13).
//!
//! Nobody is told the pitch's hidden state. Both sides start from what they can
//! see before a ball is bowled — live grass and moisture (seam), a dry,
//! abrasive surface (turn), cloud and humidity and a shiny new ball (swing) —
//! and then watch what the ball actually does. Every delivery is evidence:
//! after a few overs of the ball going straight on a flat deck under a clear
//! sky, everyone knows it is a flat deck.
//!
//! The read changes behaviour, never outcomes directly:
//! - batters' risk sense comes from shot knowledge learned separately for
//!   benign, moderate and lively conditions, so on a surface they have seen
//!   doing nothing they trust their shots, and on a seaming one they don't;
//! - bowling plans follow it: no swing, stop pitching it up for swing; seam,
//!   hit the deck; nothing at all, go to variations and hard lengths;
//! - captains set a higher par, and a more aggressive intent, on a flat deck.
//!
//! Movement is read as angles, the way ball tracking quotes it: swing over the
//! standard 12 m flight (so a full ball is no stronger evidence than a good
//! length), seam and turn as the deviation angle off the pitch.
//!
//! Pitch evidence (seam, turn) carries across innings; swing belongs to the
//! ball, so it is read afresh each innings and weighted to recent balls as the
//! ball ages.

use crate::ball::BallCondition;
use crate::environment::Weather;
use crate::math::clamp;
use crate::pitch::PitchProfile;
use serde::{Deserialize, Serialize};

/// How many balls of evidence the look of the pitch is worth.
const PRIOR_WEIGHT: f64 = 10.0;
/// Swing evidence is a moving average over roughly this many balls.
const SWING_MEMORY: f64 = 18.0;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct ConditionsRead {
    /// Expected swing in the air for pace, degrees over the standard 12 m flight.
    pub swing: f64,
    /// Expected seam movement off the pitch for pace, degrees.
    pub seam: f64,
    /// Expected turn for spin, degrees.
    pub turn: f64,
    /// Balls of evidence behind each estimate, including the prior.
    pub swing_weight: f64,
    pub seam_weight: f64,
    pub turn_weight: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Liveliness {
    Benign,
    Moderate,
    Lively,
}

impl Liveliness {
    pub const ALL: [Liveliness; 3] = [Liveliness::Benign, Liveliness::Moderate, Liveliness::Lively];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Liveliness::Benign => "doing nothing",
            Liveliness::Moderate => "doing a bit",
            Liveliness::Lively => "doing plenty",
        }
    }
}

fn blend(est: &mut f64, weight: &mut f64, obs: f64, cap: f64) {
    *est = (*est * *weight + obs) / (*weight + 1.0);
    *weight = (*weight + 1.0).min(cap);
}

impl ConditionsRead {
    /// Before any evidence: what the surface, the sky and the ball look like.
    pub fn from_look(
        pitch: &PitchProfile,
        weather: &Weather,
        ball: &BallCondition,
    ) -> ConditionsRead {
        ConditionsRead {
            swing: 0.1 + 0.12 * ball.shine + 0.12 * weather.cloud_cover + 0.04 * weather.humidity,
            seam: 0.21 + 0.4 * pitch.grass + 0.28 * pitch.moisture,
            turn: 1.5 + 1.45 * pitch.abrasiveness,
            swing_weight: PRIOR_WEIGHT,
            seam_weight: PRIOR_WEIGHT,
            turn_weight: PRIOR_WEIGHT,
        }
    }

    /// Watch a pace delivery's swing (from this innings' ball), degrees over
    /// the standard flight.
    pub fn observe_swing(&mut self, air: f64) {
        blend(
            &mut self.swing,
            &mut self.swing_weight,
            air.abs(),
            SWING_MEMORY,
        );
    }

    /// Watch a delivery's movement off the pitch, degrees.
    pub fn observe_surface(&mut self, spin: bool, movement: f64) {
        if spin {
            blend(
                &mut self.turn,
                &mut self.turn_weight,
                movement.abs(),
                f64::INFINITY,
            );
        } else {
            blend(
                &mut self.seam,
                &mut self.seam_weight,
                movement.abs(),
                f64::INFINITY,
            );
        }
    }

    /// 0 (nothing happening) .. 1 (plenty) for this type of bowling.
    pub fn liveliness_index(&self, spin: bool) -> f64 {
        if spin {
            clamp((self.turn - 1.5) / 1.0, 0.0, 1.0)
        } else {
            // A degree of swing over 12 m moves the ball about twice as far as a
            // degree of seam from a good length, so it counts double.
            clamp((2.0 * self.swing + self.seam - 0.6) / 0.48, 0.0, 1.0)
        }
    }

    pub fn liveliness(&self, spin: bool) -> Liveliness {
        match self.liveliness_index(spin) {
            x if x < 0.3 => Liveliness::Benign,
            x if x < 0.6 => Liveliness::Moderate,
            _ => Liveliness::Lively,
        }
    }

    /// Is the ball swinging enough to bowl for it?
    pub fn swinging(&self) -> f64 {
        clamp((self.swing - 0.14) / 0.2, 0.0, 1.5)
    }

    /// Is the pitch seaming enough to hit the deck for it?
    pub fn seaming(&self) -> f64 {
        clamp((self.seam - 0.2) / 0.4, 0.0, 1.5)
    }

    pub fn turning(&self) -> f64 {
        clamp((self.turn - 1.42) / 1.0, 0.0, 1.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_green_top_looks_lively_and_a_flat_deck_benign() {
        let w = Weather::default();
        let b = BallCondition::new_white();
        let green = ConditionsRead::from_look(&PitchProfile::green_seamer(), &w, &b);
        let flat = ConditionsRead::from_look(&PitchProfile::flat_batting(), &w, &b);
        let turner = ConditionsRead::from_look(&PitchProfile::slow_turner(), &w, &b);
        assert!(green.liveliness_index(false) > flat.liveliness_index(false) + 0.3);
        assert!(turner.liveliness_index(true) > flat.liveliness_index(true) + 0.3);
        // A new ball might yet swing, so a flat deck isn't written off before a ball is bowled.
        assert_ne!(flat.liveliness(false), Liveliness::Lively);
    }

    #[test]
    fn evidence_overrides_the_look_of_the_pitch() {
        let w = Weather::default();
        let mut r = ConditionsRead::from_look(
            &PitchProfile::green_seamer(),
            &w,
            &BallCondition::new_white(),
        );
        let before = r.liveliness_index(false);
        for _ in 0..60 {
            r.observe_surface(false, 0.08);
            r.observe_swing(0.04);
        }
        assert!(
            r.liveliness_index(false) < before - 0.4,
            "a green top that does nothing is read as flat"
        );
        assert_eq!(r.liveliness(false), Liveliness::Benign);
    }
}
