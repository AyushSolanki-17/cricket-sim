//! Ball tracking (MASTER_SPEC §17): a delivery from release to the stumps,
//! the way a ball-tracking replay shows it.
//!
//! Tracks use the **delivery frame**, which is the same for every ball and
//! both ends: `x` metres from the striker's stumps towards the bowler (the
//! popping crease is at 1.22, the bowler's stumps at 20.12), `off` metres from
//! middle stump with the striker's off side positive, `z` height, `t` seconds
//! since release. A pitch map, a side-on view and a 3-D view behind the
//! bowler's arm can all be drawn from it directly.
//!
//! Every delivery carries two tracks: the ball that was actually bowled and
//! the ball the bowler meant to bowl (their plan with no execution error, on
//! the pitch they expected). The difference is the story of the ball: a
//! missed length, swing that came or didn't, a seam that jagged.

use crate::ballistics::{DeliveryPath, PathSample};
use crate::delivery::LengthBand;
use crate::geometry::{
    y_to_off, Handedness, BAIL_TOP, BALL_RADIUS, STUMP_HEIGHT, WICKET_HALF_WIDTH,
};
use crate::math::{atan, atan2, deg, Vec3};
use serde::{Deserialize, Serialize};

/// Spacing of path points, seconds.
const STEP: f64 = 0.01;

/// A point in the delivery frame: `x` metres from the striker's stumps towards
/// the bowler, `off` metres from middle stump (striker's off side positive),
/// `z` height, `t` seconds since release.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackPoint {
    pub t: f64,
    pub x: f64,
    pub off: f64,
    pub z: f64,
}

/// What stopped the ball following its path.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interceptor {
    /// Bat or glove.
    Bat,
    Pad,
    Body,
}

/// Where a point lies relative to the line of the stumps, judged on the ball's
/// edge as the LBW law does.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StumpLine {
    OutsideOff,
    InLine,
    OutsideLeg,
}

/// The ball at the stumps: `hitting` with the centre of the ball inside the
/// stumps, `clipping` with only part of the ball (umpire's call on review).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StumpsVerdict {
    Hitting,
    Clipping,
    Missing,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interception {
    pub by: Interceptor,
    pub at: TrackPoint,
    pub line: StumpLine,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtStumps {
    pub off: f64,
    pub z: f64,
    pub verdict: StumpsVerdict,
    /// The ball was stopped before the stumps; this is where it was going.
    pub projected: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BallTrack {
    pub release: TrackPoint,
    pub speed_kmh: f64,
    /// Where it first pitched, if before the stumps.
    pub pitched: Option<TrackPoint>,
    pub pitched_line: Option<StumpLine>,
    /// Lateral movement in the air before pitching (swing and drift), off positive.
    pub swing: f64,
    /// Lateral movement off the pitch (seam and turn), off positive.
    pub deviation: f64,
    /// Swing as broadcast ball tracking quotes it: degrees in plan view between
    /// the release direction and the chord from release to bounce, off positive.
    pub swing_deg: f64,
    /// Seam or turn in degrees: plan-view angle between the pre-bounce line and
    /// the line from the bounce to where the ball crosses the stumps, off positive.
    pub deviation_deg: f64,
    /// Plan-view curvature of the flight before bouncing, 1/m (`2·swing / l²`
    /// over the release-to-bounce distance `l`), off positive. Unlike
    /// `swing_deg` it does not depend on the length bowled.
    pub swing_curvature: f64,
    /// Release to the stumps, every 10 ms plus each bounce. After `stopped`, the
    /// points are the projection of the unobstructed ball.
    pub path: Vec<TrackPoint>,
    pub stopped: Option<Interception>,
    pub stumps: Option<AtStumps>,
}

/// The ball that was bowled and the ball the bowler meant to bowl.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeliveryTracking {
    pub actual: BallTrack,
    pub intended: BallTrack,
}

/// Something about a planned delivery the bowling side should know before
/// bowling it.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanWarning {
    /// Passes outside the wide guideline or down the leg side.
    Wide,
    /// Bounces over the batter's head: a wide.
    AboveHead,
    /// A full toss above waist height: a no-ball.
    Beamer,
    /// Short-pitched: uses one of this over's bouncers.
    UsesBouncer,
    /// Short-pitched with no bouncers left this over: a no-ball.
    BouncerLimit,
    /// From this wide on the crease the back foot lands outside the return crease: a no-ball.
    BackFootNoBall,
    /// The back foot lands close to the return crease; small errors will be no-balls.
    BackFootRisk,
    /// Arrives on the full without pitching.
    FullToss,
}

/// A planned delivery as the bowling side imagines it: no execution error,
/// on the pitch they expect. The ball actually bowled will differ by the
/// bowler's control, the pitch and the ball.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeliveryPreview {
    pub track: BallTrack,
    /// The length band where it pitches, for this kind of bowler.
    pub length: Option<LengthBand>,
    /// How the line at the stumps would be described.
    pub line: String,
    /// Metres between the back foot and the return crease (negative: a no-ball).
    pub back_foot_margin: f64,
    pub warnings: Vec<PlanWarning>,
}

pub(crate) fn stumps_verdict(s: &PathSample) -> StumpsVerdict {
    let y = s.pos.y.abs();
    if y <= WICKET_HALF_WIDTH && s.pos.z <= STUMP_HEIGHT {
        StumpsVerdict::Hitting
    } else if y <= WICKET_HALF_WIDTH + BALL_RADIUS && s.pos.z <= BAIL_TOP + 0.5 * BALL_RADIUS {
        StumpsVerdict::Clipping
    } else {
        StumpsVerdict::Missing
    }
}

pub(crate) fn stump_line(off: f64) -> StumpLine {
    let edge = WICKET_HALF_WIDTH + BALL_RADIUS;
    if off > edge {
        StumpLine::OutsideOff
    } else if off < -edge {
        StumpLine::OutsideLeg
    } else {
        StumpLine::InLine
    }
}

/// Swing/drift before pitching (if it pitched) and seam/turn after, off positive.
pub(crate) fn movement(
    path: &DeliveryPath,
    release_pos: Vec3,
    release_vel: Vec3,
    hand: Handedness,
) -> (Option<f64>, f64) {
    let bounce = path.first_bounce().filter(|b| b.pos.x > -0.5);
    let start_dir = release_vel.xy();
    let air = bounce.map(|b| {
        let proj = release_pos.y + start_dir.y / start_dir.x * (b.pos.x - release_pos.x);
        y_to_off(b.pos.y - proj, hand)
    });
    let pitch = match (bounce, path.at_x(0.0)) {
        (Some(b), Some(s)) if b.pos.x > 0.0 => {
            let proj = b.pos.y + b.vel_in.y / b.vel_in.x * (0.0 - b.pos.x);
            y_to_off(s.pos.y - proj, hand)
        }
        _ => 0.0,
    };
    (air, pitch)
}

/// Swing angle in degrees for `swing` metres of air movement between release
/// at `release_x` and the bounce at `pitched_x` (delivery frame).
pub fn swing_degrees(release_x: f64, pitched_x: Option<f64>, swing: f64) -> f64 {
    match pitched_x.map(|p| release_x - p) {
        Some(l) if l > 0.0 => deg(atan2(swing, l)),
        _ => 0.0,
    }
}

/// Seam or turn angle in degrees for `deviation` metres of movement between
/// the bounce at `pitched_x` and the stumps.
pub fn deviation_degrees(pitched_x: Option<f64>, deviation: f64) -> f64 {
    match pitched_x {
        Some(p) if p > 0.0 => deg(atan2(deviation, p)),
        _ => 0.0,
    }
}

/// Plan-view curvature of a parabolic flight with `swing` metres of sideways
/// movement over the release-to-bounce distance, 1/m.
pub fn swing_curvature(release_x: f64, pitched_x: Option<f64>, swing: f64) -> f64 {
    match pitched_x.map(|p| release_x - p) {
        Some(l) if l > 0.0 => 2.0 * swing / (l * l),
        _ => 0.0,
    }
}

/// Flight length over which [`standard_swing_degrees`] states swing: release
/// to a good length for pace, metres.
pub const STANDARD_FLIGHT: f64 = 12.0;

/// Swing in degrees as if the same curve had been bowled over
/// [`STANDARD_FLIGHT`]. Unlike [`swing_degrees`] it does not grow with a fuller
/// length, so balls of different lengths are fair evidence of how much the
/// ball is swinging.
pub fn standard_swing_degrees(curvature: f64) -> f64 {
    deg(atan(0.5 * curvature * STANDARD_FLIGHT))
}

/// Track a delivery path up to the stumps. `stopped` is where bat or body
/// interrupted it.
pub(crate) fn track(
    path: &DeliveryPath,
    release_pos: Vec3,
    release_vel: Vec3,
    hand: Handedness,
    stopped: Option<(PathSample, Interceptor)>,
) -> BallTrack {
    let point = |t: f64, p: Vec3| TrackPoint {
        t,
        x: p.x,
        off: y_to_off(p.y, hand),
        z: p.z,
    };
    let crossing = path.at_x(0.0);
    let end_t = crossing.map(|s| s.t).unwrap_or_else(|| path.last().t);

    let mut pts = Vec::with_capacity(1 + (end_t / STEP) as usize + 4);
    let mut next = f64::NEG_INFINITY;
    for s in path.samples.iter().take_while(|s| s.t <= end_t) {
        if s.t >= next {
            pts.push(point(s.t, s.pos));
            next = s.t + STEP;
        }
    }
    pts.extend(
        path.bounces
            .iter()
            .filter(|b| b.t < end_t)
            .map(|b| point(b.t, b.pos)),
    );
    pts.extend(crossing.map(|s| point(s.t, s.pos)));
    pts.sort_by(|a, b| a.t.total_cmp(&b.t));
    pts.dedup_by(|a, b| (a.t - b.t).abs() < 1e-6);

    let bounce = path.first_bounce().filter(|b| b.pos.x > -0.5);
    let pitched = bounce.filter(|b| b.pos.x > 0.0).map(|b| point(b.t, b.pos));
    let (swing, deviation) = movement(path, release_pos, release_vel, hand);
    let swing = swing.unwrap_or(0.0);
    let pitched_x = bounce.map(|b| b.pos.x);
    let stopped = stopped.map(|(s, by)| Interception {
        by,
        at: point(s.t, s.pos),
        line: stump_line(y_to_off(s.pos.y, hand)),
    });
    BallTrack {
        release: point(path.samples[0].t, release_pos),
        speed_kmh: release_vel.len() * 3.6,
        pitched,
        pitched_line: pitched.map(|p| stump_line(p.off)),
        swing,
        deviation,
        swing_deg: swing_degrees(release_pos.x, pitched_x, swing),
        deviation_deg: deviation_degrees(pitched_x, deviation),
        swing_curvature: swing_curvature(release_pos.x, pitched_x, swing),
        path: pts,
        stopped,
        stumps: crossing.map(|s| AtStumps {
            off: y_to_off(s.pos.y, hand),
            z: s.pos.z,
            verdict: stumps_verdict(&s),
            projected: stopped.is_some_and(|i| i.at.t < s.t),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_follow_the_chord_from_release_and_from_the_bounce() {
        // 8 cm of swing over 12 m of flight is about a third of a degree.
        let sw = swing_degrees(19.2, Some(7.2), 0.08);
        assert!((sw - 0.382).abs() < 0.001, "{sw}");
        assert!((swing_degrees(19.2, Some(7.2), -0.08) + sw).abs() < 1e-12);
        // 18 cm of turn from a ball pitching 5 m out is about 2 degrees.
        let dv = deviation_degrees(Some(5.0), 0.18);
        assert!((dv - 2.062).abs() < 0.001, "{dv}");
        // Curvature does not depend on length: the same curve swings 4x as far over 2x the flight.
        let k1 = swing_curvature(19.0, Some(9.0), 0.05);
        let k2 = swing_curvature(19.0, Some(-1.0), 0.20);
        assert!((k1 - k2).abs() < 1e-12 && (k1 - 0.001).abs() < 1e-12);
        // Full tosses and balls pitching behind the stumps have no angle.
        assert_eq!(swing_degrees(19.0, None, 0.1), 0.0);
        assert_eq!(deviation_degrees(Some(-0.2), 0.1), 0.0);
    }
}
