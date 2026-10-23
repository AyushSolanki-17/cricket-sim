//! Per-delivery event record (MASTER_SPEC §18.1). Everything commentary,
//! analytics and replays need is captured here; nothing downstream invents
//! facts the simulation did not record.

use crate::batting::contact::ContactKind;
use crate::batting::decision::BatDecision;
use crate::delivery::{DeliveryFamily, DeliveryIntent};
use crate::geometry::End;
use crate::math::Vec3;
use crate::players::PlayerId;
use crate::rules::{Adjudication, DeliveryFacts};
use crate::running::RunResult;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReleaseSummary {
    pub speed_kmh: f64,
    pub spin_rpm: f64,
    pub pos: Vec3,
    /// Front heel distance behind the popping crease (negative = overstepped).
    pub front_heel_margin: f64,
    pub seam_deg: f64,
    pub wobble: f64,
    pub reverse_grip: bool,
    pub extreme_error: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlightSummary {
    /// Pitching distance from the striker's stumps, if it pitched before reaching them.
    pub pitched_at: Option<f64>,
    /// Off-positive lateral at the pitching point.
    pub pitched_line: Option<f64>,
    /// Lateral movement in the air before pitching (swing + drift), off positive.
    pub air_movement: f64,
    /// Lateral movement off the pitch (seam + turn), off positive.
    pub pitch_movement: f64,
    /// Off-positive line and height as the ball passes the stumps.
    pub line_at_stumps: Option<f64>,
    pub height_at_stumps: Option<f64>,
    pub would_hit_stumps: bool,
    pub speed_at_bat_kmh: Option<f64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerceptionSummary {
    pub believed_family: DeliveryFamily,
    pub read_variation: bool,
    pub length_error: f64,
    pub line_error: f64,
    pub decision_time: f64,
    pub quality: f64,
    /// What the batter believed the conditions were doing before this ball.
    #[serde(default)]
    pub conditions: crate::conditions::ConditionsRead,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactSummary {
    pub kind: ContactKind,
    pub quality: f64,
    pub timing_ms: f64,
    pub across_cm: f64,
    pub late_correction: f64,
    pub exit_speed_kmh: Option<f64>,
    pub direction: Option<f64>,
    pub launch: Option<f64>,
    /// A technical weakness that shaped the outcome.
    #[serde(default)]
    pub flaw: Option<crate::batting::technique::TechniqueFlaw>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitSummary {
    /// Distance from the striker where it first landed.
    pub carry: Option<f64>,
    pub max_height: f64,
    pub reached_rope: bool,
    pub on_the_full: bool,
    /// Batter-frame angle of the ball's final position.
    pub region_angle: f64,
    pub distance: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FieldingEventKind {
    Caught,
    Dropped,
    Fielded,
    Misfield,
    DiveStop,
    KeeperTake,
    KeeperMiss,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldingEvent {
    pub fielder: PlayerId,
    pub position: String,
    pub kind: FieldingEventKind,
    pub t: f64,
    pub difficulty: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeliveryRecord {
    pub innings: usize,
    pub seq: u32,
    /// Over index (0-based) and legal-ball number within it this delivery attempts (1-based).
    pub over: u32,
    pub ball: u32,
    pub bowler: PlayerId,
    pub striker: PlayerId,
    pub non_striker: PlayerId,
    pub striker_end: End,
    pub field: String,
    /// What the bowler actually tried to bowl (after any reaction to the batter's early movement).
    pub intent: DeliveryIntent,
    /// The bowler saw the batter move early (charge, sweep, ramp) and changed the ball in the delivery stride.
    #[serde(default)]
    pub bowler_reacted: bool,
    pub release: ReleaseSummary,
    pub flight: FlightSummary,
    pub perception: PerceptionSummary,
    pub decision: BatDecision,
    pub contact: ContactSummary,
    pub hit: Option<HitSummary>,
    pub fielding: Vec<FieldingEvent>,
    pub running: RunResult,
    pub facts: DeliveryFacts,
    pub adjudication: Adjudication,
    pub free_hit: bool,
    /// Score after the delivery: (runs, wickets, legal balls).
    pub score_after: (u32, u32, u32),
}

impl DeliveryRecord {
    /// Swing as an angle over the standard flight (degrees, off positive): how
    /// much the ball curved, whatever length it was bowled.
    pub fn standard_swing_deg(&self) -> f64 {
        let f = &self.flight;
        let pitched = f.pitched_at.filter(|&p| p > -0.5);
        crate::tracking::standard_swing_degrees(crate::tracking::swing_curvature(
            self.release.pos.x,
            pitched,
            f.air_movement,
        ))
    }

    /// Seam or turn off the pitch as an angle (degrees, off positive).
    pub fn deviation_deg(&self) -> f64 {
        crate::tracking::deviation_degrees(self.flight.pitched_at, self.flight.pitch_movement)
    }
}
