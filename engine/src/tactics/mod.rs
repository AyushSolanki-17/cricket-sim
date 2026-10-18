//! Baseline AI policies (MASTER_SPEC §13): captain, bowling planner, field
//! setter and batting intent.
//!
//! These are heuristic, explainable policies that issue the same commands a
//! human would (a bowler, a field, a delivery intent, a batting intent). They
//! see only what the role is allowed to see: player attributes and the
//! scoreboard, never the pitch's hidden local state or future random draws.

use crate::batting::decision::BattingIntent;
use crate::content::Team;
use crate::delivery::{line, DeliveryFamily, DeliveryIntent, LengthBand, SideOfWicket};
use crate::fielding::{nearest_position, FieldSetting};
use crate::geometry::Handedness;
use crate::math::clamp;
use crate::players::{n, BowlingArm, BowlingProfile, BowlingStyle, Player, PlayerId};
use crate::rng::Rng;
use crate::rules::state::Innings;
use crate::rules::Ruleset;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Powerplay,
    Middle,
    Death,
}

impl Phase {
    pub fn of(rules: &Ruleset, over_index: u32) -> Phase {
        if over_index < rules.powerplay_overs {
            Phase::Powerplay
        } else if over_index + 4 >= rules.overs {
            Phase::Death
        } else {
            Phase::Middle
        }
    }
}

/// Snapshot of the match from the scoreboard.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Situation {
    pub phase: Phase,
    pub over: u32,
    pub runs: u32,
    pub wickets: u32,
    pub balls_left: u32,
    pub runs_needed: Option<u32>,
    pub free_hit: bool,
}

impl Situation {
    pub fn from(rules: &Ruleset, inn: &Innings) -> Situation {
        Situation {
            phase: Phase::of(rules, inn.over_index()),
            over: inn.over_index(),
            runs: inn.runs,
            wickets: inn.wickets,
            balls_left: inn.balls_remaining(rules),
            runs_needed: inn.runs_needed(),
            free_hit: inn.free_hit,
        }
    }

    pub fn required_rate(&self) -> Option<f64> {
        self.runs_needed.map(|r| r as f64 * 6.0 / self.balls_left.max(1) as f64)
    }

    /// 0..1 pressure on the batting side.
    pub fn pressure(&self) -> f64 {
        let chase = self.required_rate().map(|r| clamp((r - 8.0) / 8.0, 0.0, 1.0)).unwrap_or(0.0);
        let wickets = clamp((self.wickets as f64 - 3.0) / 6.0, 0.0, 1.0);
        let late = if self.balls_left < 18 { 0.3 } else { 0.0 };
        clamp(0.15 + 0.5 * chase + 0.3 * wickets + late, 0.0, 1.0)
    }
}

fn death_skill(p: &BowlingProfile) -> f64 {
    let s = &p.skills;
    if p.style.is_spin() {
        0.5 * (s.spin_control + s.disguise) - 10.0
    } else {
        (s.yorker + s.slower_ball + s.accuracy) / 3.0
    }
}

fn general_skill(p: &BowlingProfile) -> f64 {
    let s = &p.skills;
    if p.style.is_spin() {
        (s.spin_control + s.flight + s.disguise + s.accuracy) / 4.0
    } else {
        (s.accuracy + s.consistency + 0.5 * (s.swing + s.seam) + (s.pace_kmh - 120.0)) / 3.5
    }
}

/// Can `overs_left` overs still be bowled given remaining quotas, if `last` bowled the previous over?
fn feasible(quotas: &[(PlayerId, u32)], overs_left: u32, last: Option<PlayerId>) -> bool {
    let cap_other = overs_left.div_ceil(2);
    let cap_last = overs_left / 2;
    let total: u32 = quotas.iter().map(|&(id, q)| q.min(if Some(id) == last { cap_last } else { cap_other })).sum();
    total >= overs_left
}

/// Bowlers who may bowl the next over: quota left, not the previous over's
/// bowler, and the remaining overs still coverable afterwards.
pub fn eligible_bowlers(rules: &Ruleset, inn: &Innings, team: &Team) -> Vec<PlayerId> {
    let overs_left = rules.overs - inn.over_index();
    let quotas: Vec<(PlayerId, u32)> = team.bowlers().map(|p| (p.id, rules.max_overs_per_bowler.saturating_sub(inn.overs_bowled_by(p.id)))).collect();
    quotas
        .iter()
        .filter(|&&(id, q)| q > 0 && inn.last_over_bowler != Some(id))
        .filter(|&&(id, _)| {
            let after: Vec<(PlayerId, u32)> = quotas.iter().map(|&(i, qq)| (i, if i == id { qq - 1 } else { qq })).collect();
            feasible(&after, overs_left - 1, Some(id))
        })
        .map(|&(id, _)| id)
        .collect()
}

/// Pick the next bowler: best phase fit and matchup among eligible bowlers.
pub fn choose_bowler(rules: &Ruleset, inn: &Innings, team: &Team, striker: &Player, rng: &mut Rng) -> PlayerId {
    let over = inn.over_index();
    let phase = Phase::of(rules, over);
    let best_death = team.bowlers().map(|p| death_skill(p.bowling.as_ref().unwrap())).fold(f64::MIN, f64::max);
    let eligible = eligible_bowlers(rules, inn, team);

    let mut best = (f64::MIN, eligible[0]);
    for p in team.bowlers().filter(|p| eligible.contains(&p.id)) {
        let prof = p.bowling.as_ref().unwrap();
        let q = rules.max_overs_per_bowler - inn.overs_bowled_by(p.id);
        let spin = prof.style.is_spin();
        let mut u = general_skill(prof);
        u += match (phase, spin) {
            (Phase::Powerplay, false) => 6.0 + 0.1 * prof.skills.swing,
            (Phase::Powerplay, true) => -6.0,
            (Phase::Middle, true) => 8.0,
            (Phase::Middle, false) => 0.0,
            (Phase::Death, _) => death_skill(prof) - general_skill(prof) + 6.0,
        };
        // Keep the best death bowler's overs for the death.
        if phase != Phase::Death && death_skill(prof) >= best_death - 2.0 && q <= 2 {
            u -= 12.0;
        }
        // Spinners turning the ball away from the bat are preferred.
        let away = matches!(
            (prof.style, prof.arm, striker.bats),
            (BowlingStyle::FingerSpin, BowlingArm::Right, Handedness::Left)
                | (BowlingStyle::FingerSpin, BowlingArm::Left, Handedness::Right)
                | (BowlingStyle::WristSpin, BowlingArm::Right, Handedness::Right)
                | (BowlingStyle::WristSpin, BowlingArm::Left, Handedness::Left)
        );
        if spin && away {
            u += 3.0;
        }
        // Bowlers are rested after long spells.
        if let Some(c) = inn.bowler_card(p.id) {
            u += 0.3 * (c.wickets as f64) - 0.4 * (c.runs as f64 / (c.legal_balls.max(1) as f64 / 6.0) - 8.0).max(0.0);
        }
        u += rng.gauss(0.0, 2.0);
        if u > best.0 {
            best = (u, p.id);
        }
    }
    best.1
}

/// Runs a batter has scored in each 45° sector of the field (batter frame,
/// sector 0 starts at -180°, i.e. fine leg, going round to third man).
pub type ScoringZones = [f64; 8];

pub fn sector_of(angle: f64) -> usize {
    (((angle + 180.0) / 45.0).floor() as i64).rem_euclid(8) as usize
}

fn sector_centre(i: usize) -> f64 {
    -180.0 + 45.0 * i as f64 + 22.5
}

/// Captain's adaptation: if the batter keeps scoring in an uncovered sector,
/// move the fielder from the quietest sector there (on the rope if they are
/// clearing the infield), as long as the field stays legal.
fn adapt_field(field: &mut FieldSetting, zones: &ScoringZones, hand: Handedness, rope: &dyn Fn(f64) -> f64, max_out: usize, max_behind_leg: usize) {
    let (hot, &hot_runs) = zones.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    if hot_runs < 8.0 {
        return;
    }
    let centre = sector_centre(hot);
    let covered = field.fielders.iter().any(|p| sector_of(p.angle) == hot);
    if covered && hot_runs < 16.0 {
        return;
    }
    let deep_needed = hot_runs >= 12.0;
    let donor = field
        .fielders
        .iter()
        .enumerate()
        .filter(|(_, p)| sector_of(p.angle) != hot && !p.name.contains("slip"))
        .min_by(|a, b| zones[sector_of(a.1.angle)].total_cmp(&zones[sector_of(b.1.angle)]))
        .map(|(i, _)| i);
    let Some(i) = donor else { return };
    for deep in [deep_needed, false] {
        let mut trial = field.clone();
        trial.fielders[i] = nearest_position(centre, deep);
        if trial.fielders.iter().filter(|p| p.name == trial.fielders[i].name).count() > 1 {
            continue;
        }
        if trial.check(hand, rope, max_out, max_behind_leg).is_ok() {
            trial.name = format!("{} (adjusted)", field.name);
            *field = trial;
            return;
        }
    }
}

const PRESETS: &[(&str, bool, [&str; 9])] = &[
    ("new-ball attack", false, ["slip", "second slip", "gully", "point", "cover", "mid-off", "mid-on", "square leg", "fine leg"]),
    ("powerplay pace", false, ["slip", "point", "cover", "mid-off", "mid-on", "midwicket", "square leg", "third man", "fine leg"]),
    ("powerplay spin", true, ["slip", "point", "cover", "mid-off", "mid-on", "midwicket", "square leg", "long-on", "deep square"]),
    ("middle overs pace", false, ["point", "cover", "mid-off", "mid-on", "midwicket", "third man", "fine leg", "deep point", "long-on"]),
    ("middle overs spin", true, ["point", "cover", "mid-on", "midwicket", "short fine leg", "deep cover", "long-on", "deep midwicket", "deep square"]),
    ("death pace", false, ["short third", "point", "cover", "square leg", "deep point", "long-off", "long-on", "deep midwicket", "fine leg"]),
    ("death spin", true, ["point", "cover", "midwicket", "short fine leg", "deep cover", "long-off", "long-on", "deep midwicket", "deep square"]),
];

/// The named field presets. Whether each is legal depends on the phase and
/// the batter; check with [`FieldSetting::check`].
pub fn field_presets() -> Vec<FieldSetting> {
    PRESETS.iter().map(|(name, keeper_up, names)| FieldSetting::from_names(name, *keeper_up, names)).collect()
}

fn preset(name: &str) -> FieldSetting {
    let (n, up, names) = PRESETS.iter().find(|p| p.0 == name).expect("preset exists");
    FieldSetting::from_names(n, *up, names)
}

pub fn choose_field(rules: &Ruleset, sit: &Situation, prof: &BowlingProfile, hand: Handedness, rope: &dyn Fn(f64) -> f64, zones: &ScoringZones) -> FieldSetting {
    let spin = prof.style.is_spin();
    let name = match (sit.phase, spin) {
        (Phase::Powerplay, false) if sit.over < 2 => "new-ball attack",
        (Phase::Powerplay, false) => "powerplay pace",
        (Phase::Powerplay, true) => "powerplay spin",
        (Phase::Middle, false) => "middle overs pace",
        (Phase::Middle, true) => "middle overs spin",
        (Phase::Death, false) => "death pace",
        (Phase::Death, true) => "death spin",
    };
    let max_out = rules.max_outside_circle_at(sit.over);
    let mut f = preset(name);
    if f.check(hand, rope, max_out, rules.max_behind_square_leg).is_ok() {
        adapt_field(&mut f, zones, hand, rope, max_out, rules.max_behind_square_leg);
        return f;
    }
    preset("powerplay pace")
}

struct Plan {
    w: f64,
    family: DeliveryFamily,
    len: f64,
    line: f64,
    label: &'static str,
}

/// Choose the next delivery: a weighted mix of plans for the phase, adjusted
/// to the bowler's strengths and the batter's hand.
pub fn plan_delivery(sit: &Situation, bowler: &Player, batter: &Player, ball_shine: f64, rng: &mut Rng) -> DeliveryIntent {
    let prof = bowler.bowling.as_ref().expect("bowler can bowl");
    let s = &prof.skills;
    let spin = prof.style.is_spin();
    let has = |f: DeliveryFamily| prof.repertoire.contains(&f);
    let m = |b: LengthBand| b.metres(spin);
    let mut plans: Vec<Plan> = Vec::new();
    let mut push = |w: f64, family: DeliveryFamily, len: f64, line: f64, label: &'static str| {
        if w > 0.0 && (has(family) || family == DeliveryFamily::SeamUp || family == DeliveryFamily::StockSpin) {
            plans.push(Plan { w, family, len, line, label });
        }
    };
    use DeliveryFamily::*;
    if !spin {
        let swinging = ball_shine > 0.8 && n(s.swing) > 0.55;
        match sit.phase {
            Phase::Powerplay => {
                push(if swinging { 3.0 } else { 0.8 }, Outswinger, m(LengthBand::Full) + 0.6, line::FOURTH_STUMP, "full and swinging away");
                push(if swinging { 1.5 } else { 0.5 }, Inswinger, m(LengthBand::Full) + 1.0, line::MIDDLE, "inswinger at the stumps");
                push(3.0, SeamUp, m(LengthBand::Good) + 0.5, line::FOURTH_STUMP, "hard length in the channel");
                push(0.6 * n(s.bouncer) + 0.2, SeamUp, m(LengthBand::Bouncer), line::MIDDLE, "bouncer");
                push(0.6 * n(s.cutters), OffCutter, m(LengthBand::BackOfLength), line::OFF_STUMP, "cutter into the pitch");
            }
            Phase::Middle => {
                push(3.0, SeamUp, m(LengthBand::BackOfLength), line::OFF_STUMP, "back of a length");
                push(1.5, WobbleSeam, m(LengthBand::Good) + 0.8, line::FOURTH_STUMP, "wobble seam on a length");
                push(2.0 * n(s.cutters), OffCutter, m(LengthBand::BackOfLength), line::OFF_STUMP, "off-cutter");
                push(1.2 * n(s.cutters), LegCutter, m(LengthBand::BackOfLength), line::FOURTH_STUMP, "leg-cutter");
                push(0.8 * n(s.bouncer), SeamUp, m(LengthBand::Bouncer), line::MIDDLE, "bouncer");
                push(1.0 * n(s.slower_ball), KnuckleBall, m(LengthBand::Good), line::OFF_STUMP, "knuckle ball");
            }
            Phase::Death => {
                push(3.0 * n(s.yorker), SeamUp, m(LengthBand::Yorker), line::MIDDLE, "yorker at the stumps");
                push(2.0 * n(s.yorker), SeamUp, m(LengthBand::Yorker) + 0.1, line::WIDE_OFF, "wide yorker");
                push(1.8 * n(s.slower_ball), KnuckleBall, m(LengthBand::BackOfLength), line::FOURTH_STUMP, "slower ball into the pitch");
                push(1.2 * n(s.slower_ball), BackOfHand, m(LengthBand::Full), line::OFF_STUMP, "slower ball full");
                push(1.0 * n(s.cutters), OffCutter, m(LengthBand::BackOfLength), line::OUTSIDE_OFF, "cutter wide of off");
                push(1.0 * n(s.bouncer) + 0.2, SeamUp, m(LengthBand::Bouncer), line::MIDDLE, "bouncer");
                push(0.8, SeamUp, m(LengthBand::BackOfLength), line::OUTSIDE_OFF, "hard length wide");
            }
        }
    } else {
        let flat = sit.phase == Phase::Death;
        push(4.0, StockSpin, m(LengthBand::Good), line::OFF_STUMP - 0.05, "stock ball on the stumps");
        push(if flat { 2.0 } else { 0.8 }, StockSpin, m(LengthBand::Good) + 0.6, line::OUTSIDE_OFF, "flatter and wider");
        push(1.0 * n(s.disguise), WrongUn, m(LengthBand::Good), line::OFF_STUMP, "wrong'un");
        push(1.2, Quicker, m(LengthBand::Good) + 0.4, line::MIDDLE, "quicker, darted in");
        push(0.7, TopSpinner, m(LengthBand::Good) - 0.2, line::OFF_STUMP, "top-spinner");
        push(0.8, Slider, m(LengthBand::Good) + 0.2, line::OFF_STUMP, "skidder");
        push(0.5, Flipper, m(LengthBand::Good) + 0.5, line::MIDDLE, "flipper");
        push(if flat { 0.2 } else { 0.8 }, StockSpin, m(LengthBand::Full) + 0.4, line::OFF_STUMP, "tossed up");
    }
    let weights: Vec<f64> = plans.iter().map(|p| p.w).collect();
    let pick = &plans[rng.weighted(&weights)];

    // Angle: come around the wicket when the natural angle helps against this hand.
    let around_p = match (prof.style, prof.arm, batter.bats) {
        (BowlingStyle::FingerSpin, BowlingArm::Right, Handedness::Left) => 0.6,
        (BowlingStyle::FingerSpin, BowlingArm::Left, Handedness::Left) => 0.35,
        (BowlingStyle::WristSpin, _, Handedness::Left) => 0.3,
        (BowlingStyle::Pace, BowlingArm::Right, Handedness::Left) => 0.35,
        (BowlingStyle::Pace, BowlingArm::Left, Handedness::Right) => 0.2,
        _ => 0.05,
    };
    let side = if rng.chance(around_p) { SideOfWicket::Around } else { SideOfWicket::Over };
    let crease = if rng.chance(0.15) { 0.85 } else { prof.action.natural_crease };
    let flight = match (spin, pick.label) {
        (true, "tossed up") => 0.9,
        (true, _) if sit.phase == Phase::Death => 0.15,
        (true, _) => 0.5,
        _ => 0.0,
    };
    DeliveryIntent {
        family: pick.family,
        side,
        crease,
        length_m: pick.len + rng.gauss(0.0, 0.15),
        line_m: pick.line + rng.gauss(0.0, 0.03),
        effort: if sit.phase == Phase::Death { 1.0 } else { 0.95 },
        flight,
        label: pick.label.to_string(),
    }
}

/// How hard the batter should go, from the scoreboard and how set they are.
pub fn batting_intent(rules: &Ruleset, sit: &Situation, balls_faced: u32) -> BattingIntent {
    let mut a: f64 = match sit.phase {
        Phase::Powerplay => 0.62,
        Phase::Middle => 0.5,
        Phase::Death => 0.86,
    };
    a -= 0.04 * (sit.wickets as f64 - 3.0).max(0.0);
    if balls_faced < 6 {
        a -= 0.12;
    }
    if let Some(rr) = sit.required_rate() {
        a += clamp((rr - 8.5) * 0.06, -0.25, 0.4);
    } else if sit.phase == Phase::Death && sit.wickets <= 5 {
        a += 0.06;
    }
    if sit.balls_left <= 6 {
        a = a.max(0.8);
    }
    if sit.free_hit {
        a += 0.3;
    }
    let _ = rules;
    BattingIntent { aggression: clamp(a, 0.05, 1.0) }
}
