//! Player entities and attributes (MASTER_SPEC §6.2).
//!
//! Ratings are on a 0–100 scale: 50 is a competent domestic professional,
//! 70 a solid IPL regular, 85+ elite. Each rating feeds specific model
//! parameters (documented where it is read) rather than acting as a
//! universal multiplier.

use crate::delivery::DeliveryFamily;
use crate::geometry::Handedness;
use serde::{Deserialize, Serialize};

pub type PlayerId = u32;

/// Rating (0–100) → 0..1.
#[inline]
pub fn n(r: f64) -> f64 {
    (r / 100.0).clamp(0.0, 1.0)
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Physical {
    pub height_m: f64,
    /// Top running speed between the wickets/in the field, m/s.
    pub sprint_ms: f64,
    pub accel_ms2: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BattingSkills {
    /// Perception quality and late adjustment against pace.
    pub vs_pace: f64,
    /// Perception quality and late adjustment against spin.
    pub vs_spin: f64,
    pub front_foot: f64,
    pub back_foot: f64,
    pub defence: f64,
    pub drive: f64,
    pub cut_pull: f64,
    pub sweep: f64,
    /// Lofted-shot execution.
    pub lofted: f64,
    /// Bat placement precision (across-the-face error).
    pub bat_control: f64,
    /// Swing timing precision.
    pub timing: f64,
    /// Bat speed.
    pub power: f64,
    /// Judgement and speed of running between wickets.
    pub running: f64,
    /// Judgement of what to leave outside off stump.
    pub leave: f64,
    /// Reading disguised variations out of the hand.
    pub reading: f64,
    /// Finding gaps.
    pub placement: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BowlingArm {
    Right,
    Left,
}

impl BowlingArm {
    /// +1 right arm, -1 left arm.
    pub fn sign(self) -> f64 {
        match self {
            BowlingArm::Right => 1.0,
            BowlingArm::Left => -1.0,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BowlingStyle {
    Pace,
    /// Off-spin (right arm) or left-arm orthodox.
    FingerSpin,
    /// Leg-spin (right arm) or left-arm wrist spin.
    WristSpin,
}

impl BowlingStyle {
    pub fn is_spin(self) -> bool {
        !matches!(self, BowlingStyle::Pace)
    }
}

/// Physical delivery action — where the hand is at release.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingAction {
    pub release_height_m: f64,
    /// Lateral distance of the bowling hand from the body line at release.
    /// Slingy, round-arm actions are wider (~0.45); a high arm is ~0.15.
    pub arm_offset_m: f64,
    /// Preferred crease position, 0 = tight to the stumps, 1 = wide on the return crease.
    pub natural_crease: f64,
    /// Mean distance the front heel lands behind the popping crease, metres.
    pub front_foot_margin_m: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingSkills {
    /// Release speed of the stock ball at full effort.
    pub pace_kmh: f64,
    /// Line/length precision of stock deliveries.
    pub accuracy: f64,
    /// Repeatability: speed variance, extreme-error rate.
    pub consistency: f64,
    /// Seam presentation for swing (seam angle precision and wobble).
    pub swing: f64,
    /// Upright seam presentation (seam movement off the pitch).
    pub seam: f64,
    /// Stock spin rate in rpm (spinners), cutter rpm (pace).
    pub spin_rpm: f64,
    pub spin_control: f64,
    /// Flight and dip control (spinners).
    pub flight: f64,
    pub yorker: f64,
    pub slower_ball: f64,
    pub bouncer: f64,
    pub cutters: f64,
    /// Disguise of variations out of the hand.
    pub disguise: f64,
    pub stamina: f64,
    /// Knowledge of when and how the ball will reverse.
    pub reverse_swing: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingProfile {
    pub arm: BowlingArm,
    pub style: BowlingStyle,
    pub action: BowlingAction,
    pub skills: BowlingSkills,
    pub repertoire: Vec<DeliveryFamily>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldingSkills {
    /// Reaction time quality.
    pub reaction: f64,
    pub catching: f64,
    pub ground: f64,
    pub throw_power: f64,
    pub throw_accuracy: f64,
    pub anticipation: f64,
    /// Wicketkeeping glovework (only meaningful for keepers).
    pub keeping: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MentalSkills {
    /// Composure under pressure: damps pressure-driven execution variance.
    pub temperament: f64,
    /// Decision quality: lower softmax temperature in shot selection.
    pub decisions: f64,
    /// Natural attacking tendency (shifts the batting-intent baseline).
    pub aggression: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Batter,
    WicketKeeper,
    AllRounder,
    Bowler,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub role: Role,
    pub overseas: bool,
    pub bats: Handedness,
    pub physical: Physical,
    pub batting: BattingSkills,
    pub bowling: Option<BowlingProfile>,
    pub fielding: FieldingSkills,
    pub mental: MentalSkills,
}

impl Player {
    pub fn is_keeper(&self) -> bool {
        self.role == Role::WicketKeeper
    }

    /// A one-line description such as "RA fast" or "LA orthodox".
    pub fn bowling_label(&self) -> String {
        let Some(b) = &self.bowling else { return "does not bowl".into() };
        let arm = match b.arm {
            BowlingArm::Right => "RA",
            BowlingArm::Left => "LA",
        };
        let kind = match (b.style, b.arm) {
            (BowlingStyle::Pace, _) if b.skills.pace_kmh >= 145.0 => "express",
            (BowlingStyle::Pace, _) if b.skills.pace_kmh >= 136.0 => "fast",
            (BowlingStyle::Pace, _) if b.skills.pace_kmh >= 128.0 => "fast-medium",
            (BowlingStyle::Pace, _) => "medium",
            (BowlingStyle::FingerSpin, BowlingArm::Right) => "off-spin",
            (BowlingStyle::FingerSpin, BowlingArm::Left) => "orthodox",
            (BowlingStyle::WristSpin, BowlingArm::Right) => "leg-spin",
            (BowlingStyle::WristSpin, BowlingArm::Left) => "wrist-spin",
        };
        format!("{arm} {kind}")
    }
}
