//! Field placement, interception, catching and throwing (MASTER_SPEC §11).
//!
//! Every fielding outcome is a race against the actual ball trajectory: each
//! fielder reacts, accelerates and runs towards points on the ball's path,
//! and the first one who can get there in time — standing or diving, with a
//! reach that depends on the ball's height — makes the play. Catch and
//! pickup success then depend on how hard that particular chance was.

use crate::ballistics::HitPath;
use crate::geometry::{
    inside_inner_circle, polar_to_world, world_to_polar, Handedness, POPPING_CREASE,
};
use crate::math::{clamp, exp, sqrt, Vec2, Vec3};
use crate::players::{n, FieldingSkills, Physical, PlayerId};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A fielding position in the batter frame: `angle` in degrees from straight
/// down the ground with the off side positive, `dist` metres from the striker's
/// stumps. `dist <= 0` means "on the rope": it is resolved against the ground
/// to a few metres inside the boundary. Because it is batter-relative, a field
/// mirrors automatically for a left-hander.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub name: String,
    pub angle: f64,
    pub dist: f64,
    /// Who stands here; unassigned positions are filled automatically.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub player: Option<PlayerId>,
}

pub fn position(name: &str) -> Placement {
    let (angle, dist) = match name {
        "slip" => (167.0, 19.0),
        "second slip" => (161.0, 20.0),
        "gully" => (140.0, 19.0),
        "point" => (100.0, 24.0),
        "backward point" => (118.0, 24.0),
        "cover" => (65.0, 26.0),
        "extra cover" => (42.0, 27.0),
        "mid-off" => (14.0, 26.0),
        "mid-on" => (-14.0, 26.0),
        "midwicket" => (-55.0, 25.0),
        "square leg" => (-95.0, 23.0),
        "backward square" => (-118.0, 24.0),
        "short fine leg" => (-150.0, 16.0),
        "short third" => (140.0, 32.0),
        "short leg" => (-80.0, 6.5),
        "silly point" => (80.0, 6.5),
        "leg slip" => (-165.0, 17.0),
        "third man" => (145.0, 0.0),
        "deep point" => (100.0, 0.0),
        "deep cover" => (62.0, 0.0),
        "long-off" => (12.0, 0.0),
        "long-on" => (-12.0, 0.0),
        "cow corner" => (-38.0, 0.0),
        "deep midwicket" => (-60.0, 0.0),
        "deep square" => (-95.0, 0.0),
        "deep backward square" => (-122.0, 0.0),
        "fine leg" => (-155.0, 0.0),
        other => panic!("unknown fielding position {other:?}"),
    };
    Placement {
        name: name.to_string(),
        angle,
        dist,
        player: None,
    }
}

const NAMED: &[&str] = &[
    "slip",
    "gully",
    "point",
    "backward point",
    "cover",
    "extra cover",
    "mid-off",
    "mid-on",
    "midwicket",
    "square leg",
    "backward square",
    "short fine leg",
    "short third",
    "third man",
    "deep point",
    "deep cover",
    "long-off",
    "long-on",
    "cow corner",
    "deep midwicket",
    "deep square",
    "deep backward square",
    "fine leg",
];

/// The standard position nearest to a batter-frame angle, on the rope or in the ring.
pub fn nearest_position(angle: f64, deep: bool) -> Placement {
    positions_near(angle, deep)
        .into_iter()
        .next()
        .expect("named positions")
}

/// The standard positions on the rope or in the ring, nearest to a
/// batter-frame angle first.
pub fn positions_near(angle: f64, deep: bool) -> Vec<Placement> {
    let d = |p: &Placement| ((p.angle - angle + 540.0) % 360.0 - 180.0).abs();
    let mut out: Vec<Placement> = NAMED
        .iter()
        .map(|n| position(n))
        .filter(|p| (p.dist <= 0.0) == deep && (deep || p.dist > 15.0))
        .collect();
    out.sort_by(|a, b| d(a).total_cmp(&d(b)));
    out
}

/// Every name `position` knows, for naming fielders. `NAMED` is the smaller set
/// the AI picks from, so it is not used here.
const LABELLED: &[&str] = &[
    "slip",
    "second slip",
    "gully",
    "point",
    "backward point",
    "cover",
    "extra cover",
    "mid-off",
    "mid-on",
    "midwicket",
    "square leg",
    "backward square",
    "short fine leg",
    "short third",
    "short leg",
    "silly point",
    "leg slip",
    "third man",
    "deep point",
    "deep cover",
    "long-off",
    "long-on",
    "cow corner",
    "deep midwicket",
    "deep square",
    "deep backward square",
    "fine leg",
];

/// Each standard position resolved to a ground point for this batter and ground.
pub fn named_spots(hand: Handedness, rope: &dyn Fn(f64) -> f64) -> Vec<(&'static str, Vec2)> {
    let all = FieldSetting::from_names("", false, LABELLED);
    LABELLED
        .iter()
        .copied()
        .zip(all.world_positions(hand, rope))
        .collect()
}

/// How far (m) a fielder can stand from their named spot and still be called by
/// its name. Field placements are approximate, so small moves keep the name.
pub const STAND_TOLERANCE_M: f64 = 3.0;

/// The name of the standard position nearest to a ground point.
pub fn nearest_spot_name(p: Vec2, spots: &[(&'static str, Vec2)]) -> &'static str {
    spots
        .iter()
        .min_by(|a, b| a.1.dist(p).total_cmp(&b.1.dist(p)))
        .map(|(name, _)| *name)
        .expect("named positions")
}

/// The name a fielder is called by when they stand at `at`. A fielder placed
/// at `name`'s own spot (within `STAND_TOLERANCE_M`) keeps that name. One the
/// captain has dragged away is named for the spot they now stand on, so
/// commentary does not say "at cover" for a man at long-off.
pub fn label_for(name: &str, at: Vec2, spots: &[(&'static str, Vec2)]) -> String {
    match spots.iter().find(|(n, _)| *n == name) {
        Some((_, own)) if own.dist(at) <= STAND_TOLERANCE_M => name.to_string(),
        _ => nearest_spot_name(at, spots).to_string(),
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldSetting {
    pub name: String,
    pub keeper_up: bool,
    /// The nine fielders other than the bowler and wicketkeeper.
    pub fielders: Vec<Placement>,
}

impl FieldSetting {
    pub fn from_names(name: &str, keeper_up: bool, names: &[&str]) -> FieldSetting {
        FieldSetting {
            name: name.into(),
            keeper_up,
            fielders: names.iter().map(|n| position(n)).collect(),
        }
    }

    /// Resolve to world positions for this batter and ground.
    pub fn world_positions(&self, hand: Handedness, rope: &dyn Fn(f64) -> f64) -> Vec<Vec2> {
        self.fielders
            .iter()
            .map(|p| {
                let d = if p.dist <= 0.0 {
                    rope(p.angle) - 3.5
                } else {
                    p.dist
                };
                polar_to_world(p.angle, d, hand)
            })
            .collect()
    }

    /// Check fielding restrictions (MASTER_SPEC §11.1): fielders outside the
    /// 30-yard circle, and at most two behind square on the leg side.
    pub fn check(
        &self,
        hand: Handedness,
        rope: &dyn Fn(f64) -> f64,
        max_outside: usize,
        max_behind_square_leg: usize,
    ) -> Result<(), String> {
        if self.fielders.len() != 9 {
            return Err(format!(
                "{} fielders placed, expected 9",
                self.fielders.len()
            ));
        }
        for p in &self.fielders {
            if !p.angle.is_finite() || !p.dist.is_finite() || p.dist > 200.0 {
                return Err(format!(
                    "{}: position is not a finite point on the ground",
                    p.name
                ));
            }
            if p.dist > 0.0 && p.dist < 3.0 {
                return Err(format!("{}: too close to the striker", p.name));
            }
        }
        let pos = self.world_positions(hand, rope);
        let outside = pos.iter().filter(|p| !inside_inner_circle(**p)).count();
        if outside > max_outside {
            return Err(format!(
                "{outside} fielders outside the circle, at most {max_outside} allowed"
            ));
        }
        let behind_leg = pos
            .iter()
            .filter(|p| p.x < POPPING_CREASE && world_to_polar(**p, hand).0 < 0.0)
            .count();
        if behind_leg > max_behind_square_leg {
            return Err(format!("{behind_leg} fielders behind square on the leg side, at most {max_behind_square_leg} allowed"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Fielder<'a> {
    pub id: PlayerId,
    pub label: String,
    pub pos: Vec2,
    pub skills: &'a FieldingSkills,
    pub physical: &'a Physical,
    pub is_keeper: bool,
    /// The bowler, catching off balance in the follow-through.
    pub is_bowler: bool,
    /// Extra delay before this fielder can move (e.g. just fumbled).
    pub delay: f64,
}

impl Fielder<'_> {
    pub fn reaction(&self) -> f64 {
        0.30 - 0.12 * n(self.skills.reaction) - 0.05 * n(self.skills.anticipation) + self.delay
    }
}

/// Time to cover `d` metres from a standstill with constant acceleration up to `vmax`.
pub fn time_to_cover(d: f64, accel: f64, vmax: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    let d_acc = vmax * vmax / (2.0 * accel);
    if d <= d_acc {
        sqrt(2.0 * d / accel)
    } else {
        vmax / accel + (d - d_acc) / vmax
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterceptKind {
    Catch,
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interception {
    pub fielder: usize,
    pub t: f64,
    pub ball: Vec3,
    pub ball_speed: f64,
    pub kind: InterceptKind,
    pub dive: bool,
    /// Distance the fielder had to run.
    pub run: f64,
    /// Spare time on arrival, seconds (≈0 for a desperate effort).
    pub margin: f64,
}

/// Seconds to throw the body into a full-length dive, beyond reaction time.
const DIVE_TIME: f64 = 0.2;
/// A keeper is crouched and already moving with the ball: a much quicker dive.
const KEEPER_DIVE_TIME: f64 = 0.04;

/// Standing and diving reach for a ball at height `z`.
fn reach(z: f64) -> Option<(f64, f64)> {
    match z {
        z if z <= 0.25 => Some((0.55, 1.7)),
        z if z <= 1.7 => Some((0.75, 1.9)),
        z if z <= 2.2 => Some((0.75, 0.9)),
        z if z <= 2.9 => Some((0.35, 0.35)),
        _ => None,
    }
}

/// The first fielder able to reach the ball, scanning the path from `t_from`.
pub fn find_interception(
    path: &HitPath,
    fielders: &[Fielder],
    exclude: &[usize],
    t_from: f64,
) -> Option<Interception> {
    let t0 = path.samples[0].t;
    let mut best: Option<Interception> = None;
    for (i, f) in fielders.iter().enumerate() {
        if exclude.contains(&i) {
            continue;
        }
        let react = f.reaction();
        let vmax = f.physical.sprint_ms;
        let acc = f.physical.accel_ms2;
        let mut standing: Option<Interception> = None;
        let mut dive: Option<Interception> = None;
        for s in path.samples.iter().filter(|s| s.t >= t_from) {
            if best.as_ref().is_some_and(|b| s.t >= b.t) {
                break;
            }
            let Some((r_stand, r_dive)) = reach(s.pos.z) else {
                continue;
            };
            let avail = s.t - t0 - react;
            if avail <= 0.0 {
                continue;
            }
            let d = s.pos.xy().dist(f.pos);
            let kind = if s.airborne {
                InterceptKind::Catch
            } else {
                InterceptKind::Ground
            };
            let need = time_to_cover(d - r_stand, acc, vmax);
            if need <= avail {
                standing = Some(Interception {
                    fielder: i,
                    t: s.t,
                    ball: s.pos,
                    ball_speed: s.vel.len(),
                    kind,
                    dive: false,
                    run: (d - r_stand).max(0.0),
                    margin: avail - need,
                });
                break;
            }
            // Launching into a dive takes time, more the further it stretches
            // past standing reach: no full-length dive the instant they react.
            let stretch = clamp((d - r_stand) / (r_dive - r_stand).max(1e-6), 0.0, 1.0);
            let dive_time = if f.is_keeper {
                KEEPER_DIVE_TIME
            } else {
                DIVE_TIME
            };
            let dive_need = time_to_cover(d - r_dive, acc, vmax) + dive_time * stretch;
            if dive.is_none() && dive_need <= avail {
                dive = Some(Interception {
                    fielder: i,
                    t: s.t,
                    ball: s.pos,
                    ball_speed: s.vel.len(),
                    kind,
                    dive: true,
                    run: (d - r_dive).max(0.0),
                    margin: 0.0,
                });
            }
            // Only keep looking for a standing take shortly after a diving chance.
            if dive.is_some_and(|d| s.t - d.t > 0.5) {
                break;
            }
        }
        let cand = match (standing, dive) {
            // A dive only beats a later standing take for a catch that would otherwise land.
            (Some(s), Some(d))
                if d.kind == InterceptKind::Catch && s.kind == InterceptKind::Ground =>
            {
                d
            }
            (Some(s), _) => s,
            (None, Some(d)) => d,
            (None, None) => continue,
        };
        if best.as_ref().is_none_or(|b| cand.t < b.t) {
            best = Some(cand);
        }
    }
    best
}

/// Probability a catching chance is held.
/// `flight` is how long the ball has been travelling since it was hit: a
/// chance that arrives inside the fielder's reaction time is mostly a snatch.
pub fn catch_probability(ic: &Interception, f: &Fielder, near_rope: bool, flight: f64) -> f64 {
    let skill = if f.is_keeper {
        n(f.skills.keeping)
    } else {
        n(f.skills.catching)
    };
    let speed = clamp((ic.ball_speed - 15.0) / 25.0, 0.0, 1.0);
    let run = clamp(ic.run / 20.0, 0.0, 1.0);
    // A keeper is crouched, gloved and watching the edge come off the bat:
    // low chances, dives and snatches are their everyday work.
    let keeper = f.is_keeper;
    let height = if ic.ball.z > 2.1 || (ic.ball.z < 0.35 && !keeper) {
        0.25
    } else if ic.ball.z < 0.35 {
        0.1
    } else {
        0.0
    };
    let tight = if ic.dive {
        if keeper {
            0.1
        } else {
            0.45
        }
    } else {
        clamp(0.2 - ic.margin, 0.0, 0.2)
    };
    let rope = if near_rope { 0.15 } else { 0.0 };
    let reflex = if keeper { 0.3 } else { 1.0 }
        * 0.9
        * clamp((f.reaction().max(0.08) + 0.15 - flight) / 0.25, 0.0, 1.0);
    let follow_through = if f.is_bowler { 0.1 + 0.4 * speed } else { 0.0 };
    let difficulty = 0.25 * speed + 0.2 * run + height + tight + rope + reflex + follow_through;
    clamp(
        (0.975 - 0.05 * (1.0 - skill)) * (1.0 - difficulty * (1.05 - 0.55 * skill)),
        0.02,
        0.99,
    )
}

/// Probability of a clean pick-up or stop on the ground.
pub fn pickup_probability(ic: &Interception, f: &Fielder) -> f64 {
    let skill = if f.is_keeper {
        n(f.skills.keeping)
    } else {
        n(f.skills.ground)
    };
    let speed = clamp((ic.ball_speed - 8.0) / 25.0, 0.0, 1.0);
    let dive = if ic.dive { 0.3 } else { 0.0 };
    clamp(
        0.995 - (0.02 + 0.15 * speed + dive) * (1.1 - 0.7 * skill),
        0.2,
        0.998,
    )
}

/// Seconds from holding the ball to it arriving at `target`, and whether it can
/// be a direct-hit attempt.
pub fn throw_time(f: &Fielder, from: Vec2, target: Vec2) -> f64 {
    let d = from.dist(target);
    let release = 0.42 - 0.18 * n(f.skills.throw_power) - 0.05 * n(f.skills.anticipation);
    let speed =
        (22.0 + 12.0 * n(f.skills.throw_power)) * (1.0 - clamp((d - 40.0) / 220.0, 0.0, 0.35));
    release + d / speed
}

pub fn direct_hit_probability(f: &Fielder, dist: f64) -> f64 {
    (0.12 + 0.35 * n(f.skills.throw_accuracy)) * exp(-dist / 22.0)
}

/// Random small deflection after a fumble or drop: a slow ball near the fielder.
pub fn spill_velocity(rng: &mut Rng, incoming: Vec3) -> Vec3 {
    let sp = clamp(incoming.len() * rng.uniform(0.05, 0.2), 0.5, 5.0);
    let a = rng.uniform(0.0, crate::math::TAU);
    Vec3::new(sp * crate::math::cos(a), sp * crate::math::sin(a), 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight line at 13 m/s and 0.5 m high, level with the origin at 0.23 s.
    fn passing_ball(offset: f64) -> HitPath {
        use crate::ballistics::HitSample;
        let samples = (0..=60)
            .map(|i| {
                let t = i as f64 * 0.01;
                HitSample {
                    t,
                    pos: Vec3::new(offset, 3.0 - 13.0 * t, 0.5),
                    vel: Vec3::new(0.0, -13.0, 0.0),
                    airborne: true,
                }
            })
            .collect();
        HitPath {
            samples,
            first_landing: None,
            rope: None,
            ground_contacts: 0,
            max_height: 0.5,
        }
    }

    #[test]
    fn a_full_length_dive_needs_time_to_launch() {
        let skills = FieldingSkills {
            reaction: 70.0,
            catching: 70.0,
            ground: 70.0,
            throw_power: 70.0,
            throw_accuracy: 70.0,
            anticipation: 70.0,
            keeping: 70.0,
        };
        let physical = Physical {
            height_m: 1.8,
            sprint_ms: 8.0,
            accel_ms2: 4.5,
        };
        let fielder = |is_keeper| Fielder {
            id: 1,
            label: "close".into(),
            pos: Vec2::new(0.0, 0.0),
            skills: &skills,
            physical: &physical,
            is_keeper,
            is_bowler: false,
            delay: 0.0,
        };
        // Passing 1.8 m away, just after the fielder has reacted: inside
        // diving reach, never within standing reach.
        let path = passing_ball(1.8);
        let fielder_ic = find_interception(&path, &[fielder(false)], &[], 0.0);
        assert!(
            fielder_ic.is_none(),
            "an instant full-length dive: {fielder_ic:?}"
        );
        // A keeper is already set and moving: they get there.
        assert!(find_interception(&path, &[fielder(true)], &[], 0.0).is_some());
        // A ball that stays in reach for longer is still a diving chance.
        let slow = passing_ball(1.0);
        let ic = find_interception(&slow, &[fielder(false)], &[], 0.0).expect("diving chance");
        assert!(ic.dive);
    }

    #[test]
    fn cover_time_is_monotonic_and_realistic() {
        assert!(time_to_cover(0.0, 4.5, 8.0) == 0.0);
        let t20 = time_to_cover(20.0, 4.5, 8.0);
        assert!(t20 > 3.0 && t20 < 3.6, "{t20}");
        assert!(time_to_cover(30.0, 4.5, 8.0) > t20);
    }

    #[test]
    fn restriction_check_counts_outside_circle() {
        let rope = |_: f64| 70.0;
        let pp = FieldSetting::from_names(
            "pp",
            false,
            &[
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
        );
        assert!(pp.check(Handedness::Right, &rope, 2, 2).is_ok());
        let bad = FieldSetting::from_names(
            "bad",
            false,
            &[
                "point",
                "cover",
                "mid-off",
                "mid-on",
                "midwicket",
                "deep point",
                "third man",
                "fine leg",
                "long-on",
            ],
        );
        assert!(bad.check(Handedness::Right, &rope, 2, 2).is_err());
        assert!(bad.check(Handedness::Left, &rope, 5, 2).is_ok());
    }

    #[test]
    fn a_dragged_fielder_is_named_for_where_they_stand() {
        let rope = |_: f64| 70.0;
        let spots = named_spots(Handedness::Right, &rope);
        // A preset fielder stands exactly on its own spot, so keeps its name.
        let cover = position("cover");
        let cover_at = polar_to_world(cover.angle, cover.dist, Handedness::Right);
        assert_eq!(label_for("cover", cover_at, &spots), "cover");
        // Dragged out to where long-off stands, the fielder is now long-off.
        let long_off = position("long-off");
        let long_off_at = polar_to_world(
            long_off.angle,
            rope(long_off.angle) - 3.5,
            Handedness::Right,
        );
        assert_eq!(label_for("cover", long_off_at, &spots), "long-off");
    }
}
