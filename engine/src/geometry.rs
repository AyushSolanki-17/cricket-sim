//! Canonical coordinate system and pitch geometry (MASTER_SPEC §9.2).
//!
//! **Delivery (world) frame**, SI units, fixed for the duration of an over:
//! - origin: base of the striker's middle stump;
//! - `+x`: down the pitch towards the bowler's stumps (at `x = PITCH_LENGTH`);
//! - `+z`: up;
//! - `+y`: completes a right-handed frame — the bowler's right as they run in.
//!
//! The off side of a right-handed batter is `-y`; of a left-hander, `+y`.
//! Batter-relative quantities (line, field angles) use **off side positive**
//! and convert through [`Handedness::off_sign`], so one code path serves both
//! hands (§9.2: "handedness through geometry transforms, not duplicate logic").
//!
//! **Ground frame**: origin at the pitch centre, `+x` towards end B. It never
//! moves. When the striker is at end A the world frame is the ground frame
//! shifted by half a pitch; at end B it is additionally rotated 180°.

use crate::math::{atan2, clamp, cos, deg, rad, sin, Vec2};
use serde::{Deserialize, Serialize};

pub const PITCH_LENGTH: f64 = 20.12;
pub const HALF_PITCH: f64 = PITCH_LENGTH / 2.0;
/// Popping crease distance in front of the stumps.
pub const POPPING_CREASE: f64 = 1.22;
/// Bowler's popping crease x in the world frame.
pub const BOWLER_POPPING_X: f64 = PITCH_LENGTH - POPPING_CREASE;
/// Distance between the two popping creases.
pub const RUN_LENGTH: f64 = PITCH_LENGTH - 2.0 * POPPING_CREASE;
/// Return creases are this far either side of the middle-stump line.
pub const RETURN_CREASE_HALF: f64 = 1.32;
pub const PITCH_HALF_WIDTH: f64 = 1.525;
pub const STUMP_HEIGHT: f64 = 0.711;
/// Top of the bails.
pub const BAIL_TOP: f64 = 0.724;
pub const WICKET_HALF_WIDTH: f64 = 0.1143;
pub const BALL_RADIUS: f64 = 0.0360;
pub const BALL_MASS: f64 = 0.160;
pub const BALL_AREA: f64 = std::f64::consts::PI * BALL_RADIUS * BALL_RADIUS;
/// Radius of the fielding-restriction circle (30 yards), centred on each middle stump.
pub const INNER_CIRCLE_RADIUS: f64 = 27.43;
pub const GRAVITY: f64 = 9.80665;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Handedness {
    Right,
    Left,
}

impl Handedness {
    /// World-`y` sign of the batter's off side.
    #[inline]
    pub fn off_sign(self) -> f64 {
        match self {
            Handedness::Right => -1.0,
            Handedness::Left => 1.0,
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Handedness::Right => "RHB",
            Handedness::Left => "LHB",
        }
    }
}

/// Batter-frame lateral (off positive) → world `y`.
#[inline]
pub fn off_to_y(off: f64, hand: Handedness) -> f64 {
    off * hand.off_sign()
}

/// World `y` → batter-frame lateral (off positive).
#[inline]
pub fn y_to_off(y: f64, hand: Handedness) -> f64 {
    y * hand.off_sign()
}

/// A field location in the batter's frame: `angle_deg` measured from straight
/// down the ground (0°) with the off side positive (keeper ≈ ±180°), and
/// `dist` metres from the striker's stumps.
pub fn polar_to_world(angle_deg: f64, dist: f64, hand: Handedness) -> Vec2 {
    let a = rad(angle_deg);
    Vec2::new(dist * cos(a), off_to_y(dist * sin(a), hand))
}

/// Inverse of [`polar_to_world`]: `(angle_deg, dist)`.
pub fn world_to_polar(p: Vec2, hand: Handedness) -> (f64, f64) {
    let off = y_to_off(p.y, hand);
    (deg(atan2(off, p.x)), p.len())
}

/// Inside the 30-yard circle: two semicircles around the middle stumps joined by straight lines.
pub fn inside_inner_circle(p: Vec2) -> bool {
    let cx = clamp(p.x, 0.0, PITCH_LENGTH);
    Vec2::new(p.x - cx, p.y).len() <= INNER_CIRCLE_RADIUS
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum End {
    A,
    B,
}

impl End {
    pub fn other(self) -> End {
        match self {
            End::A => End::B,
            End::B => End::A,
        }
    }
}

/// Ground-frame point → world frame, given the end the striker stands at.
pub fn ground_to_world(p: Vec2, striker_end: End) -> Vec2 {
    match striker_end {
        End::A => Vec2::new(p.x + HALF_PITCH, p.y),
        End::B => Vec2::new(HALF_PITCH - p.x, -p.y),
    }
}

/// World-frame point → ground frame.
pub fn world_to_ground(p: Vec2, striker_end: End) -> Vec2 {
    match striker_end {
        End::A => Vec2::new(p.x - HALF_PITCH, p.y),
        End::B => Vec2::new(HALF_PITCH - p.x, -p.y),
    }
}

/// Ground-frame direction → world frame.
pub fn ground_dir_to_world(d: Vec2, striker_end: End) -> Vec2 {
    match striker_end {
        End::A => d,
        End::B => -d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_round_trip_both_hands() {
        for hand in [Handedness::Right, Handedness::Left] {
            for &(a, d) in &[(0.0, 30.0), (60.0, 25.0), (-95.0, 70.0), (170.0, 18.0)] {
                let p = polar_to_world(a, d, hand);
                let (a2, d2) = world_to_polar(p, hand);
                assert!((a - a2).abs() < 1e-9 && (d - d2).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn off_side_is_mirrored() {
        // Cover for a right-hander is on the bowler's left (-y); for a left-hander on the right.
        assert!(polar_to_world(60.0, 25.0, Handedness::Right).y < 0.0);
        assert!(polar_to_world(60.0, 25.0, Handedness::Left).y > 0.0);
    }

    #[test]
    fn ground_world_round_trip() {
        for end in [End::A, End::B] {
            let p = Vec2::new(12.3, -40.1);
            let w = ground_to_world(p, end);
            let g = world_to_ground(w, end);
            assert!((p - g).len() < 1e-12);
        }
        // Bowler's stumps always land at x = PITCH_LENGTH.
        assert!(
            (ground_to_world(Vec2::new(HALF_PITCH, 0.0), End::A).x - PITCH_LENGTH).abs() < 1e-12
        );
        assert!(
            (ground_to_world(Vec2::new(-HALF_PITCH, 0.0), End::B).x - PITCH_LENGTH).abs() < 1e-12
        );
    }

    #[test]
    fn inner_circle_shape() {
        assert!(inside_inner_circle(Vec2::new(10.0, 27.0)));
        assert!(!inside_inner_circle(Vec2::new(10.0, 28.0)));
        assert!(inside_inner_circle(Vec2::new(-27.0, 0.0)));
        assert!(!inside_inner_circle(Vec2::new(-28.0, 0.0)));
    }
}
