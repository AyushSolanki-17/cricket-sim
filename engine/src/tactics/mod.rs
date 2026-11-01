//! Baseline AI policies (MASTER_SPEC §13): captain, bowling planner, field
//! setter and batting intent.
//!
//! These are heuristic, explainable policies that issue the same commands a
//! human would (a bowler, a field, a delivery intent, a batting intent). They
//! see only what the role is allowed to see: player attributes and the
//! scoreboard, never the pitch's hidden local state or future random draws.

pub mod selection;

use crate::batting::decision::BattingIntent;
use crate::batting::footwork::Premeditation;
use crate::conditions::ConditionsRead;
use crate::content::Team;
use crate::delivery::{line, DeliveryFamily, DeliveryIntent, LengthBand, SideOfWicket};
use crate::fielding::{nearest_position, position, positions_near, FieldSetting, Placement};
use crate::geometry::Handedness;
use crate::math::{clamp, pow};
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
        } else if over_index + rules.death_overs >= rules.overs {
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
        self.runs_needed
            .map(|r| r as f64 * 6.0 / self.balls_left.max(1) as f64)
    }

    /// 0..1 pressure on the batting side.
    pub fn pressure(&self) -> f64 {
        let chase = self
            .required_rate()
            .map(|r| clamp((r - 8.0) / 8.0, 0.0, 1.0))
            .unwrap_or(0.0);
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
    let total: u32 = quotas
        .iter()
        .map(|&(id, q)| {
            q.min(if Some(id) == last {
                cap_last
            } else {
                cap_other
            })
        })
        .sum();
    total >= overs_left
}

/// Bowlers who may bowl the next over, or finish an interrupted one: quota
/// left for those balls, not the previous over's bowler, not `barred`, and the
/// remaining overs still coverable afterwards. Quotas count balls, so a
/// bowler who finished part of an over cannot overrun theirs.
pub fn eligible_bowlers(
    rules: &Ruleset,
    inn: &Innings,
    team: &Team,
    barred: &[PlayerId],
) -> Vec<PlayerId> {
    let bpo = rules.balls_per_over;
    let max_balls = rules.max_overs_per_bowler * bpo;
    let now = inn.balls_left_in_over();
    let overs_after = rules.overs.saturating_sub(inn.over_index() + 1);
    let used: Vec<(PlayerId, u32)> = team
        .bowlers()
        .map(|p| (p.id, inn.balls_bowled_by(p.id)))
        .collect();
    used.iter()
        .filter(|&&(id, balls)| {
            balls + now <= max_balls && inn.last_over_bowler != Some(id) && !barred.contains(&id)
        })
        .filter(|&&(id, _)| {
            let after: Vec<(PlayerId, u32)> = used
                .iter()
                .map(|&(i, b)| {
                    let b = if i == id { b + now } else { b };
                    (i, (max_balls - b.min(max_balls)) / bpo)
                })
                .collect();
            feasible(&after, overs_after, Some(id))
        })
        .map(|&(id, _)| id)
        .collect()
}

/// Pick the next bowler: best phase fit and matchup among eligible bowlers.
pub fn choose_bowler(
    rules: &Ruleset,
    inn: &Innings,
    team: &Team,
    striker: &Player,
    barred: &[PlayerId],
    rng: &mut Rng,
) -> PlayerId {
    let over = inn.over_index();
    let phase = Phase::of(rules, over);
    let best_death = team
        .bowlers()
        .map(|p| death_skill(p.bowling.as_ref().unwrap()))
        .fold(f64::MIN, f64::max);
    let eligible = eligible_bowlers(rules, inn, team, barred);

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
            (
                BowlingStyle::FingerSpin,
                BowlingArm::Right,
                Handedness::Left
            ) | (
                BowlingStyle::FingerSpin,
                BowlingArm::Left,
                Handedness::Right
            ) | (
                BowlingStyle::WristSpin,
                BowlingArm::Right,
                Handedness::Right
            ) | (BowlingStyle::WristSpin, BowlingArm::Left, Handedness::Left)
        );
        if spin && away {
            u += 3.0;
        }
        // Bowlers are rested after long spells.
        if let Some(c) = inn.bowler_card(p.id) {
            u += 0.3 * (c.wickets as f64)
                - 0.4 * (c.runs as f64 / (c.legal_balls.max(1) as f64 / 6.0) - 8.0).max(0.0);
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
fn adapt_field(
    field: &mut FieldSetting,
    zones: &ScoringZones,
    hand: Handedness,
    rope: &dyn Fn(f64) -> f64,
    max_out: usize,
    max_behind_leg: usize,
) {
    let (hot, &hot_runs) = zones
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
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
        if trial
            .fielders
            .iter()
            .filter(|p| p.name == trial.fielders[i].name)
            .count()
            > 1
        {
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
    (
        "new-ball attack",
        false,
        [
            "slip",
            "second slip",
            "gully",
            "point",
            "cover",
            "mid-off",
            "mid-on",
            "square leg",
            "fine leg",
        ],
    ),
    (
        "powerplay pace",
        false,
        [
            "slip",
            "point",
            "cover",
            "mid-off",
            "mid-on",
            "midwicket",
            "square leg",
            "third man",
            "fine leg",
        ],
    ),
    (
        "powerplay spin",
        true,
        [
            "slip",
            "point",
            "cover",
            "mid-off",
            "mid-on",
            "midwicket",
            "square leg",
            "long-on",
            "deep square",
        ],
    ),
    (
        "middle overs pace",
        false,
        [
            "point",
            "cover",
            "mid-off",
            "mid-on",
            "midwicket",
            "third man",
            "fine leg",
            "deep point",
            "long-on",
        ],
    ),
    (
        "middle overs spin",
        true,
        [
            "point",
            "cover",
            "mid-on",
            "midwicket",
            "short fine leg",
            "deep cover",
            "long-on",
            "deep midwicket",
            "deep square",
        ],
    ),
    (
        "death pace",
        false,
        [
            "short third",
            "point",
            "cover",
            "square leg",
            "deep point",
            "long-off",
            "long-on",
            "deep midwicket",
            "fine leg",
        ],
    ),
    (
        "death spin",
        true,
        [
            "point",
            "cover",
            "midwicket",
            "short fine leg",
            "deep cover",
            "long-off",
            "long-on",
            "deep midwicket",
            "deep square",
        ],
    ),
];

/// The named field presets. Whether each is legal depends on the phase and
/// the batter; check with [`FieldSetting::check`].
pub fn field_presets() -> Vec<FieldSetting> {
    PRESETS
        .iter()
        .map(|(name, keeper_up, names)| FieldSetting::from_names(name, *keeper_up, names))
        .collect()
}

fn preset(name: &str) -> FieldSetting {
    let (n, up, names) = PRESETS.iter().find(|p| p.0 == name).expect("preset exists");
    FieldSetting::from_names(n, *up, names)
}

/// Where a batter hits the ball in the air, from the shots in their game:
/// (batter-frame angle, weight). A captain's scouting report.
fn aerial_arcs(batter: &Player) -> Vec<(f64, f64)> {
    use crate::batting::Shot::*;
    let c = |s| batter.technique.comfort(s);
    vec![
        (-40.0, c(Slog)),
        (-62.0, 0.7 * c(SlogSweep)),
        (-90.0, 0.8 * c(Pull)),
        (-125.0, 0.6 * c(Hook)),
        (0.0, c(LoftedDrive)),
        (-12.0, 0.5 * c(AdvanceLoft)),
        (55.0, 0.8 * c(InsideOut)),
        (135.0, 0.5 * c(UpperCut)),
        (-170.0, 0.4 * c(Scoop)),
    ]
}

/// With only a few fielders allowed out, the captain puts them where this
/// batter hits in the air rather than where the template has them: a
/// power-hitter gets a cow corner, an inside-out player a deep cover.
/// Returns whether anyone moved.
fn protect_hitting_arcs(
    field: &mut FieldSetting,
    batter: &Player,
    rope: &dyn Fn(f64) -> f64,
    max_out: usize,
    max_behind_leg: usize,
) -> bool {
    let mut moved = false;
    let deep: Vec<usize> = field
        .fielders
        .iter()
        .enumerate()
        .filter(|(_, p)| p.dist <= 0.0)
        .map(|(i, _)| i)
        .collect();
    let mut arcs = aerial_arcs(batter);
    let diff = |a: f64, b: f64| ((a - b + 540.0) % 360.0 - 180.0).abs();
    for i in deep {
        let Some(&(angle, w)) = arcs.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
            break;
        };
        if w < 0.45 {
            break;
        }
        for a in arcs.iter_mut().filter(|a| diff(a.0, angle) < 35.0) {
            a.1 = 0.0;
        }
        let mut trial = field.clone();
        trial.fielders[i] = nearest_position(angle, true);
        let duplicate = trial
            .fielders
            .iter()
            .filter(|p| p.name == trial.fielders[i].name)
            .count()
            > 1;
        if !duplicate
            && trial
                .check(batter.bats, rope, max_out, max_behind_leg)
                .is_ok()
        {
            *field = trial;
            moved = true;
        }
    }
    moved
}

/// What the captain has seen since the over began, for changing the field
/// between balls. Built from the scoreboard and the balls already bowled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverWatch {
    /// Boundaries the current striker has hit this over, oldest first:
    /// batter-frame angle where the ball went.
    pub boundaries: Vec<f64>,
    /// Legal balls the current striker has faced in the innings.
    pub striker_balls: u32,
    /// Legal balls bowled so far this over.
    pub balls_this_over: u32,
    /// Batting quality (0..100) of the striker and the non-striker.
    pub striker_quality: f64,
    pub partner_quality: f64,
}

/// A rough batting quality for a captain's read of who is on strike.
pub fn batting_quality(p: &Player) -> f64 {
    let b = &p.batting;
    (b.vs_pace + b.vs_spin + b.timing + b.bat_control + b.defence) / 5.0
}

fn angle_gap(a: f64, b: f64) -> f64 {
    ((a - b + 540.0) % 360.0 - 180.0).abs()
}

/// Close catchers: never the fielder taken away to plug a gap.
fn is_catcher(p: &Placement) -> bool {
    p.name.contains("slip") || matches!(p.name.as_str(), "gully" | "short leg" | "silly point")
}

/// Fielder `i` goes to `to`, if nobody is already there and the field stays legal.
fn try_move(
    field: &mut FieldSetting,
    i: usize,
    to: Placement,
    hand: Handedness,
    rope: &dyn Fn(f64) -> f64,
    max_out: usize,
    max_behind_leg: usize,
) -> bool {
    if field.fielders.iter().any(|p| p.name == to.name) {
        return false;
    }
    let mut trial = field.clone();
    trial.fielders[i] = to;
    if trial.check(hand, rope, max_out, max_behind_leg).is_err() {
        return false;
    }
    *field = trial;
    true
}

/// Bring deep fielders up to the ring, preferring those named first, at most
/// `limit` of them. Returns how many came in.
fn bring_up(
    field: &mut FieldSetting,
    prefer: &[&str],
    limit: usize,
    hand: Handedness,
    rope: &dyn Fn(f64) -> f64,
    max_out: usize,
    max_behind_leg: usize,
) -> usize {
    let mut deep: Vec<usize> = (0..field.fielders.len())
        .filter(|&i| field.fielders[i].dist <= 0.0)
        .collect();
    let rank = |i: &usize| {
        prefer
            .iter()
            .position(|n| *n == field.fielders[*i].name)
            .unwrap_or(prefer.len())
    };
    deep.sort_by_key(rank);
    let mut moved = 0;
    for i in deep {
        if moved == limit {
            break;
        }
        // The nearest free spot in the ring, if one is close enough.
        let angle = field.fielders[i].angle;
        let came_in = positions_near(angle, false)
            .into_iter()
            .take_while(|p| angle_gap(p.angle, angle) < 50.0)
            .any(|to| try_move(field, i, to, hand, rope, max_out, max_behind_leg));
        if came_in {
            moved += 1;
        }
    }
    moved
}

/// The captain's changes between balls (MASTER_SPEC §7.5, §12.1). The field
/// set at the start of the over stays put unless something happens: a new
/// batter gets a catcher, a boundary through an empty region gets a man on
/// the rope there, a tailender on strike gets the field up to keep him there,
/// and the end of a chase brings everyone in or sends them back. Each change
/// is named in the field's name so both sides can see what the captain did.
fn captain_moves(
    field: &mut FieldSetting,
    sit: &Situation,
    watch: &OverWatch,
    spin: bool,
    batter: &Player,
    rope: &dyn Fn(f64) -> f64,
    rules: &Ruleset,
) {
    let max_out = rules.max_outside_circle_at(sit.over);
    let max_behind_leg = rules.max_behind_square_leg;
    let hand = batter.bats;
    let mut reasons: Vec<String> = Vec::new();
    let need = sit.runs_needed.map(|r| (r, sit.balls_left));

    // The last runs of a chase: stop the single, or guard the rope.
    if let Some((runs, balls)) = need {
        if runs <= 2 && balls <= 6 {
            if bring_up(field, &[], 9, hand, rope, max_out, max_behind_leg) > 0 {
                field.name = format!("{}: everyone in to save the single", field.name);
            }
            return;
        }
        if balls <= 18
            && runs >= 2 * balls
            && protect_hitting_arcs(field, batter, rope, max_out, max_behind_leg)
        {
            reasons.push("boundary riders on his hitting arcs".into());
        }
    }

    // A new batter: a catcher in while they play themselves in, unless the
    // runs matter more than the wicket.
    let chasing_hard = sit.required_rate().is_some_and(|r| r >= 10.0);
    if sit.wickets > 0 && watch.striker_balls < 4 && sit.phase != Phase::Death && !chasing_hard {
        let (catchers, donors): (&[&str], &[&str]) = if spin {
            (
                &["slip", "short leg", "silly point"],
                &[
                    "deep square",
                    "deep backward square",
                    "long-on",
                    "deep cover",
                    "deep midwicket",
                    "deep point",
                    "mid-off",
                    "cover",
                ],
            )
        } else {
            (
                &["slip", "second slip", "gully"],
                &[
                    "third man",
                    "deep point",
                    "long-on",
                    "long-off",
                    "deep cover",
                    "fine leg",
                    "mid-on",
                    "cover",
                ],
            )
        };
        let catcher = catchers
            .iter()
            .find(|c| !field.fielders.iter().any(|p| p.name == **c));
        if let Some(&c) = catcher {
            let moved = donors.iter().any(|d| {
                field
                    .fielders
                    .iter()
                    .position(|p| p.name == *d)
                    .is_some_and(|i| {
                        try_move(field, i, position(c), hand, rope, max_out, max_behind_leg)
                    })
            });
            if moved {
                reasons.push(format!("{c} for the new batter"));
            }
        }
    }

    // A tailender on strike with a batter at the other end: field up to deny
    // the single, but let them have it off the last ball of the over.
    let tail =
        watch.striker_quality < 45.0 && watch.partner_quality >= watch.striker_quality + 20.0;
    if tail && sit.phase != Phase::Powerplay && watch.balls_this_over < 5 {
        let prefer = [
            "long-on",
            "long-off",
            "deep cover",
            "deep midwicket",
            "deep point",
            "deep square",
        ];
        if bring_up(field, &prefer, 2, hand, rope, max_out, max_behind_leg) > 0 {
            reasons.push("field up to keep the tailender on strike".into());
        }
    }

    // Boundaries this over through regions nobody guards: a man to the rope
    // there, taken from the deep region furthest from where they are scoring.
    for &angle in &watch.boundaries {
        let guarded = field
            .fielders
            .iter()
            .any(|p| p.dist <= 0.0 && angle_gap(p.angle, angle) < 22.0);
        if guarded {
            continue;
        }
        let to = nearest_position(angle, true);
        let far = |p: &Placement| {
            watch
                .boundaries
                .iter()
                .map(|&b| angle_gap(p.angle, b))
                .fold(f64::INFINITY, f64::min)
        };
        let mut donors: Vec<usize> = (0..field.fielders.len())
            .filter(|&i| !is_catcher(&field.fielders[i]) && far(&field.fielders[i]) > 40.0)
            .collect();
        // Deep men first (the move keeps the count outside the circle), the
        // one furthest from the scoring first.
        donors.sort_by(|&a, &b| {
            let (pa, pb) = (&field.fielders[a], &field.fielders[b]);
            (pb.dist <= 0.0)
                .cmp(&(pa.dist <= 0.0))
                .then(far(pb).total_cmp(&far(pa)))
        });
        for i in donors {
            let from = field.fielders[i].name.clone();
            if try_move(field, i, to.clone(), hand, rope, max_out, max_behind_leg) {
                reasons.push(format!("{from} to {} after the boundary", to.name));
                break;
            }
        }
    }

    if !reasons.is_empty() {
        field.name = format!("{}: {}", field.name, reasons.join(", "));
    }
}

pub fn choose_field(
    rules: &Ruleset,
    sit: &Situation,
    prof: &BowlingProfile,
    batter: &Player,
    rope: &dyn Fn(f64) -> f64,
    zones: &ScoringZones,
    watch: &OverWatch,
) -> FieldSetting {
    let hand = batter.bats;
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
    if f.check(hand, rope, max_out, rules.max_behind_square_leg)
        .is_err()
    {
        // The template does not fit (the death-pace field has six out): the
        // captain's changes still apply to the fallback.
        let mut fallback = preset("powerplay pace");
        captain_moves(&mut fallback, sit, watch, spin, batter, rope, rules);
        return fallback;
    }
    if sit.phase == Phase::Powerplay
        && protect_hitting_arcs(&mut f, batter, rope, max_out, rules.max_behind_square_leg)
    {
        f.name = format!("{} (scouted)", f.name);
    }
    adapt_field(
        &mut f,
        zones,
        hand,
        rope,
        max_out,
        rules.max_behind_square_leg,
    );
    captain_moves(&mut f, sit, watch, spin, batter, rope, rules);
    f
}

struct Plan {
    w: f64,
    family: DeliveryFamily,
    len: f64,
    line: f64,
    label: &'static str,
}

/// One of the current bowler's earlier balls this innings, as the current
/// striker would remember it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecentBall {
    pub family: DeliveryFamily,
    /// Air movement, off positive for the current striker.
    pub swing: f64,
    /// Bowled to the current striker, rather than watched from the other end.
    pub faced: bool,
}

/// Swing a batter has come to expect from the bowler's recent balls
/// (most recent first), off positive. Balls watched from the non-striker's end count half.
pub fn expected_swing(recent: &[RecentBall]) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for (i, r) in recent.iter().take(6).enumerate() {
        let w = pow(0.7, i as f64);
        num += w * r.swing * if r.faced { 1.0 } else { 0.5 };
        den += w;
    }
    if den > 0.0 {
        num / den
    } else {
        0.0
    }
}

/// How many of the latest balls to this batter swung the same way (≥3 cm), and which way.
fn run_of_swing(recent: &[RecentBall]) -> (usize, f64) {
    let mut faced = recent.iter().filter(|r| r.faced);
    let Some(first) = faced.next().filter(|r| r.swing.abs() > 0.03) else {
        return (0, 0.0);
    };
    let dir = first.swing.signum();
    (
        1 + faced
            .take_while(|r| r.swing.abs() > 0.03 && r.swing.signum() == dir)
            .count(),
        dir,
    )
}

/// How much more a crafty bowler wants this plan against this batter's technique.
fn weakness_factor(p: &Plan, batter: &Player, craft: f64, spin: bool) -> f64 {
    use DeliveryFamily::*;
    let t = &batter.technique;
    let full = p.len <= LengthBand::Full.metres(spin) + 1.0;
    let at_stumps = p.line.abs() <= line::OFF_STUMP + 0.02;
    let channel = p.line >= line::FOURTH_STUMP - 0.02 && p.line <= line::OUTSIDE_OFF + 0.05;
    let good = (p.len - LengthBand::Good.metres(spin)).abs() < 1.0;
    let mut f = 1.0;
    if spin {
        // Crease-bound batters: skid it on straight. Big strides: hold it back, flatter.
        if matches!(p.family, Slider | Quicker | TopSpinner) && at_stumps {
            f += 1.2 * (1.0 - t.decisiveness) + 0.6 * (1.0 - t.stride);
        }
        if p.label == "flatter and wider" {
            f += 0.8 * t.stride;
        }
    } else {
        if p.family == Inswinger || (full && at_stumps) {
            f += 1.5 * t.head_fall + 1.0 * t.gate;
        }
        if p.label == "bouncer" {
            f += 2.0 * (1.0 - t.short_ball);
        }
        if p.len < LengthBand::Full.metres(false) - 1.0 {
            f += 1.5 * t.backlift;
        }
        if channel {
            f += 1.0 * t.hard_hands;
        }
    }
    if good {
        f += 0.8 * (1.0 - t.decisiveness);
    }
    // Only a crafty bowler plans around a technique; the rest bowl their stock plans.
    1.0 + craft * (f - 1.0) * 0.6
}

/// Choose the next delivery: a weighted mix of plans for the phase, adjusted
/// to the bowler's strengths, the batter's hand and technique, what the
/// conditions are doing, and — for a crafty bowler — what the last few balls
/// have set up.
pub fn plan_delivery(
    sit: &Situation,
    bowler: &Player,
    batter: &Player,
    conditions: &ConditionsRead,
    recent: &[RecentBall],
    rng: &mut Rng,
) -> DeliveryIntent {
    let prof = bowler.bowling.as_ref().expect("bowler can bowl");
    let s = &prof.skills;
    let spin = prof.style.is_spin();
    let craft = prof.technique.craft;
    // A run of balls moving one way sets up the one that goes the other way.
    let (run, run_dir) = run_of_swing(recent);
    let setup = if run >= 2 {
        1.0 + 2.5 * craft * (run.min(4) - 1) as f64 / 3.0
    } else {
        1.0
    };
    // A given bounce reaches higher on a shorter batter. Bias pace plans
    // toward the bouncer when that relative height makes it a bigger threat.
    let bouncer_factor = clamp(1.0 + (1.72 - batter.physical.height_m) * 0.7, 0.75, 1.3);
    let has = |f: DeliveryFamily| prof.repertoire.contains(&f);
    let m = |b: LengthBand| b.metres(spin);
    let mut plans: Vec<Plan> = Vec::new();
    let mut push = |w: f64, family: DeliveryFamily, len: f64, line: f64, label: &'static str| {
        if w > 0.0
            && (has(family)
                || family == DeliveryFamily::SeamUp
                || family == DeliveryFamily::StockSpin)
        {
            plans.push(Plan {
                w,
                family,
                len,
                line,
                label,
            });
        }
    };
    use DeliveryFamily::*;
    if !spin {
        // Bowl for what the conditions are giving: pitch it up only if it's
        // swinging, hit a length hard if it's seaming, and when nothing is
        // happening a crafty bowler takes pace off and goes to variations.
        let swing = conditions.swinging() * (0.4 + 0.6 * n(s.swing));
        let seam = conditions.seaming();
        let vary = 1.0 + craft * (1.0 - conditions.liveliness_index(false));
        match sit.phase {
            Phase::Powerplay => {
                push(
                    (0.4 + 2.2 * swing) * (if run_dir < 0.0 { setup } else { 1.0 }),
                    Outswinger,
                    m(LengthBand::Full) + 0.6,
                    line::FOURTH_STUMP,
                    "full and swinging away",
                );
                push(
                    (0.3 + 1.1 * swing) * (if run_dir > 0.0 { setup } else { 1.0 }),
                    Inswinger,
                    m(LengthBand::Full) + 1.0,
                    line::MIDDLE,
                    "inswinger at the stumps",
                );
                push(
                    2.2 + 1.2 * seam,
                    SeamUp,
                    m(LengthBand::Good) + 0.5,
                    line::FOURTH_STUMP,
                    "hard length in the channel",
                );
                push(
                    1.2 * seam,
                    SeamUp,
                    m(LengthBand::Good) + 0.2,
                    line::OFF_STUMP,
                    "seam it on a length at off stump",
                );
                push(
                    (0.6 * n(s.bouncer) + 0.2) * bouncer_factor,
                    SeamUp,
                    m(LengthBand::Bouncer),
                    line::MIDDLE,
                    "bouncer",
                );
                push(
                    0.6 * n(s.cutters) * vary,
                    OffCutter,
                    m(LengthBand::BackOfLength),
                    line::OFF_STUMP,
                    "cutter into the pitch",
                );
                push(
                    0.4 * n(s.slower_ball) * (vary - 1.0),
                    KnuckleBall,
                    m(LengthBand::BackOfLength),
                    line::FOURTH_STUMP,
                    "pace off on a flat deck",
                );
            }
            Phase::Middle => {
                push(
                    3.0,
                    SeamUp,
                    m(LengthBand::BackOfLength),
                    line::OFF_STUMP,
                    "back of a length",
                );
                push(
                    1.0 + 1.0 * seam,
                    WobbleSeam,
                    m(LengthBand::Good) + 0.8,
                    line::FOURTH_STUMP,
                    "wobble seam on a length",
                );
                push(
                    2.0 * n(s.cutters) * vary,
                    OffCutter,
                    m(LengthBand::BackOfLength),
                    line::OFF_STUMP,
                    "off-cutter",
                );
                push(
                    1.2 * n(s.cutters) * vary,
                    LegCutter,
                    m(LengthBand::BackOfLength),
                    line::FOURTH_STUMP,
                    "leg-cutter",
                );
                push(
                    0.8 * n(s.bouncer) * bouncer_factor,
                    SeamUp,
                    m(LengthBand::Bouncer),
                    line::MIDDLE,
                    "bouncer",
                );
                push(
                    1.0 * n(s.slower_ball) * vary,
                    KnuckleBall,
                    m(LengthBand::Good),
                    line::OFF_STUMP,
                    "knuckle ball",
                );
                if run_dir > 0.0 {
                    push(
                        0.6 * (setup - 1.0),
                        Inswinger,
                        m(LengthBand::Full) + 1.0,
                        line::MIDDLE,
                        "the set-up: back in at the stumps",
                    );
                } else if run_dir < 0.0 {
                    push(
                        0.6 * (setup - 1.0),
                        Outswinger,
                        m(LengthBand::Full) + 0.8,
                        line::FOURTH_STUMP,
                        "the set-up: one that leaves him",
                    );
                }
            }
            Phase::Death => {
                push(
                    3.0 * n(s.yorker),
                    SeamUp,
                    m(LengthBand::Yorker),
                    line::MIDDLE,
                    "yorker at the stumps",
                );
                push(
                    2.0 * n(s.yorker),
                    SeamUp,
                    m(LengthBand::Yorker) + 0.1,
                    line::WIDE_OFF,
                    "wide yorker",
                );
                push(
                    1.8 * n(s.slower_ball) * vary,
                    KnuckleBall,
                    m(LengthBand::BackOfLength),
                    line::FOURTH_STUMP,
                    "slower ball into the pitch",
                );
                push(
                    1.2 * n(s.slower_ball) * vary,
                    BackOfHand,
                    m(LengthBand::Full),
                    line::OFF_STUMP,
                    "slower ball full",
                );
                push(
                    1.0 * n(s.cutters) * vary,
                    OffCutter,
                    m(LengthBand::BackOfLength),
                    line::OUTSIDE_OFF,
                    "cutter wide of off",
                );
                push(
                    (1.0 * n(s.bouncer) + 0.2) * bouncer_factor,
                    SeamUp,
                    m(LengthBand::Bouncer),
                    line::MIDDLE,
                    "bouncer",
                );
                push(
                    0.8,
                    SeamUp,
                    m(LengthBand::BackOfLength),
                    line::OUTSIDE_OFF,
                    "hard length wide",
                );
            }
        }
    } else {
        // Turning: give it a rip and some air. Not turning: flatter, quicker, wider.
        let turn = conditions.turning();
        let dead = craft * (1.0 - conditions.liveliness_index(true));
        let flat = sit.phase == Phase::Death;
        push(
            3.0 + 1.5 * turn,
            StockSpin,
            m(LengthBand::Good),
            line::OFF_STUMP - 0.05,
            "stock ball on the stumps",
        );
        push(
            (if flat { 2.0 } else { 0.8 }) * (1.0 + dead),
            StockSpin,
            m(LengthBand::Good) + 0.6,
            line::OUTSIDE_OFF,
            "flatter and wider",
        );
        // After a string of stock balls the wrong'un is the one they're not looking for.
        let stock_run = recent
            .iter()
            .filter(|r| r.faced)
            .take_while(|r| r.family == StockSpin)
            .count();
        let wrong_setup = 1.0 + craft * (stock_run.min(4) as f64) / 2.0;
        push(
            1.0 * n(s.disguise) * wrong_setup,
            WrongUn,
            m(LengthBand::Good),
            line::OFF_STUMP,
            "wrong'un",
        );
        push(
            1.2 * (1.0 + 0.5 * dead),
            Quicker,
            m(LengthBand::Good) + 0.4,
            line::MIDDLE,
            "quicker, darted in",
        );
        push(
            0.7,
            TopSpinner,
            m(LengthBand::Good) - 0.2,
            line::OFF_STUMP,
            "top-spinner",
        );
        push(
            0.8,
            Slider,
            m(LengthBand::Good) + 0.2,
            line::OFF_STUMP,
            "skidder",
        );
        push(
            0.5,
            Flipper,
            m(LengthBand::Good) + 0.5,
            line::MIDDLE,
            "flipper",
        );
        push(
            (if flat { 0.2 } else { 0.8 }) * (0.6 + 0.8 * turn),
            StockSpin,
            m(LengthBand::Full) + 0.4,
            line::OFF_STUMP,
            "tossed up",
        );
    }
    let weights: Vec<f64> = plans
        .iter()
        .map(|p| p.w * weakness_factor(p, batter, craft, spin))
        .collect();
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
    let side = if rng.chance(around_p) {
        SideOfWicket::Around
    } else {
        SideOfWicket::Over
    };
    let crease = if rng.chance(0.15) {
        0.85
    } else {
        prof.action.natural_crease
    };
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

/// A batter who moves early — down the pitch, down on one knee, across for
/// the ramp — can be seen in the delivery stride. A bowler who spots it (more
/// often the craftier they are) changes the ball: drags it wide of the
/// charging batter, fires it in flat at the sweep, follows the ramp with a wide
/// yorker. Returns the changed ball, or `None` if the bowler didn't see it.
pub fn react_to_early_movement(
    intent: &DeliveryIntent,
    premeditated: Premeditation,
    bowler: &Player,
    rng: &mut Rng,
) -> Option<DeliveryIntent> {
    let prof = bowler.bowling.as_ref()?;
    let craft = prof.technique.craft;
    let spin = prof.style.is_spin();
    let spot = match premeditated {
        Premeditation::Advance => 0.15 + 0.45 * craft,
        Premeditation::Sweep => 0.1 + 0.3 * craft,
        Premeditation::Ramp => 0.1 + 0.35 * craft,
    };
    if !rng.chance(spot) {
        return None;
    }
    let quicker = |it: &mut DeliveryIntent| {
        if spin && prof.repertoire.contains(&DeliveryFamily::Quicker) {
            it.family = DeliveryFamily::Quicker;
        }
        it.flight = 0.1;
    };
    let mut it = intent.clone();
    match premeditated {
        Premeditation::Advance => {
            it.length_m += if spin { 0.9 } else { 1.5 };
            it.line_m = (it.line_m + 0.3).clamp(line::OUTSIDE_OFF, line::WIDE_OFF);
            quicker(&mut it);
            it.label = "sees him coming: dragged wide".into();
        }
        Premeditation::Sweep => {
            it.length_m += 0.7;
            it.line_m = line::MIDDLE;
            quicker(&mut it);
            it.label = "fired in flat at the sweep".into();
        }
        Premeditation::Ramp => {
            it.family = DeliveryFamily::SeamUp;
            it.length_m = LengthBand::Yorker.metres(false) + 0.1;
            it.line_m = line::WIDE_OFF;
            it.label = "follows him across: wide yorker".into();
        }
    }
    Some(it)
}

/// How hard the batter should go, from the scoreboard, how set they are, and
/// how lively the conditions look (a flat deck raises the par score).
pub fn batting_intent(
    rules: &Ruleset,
    sit: &Situation,
    balls_faced: u32,
    liveliness: f64,
) -> BattingIntent {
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
    a += 0.1 * (0.5 - liveliness);
    let _ = rules;
    BattingIntent::natural(clamp(a, 0.05, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{build_player, BatArchetype, BowlArchetype, BowlSpec, PlayerSpec};

    fn player(name: &str, bowling: Option<BowlSpec>) -> Player {
        let spec = PlayerSpec {
            name: name.into(),
            bats: Handedness::Right,
            overseas: false,
            keeper: false,
            batting: BatArchetype::Anchor,
            batting_tier: 70.0,
            bowling,
            fielding_tier: 60.0,
            technique: None,
            height_m: None,
        };
        build_player(&spec, 1)
    }

    #[test]
    fn a_crafty_bowler_follows_away_swingers_with_the_inswinger() {
        let bowler = player(
            "Crafty",
            Some(BowlSpec {
                arm: BowlingArm::Right,
                archetype: BowlArchetype::SwingNewBall,
                tier: 80.0,
                natural_swing: None,
                craft: Some(1.0),
            }),
        );
        let batter = player("Batter", None);
        let sit = Situation {
            phase: Phase::Powerplay,
            over: 3,
            runs: 20,
            wickets: 0,
            balls_left: 96,
            runs_needed: None,
            free_hit: false,
        };
        let away = RecentBall {
            family: DeliveryFamily::Outswinger,
            swing: 0.12,
            faced: true,
        };
        let inswingers = |recent: &[RecentBall]| {
            let mut rng = Rng::from_seed(4);
            let read = ConditionsRead {
                swing: 0.36,
                seam: 0.24,
                turn: 1.73,
                ..Default::default()
            };
            (0..3000)
                .filter(|_| {
                    plan_delivery(&sit, &bowler, &batter, &read, recent, &mut rng).family
                        == DeliveryFamily::Inswinger
                })
                .count()
        };
        let fresh = inswingers(&[]);
        let set_up = inswingers(&[away, away, away]);
        assert!(
            set_up as f64 > 1.8 * fresh as f64,
            "inswingers fresh {fresh}, after three away-swingers {set_up}"
        );
        assert!(
            expected_swing(&[away, away, away]) > 0.1,
            "the batter now expects it to leave him"
        );
    }

    #[test]
    fn a_spinner_who_sees_the_charge_drags_it_wide_and_short() {
        let spinner = player(
            "Spinner",
            Some(BowlSpec {
                arm: BowlingArm::Right,
                archetype: BowlArchetype::FingerSpinner,
                tier: 80.0,
                natural_swing: None,
                craft: Some(1.0),
            }),
        );
        let stock = DeliveryIntent {
            family: DeliveryFamily::StockSpin,
            side: SideOfWicket::Over,
            crease: 0.2,
            length_m: 4.3,
            line_m: line::OFF_STUMP,
            effort: 0.95,
            flight: 0.5,
            label: "stock".into(),
        };
        let mut rng = Rng::from_seed(2);
        let seen: Vec<DeliveryIntent> = (0..400)
            .filter_map(|_| {
                react_to_early_movement(&stock, Premeditation::Advance, &spinner, &mut rng)
            })
            .collect();
        assert!(
            seen.len() > 180 && seen.len() < 320,
            "a crafty spinner spots most charges: {}",
            seen.len()
        );
        assert!(seen.iter().all(|it| it.length_m > stock.length_m + 0.5
            && it.line_m >= line::OUTSIDE_OFF
            && it.flight < 0.2));
    }

    #[test]
    fn the_powerplay_outfielders_go_where_the_batter_hits() {
        let mut slogger = player("Slogger", None);
        for c in &mut slogger.technique.repertoire {
            c.comfort = if c.shot == crate::batting::Shot::Slog {
                1.0
            } else {
                0.2
            };
        }
        let sit = Situation {
            phase: Phase::Powerplay,
            over: 3,
            runs: 20,
            wickets: 0,
            balls_left: 96,
            runs_needed: None,
            free_hit: false,
        };
        let spinner = player(
            "Spinner",
            Some(BowlSpec {
                arm: BowlingArm::Right,
                archetype: BowlArchetype::ExpressPace,
                tier: 80.0,
                natural_swing: None,
                craft: None,
            }),
        );
        let rope = |_: f64| 70.0;
        let f = choose_field(
            &Ruleset::ipl(),
            &sit,
            spinner.bowling.as_ref().unwrap(),
            &slogger,
            &rope,
            &[0.0; 8],
            &OverWatch::default(),
        );
        assert!(
            f.fielders
                .iter()
                .any(|p| p.dist <= 0.0 && (-60.0..=-25.0).contains(&p.angle)),
            "{:?}",
            f.fielders.iter().map(|p| &p.name).collect::<Vec<_>>()
        );
    }
    #[test]
    fn the_captain_changes_the_field_only_when_something_happens() {
        let pacer = player(
            "Pacer",
            Some(BowlSpec {
                arm: BowlingArm::Right,
                archetype: BowlArchetype::ExpressPace,
                tier: 80.0,
                natural_swing: None,
                craft: None,
            }),
        );
        let prof = pacer.bowling.as_ref().unwrap();
        let batter = player("Batter", None);
        let rules = Ruleset::ipl();
        let rope = |_: f64| 70.0;
        let middle = Situation {
            phase: Phase::Middle,
            over: 10,
            runs: 80,
            wickets: 2,
            balls_left: 57,
            runs_needed: None,
            free_hit: false,
        };
        let set = OverWatch {
            striker_balls: 20,
            balls_this_over: 2,
            striker_quality: 75.0,
            partner_quality: 75.0,
            ..Default::default()
        };
        let field = |sit: &Situation, watch: &OverWatch| {
            let f = choose_field(&rules, sit, prof, &batter, &rope, &[0.0; 8], watch);
            assert!(f
                .check(
                    batter.bats,
                    &rope,
                    rules.max_outside_circle_at(sit.over),
                    rules.max_behind_square_leg
                )
                .is_ok());
            f
        };
        let quiet = field(&middle, &set);
        assert_eq!(
            quiet.name, "middle overs pace",
            "nothing happened, nothing moves"
        );

        let fresh = field(
            &middle,
            &OverWatch {
                striker_balls: 0,
                ..set.clone()
            },
        );
        assert!(
            fresh.fielders.iter().any(|p| p.name == "slip"),
            "{}",
            fresh.name
        );
        assert!(fresh.name.contains("for the new batter"));

        // Hit for four over midwicket where nobody is on the rope.
        let angle = -60.0;
        assert!(!quiet
            .fielders
            .iter()
            .any(|p| p.dist <= 0.0 && angle_gap(p.angle, angle) < 22.0));
        let plugged = field(
            &middle,
            &OverWatch {
                boundaries: vec![angle],
                ..set.clone()
            },
        );
        assert!(
            plugged
                .fielders
                .iter()
                .any(|p| p.dist <= 0.0 && angle_gap(p.angle, angle) < 22.0),
            "{}",
            plugged.name
        );
        assert!(plugged.name.contains("after the boundary"));

        // One to win off the last two balls: everyone comes in.
        let last = Situation {
            phase: Phase::Death,
            over: 19,
            runs: 160,
            wickets: 7,
            balls_left: 2,
            runs_needed: Some(1),
            free_hit: false,
        };
        let saving = field(&last, &set);
        assert!(
            saving.fielders.iter().all(|p| p.dist > 0.0),
            "{}",
            saving.name
        );

        // A tailender on strike with a batter at the other end: field up,
        // except off the last ball of the over.
        let death = Situation {
            phase: Phase::Death,
            over: 17,
            runs: 150,
            wickets: 8,
            balls_left: 16,
            runs_needed: None,
            free_hit: false,
        };
        let tail = OverWatch {
            striker_quality: 30.0,
            partner_quality: 78.0,
            ..set.clone()
        };
        let deep = |f: &FieldSetting| f.fielders.iter().filter(|p| p.dist <= 0.0).count();
        let base = field(&death, &set);
        let up = field(&death, &tail);
        assert!(deep(&up) < deep(&base), "{}", up.name);
        let last_ball = field(
            &death,
            &OverWatch {
                balls_this_over: 5,
                ..tail
            },
        );
        assert_eq!(deep(&last_ball), deep(&base));
    }
}
