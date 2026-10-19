//! Bowling intent and delivery types (MASTER_SPEC §7).
//!
//! A delivery is a structured *intent* — what the hand does (`family`),
//! where the bowler runs in from (`side`, `crease`), and where they are aiming
//! (`length_m`, `line_m`) at what effort. [`execution`] turns it into an actual
//! release; the physics decides everything after that.

pub mod execution;

use crate::players::{BowlingArm, BowlingStyle};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeliveryFamily {
    // Pace
    SeamUp,
    Outswinger,
    Inswinger,
    WobbleSeam,
    OffCutter,
    LegCutter,
    KnuckleBall,
    BackOfHand,
    // Spin
    StockSpin,
    Quicker,
    TopSpinner,
    /// Arm ball (finger spin) / slider (wrist spin): little turn, skids on.
    Slider,
    /// Googly (wrist spin), doosra/carrom ball (finger spin): turns the "wrong" way.
    WrongUn,
    /// Back-spun wrist-spin variation that skids through low.
    Flipper,
}

/// How the bowler's fingers spin the ball, in the heading frame:
/// `turn` about the direction of travel (turns off the pitch through friction),
/// `top` about the left axis (positive = top-spin, negative = back-spin),
/// `side` about the vertical (drift in the air).
#[derive(Clone, Copy, Debug)]
pub struct SpinRecipe {
    pub turn: f64,
    pub top: f64,
    pub side: f64,
    /// Multiplier on the bowler's stock rpm.
    pub rpm: f64,
    /// Turns the opposite way to the bowler's stock ball.
    pub reverses: bool,
}

impl DeliveryFamily {
    pub fn is_pace(self) -> bool {
        use DeliveryFamily::*;
        matches!(
            self,
            SeamUp
                | Outswinger
                | Inswinger
                | WobbleSeam
                | OffCutter
                | LegCutter
                | KnuckleBall
                | BackOfHand
        )
    }

    /// Disguised out of the hand: the batter must read it.
    pub fn is_variation(self) -> bool {
        use DeliveryFamily::*;
        matches!(
            self,
            OffCutter
                | LegCutter
                | KnuckleBall
                | BackOfHand
                | Quicker
                | TopSpinner
                | Slider
                | WrongUn
                | Flipper
        )
    }

    pub fn is_slower_ball(self) -> bool {
        matches!(
            self,
            DeliveryFamily::KnuckleBall | DeliveryFamily::BackOfHand
        )
    }

    /// The stock ball a batter assumes if they fail to read this one.
    pub fn stock_for(style: BowlingStyle) -> DeliveryFamily {
        if style.is_spin() {
            DeliveryFamily::StockSpin
        } else {
            DeliveryFamily::SeamUp
        }
    }

    /// Release speed relative to the bowler's stock delivery.
    pub fn pace_factor(self) -> f64 {
        use DeliveryFamily::*;
        match self {
            SeamUp | Outswinger | Inswinger | WobbleSeam | StockSpin => 1.0,
            OffCutter | LegCutter => 0.88,
            KnuckleBall => 0.80,
            BackOfHand => 0.77,
            Quicker => 1.12,
            TopSpinner | WrongUn => 0.97,
            Slider | Flipper => 1.06,
        }
    }

    pub fn spin_recipe(self) -> SpinRecipe {
        use DeliveryFamily::*;
        let r = |turn, top, side, rpm, reverses| SpinRecipe {
            turn,
            top,
            side,
            rpm,
            reverses,
        };
        match self {
            SeamUp | Outswinger | Inswinger => r(0.0, -1.0, 0.0, 1.0, false),
            WobbleSeam => r(0.1, -0.9, 0.0, 0.8, false),
            OffCutter => r(0.8, -0.35, 0.15, 1.25, false),
            LegCutter => r(0.8, -0.35, 0.15, 1.25, true),
            KnuckleBall => r(0.1, -0.3, 0.05, 0.25, false),
            BackOfHand => r(0.3, 0.7, 0.1, 0.6, false),
            StockSpin => r(0.7, 0.45, 0.45, 1.0, false),
            Quicker => r(0.55, 0.2, 0.3, 0.85, false),
            TopSpinner => r(0.15, 1.0, 0.1, 1.0, false),
            Slider => r(0.1, -0.5, 0.15, 0.6, false),
            WrongUn => r(0.7, 0.45, 0.4, 0.95, true),
            Flipper => r(0.1, -0.95, 0.1, 0.8, false),
        }
    }

    /// Sign of turn off the pitch in the world frame: +1 = towards +y (the
    /// bowler's right). Off-breaks and off-cutters from a right-armer turn to
    /// the right; leg-breaks to the left; left-armers mirror; wrong'uns flip.
    pub fn turn_sign(self, arm: BowlingArm, style: BowlingStyle) -> f64 {
        let base = match style {
            BowlingStyle::WristSpin => -1.0,
            _ => 1.0,
        };
        let flip = if self.spin_recipe().reverses {
            -1.0
        } else {
            1.0
        };
        arm.sign() * base * flip
    }

    pub fn label(self, style: BowlingStyle, arm: BowlingArm) -> &'static str {
        use DeliveryFamily::*;
        match self {
            SeamUp => "seam-up",
            Outswinger => "outswinger",
            Inswinger => "inswinger",
            WobbleSeam => "wobble seam",
            OffCutter => "off-cutter",
            LegCutter => "leg-cutter",
            KnuckleBall => "knuckle ball",
            BackOfHand => "back-of-the-hand slower ball",
            StockSpin => match (style, arm) {
                (BowlingStyle::WristSpin, BowlingArm::Right) => "leg-break",
                (BowlingStyle::WristSpin, BowlingArm::Left) => "left-arm wrist spin",
                (_, BowlingArm::Right) => "off-break",
                (_, BowlingArm::Left) => "left-arm orthodox",
            },
            Quicker => "quicker one",
            TopSpinner => "top-spinner",
            Slider => match style {
                BowlingStyle::WristSpin => "slider",
                _ => "arm ball",
            },
            WrongUn => match style {
                BowlingStyle::WristSpin => "googly",
                _ => "carrom ball",
            },
            Flipper => "flipper",
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SideOfWicket {
    Over,
    Around,
}

/// Length bands as distances from the striker's stumps.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LengthBand {
    Yorker,
    Full,
    Good,
    BackOfLength,
    Short,
    Bouncer,
}

impl LengthBand {
    pub const ALL: [LengthBand; 6] = [
        LengthBand::Yorker,
        LengthBand::Full,
        LengthBand::Good,
        LengthBand::BackOfLength,
        LengthBand::Short,
        LengthBand::Bouncer,
    ];

    pub fn metres(self, spin: bool) -> f64 {
        use LengthBand::*;
        match (self, spin) {
            (Yorker, false) => 1.25,
            (Full, false) => 3.5,
            (Good, false) => 6.0,
            (BackOfLength, false) => 8.0,
            (Short, false) => 10.0,
            (Bouncer, false) => 12.0,
            (Yorker, true) => 1.5,
            (Full, true) => 3.0,
            (Good, true) => 4.3,
            (BackOfLength, true) => 5.4,
            (Short, true) => 6.8,
            (Bouncer, true) => 8.5,
        }
    }

    pub fn classify(len: f64, spin: bool) -> LengthBand {
        use LengthBand::*;
        let bands = [Yorker, Full, Good, BackOfLength, Short, Bouncer];
        let mut best = Good;
        let mut best_d = f64::INFINITY;
        for b in bands {
            let d = (b.metres(spin) - len).abs();
            if d < best_d {
                best_d = d;
                best = b;
            }
        }
        best
    }

    pub fn name(self) -> &'static str {
        use LengthBand::*;
        match self {
            Yorker => "yorker",
            Full => "full",
            Good => "good length",
            BackOfLength => "back of a length",
            Short => "short",
            Bouncer => "bouncer",
        }
    }
}

/// Named lines, as the ball passes the striker's stumps.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineBand {
    WideOutsideOff,
    OutsideOff,
    FourthStump,
    OffStump,
    Middle,
    LegStump,
    Pads,
}

impl LineBand {
    pub const ALL: [LineBand; 7] = [
        LineBand::WideOutsideOff,
        LineBand::OutsideOff,
        LineBand::FourthStump,
        LineBand::OffStump,
        LineBand::Middle,
        LineBand::LegStump,
        LineBand::Pads,
    ];

    /// Off side positive, metres from middle stump.
    pub fn metres(self) -> f64 {
        use LineBand::*;
        match self {
            WideOutsideOff => line::WIDE_OFF,
            OutsideOff => line::OUTSIDE_OFF,
            FourthStump => line::FOURTH_STUMP,
            OffStump => line::OFF_STUMP,
            Middle => line::MIDDLE,
            LegStump => line::LEG_STUMP,
            Pads => line::PADS,
        }
    }

    pub fn name(self) -> &'static str {
        use LineBand::*;
        match self {
            WideOutsideOff => "wide outside off",
            OutsideOff => "outside off",
            FourthStump => "fourth stump",
            OffStump => "off stump",
            Middle => "middle stump",
            LegStump => "leg stump",
            Pads => "at the pads",
        }
    }
}

/// Line as the ball passes the striker's stumps, off side positive, metres from middle stump.
pub mod line {
    pub const WIDE_OFF: f64 = 0.72;
    pub const OUTSIDE_OFF: f64 = 0.40;
    pub const FOURTH_STUMP: f64 = 0.24;
    pub const OFF_STUMP: f64 = 0.11;
    pub const MIDDLE: f64 = 0.0;
    pub const LEG_STUMP: f64 = -0.11;
    pub const PADS: f64 = -0.22;

    pub fn describe(off: f64) -> &'static str {
        match off {
            x if x > 0.85 => "very wide outside off",
            x if x > 0.45 => "wide outside off",
            x if x > 0.17 => "outside off",
            x if x > 0.06 => "on off stump",
            x if x > -0.06 => "on middle",
            x if x > -0.17 => "on leg stump",
            x if x > -0.40 => "on the pads",
            _ => "down the leg side",
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeliveryIntent {
    pub family: DeliveryFamily,
    pub side: SideOfWicket,
    /// 0 = tight to the stumps, 1 = wide on the return crease.
    pub crease: f64,
    /// Target pitching distance from the striker's stumps, metres.
    pub length_m: f64,
    /// Target line as the ball passes the striker's stumps, off side positive.
    pub line_m: f64,
    /// 0..1 effort; 1 = the family's full pace.
    pub effort: f64,
    /// Spinners: 0 = flat and darted, 1 = tossed up.
    pub flight: f64,
    /// Short tactical label, e.g. "wide yorker".
    pub label: String,
}
