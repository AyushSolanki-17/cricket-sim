//! Data-driven content: squads from compact JSON specs (MASTER_SPEC §22.3).
//!
//! A player is authored as a batting archetype + tier and an optional bowling
//! archetype + tier; the archetype fixes the *shape* of the attribute profile,
//! the tier its level, and a deterministic per-name jitter keeps two players
//! of the same archetype from being identical. Any attribute can still be
//! overridden explicitly.

use crate::delivery::DeliveryFamily::{self, *};
use crate::geometry::Handedness;
use crate::players::*;
use crate::rng::{hash_key, Rng};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatArchetype {
    Anchor,
    AggressiveOpener,
    PowerHitter,
    Finisher,
    Accumulator,
    AllRounder,
    Tailender,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BowlArchetype {
    ExpressPace,
    SwingNewBall,
    DeathSpecialist,
    MediumCutters,
    FingerSpinner,
    WristSpinner,
    PartTimeSpin,
    PartTimeMedium,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlSpec {
    pub arm: BowlingArm,
    pub archetype: BowlArchetype,
    pub tier: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerSpec {
    pub name: String,
    pub bats: Handedness,
    #[serde(default)]
    pub overseas: bool,
    #[serde(default)]
    pub keeper: bool,
    pub batting: BatArchetype,
    pub batting_tier: f64,
    #[serde(default)]
    pub bowling: Option<BowlSpec>,
    #[serde(default = "default_fielding")]
    pub fielding_tier: f64,
}

fn default_fielding() -> f64 {
    65.0
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamSpec {
    pub name: String,
    pub short: String,
    /// Playing XI in batting order.
    pub players: Vec<PlayerSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub short: String,
    /// Playing XI in batting order.
    pub players: Vec<Player>,
}

impl Team {
    pub fn player(&self, id: PlayerId) -> &Player {
        self.players.iter().find(|p| p.id == id).expect("player in team")
    }
    pub fn keeper(&self) -> &Player {
        self.players.iter().find(|p| p.is_keeper()).unwrap_or(&self.players[0])
    }
    pub fn bowlers(&self) -> impl Iterator<Item = &Player> {
        self.players.iter().filter(|p| p.bowling.is_some())
    }
}

impl TeamSpec {
    pub fn build(&self, team_index: u32) -> Result<Team, String> {
        if self.players.len() != 11 {
            return Err(format!("{}: a playing XI needs 11 players, found {}", self.name, self.players.len()));
        }
        let overseas = self.players.iter().filter(|p| p.overseas).count();
        if overseas > 4 {
            return Err(format!("{}: {overseas} overseas players in the XI (IPL limit is 4)", self.name));
        }
        if self.players.iter().filter(|p| p.keeper).count() != 1 {
            return Err(format!("{}: exactly one wicketkeeper required", self.name));
        }
        let bowlers = self.players.iter().filter(|p| p.bowling.is_some()).count();
        if bowlers < 5 {
            return Err(format!("{}: need at least five bowling options to cover 20 overs, found {bowlers}", self.name));
        }
        let players = self.players.iter().enumerate().map(|(i, s)| build_player(s, team_index * 100 + i as u32 + 1)).collect();
        Ok(Team { name: self.name.clone(), short: self.short.clone(), players })
    }
}

fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01B3))
}

pub fn build_player(spec: &PlayerSpec, id: PlayerId) -> Player {
    let mut rng = Rng::from_seed(hash_key(name_hash(&spec.name), &[id as u64]));
    let mut j = |base: f64| (base + rng.gauss(0.0, 3.0)).clamp(5.0, 99.0);
    let t = spec.batting_tier;
    use BatArchetype::*;
    // (vs_pace, vs_spin, front, back, defence, drive, cut_pull, sweep, lofted, control, timing, power, running, leave, reading, placement, aggression)
    let o: [f64; 17] = match spec.batting {
        Anchor => [4., 3., 4., 3., 8., 4., 0., 0., -10., 6., 5., -8., 2., 8., 3., 5., 35.],
        AggressiveOpener => [3., -3., 2., 3., -4., 5., 5., -2., 6., 0., 3., 5., 2., -2., 0., 2., 74.],
        PowerHitter => [-2., -6., -2., 2., -10., 0., 3., -5., 10., -5., -2., 14., -2., -8., -4., -3., 84.],
        Finisher => [0., 2., 0., 2., -6., 2., 2., 5., 8., 2., 3., 8., 6., -4., 2., 4., 76.],
        Accumulator => [1., 6., 3., 2., 4., 3., 1., 6., -4., 6., 4., -6., 6., 3., 4., 8., 50.],
        AllRounder => [-3., -2., -2., -2., -3., -2., 0., 0., 4., -3., -2., 4., 0., -4., -3., -2., 65.],
        Tailender => [-6., -6., -5., -5., 0., -8., -6., -8., -4., -8., -6., 0., -4., -6., -6., -8., 55.],
    };
    let batting = BattingSkills {
        vs_pace: j(t + o[0]),
        vs_spin: j(t + o[1]),
        front_foot: j(t + o[2]),
        back_foot: j(t + o[3]),
        defence: j(t + o[4]),
        drive: j(t + o[5]),
        cut_pull: j(t + o[6]),
        sweep: j(t + o[7]),
        lofted: j(t + o[8]),
        bat_control: j(t + o[9]),
        timing: j(t + o[10]),
        power: j(t + o[11]),
        running: j(t + o[12]),
        leave: j(t + o[13]),
        reading: j(t + o[14]),
        placement: j(t + o[15]),
    };
    let mental = MentalSkills { temperament: j(t.min(80.0) + 2.0), decisions: j(t), aggression: j(o[16]) };
    let ft = spec.fielding_tier;
    let fielding = FieldingSkills {
        reaction: j(ft),
        catching: j(ft + 3.0),
        ground: j(ft),
        throw_power: j(ft),
        throw_accuracy: j(ft - 2.0),
        anticipation: j(ft),
        keeping: if spec.keeper { j(ft + 12.0) } else { j(20.0) },
    };
    let physical = Physical {
        height_m: 1.72 + 0.04 * rng.normal().clamp(-2.0, 2.5),
        sprint_ms: 7.0 + 1.6 * (ft / 100.0) + 0.2 * rng.normal(),
        accel_ms2: 4.0 + 1.0 * (ft / 100.0),
    };
    let bowling = spec.bowling.as_ref().map(|b| build_bowling(b, physical.height_m, &mut rng));
    let role = if spec.keeper {
        Role::WicketKeeper
    } else {
        match (&spec.bowling, spec.batting) {
            (Some(b), BatArchetype::Tailender) if b.tier > 0.0 => Role::Bowler,
            (Some(b), _) if b.tier >= 60.0 => Role::AllRounder,
            _ => Role::Batter,
        }
    };
    Player { id, name: spec.name.clone(), role, overseas: spec.overseas, bats: spec.bats, physical, batting, bowling, fielding, mental }
}

fn build_bowling(b: &BowlSpec, height: f64, rng: &mut Rng) -> BowlingProfile {
    let t = b.tier;
    let (pace_jitter, rpm_jitter) = (rng.gauss(0.0, 1.5), 1.0 + 0.04 * rng.normal());
    let mut j = |base: f64| (base + rng.gauss(0.0, 3.0)).clamp(5.0, 99.0);
    use BowlArchetype::*;
    let style = match b.archetype {
        FingerSpinner | PartTimeSpin => BowlingStyle::FingerSpin,
        WristSpinner => BowlingStyle::WristSpin,
        _ => BowlingStyle::Pace,
    };
    // (pace_kmh, accuracy, consistency, swing, seam, rpm, spin_control, flight, yorker, slower, bouncer, cutters, disguise, stamina, reverse)
    let o: [f64; 15] = match b.archetype {
        ExpressPace => [138.0 + 0.13 * t, -6., -8., -10., 0., 1150., 40., 0., -4., -8., 8., -10., -8., -2., 0.],
        SwingNewBall => [131.0 + 0.08 * t, 4., 3., 12., 4., 1100., 40., 0., -8., -4., -6., -4., -6., 2., -4.],
        DeathSpecialist => [131.0 + 0.09 * t, 0., 2., -10., -5., 1100., 40., 0., 10., 10., 4., 6., 8., 0., 4.],
        MediumCutters => [121.0 + 0.09 * t, 4., 4., -8., 4., 1000., 45., 0., -6., 6., -10., 10., 4., 4., -4.],
        PartTimeMedium => [116.0 + 0.1 * t, -4., -6., -8., 0., 900., 40., 0., -10., -6., -12., 0., -6., -4., -10.],
        FingerSpinner => [83.0 + 0.07 * t, 2., 2., 0., 0., 1800.0 + 10.0 * t, 3., 2., -10., 0., -20., 0., -4., 4., 0.],
        WristSpinner => [79.0 + 0.09 * t, -6., -6., 0., 0., 2000.0 + 12.0 * t, -6., 5., -10., 0., -20., 0., 8., 0., 0.],
        PartTimeSpin => [82.0 + 0.06 * t, -6., -8., 0., 0., 1600.0 + 8.0 * t, -6., -4., -15., -6., -20., 0., -8., -4., 0.],
    };
    let skills = BowlingSkills {
        pace_kmh: o[0] + pace_jitter,
        accuracy: j(t + o[1]),
        consistency: j(t + o[2]),
        swing: j(t + o[3]),
        seam: j(t + o[4]),
        spin_rpm: o[5] * rpm_jitter,
        spin_control: if style.is_spin() { j(t + o[6]) } else { j(o[6]) },
        flight: if style.is_spin() { j(t + o[7]) } else { j(30.0) },
        yorker: j(t + o[8]),
        slower_ball: j(t + o[9]),
        bouncer: j(t + o[10]),
        cutters: j(t + o[11]),
        disguise: j(t + o[12]),
        stamina: j(t + o[13]),
        reverse_swing: j(t + o[14]),
    };
    let (arm_offset, crease, release_scale) = match b.archetype {
        DeathSpecialist => (0.40, 0.35, 1.12),
        ExpressPace => (0.24, 0.2, 1.22),
        SwingNewBall => (0.18, 0.15, 1.2),
        MediumCutters | PartTimeMedium => (0.22, 0.25, 1.18),
        FingerSpinner | PartTimeSpin => (0.18, 0.2, 1.1),
        WristSpinner => (0.24, 0.25, 1.08),
    };
    let action = BowlingAction {
        release_height_m: height * release_scale + 0.03 * rng.normal(),
        arm_offset_m: arm_offset + 0.03 * rng.normal(),
        natural_crease: crease,
        front_foot_margin_m: if style.is_spin() { 0.14 } else { 0.10 + 0.02 * (skills.consistency / 100.0) },
    };
    let repertoire: Vec<DeliveryFamily> = match b.archetype {
        ExpressPace => vec![SeamUp, Outswinger, Inswinger, OffCutter, BackOfHand],
        SwingNewBall => vec![SeamUp, Outswinger, Inswinger, WobbleSeam, OffCutter, KnuckleBall],
        DeathSpecialist => vec![SeamUp, Inswinger, OffCutter, LegCutter, KnuckleBall, BackOfHand],
        MediumCutters | PartTimeMedium => vec![SeamUp, WobbleSeam, OffCutter, LegCutter, KnuckleBall],
        FingerSpinner => vec![StockSpin, Quicker, Slider, TopSpinner, WrongUn],
        WristSpinner => vec![StockSpin, WrongUn, TopSpinner, Slider, Flipper, Quicker],
        PartTimeSpin => vec![StockSpin, Quicker, Slider],
    };
    BowlingProfile { arm: b.arm, style, action, skills, repertoire }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchPreset {
    pub key: String,
    pub profile: crate::pitch::PitchProfile,
}

/// Squads, grounds and pitches bundled with the engine.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub teams: Vec<TeamSpec>,
    pub grounds: Vec<crate::ground::GroundSpec>,
    pub pitches: Vec<PitchPreset>,
}

pub fn catalog() -> Catalog {
    let parse = |s: &str| serde_json::from_str(s).expect("bundled content is valid");
    Catalog {
        teams: vec![parse(include_str!("../../data/teams/mariners.json")), parse(include_str!("../../data/teams/thunder.json"))],
        grounds: vec![
            serde_json::from_str(include_str!("../../data/grounds/harbour_oval.json")).expect("bundled ground"),
            serde_json::from_str(include_str!("../../data/grounds/garden_park.json")).expect("bundled ground"),
        ],
        pitches: ["flat", "turner", "green", "bouncy"]
            .iter()
            .map(|k| PitchPreset { key: k.to_string(), profile: crate::pitch::PitchProfile::by_key(k).expect("preset") })
            .collect(),
    }
}
