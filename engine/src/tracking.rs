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
use crate::math::Vec3;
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
        swing: swing.unwrap_or(0.0),
        deviation,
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
