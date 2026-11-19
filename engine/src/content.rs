//! Data-driven content: squads from compact JSON specs (MASTER_SPEC §22.3).
//!
//! A player is authored as a batting archetype + tier and an optional bowling
//! archetype + tier; players without a specialist bowling spec receive a
//! modest part-time profile. The archetype fixes the *shape* of the attribute
//! profile, the tier its level, and deterministic per-name jitter keeps two
//! players of the same archetype from being identical.

use crate::batting::{Shot, SHOTS};
use crate::delivery::DeliveryFamily::{self, *};
use crate::geometry::Handedness;
use crate::players::*;
use crate::rng::{hash_key, Rng};
use crate::rules::{Ruleset, SheetTiming};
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
    /// Overrides the generated natural shape of the stock ball (−1..1, positive away).
    #[serde(default)]
    pub natural_swing: Option<f64>,
    /// Overrides the generated craft (0..1).
    #[serde(default)]
    pub craft: Option<f64>,
}

/// Authored technique traits; anything left out is generated from the archetype.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TechniqueSpec {
    #[serde(default)]
    pub stride: Option<f64>,
    #[serde(default)]
    pub trigger: Option<f64>,
    #[serde(default)]
    pub head_fall: Option<f64>,
    #[serde(default)]
    pub gate: Option<f64>,
    #[serde(default)]
    pub hard_hands: Option<f64>,
    #[serde(default)]
    pub decisiveness: Option<f64>,
    #[serde(default)]
    pub short_ball: Option<f64>,
    #[serde(default)]
    pub backlift: Option<f64>,
    /// Shots this batter never plays.
    #[serde(default)]
    pub avoids: Vec<Shot>,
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
    #[serde(default)]
    pub technique: Option<TechniqueSpec>,
    /// Standing height; generated from the role when absent.
    #[serde(default)]
    pub height_m: Option<f64>,
}

fn default_fielding() -> f64 {
    65.0
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamSpec {
    pub name: String,
    pub short: String,
    /// Captain's name in the selected XI; defaults to the first player for older configs.
    #[serde(default)]
    pub captain: Option<String>,
    /// Playing XI in batting order.
    pub players: Vec<PlayerSpec>,
    /// Additional contracted squad players available for XI selection.
    #[serde(default)]
    pub reserves: Vec<PlayerSpec>,
}

/// A side's choice from its squad: the XI in batting order, the named
/// substitutes, and who captains and keeps wicket. Players are squad ids
/// (see [`TeamSpec::squad`]).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSheet {
    pub players: Vec<PlayerId>,
    pub substitutes: Vec<PlayerId>,
    pub captain: PlayerId,
    pub keeper: PlayerId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub short: String,
    pub captain: PlayerId,
    pub keeper: PlayerId,
    /// The side on the field, in batting order as named.
    pub players: Vec<Player>,
    /// The rest of the squad: named substitutes, players left out, and anyone
    /// replaced during the match. Empty when the XI is fixed before the toss.
    pub bench: Vec<Player>,
    /// Bench players named on the team sheet who may come on.
    pub substitutes: Vec<PlayerId>,
}

impl Team {
    /// Any squad member, on the field or not (scorecards keep replaced players).
    pub fn player(&self, id: PlayerId) -> &Player {
        self.players
            .iter()
            .chain(&self.bench)
            .find(|p| p.id == id)
            .expect("player in team")
    }
    pub fn is_playing(&self, id: PlayerId) -> bool {
        self.players.iter().any(|p| p.id == id)
    }
    pub fn keeper(&self) -> &Player {
        self.players
            .iter()
            .find(|p| p.id == self.keeper)
            .unwrap_or(&self.players[0])
    }
    pub fn bowlers(&self) -> impl Iterator<Item = &Player> {
        self.players
            .iter()
            .filter(|p| p.bowling.is_some() && p.id != self.keeper)
    }
    pub fn overseas_playing(&self) -> usize {
        self.players.iter().filter(|p| p.overseas).count()
    }
    /// Bring `player_in` off the bench in place of `out`, who takes no further
    /// part. `player_in` takes `out`'s place in the batting order.
    pub fn replace(&mut self, out: PlayerId, player_in: PlayerId) {
        let i = self.players.iter().position(|p| p.id == out).expect("out is playing");
        let j = self.bench.iter().position(|p| p.id == player_in).expect("in is on the bench");
        std::mem::swap(&mut self.players[i], &mut self.bench[j]);
        self.substitutes.retain(|&id| id != player_in);
    }
}

/// A squad member's id: the team's hundred plus its place in the squad
/// (`players` first, then `reserves`). Ratings are drawn from the id, so it
/// must not depend on the batting order chosen.
fn squad_id(team_index: u32, index: usize) -> PlayerId {
    team_index * 100 + index as u32 + 1
}

impl TeamSpec {
    /// Every squad member with their id: the suggested XI, then the
    /// reserves. A reserve also listed in the XI is counted once.
    pub fn squad(&self, team_index: u32) -> Vec<(PlayerId, &PlayerSpec)> {
        let reserves = self
            .reserves
            .iter()
            .filter(|r| !self.players.iter().any(|p| p.name == r.name));
        self.players
            .iter()
            .chain(reserves)
            .enumerate()
            .map(|(i, p)| (squad_id(team_index, i), p))
            .collect()
    }

    /// The XI as listed in `players`, with the captain and keeper the spec
    /// names. When the rules pick the XI after the toss this is a provisional
    /// side, and the reserves sit on the bench.
    pub fn build(&self, team_index: u32, rules: &Ruleset) -> Result<Team, String> {
        let squad = self.squad(team_index);
        let (xi, reserves) = squad.split_at(self.players.len());
        validate_xi(&self.name, xi.iter().map(|(_, p)| *p), rules)?;
        let captain = self.captain.as_deref().unwrap_or(&self.players[0].name);
        let captain = xi
            .iter()
            .find(|(_, p)| p.name == captain)
            .ok_or_else(|| format!("{}: captain must be in the playing XI", self.name))?
            .0;
        let keeper = xi.iter().find(|(_, p)| p.keeper).expect("validated").0;
        let bench = match rules.squad.team_sheet {
            SheetTiming::AfterToss => reserves.iter().map(|&(id, p)| build_player(p, id)).collect(),
            SheetTiming::BeforeToss => Vec::new(),
        };
        Ok(Team {
            name: self.name.clone(),
            short: self.short.clone(),
            captain,
            keeper,
            players: xi.iter().map(|&(id, p)| build_player(p, id)).collect(),
            bench,
            substitutes: Vec::new(),
        })
    }

    /// The team a sheet picks from this squad. The chosen keeper gives up
    /// bowling; another keeper in the XI plays as a part-time bowler.
    pub fn build_sheet(
        &self,
        team_index: u32,
        rules: &Ruleset,
        sheet: &TeamSheet,
    ) -> Result<Team, String> {
        let name = &self.name;
        let squad = self.squad(team_index);
        let find = |id: PlayerId| {
            squad
                .iter()
                .find(|(i, _)| *i == id)
                .map(|&(_, p)| p)
                .ok_or_else(|| format!("{name}: player {id} is not in the squad"))
        };
        let mut picked: Vec<PlayerId> = Vec::new();
        for &id in sheet.players.iter().chain(&sheet.substitutes) {
            find(id)?;
            if picked.contains(&id) {
                return Err(format!("{name}: {} is named twice", find(id)?.name));
            }
            picked.push(id);
        }
        if sheet.substitutes.len() > rules.squad.substitutes {
            return Err(format!(
                "{name}: name at most {} substitutes, found {}",
                rules.squad.substitutes,
                sheet.substitutes.len()
            ));
        }
        if !sheet.players.contains(&sheet.keeper) {
            return Err(format!("{name}: choose a wicketkeeper in the playing XI"));
        }
        if !sheet.players.contains(&sheet.captain) {
            return Err(format!("{name}: captain must be in the playing XI"));
        }
        let xi: Vec<(PlayerId, PlayerSpec)> = sheet
            .players
            .iter()
            .map(|&id| {
                let mut spec = find(id)?.clone();
                spec.keeper = id == sheet.keeper;
                if spec.keeper {
                    spec.bowling = None;
                }
                Ok((id, spec))
            })
            .collect::<Result<_, String>>()?;
        validate_xi(name, xi.iter().map(|(_, p)| p), rules)?;
        Ok(Team {
            name: name.clone(),
            short: self.short.clone(),
            captain: sheet.captain,
            keeper: sheet.keeper,
            players: xi.iter().map(|(id, p)| build_player(p, *id)).collect(),
            bench: squad
                .iter()
                .filter(|(id, _)| !sheet.players.contains(id))
                .map(|&(id, p)| build_player(p, id))
                .collect(),
            substitutes: sheet.substitutes.clone(),
        })
    }
}

/// The checks every playing XI must pass under these rules.
fn validate_xi<'a>(
    name: &str,
    xi: impl Iterator<Item = &'a PlayerSpec> + Clone,
    rules: &Ruleset,
) -> Result<(), String> {
    let squad = &rules.squad;
    let size = xi.clone().count();
    if size != squad.side_size {
        return Err(format!(
            "{name}: a playing XI needs {} players, found {size}",
            squad.side_size
        ));
    }
    let overseas = xi.clone().filter(|p| p.overseas).count();
    if let Some(max) = squad.max_overseas.filter(|&max| overseas > max) {
        return Err(format!(
            "{name}: {overseas} overseas players in the XI (the limit is {max})"
        ));
    }
    if xi.clone().filter(|p| p.keeper).count() != 1 {
        return Err(format!("{name}: exactly one wicketkeeper required"));
    }
    if xi.clone().any(|p| p.keeper && p.bowling.is_some()) {
        return Err(format!("{name}: the wicketkeeper cannot bowl"));
    }
    let bowlers = xi.filter(|p| !p.keeper).count();
    if bowlers < squad.min_bowling_options {
        return Err(format!(
            "{name}: need at least {} bowling options to cover {} overs, found {bowlers}",
            squad.min_bowling_options, rules.overs
        ));
    }
    Ok(())
}

fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01B3)
    })
}

pub fn build_player(spec: &PlayerSpec, id: PlayerId) -> Player {
    let mut rng = Rng::from_seed(hash_key(name_hash(&spec.name), &[id as u64]));
    let mut j = |base: f64| (base + rng.gauss(0.0, 3.0)).clamp(5.0, 99.0);
    let t = spec.batting_tier;
    use BatArchetype::*;
    // (vs_pace, vs_spin, front, back, defence, drive, cut_pull, sweep, lofted, control, timing, power, running, leave, reading, placement, aggression)
    let o: [f64; 17] = match spec.batting {
        Anchor => [
            4., 3., 4., 3., 8., 4., 0., 0., -10., 6., 5., -8., 2., 8., 3., 5., 35.,
        ],
        AggressiveOpener => [
            3., -3., 2., 3., -4., 5., 5., -2., 6., 0., 3., 5., 2., -2., 0., 2., 74.,
        ],
        PowerHitter => [
            -2., -6., -2., 2., -10., 0., 3., -5., 10., -5., -2., 14., -2., -8., -4., -3., 84.,
        ],
        Finisher => [
            0., 2., 0., 2., -6., 2., 2., 5., 8., 2., 3., 8., 6., -4., 2., 4., 76.,
        ],
        Accumulator => [
            1., 6., 3., 2., 4., 3., 1., 6., -4., 6., 4., -6., 6., 3., 4., 8., 50.,
        ],
        AllRounder => [
            -3., -2., -2., -2., -3., -2., 0., 0., 4., -3., -2., 4., 0., -4., -3., -2., 65.,
        ],
        Tailender => [
            -6., -6., -5., -5., 0., -8., -6., -8., -4., -8., -6., 0., -4., -6., -6., -8., 55.,
        ],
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
    let mental = MentalSkills {
        temperament: j(t.min(80.0) + 2.0),
        decisions: j(t),
        aggression: j(o[16]),
    };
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
    // Fast bowlers run tall; everyone else spreads around the population.
    let mean_height = match spec.bowling.as_ref().map(|b| b.archetype) {
        Some(BowlArchetype::ExpressPace) => 1.88,
        Some(BowlArchetype::SwingNewBall) => 1.84,
        Some(BowlArchetype::DeathSpecialist) => 1.81,
        Some(BowlArchetype::MediumCutters) => 1.80,
        _ => 1.76,
    };
    let height_draw = mean_height + 0.065 * rng.normal().clamp(-2.2, 2.5);
    let physical = Physical {
        height_m: spec.height_m.unwrap_or(height_draw).clamp(1.5, 2.15),
        sprint_ms: 7.0 + 1.6 * (ft / 100.0) + 0.2 * rng.normal(),
        accel_ms2: 4.0 + 1.0 * (ft / 100.0),
    };
    let bowling = if spec.keeper {
        None
    } else {
        // Missing bowling specs mean a genuine part-time option, not an
        // inability to bowl. Keep it materially weaker than specialist specs.
        let part_time = BowlSpec {
            arm: BowlingArm::Right,
            archetype: BowlArchetype::PartTimeMedium,
            tier: 38.0,
            natural_swing: None,
            craft: None,
        };
        Some(build_bowling(
            spec.bowling.as_ref().unwrap_or(&part_time),
            physical.height_m,
            &mut rng,
            spec,
            id,
        ))
    };
    let role = if spec.keeper {
        Role::WicketKeeper
    } else {
        match (&spec.bowling, spec.batting) {
            (Some(b), BatArchetype::Tailender) if b.tier > 0.0 => Role::Bowler,
            (Some(b), _) if b.tier >= 60.0 => Role::AllRounder,
            _ => Role::Batter,
        }
    };
    let technique = build_technique(spec, id);
    Player {
        id,
        name: spec.name.clone(),
        role,
        overseas: spec.overseas,
        bats: spec.bats,
        physical,
        batting,
        technique,
        bowling,
        fielding,
        mental,
    }
}

/// A separate generator per player for technique, so adding traits never
/// shifts the skill ratings drawn above.
fn technique_rng(spec: &PlayerSpec, id: PlayerId, part: u64) -> Rng {
    Rng::from_seed(hash_key(
        name_hash(&spec.name),
        &[id as u64, 0x5445_4348, part],
    ))
}

fn build_technique(spec: &PlayerSpec, id: PlayerId) -> BattingTechnique {
    let mut rng = technique_rng(spec, id, 0);
    use BatArchetype::*;
    // (stride, trigger, head_fall, gate, hard_hands, decisiveness, short_ball, backlift)
    let o: [f64; 8] = match spec.batting {
        Anchor => [0.62, 0.0, 0.15, 0.15, 0.2, 0.75, 0.65, 0.35],
        AggressiveOpener => [0.55, 0.2, 0.3, 0.3, 0.5, 0.6, 0.55, 0.6],
        PowerHitter => [0.45, -0.1, 0.35, 0.35, 0.6, 0.5, 0.5, 0.8],
        Finisher => [0.5, -0.3, 0.3, 0.25, 0.45, 0.6, 0.55, 0.6],
        Accumulator => [0.55, 0.0, 0.2, 0.2, 0.25, 0.7, 0.55, 0.35],
        AllRounder => [0.5, 0.0, 0.35, 0.35, 0.5, 0.5, 0.45, 0.55],
        Tailender => [0.35, 0.0, 0.5, 0.55, 0.55, 0.3, 0.25, 0.5],
    };
    let mut j = |base: f64| (base + rng.gauss(0.0, 0.1)).clamp(0.0, 1.0);
    let mut t = [
        j(o[0]),
        0.0,
        j(o[2]),
        j(o[3]),
        j(o[4]),
        j(o[5]),
        j(o[6]),
        j(o[7]),
    ];
    t[1] = (o[1] + rng.gauss(0.0, 0.35)).clamp(-1.0, 1.0);
    // Most batters have one weakness bowlers talk about; better players hide it better.
    let size = 0.3 * clamp01(1.0 - (spec.batting_tier - 50.0) / 60.0) + 0.1;
    match rng.below(6) {
        0 => t[2] += size,
        1 => t[3] += size,
        2 => t[6] -= size,
        3 => t[7] += size,
        4 => t[4] += size,
        _ => t[5] -= size,
    }
    let t = t.map(|v| v.clamp(-1.0, 1.0));
    let a = spec.technique.clone().unwrap_or_default();
    let pick = |v: Option<f64>, g: f64, lo: f64| v.unwrap_or(g).clamp(lo, 1.0);
    let repertoire = build_repertoire(spec, id, &a.avoids);
    BattingTechnique {
        stride: pick(a.stride, t[0], 0.0),
        trigger: pick(a.trigger, t[1], -1.0),
        head_fall: pick(a.head_fall, t[2], 0.0),
        gate: pick(a.gate, t[3], 0.0),
        hard_hands: pick(a.hard_hands, t[4], 0.0),
        decisiveness: pick(a.decisiveness, t[5], 0.0),
        short_ball: pick(a.short_ball, t[6], 0.0),
        backlift: pick(a.backlift, t[7], 0.0),
        repertoire,
    }
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Which shots a batter plays, shaped by archetype: anchors don't scoop,
/// finishers ramp and reverse, tailenders mostly swing.
fn build_repertoire(spec: &PlayerSpec, id: PlayerId, avoids: &[Shot]) -> Vec<ShotComfort> {
    use BatArchetype::*;
    use Shot::*;
    let mut rng = technique_rng(spec, id, 1);
    let base = |s: Shot| match s {
        Hook => 0.4,
        Sweep => 0.5,
        SlogSweep => 0.45,
        ReverseSweep => 0.25,
        LoftedDrive => 0.55,
        InsideOut => 0.45,
        Slog => 0.5,
        Scoop => 0.12,
        UpperCut => 0.25,
        AdvanceLoft => 0.4,
        LateCut => 0.4,
        _ => 0.6,
    };
    let delta = |s: Shot| -> f64 {
        match (spec.batting, s) {
            (Anchor, StraightDrive | CoverDrive | OnDrive | ForwardDefence | BackDefence) => 0.15,
            (Anchor, Slog | Scoop) => -0.3,
            (Anchor, LoftedDrive | InsideOut | ReverseSweep | UpperCut | SlogSweep) => -0.15,
            (AggressiveOpener, LoftedDrive | UpperCut) => 0.2,
            (AggressiveOpener, Pull | Hook | Slog | Scoop) => 0.1,
            (AggressiveOpener, Sweep | ReverseSweep) => -0.1,
            (PowerHitter, Slog) => 0.4,
            (PowerHitter, LoftedDrive | SlogSweep) => 0.25,
            (PowerHitter, Hook | Pull | AdvanceLoft) => 0.15,
            (PowerHitter, LateCut | Glance | ReverseSweep) => -0.15,
            (PowerHitter, StraightDrive | CoverDrive | OnDrive) => -0.1,
            (Finisher, Scoop | ReverseSweep) => 0.35,
            (Finisher, InsideOut | Slog) => 0.25,
            (Finisher, UpperCut | SlogSweep) => 0.2,
            (Finisher, LoftedDrive) => 0.15,
            (Accumulator, Sweep | LateCut) => 0.25,
            (Accumulator, ReverseSweep | Glance) => 0.15,
            (Accumulator, Punch) => 0.1,
            (Accumulator, Slog | Hook) => -0.15,
            (AllRounder, Slog) => 0.2,
            (AllRounder, LoftedDrive) => 0.1,
            (Tailender, Slog) => 0.25,
            (Tailender, LateCut | ReverseSweep | Scoop | InsideOut | UpperCut) => -0.25,
            (Tailender, _) => -0.15,
            _ => 0.0,
        }
    };
    SHOTS
        .iter()
        .filter(|s| s.shot != Leave && !avoids.contains(&s.shot))
        .filter_map(|s| {
            let defensive = matches!(s.shot, ForwardDefence | BackDefence);
            let c = clamp01(base(s.shot) + delta(s.shot) + rng.gauss(0.0, 0.1));
            let c = if defensive { c.max(0.35) } else { c };
            (c >= 0.12).then_some(ShotComfort {
                shot: s.shot,
                comfort: c,
            })
        })
        .collect()
}

fn build_bowling(
    b: &BowlSpec,
    height: f64,
    rng: &mut Rng,
    spec: &PlayerSpec,
    id: PlayerId,
) -> BowlingProfile {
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
        ExpressPace => [
            138.0 + 0.13 * t,
            -6.,
            -8.,
            -10.,
            0.,
            1150.,
            40.,
            0.,
            -4.,
            -8.,
            8.,
            -10.,
            -8.,
            -2.,
            0.,
        ],
        SwingNewBall => [
            131.0 + 0.08 * t,
            4.,
            3.,
            12.,
            4.,
            1100.,
            40.,
            0.,
            -8.,
            -4.,
            -6.,
            -4.,
            -6.,
            2.,
            -4.,
        ],
        DeathSpecialist => [
            131.0 + 0.09 * t,
            0.,
            2.,
            -10.,
            -5.,
            1100.,
            40.,
            0.,
            10.,
            10.,
            4.,
            6.,
            8.,
            0.,
            4.,
        ],
        MediumCutters => [
            121.0 + 0.09 * t,
            4.,
            4.,
            -8.,
            4.,
            1000.,
            45.,
            0.,
            -6.,
            6.,
            -10.,
            10.,
            4.,
            4.,
            -4.,
        ],
        PartTimeMedium => [
            116.0 + 0.1 * t,
            -4.,
            -6.,
            -8.,
            0.,
            900.,
            40.,
            0.,
            -10.,
            -6.,
            -12.,
            0.,
            -6.,
            -4.,
            -10.,
        ],
        FingerSpinner => [
            83.0 + 0.07 * t,
            2.,
            2.,
            0.,
            0.,
            1800.0 + 10.0 * t,
            3.,
            2.,
            -10.,
            0.,
            -20.,
            0.,
            -4.,
            4.,
            0.,
        ],
        WristSpinner => [
            79.0 + 0.09 * t,
            -6.,
            -6.,
            0.,
            0.,
            2000.0 + 12.0 * t,
            -6.,
            5.,
            -10.,
            0.,
            -20.,
            0.,
            8.,
            0.,
            0.,
        ],
        PartTimeSpin => [
            82.0 + 0.06 * t,
            -6.,
            -8.,
            0.,
            0.,
            1600.0 + 8.0 * t,
            -6.,
            -4.,
            -15.,
            -6.,
            -20.,
            0.,
            -8.,
            -4.,
            0.,
        ],
    };
    let skills = BowlingSkills {
        pace_kmh: o[0] + pace_jitter,
        accuracy: j(t + o[1]),
        consistency: j(t + o[2]),
        swing: j(t + o[3]),
        seam: j(t + o[4]),
        spin_rpm: o[5] * rpm_jitter,
        spin_control: if style.is_spin() {
            j(t + o[6])
        } else {
            j(o[6])
        },
        flight: if style.is_spin() {
            j(t + o[7])
        } else {
            j(30.0)
        },
        yorker: j(t + o[8]),
        slower_ball: j(t + o[9]),
        bouncer: j(t + o[10]),
        cutters: j(t + o[11]),
        disguise: j(t + o[12]),
        stamina: j(t + o[13]),
        reverse_swing: j(t + o[14]),
    };
    let (arm_offset, crease) = match b.archetype {
        DeathSpecialist => (0.40, 0.35),
        ExpressPace => (0.24, 0.2),
        SwingNewBall => (0.18, 0.15),
        MediumCutters | PartTimeMedium => (0.22, 0.25),
        FingerSpinner | PartTimeSpin => (0.18, 0.2),
        WristSpinner => (0.24, 0.25),
    };
    // The hand at release: shoulder height in the delivery stride (front knee
    // braced, trunk leaning) plus the bowling arm, which reaches less high the
    // further it swings out from the body (a slinger releases lower than a
    // high-arm bowler of the same height). Spinners bowl with a bent, more
    // front-on body.
    let arm_offset_m = (arm_offset + 0.05 * rng.normal()).clamp(0.08, 0.55);
    let shoulder = 0.78 * height;
    let arm = 0.44 * height * if style.is_spin() { 0.88 } else { 1.0 };
    let release_height_m =
        shoulder + (arm * arm - arm_offset_m * arm_offset_m).max(0.0).sqrt() + 0.02 * rng.normal();
    let action = BowlingAction {
        release_height_m,
        arm_offset_m,
        natural_crease: crease,
        front_foot_margin_m: if style.is_spin() {
            0.14
        } else {
            0.10 + 0.02 * (skills.consistency / 100.0)
        },
    };
    let repertoire: Vec<DeliveryFamily> = match b.archetype {
        ExpressPace => vec![SeamUp, Outswinger, Inswinger, OffCutter, BackOfHand],
        SwingNewBall => vec![
            SeamUp,
            Outswinger,
            Inswinger,
            WobbleSeam,
            OffCutter,
            KnuckleBall,
        ],
        DeathSpecialist => vec![
            SeamUp,
            Inswinger,
            OffCutter,
            LegCutter,
            KnuckleBall,
            BackOfHand,
        ],
        MediumCutters | PartTimeMedium => {
            vec![SeamUp, WobbleSeam, OffCutter, LegCutter, KnuckleBall]
        }
        FingerSpinner => vec![StockSpin, Quicker, Slider, TopSpinner, WrongUn],
        WristSpinner => vec![StockSpin, WrongUn, TopSpinner, Slider, Flipper, Quicker],
        PartTimeSpin => vec![StockSpin, Quicker, Slider],
    };
    let mut trng = technique_rng(spec, id, 2);
    let (swing_sd, craft) = match b.archetype {
        SwingNewBall => (0.5, 0.6),
        DeathSpecialist => (0.25, 0.65),
        MediumCutters => (0.25, 0.6),
        ExpressPace => (0.3, 0.45),
        FingerSpinner => (0.0, 0.55),
        WristSpinner => (0.0, 0.6),
        PartTimeSpin | PartTimeMedium => (0.25, 0.3),
    };
    let natural_swing = if style.is_spin() {
        0.0
    } else {
        trng.gauss(0.0, swing_sd).clamp(-1.0, 1.0)
    };
    let craft = clamp01(craft + (t - 60.0) / 150.0 + trng.gauss(0.0, 0.1));
    let technique = BowlingTechnique {
        natural_swing: b.natural_swing.unwrap_or(natural_swing).clamp(-1.0, 1.0),
        craft: clamp01(b.craft.unwrap_or(craft)),
    };
    BowlingProfile {
        arm: b.arm,
        style,
        action,
        skills,
        repertoire,
        technique,
    }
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
    /// Playing-condition presets, playable or not (see `rules::presets`).
    pub rules: Vec<Ruleset>,
}

pub fn catalog() -> Catalog {
    let parse = |s: &str| serde_json::from_str(s).expect("bundled content is valid");
    Catalog {
        teams: vec![
            parse(include_str!("../../data/teams/rcb.json")),
            parse(include_str!("../../data/teams/mi.json")),
            parse(include_str!("../../data/teams/csk.json")),
            parse(include_str!("../../data/teams/pbks.json")),
            parse(include_str!("../../data/teams/gt.json")),
            parse(include_str!("../../data/teams/kkr.json")),
            parse(include_str!("../../data/teams/dc.json")),
            parse(include_str!("../../data/teams/lsg.json")),
            parse(include_str!("../../data/teams/rr.json")),
            parse(include_str!("../../data/teams/srh.json")),
        ],
        grounds: vec![
            serde_json::from_str(include_str!("../../data/grounds/chinnaswamy.json"))
                .expect("bundled ground"),
            serde_json::from_str(include_str!("../../data/grounds/wankhede.json"))
                .expect("bundled ground"),
            serde_json::from_str(include_str!("../../data/grounds/chepauk.json"))
                .expect("bundled ground"),
        ],
        pitches: ["flat", "turner", "green", "bouncy"]
            .iter()
            .map(|k| PitchPreset {
                key: k.to_string(),
                profile: crate::pitch::PitchProfile::by_key(k).expect("preset"),
            })
            .collect(),
        rules: crate::rules::presets::all(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_player_bats_and_every_non_keeper_can_bowl() {
        for (i, spec) in catalog().teams.iter().enumerate() {
            let team = spec.build(i as u32, &Ruleset::ipl()).unwrap();
            assert!(team
                .players
                .iter()
                .all(|player| player.batting.timing > 0.0));
            assert_eq!(
                team.players
                    .iter()
                    .filter(|player| player.bowling.is_some())
                    .count(),
                10
            );
            assert!(team
                .players
                .iter()
                .filter(|player| player.is_keeper())
                .all(|player| player.bowling.is_none()));
            let captain = spec.captain.as_deref().unwrap_or(&spec.players[0].name);
            assert_eq!(team.player(team.captain).name, captain);
        }
    }

    #[test]
    fn selected_captain_is_resolved_from_the_xi_and_selected_keeper_cannot_bowl() {
        let mut spec = catalog().teams[0].clone();
        let captain_name = spec.players[1].name.clone();
        spec.captain = Some(captain_name);
        let old_keeper = spec.players.iter().position(|player| player.keeper).unwrap();
        let new_keeper = (0..spec.players.len()).find(|index| *index != old_keeper).unwrap();
        spec.players[old_keeper].keeper = false;
        spec.players[new_keeper].keeper = true;
        spec.players[new_keeper].bowling = None;

        let team = spec.build(0, &Ruleset::ipl()).unwrap();
        assert_eq!(team.captain, team.players[1].id);
        assert!(team.players[new_keeper].is_keeper());
        assert!(team.players[new_keeper].bowling.is_none());
        assert!(team.players[old_keeper].bowling.is_some());
    }

    #[test]
    fn rejects_captain_outside_the_playing_xi() {
        let mut spec = catalog().teams[0].clone();
        spec.captain = Some("Not in the XI".to_string());
        assert!(spec.build(0, &Ruleset::ipl()).unwrap_err().contains("captain must be in the playing XI"));
    }

    #[test]
    fn ipl_2026_catalog_teams_have_full_squads_and_valid_default_elevens() {
        let catalog = catalog();
        for short in ["RCB", "MI", "CSK", "PBKS", "GT", "KKR", "DC", "LSG", "RR", "SRH"] {
            let team = catalog
                .teams
                .iter()
                .find(|team| team.short == short)
                .unwrap();
            assert_eq!(team.players.len(), 11, "{short} default XI");
            assert_eq!(
                team.players.len() + team.reserves.len(),
                25,
                "{short} full squad"
            );
            assert!(
                team.players
                    .iter()
                    .chain(&team.reserves)
                    .all(|player| player.keeper == player.bowling.is_none()),
                "{short}: every non-wicketkeeper needs a bowling style and wicketkeepers must not bowl"
            );
            team.build(0, &Ruleset::ipl()).unwrap();
        }
        let csk = catalog.teams.iter().find(|team| team.short == "CSK").unwrap();
        let ruturaj = csk.players.iter().find(|player| player.name == "Ruturaj Gaikwad").unwrap();
        assert_eq!(ruturaj.bats, Handedness::Right);
        assert_eq!(ruturaj.bowling.as_ref().unwrap().arm, BowlingArm::Right);
        assert_eq!(
            ruturaj.bowling.as_ref().unwrap().archetype,
            BowlArchetype::PartTimeSpin
        );
        let mi = catalog.teams.iter().find(|team| team.short == "MI").unwrap();
        for name in ["Naman Dhir", "Tilak Varma"] {
            let player = mi.players.iter().chain(&mi.reserves).find(|player| player.name == name).unwrap();
            let bowling = player.bowling.as_ref().unwrap();
            assert_eq!(bowling.arm, BowlingArm::Right, "{name}");
            assert_eq!(bowling.archetype, BowlArchetype::PartTimeSpin, "{name}");
        }
        let santner = mi.players.iter().chain(&mi.reserves).find(|player| player.name == "Mitchell Santner").unwrap();
        let bowling = santner.bowling.as_ref().unwrap();
        assert_eq!(bowling.arm, BowlingArm::Left);
        assert_eq!(bowling.archetype, BowlArchetype::FingerSpinner);
    }

    #[test]
    fn squad_ids_follow_the_squad_and_count_a_promoted_reserve_once() {
        let mut spec = catalog().teams[0].clone();
        let squad: Vec<PlayerId> = spec.squad(1).iter().map(|(id, _)| *id).collect();
        assert_eq!(squad, (101..=125).collect::<Vec<_>>());
        // The web lists a reserve picked for the XI in both places.
        spec.players[10] = spec.reserves[0].clone();
        let squad = spec.squad(1);
        assert_eq!(squad.len(), 24);
        let names: std::collections::BTreeSet<_> = squad.iter().map(|(_, p)| &p.name).collect();
        assert_eq!(names.len(), 24);
    }

    #[test]
    fn a_sheet_picks_any_eleven_from_the_squad_and_its_keeper_does_not_bowl() {
        let rules = Ruleset::ipl();
        let spec = catalog().teams[0].clone();
        let provisional = spec.build(0, &rules).unwrap();
        assert_eq!(provisional.bench.len(), 14);
        let incoming_keeper = provisional.bench.iter().find(|p| p.is_keeper()).unwrap();
        let keeper = incoming_keeper.id;
        let old_keeper = provisional.keeper;
        let mut players: Vec<PlayerId> = provisional.players.iter().map(|p| p.id).collect();
        let i = players
            .iter()
            .position(|&id| {
                id != old_keeper
                    && id != provisional.captain
                    && provisional.player(id).overseas == incoming_keeper.overseas
            })
            .unwrap();
        players[i] = keeper;
        let sheet = TeamSheet {
            players,
            substitutes: vec![],
            captain: provisional.captain,
            keeper,
        };
        let team = spec.build_sheet(0, &rules, &sheet).unwrap();
        assert_eq!(team.keeper().id, keeper);
        assert!(team.keeper().bowling.is_none());
        // The keeper who gave up the gloves plays on as a part-time bowler.
        assert!(team.player(old_keeper).bowling.is_some());
        assert!(team.bench.iter().all(|p| !team.is_playing(p.id)));
    }

    #[test]
    fn bundled_grounds_name_both_ends() {
        let ends: Vec<[String; 2]> = catalog().grounds.iter().map(|g| g.end_names()).collect();
        assert_eq!(
            ends[1],
            ["Garware Pavilion End".to_string(), "Tata End".to_string()]
        );
        assert!(ends.iter().flatten().all(|name| !name.starts_with("End ")));
    }

    #[test]
    fn wicketkeeper_bowling_spec_is_rejected() {
        let mut spec = catalog().teams.remove(0);
        let keeper = spec
            .players
            .iter_mut()
            .find(|player| player.keeper)
            .unwrap();
        keeper.bowling = Some(BowlSpec {
            arm: BowlingArm::Right,
            archetype: BowlArchetype::PartTimeMedium,
            tier: 30.0,
            natural_swing: None,
            craft: None,
        });
        assert!(spec
            .build(0, &Ruleset::ipl())
            .unwrap_err()
            .contains("wicketkeeper cannot bowl"));
    }
}
