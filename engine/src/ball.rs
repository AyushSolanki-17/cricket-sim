//! Ball state and ageing (MASTER_SPEC §10.3).
//!
//! The fielding side polishes one side of the ball and lets the other
//! deteriorate, so the ball is modelled as a maintained (shiny) side and a
//! rough side. Swing in [`crate::ballistics`] reads these directly; reverse
//! swing is never granted by age alone, only through accumulated roughness.

use crate::math::clamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BallCondition {
    pub legal_deliveries: u32,
    /// Polish on the maintained side, 0..1.
    pub shine: f64,
    /// Roughness of the side allowed to deteriorate, 0..1.
    pub rough: f64,
    /// Seam prominence, 0..1 (1 = brand new, proud seam).
    pub seam: f64,
    /// 0..1; a softer ball comes off the pitch and the bat more slowly.
    pub hardness: f64,
    /// Dew/moisture on the ball, 0..1. Reduces grip for spinners and off the pitch.
    pub wetness: f64,
}

impl BallCondition {
    pub fn new_white() -> BallCondition {
        BallCondition {
            legal_deliveries: 0,
            shine: 1.0,
            rough: 0.05,
            seam: 1.0,
            hardness: 1.0,
            wetness: 0.0,
        }
    }

    /// Roughness of the maintained side.
    pub fn smooth_side_rough(&self) -> f64 {
        (1.0 - self.shine) * 0.5
    }

    /// Age the ball after a delivery.
    ///
    /// `pitch_abrasion` is the abrasiveness of the surface (0..1),
    /// `outfield_contacts` the number of times it bounced on the outfield,
    /// `dew` the current dew intensity.
    pub fn after_delivery(
        &mut self,
        legal: bool,
        pitch_abrasion: f64,
        outfield_contacts: u32,
        dew: f64,
    ) {
        if legal {
            self.legal_deliveries += 1;
        }
        let scuff = 0.0026 * (0.4 + pitch_abrasion) + 0.0012 * outfield_contacts as f64;
        self.rough = clamp(self.rough + scuff, 0.0, 1.0);
        self.shine = clamp(self.shine - 0.0022 - 0.002 * pitch_abrasion, 0.25, 1.0);
        self.seam = clamp(self.seam - 0.0022, 0.35, 1.0);
        self.hardness = clamp(self.hardness - 0.0018, 0.4, 1.0);
        // Wetness drifts towards the dew level; towelling keeps it from saturating.
        self.wetness = clamp(self.wetness + 0.08 * (0.7 * dew - self.wetness), 0.0, 1.0);
    }
}
