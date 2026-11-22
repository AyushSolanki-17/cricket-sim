//! Batting: shot repertoire, perception, decision and contact (MASTER_SPEC §8).
//!
//! The flow for one delivery:
//! 1. [`perception`] builds the ball the batter *believes* is coming — from the
//!    release cues they read (or misread) and the pitch they expect — plus
//!    observation noise that grows the less time they have.
//! 2. [`footwork`] commits the feet: premeditated before release, or front or
//!    back from the perceived length (or neither: caught on the crease).
//! 3. [`decision`] picks a shot those feet allow against that believed ball,
//!    the field, and the batting intent.
//! 4. [`contact`] aims the bat at the believed ball, corrects late towards the
//!    true ball where reaction time allows, adds execution error, and resolves
//!    the geometry of bat against the *true* ball: middle, edge or miss.
//!    [`technique`] decides where the bat plane and pads are, and how the
//!    batter's habits bend the bat's path.

pub mod contact;
pub mod decision;
pub mod footwork;
pub mod knowledge;
pub mod perception;
pub mod technique;

use crate::players::BattingSkills;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shot {
    Leave,
    ForwardDefence,
    BackDefence,
    StraightDrive,
    CoverDrive,
    OnDrive,
    Flick,
    Glance,
    Punch,
    SquareCut,
    LateCut,
    Pull,
    Hook,
    Sweep,
    SlogSweep,
    ReverseSweep,
    LoftedDrive,
    InsideOut,
    Slog,
    Scoop,
    UpperCut,
    AdvanceLoft,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Footwork {
    Front,
    Back,
    /// Down the pitch to a spinner.
    Advance,
    /// Stays in the crease (ramps, glances, slogs).
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatPlane {
    Vertical,
    Horizontal,
    None,
}

pub struct ShotSpec {
    pub shot: Shot,
    pub name: &'static str,
    /// The feet the shot is played from (see [`footwork::allows`]).
    pub footwork: Footwork,
    pub plane: BatPlane,
    /// Natural direction arc, batter frame degrees (0 = straight, off positive).
    pub arc: (f64, f64),
    /// Intended launch elevation, degrees.
    pub launch: f64,
    /// Bat speed at contact for a full-power swing, m/s.
    pub bat_speed: f64,
    /// Ideal pitching length, pace-equivalent metres from the stumps. Playing
    /// the shot to a ball outside it costs precision.
    pub len: (f64, f64),
    /// Ideal line at the contact plane, off positive.
    pub line: (f64, f64),
    /// Ideal ball height at the contact plane.
    pub height: (f64, f64),
    pub skill: fn(&BattingSkills) -> f64,
    /// Scales execution error.
    pub difficulty: f64,
    pub lofted: bool,
    pub attacking: bool,
    /// +1 if an early bat closes the face towards leg; -1 for reverse shots.
    pub timing_sign: f64,
    pub spin_only: bool,
}

fn s_defence(b: &BattingSkills) -> f64 {
    b.defence
}
fn s_drive(b: &BattingSkills) -> f64 {
    b.drive
}
fn s_flick(b: &BattingSkills) -> f64 {
    0.5 * (b.drive + b.timing)
}
fn s_control(b: &BattingSkills) -> f64 {
    b.bat_control
}
fn s_back(b: &BattingSkills) -> f64 {
    0.5 * (b.back_foot + b.drive)
}
fn s_cut_pull(b: &BattingSkills) -> f64 {
    b.cut_pull
}
fn s_sweep(b: &BattingSkills) -> f64 {
    b.sweep
}
fn s_lofted(b: &BattingSkills) -> f64 {
    b.lofted
}
fn s_power(b: &BattingSkills) -> f64 {
    0.5 * (b.power + b.lofted)
}

macro_rules! shot {
    ($shot:ident, $name:expr, $fw:ident, $plane:ident, $arc:expr, $launch:expr, $bs:expr, $len:expr, $line:expr, $h:expr, $skill:ident, $diff:expr, $lofted:expr, $att:expr, $ts:expr, $spin:expr) => {
        ShotSpec {
            shot: Shot::$shot,
            name: $name,
            footwork: Footwork::$fw,
            plane: BatPlane::$plane,
            arc: $arc,
            launch: $launch,
            bat_speed: $bs,
            len: $len,
            line: $line,
            height: $h,
            skill: $skill,
            difficulty: $diff,
            lofted: $lofted,
            attacking: $att,
            timing_sign: $ts,
            spin_only: $spin,
        }
    };
}

pub static SHOTS: &[ShotSpec] = &[
    shot!(
        Leave,
        "leave",
        Front,
        None,
        (0.0, 0.0),
        0.0,
        0.0,
        (0.0, 30.0),
        (-9.0, 9.0),
        (0.0, 9.0),
        s_defence,
        1.0,
        false,
        false,
        1.0,
        false
    ),
    shot!(
        ForwardDefence,
        "forward defence",
        Front,
        Vertical,
        (-25.0, 30.0),
        -12.0,
        4.0,
        (2.0, 7.5),
        (-0.2, 0.4),
        (0.05, 0.95),
        s_defence,
        0.7,
        false,
        false,
        1.0,
        false
    ),
    shot!(
        BackDefence,
        "back-foot defence",
        Back,
        Vertical,
        (-30.0, 30.0),
        -15.0,
        3.0,
        (6.5, 12.0),
        (-0.25, 0.4),
        (0.5, 1.45),
        s_defence,
        0.8,
        false,
        false,
        1.0,
        false
    ),
    shot!(
        StraightDrive,
        "straight drive",
        Front,
        Vertical,
        (-12.0, 12.0),
        2.0,
        20.0,
        (0.8, 5.0),
        (-0.12, 0.15),
        (0.0, 0.85),
        s_drive,
        1.0,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        CoverDrive,
        "cover drive",
        Front,
        Vertical,
        (35.0, 75.0),
        3.0,
        20.0,
        (0.8, 5.0),
        (0.12, 0.7),
        (0.0, 0.85),
        s_drive,
        1.15,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        OnDrive,
        "on drive",
        Front,
        Vertical,
        (-35.0, -8.0),
        2.0,
        19.0,
        (0.8, 5.0),
        (-0.25, 0.05),
        (0.0, 0.85),
        s_drive,
        1.15,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        Flick,
        "flick",
        Front,
        Vertical,
        (-85.0, -35.0),
        3.0,
        18.0,
        (0.8, 6.0),
        (-0.5, -0.02),
        (0.0, 0.9),
        s_flick,
        1.0,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        Glance,
        "leg glance",
        Stay,
        Vertical,
        (-155.0, -115.0),
        -3.0,
        8.0,
        (2.0, 9.0),
        (-0.55, -0.08),
        (0.2, 1.2),
        s_control,
        1.0,
        false,
        false,
        1.0,
        false
    ),
    shot!(
        Punch,
        "back-foot punch",
        Back,
        Vertical,
        (10.0, 55.0),
        0.0,
        18.0,
        (6.0, 9.5),
        (0.0, 0.5),
        (0.55, 1.2),
        s_back,
        1.1,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        SquareCut,
        "square cut",
        Back,
        Horizontal,
        (78.0, 110.0),
        -3.0,
        23.0,
        (6.5, 12.0),
        (0.35, 1.05),
        (0.45, 1.35),
        s_cut_pull,
        1.15,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        LateCut,
        "late cut",
        Back,
        Horizontal,
        (118.0, 150.0),
        -4.0,
        10.0,
        (5.5, 11.0),
        (0.3, 0.9),
        (0.3, 1.1),
        s_control,
        1.25,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        Pull,
        "pull",
        Back,
        Horizontal,
        (-115.0, -55.0),
        6.0,
        24.0,
        (8.5, 13.0),
        (-0.4, 0.4),
        (0.8, 1.6),
        s_cut_pull,
        1.15,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        Hook,
        "hook",
        Back,
        Horizontal,
        (-155.0, -100.0),
        22.0,
        25.0,
        (10.5, 15.0),
        (-0.45, 0.3),
        (1.35, 2.2),
        s_cut_pull,
        1.5,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        Sweep,
        "sweep",
        Front,
        Horizontal,
        (-120.0, -75.0),
        3.0,
        17.0,
        (2.0, 6.5),
        (-0.45, 0.25),
        (0.05, 0.75),
        s_sweep,
        1.2,
        false,
        true,
        1.0,
        false
    ),
    shot!(
        SlogSweep,
        "slog sweep",
        Front,
        Horizontal,
        (-75.0, -40.0),
        30.0,
        26.0,
        (2.0, 6.0),
        (-0.35, 0.35),
        (0.05, 0.8),
        s_sweep,
        1.4,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        ReverseSweep,
        "reverse sweep",
        Front,
        Horizontal,
        (95.0, 145.0),
        4.0,
        16.0,
        (2.0, 6.5),
        (-0.15, 0.55),
        (0.05, 0.75),
        s_sweep,
        1.5,
        false,
        true,
        -1.0,
        false
    ),
    shot!(
        LoftedDrive,
        "lofted drive",
        Front,
        Vertical,
        (-25.0, 25.0),
        30.0,
        28.0,
        (0.5, 5.5),
        (-0.25, 0.35),
        (0.0, 0.95),
        s_lofted,
        1.25,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        InsideOut,
        "inside-out loft",
        Front,
        Vertical,
        (30.0, 70.0),
        26.0,
        26.0,
        (1.5, 6.0),
        (-0.15, 0.5),
        (0.0, 0.95),
        s_lofted,
        1.4,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        Slog,
        "slog",
        Stay,
        Horizontal,
        (-65.0, -25.0),
        32.0,
        30.0,
        (1.0, 7.0),
        // Across the line from middle and leg; a ball wider of off stump has to be dragged.
        (-0.35, 0.15),
        (0.1, 1.3),
        s_power,
        1.4,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        Scoop,
        "scoop",
        Stay,
        Horizontal,
        (-178.0, -150.0),
        35.0,
        10.0,
        (0.5, 4.0),
        (-0.25, 0.3),
        (0.0, 0.7),
        s_control,
        1.7,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        UpperCut,
        "upper cut",
        Back,
        Horizontal,
        (118.0, 150.0),
        28.0,
        18.0,
        (9.5, 14.0),
        (0.25, 0.9),
        (1.0, 2.0),
        s_cut_pull,
        1.4,
        true,
        true,
        1.0,
        false
    ),
    shot!(
        AdvanceLoft,
        "down the track and lofted",
        Advance,
        Vertical,
        (-25.0, 25.0),
        28.0,
        28.0,
        (2.5, 7.5),
        (-0.3, 0.4),
        (0.0, 1.0),
        s_lofted,
        1.35,
        true,
        true,
        1.0,
        true
    ),
];

pub fn spec(shot: Shot) -> &'static ShotSpec {
    SHOTS
        .iter()
        .find(|s| s.shot == shot)
        .expect("shot in catalogue")
}

/// Distance of `x` outside the window `(lo, hi)`; 0 inside.
#[inline]
pub fn outside(x: f64, w: (f64, f64)) -> f64 {
    if x < w.0 {
        w.0 - x
    } else if x > w.1 {
        x - w.1
    } else {
        0.0
    }
}
