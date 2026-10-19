//! Where a batter's technique puts the bat and the body (MASTER_SPEC §8.4).
//!
//! Skill ratings say how *precisely* a batter plays; technique says *what*
//! their body does. A long stride meets the ball nearer the pitch; a
//! back-and-across trigger starts the batter on off stump, so the pads are in
//! line more often; a head that falls to the off side drags the bat across the
//! line and the front pad in front of the stumps; a wide gate between bat and
//! pad lets the ball that moves in through to the stumps. None of these decide
//! an outcome: they move bat and pads, and the ball's true path does the rest.

use super::{spec, BatPlane, Footwork, Shot};
use crate::math::clamp;
use crate::players::BattingTechnique;
use serde::{Deserialize, Serialize};

/// A technical weakness that measurably shaped what happened to a ball.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TechniqueFlaw {
    /// Head fell to the off side: beaten on the inside by a ball moving in.
    FallingOver,
    /// The ball went between bat and pad.
    Gate,
    /// Eyes off a short ball: fended or gloved.
    ShortBall,
    /// High backlift: late on a full, fast ball.
    Backlift,
    /// Hard hands: an edge that carried, or a chase at a wide one.
    HardHands,
}

impl TechniqueFlaw {
    pub fn describe(self) -> &'static str {
        match self {
            TechniqueFlaw::FallingOver => "falls over to the off side",
            TechniqueFlaw::Gate => "a gap between bat and pad",
            TechniqueFlaw::ShortBall => "takes the eyes off the short ball",
            TechniqueFlaw::Backlift => "the high backlift is late coming down",
            TechniqueFlaw::HardHands => "pushes at it with hard hands",
        }
    }
}

/// x of the plane where bat meets ball for the footwork actually used.
pub fn plane_x(footwork: Footwork, vs_spin: bool, t: &BattingTechnique) -> f64 {
    match (footwork, vs_spin) {
        (Footwork::Front, false) => 1.95 + 0.3 * (t.stride - 0.5) + 0.08 * t.trigger.max(0.0),
        (Footwork::Front, true) => 2.15 + 0.4 * (t.stride - 0.5) + 0.08 * t.trigger.max(0.0),
        (Footwork::Back, _) => 0.85 - 0.06 * (-t.trigger).max(0.0),
        (Footwork::Advance, true) => 3.4,
        (Footwork::Advance, false) => 2.6,
        (Footwork::Stay, _) => 1.3,
    }
}

/// Off-side shift of the whole body from the trigger movement.
pub fn stance_shift(t: &BattingTechnique) -> f64 {
    0.10 * (-t.trigger).max(0.0)
}

/// Lateral distance by which the bat leads the front pad on a forward shot.
pub fn bat_pad_gap(t: &BattingTechnique) -> f64 {
    0.10 + 0.22 * t.gate
}

/// Shots that clear the front leg out of the way.
fn clears_leg(shot: Shot) -> bool {
    matches!(shot, Shot::Slog | Shot::Scoop)
}

/// Where the leading pad is: (x of the pad plane, off-positive centre).
/// `bat_line` is where the bat went (None if no shot was played).
pub fn pad(
    shot: Shot,
    footwork: Footwork,
    believed_line: f64,
    bat_line: Option<f64>,
    plane: f64,
    t: &BattingTechnique,
) -> (f64, f64) {
    let s = spec(shot);
    let shift = stance_shift(t);
    let across = 0.05 * t.head_fall;
    let (x, c) = match (shot, footwork) {
        (Shot::Leave, _) => (
            1.6,
            clamp(0.5 * believed_line, -0.08, 0.18) + shift + across,
        ),
        (_, Footwork::Stay | Footwork::Front) if clears_leg(shot) => (1.15, -0.30),
        (_, Footwork::Stay) => (1.15, clamp(0.6 * believed_line, -0.12, 0.22) + shift),
        (_, Footwork::Back) => (
            0.75,
            clamp(0.6 * believed_line, -0.12, 0.22) + shift + 0.5 * across,
        ),
        (_, Footwork::Advance) => (plane - 0.3, clamp(believed_line, -0.2, 0.3)),
        // Sweeps: the front pad goes down the line of the ball.
        (_, Footwork::Front) if s.plane == BatPlane::Horizontal => {
            (plane - 0.1, clamp(0.9 * believed_line, -0.2, 0.3) + shift)
        }
        (_, Footwork::Front) => {
            // The pad sits inside the bat; how far inside is the gate. A ball
            // that beats the inside edge goes between the two when the gap is
            // wider than pad + ball (~0.22 m).
            let from_bat = bat_line
                .map(|b| b - bat_pad_gap(t))
                .unwrap_or(0.75 * believed_line - 0.1);
            (plane - 0.2, clamp(from_bat, -0.3, 0.32) + across)
        }
    };
    (x, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::BALL_RADIUS;

    /// Does a ball that just beats the inside edge still find the front pad?
    fn pad_covers_inside_edge(gate: f64) -> bool {
        let t = BattingTechnique {
            gate,
            head_fall: 0.0,
            ..Default::default()
        };
        let bat = 0.05;
        let (_, c) = pad(
            Shot::ForwardDefence,
            Footwork::Front,
            bat,
            Some(bat),
            1.95,
            &t,
        );
        let ball = bat - 0.09;
        (ball - c).abs() <= 0.10 + BALL_RADIUS
    }

    #[test]
    fn a_wide_gate_lets_the_ball_through_between_bat_and_pad() {
        assert!(pad_covers_inside_edge(0.1));
        assert!(!pad_covers_inside_edge(0.95));
    }

    #[test]
    fn falling_over_puts_the_front_pad_across_the_stumps() {
        let upright = BattingTechnique {
            head_fall: 0.0,
            ..Default::default()
        };
        let falls = BattingTechnique {
            head_fall: 1.0,
            ..Default::default()
        };
        let c = |t: &BattingTechnique| {
            pad(Shot::CoverDrive, Footwork::Front, 0.0, Some(0.0), 1.95, t).1
        };
        assert!(c(&falls) > c(&upright) + 0.04);
    }

    #[test]
    fn longer_strides_meet_the_ball_further_down_the_pitch() {
        let short = BattingTechnique {
            stride: 0.0,
            ..Default::default()
        };
        let long = BattingTechnique {
            stride: 1.0,
            ..Default::default()
        };
        for spin in [false, true] {
            assert!(
                plane_x(Footwork::Front, spin, &long)
                    > plane_x(Footwork::Front, spin, &short) + 0.25
            );
            assert!(
                plane_x(Footwork::Front, spin, &short)
                    > plane_x(Footwork::Back, spin, &short) + 0.8
            );
        }
    }
}
