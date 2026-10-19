//! Committing the feet before choosing the shot (MASTER_SPEC §8.2).
//!
//! A batter's feet move before the shot is chosen, on what they have seen of
//! the length by then:
//!
//! 1. **Premeditation**, before the ball is bowled: an aggressive batter may
//!    decide to charge a spinner, sweep, or ramp the quick, whatever comes.
//!    That is how sweeps get played to quicker, shorter balls and how charging
//!    batters get stumped.
//! 2. **Front or back**, from the *perceived* length. Each batter has a
//!    boundary length, set by stride, trigger and whether they are more at
//!    home forward or back, around which they are unsure. Good length sits
//!    right on it, which is why it is good: a misjudged length sends the
//!    batter back to a full ball or forward to a short one.
//! 3. **Caught on the crease**: near the boundary, an indecisive batter moves
//!    neither way and plays from the crease with pads in line.
//!
//! The shot is then chosen only from the shots those feet allow.
//!
//! A [`FootPlan`] from the batting orders leans on the first two steps: a
//! batter told to use their feet charges more often (but not every ball), and
//! one told to get forward moves their front/back boundary deeper.

use super::decision::effective_aggression;
use super::perception::Perception;
use super::{spec, Footwork, Shot};
use crate::math::{clamp, exp, logistic};
use crate::players::{n, Player};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Premeditation {
    /// Down the pitch to the spinner as it is released.
    Advance,
    /// Down on one knee to sweep, slog-sweep or reverse.
    Sweep,
    /// Stays deep in the crease to ramp the quick over the keeper.
    Ramp,
}

/// The batter's footwork plan for the ball, from the batting orders. A lean,
/// not a rule: the batter still reads the ball, and a plan that does not fit
/// the bowler (a ramp to a spinner) is ignored.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FootPlan {
    /// Read every ball on its merits: nothing premeditated.
    OnMerit,
    /// Look to get forward: more lengths are played off the front foot.
    Forward,
    /// Stay back and wait for it: more lengths are played off the back foot.
    Back,
    /// Use the feet to the spinner.
    Advance,
    /// Look for the sweep against spin.
    Sweep,
    /// Look for the ramp against pace.
    Ramp,
}

impl FootPlan {
    pub const ALL: [FootPlan; 6] = [
        FootPlan::OnMerit,
        FootPlan::Forward,
        FootPlan::Back,
        FootPlan::Advance,
        FootPlan::Sweep,
        FootPlan::Ramp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FootPlan::OnMerit => "play on merit",
            FootPlan::Forward => "get forward",
            FootPlan::Back => "stay back",
            FootPlan::Advance => "use the feet",
            FootPlan::Sweep => "look to sweep",
            FootPlan::Ramp => "look to ramp",
        }
    }

    /// Does this plan apply against this type of bowling?
    pub fn fits(self, vs_spin: bool) -> bool {
        match self {
            FootPlan::Advance | FootPlan::Sweep => vs_spin,
            FootPlan::Ramp => !vs_spin,
            _ => true,
        }
    }

    /// How far (m) the plan moves the length at which the batter goes back.
    fn boundary_shift(self) -> f64 {
        match self {
            FootPlan::Forward => 0.7,
            FootPlan::Back => -0.7,
            _ => 0.0,
        }
    }
}

/// What the feet did, decided before the shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootworkChoice {
    pub footwork: Footwork,
    pub premeditated: Option<Premeditation>,
    pub caught_on_crease: bool,
}

/// Decided before the ball is bowled: only the bowler's type is known.
pub fn premeditate(
    batter: &Player,
    aggression: f64,
    plan: Option<FootPlan>,
    vs_spin: bool,
    rng: &mut Rng,
) -> Option<Premeditation> {
    let t = &batter.technique;
    // Ordered to make a move: they look for it often, more often the more it
    // is in their game, but never every ball. Without the shot they rarely try.
    let ordered = |comfort: f64, base: f64, move_: Premeditation, rng: &mut Rng| {
        let p = if comfort > 0.0 {
            clamp(base + 0.5 * comfort, 0.0, 0.85)
        } else {
            0.3 * base
        };
        rng.chance(p).then_some(move_)
    };
    match plan.filter(|p| p.fits(vs_spin)) {
        None => {}
        Some(FootPlan::Advance) => {
            return ordered(
                t.comfort(Shot::AdvanceLoft),
                0.3,
                Premeditation::Advance,
                rng,
            )
        }
        Some(FootPlan::Sweep) => {
            let sweeps = [Shot::Sweep, Shot::SlogSweep, Shot::ReverseSweep]
                .map(|s| t.comfort(s))
                .into_iter()
                .fold(0.0, f64::max);
            return ordered(sweeps, 0.3, Premeditation::Sweep, rng);
        }
        Some(FootPlan::Ramp) => {
            return ordered(t.comfort(Shot::Scoop), 0.15, Premeditation::Ramp, rng)
        }
        Some(FootPlan::OnMerit | FootPlan::Forward | FootPlan::Back) => return None,
    }
    let a = effective_aggression(aggression, batter);
    if vs_spin {
        let charge =
            t.comfort(Shot::AdvanceLoft) * a * a * 0.45 * (0.6 + 0.4 * n(batter.batting.vs_spin));
        if rng.chance(charge) {
            return Some(Premeditation::Advance);
        }
        let sweeps = [Shot::Sweep, Shot::SlogSweep, Shot::ReverseSweep]
            .map(|s| t.comfort(s))
            .into_iter()
            .fold(0.0, f64::max);
        if rng.chance(sweeps * (0.05 + 0.25 * a)) {
            return Some(Premeditation::Sweep);
        }
    } else if rng.chance(t.comfort(Shot::Scoop) * a * a * a * 0.1) {
        return Some(Premeditation::Ramp);
    }
    None
}

/// Pace-equivalent length (m from the stumps) beyond which this batter goes back.
pub fn front_back_boundary(batter: &Player, vs_spin: bool) -> f64 {
    let t = &batter.technique;
    let b = &batter.batting;
    let base = if vs_spin { 6.6 } else { 6.4 };
    base + (if vs_spin { 1.2 } else { 1.0 }) * (t.stride - 0.5)
        + 0.6 * t.trigger
        + 1.0 * (n(b.front_foot) - n(b.back_foot))
}

pub fn commit(
    p: &Perception,
    batter: &Player,
    premeditated: Option<Premeditation>,
    plan: Option<FootPlan>,
    rng: &mut Rng,
) -> FootworkChoice {
    let t = &batter.technique;
    let choice = |footwork, caught_on_crease| FootworkChoice {
        footwork,
        premeditated,
        caught_on_crease,
    };
    match premeditated {
        Some(Premeditation::Advance) => return choice(Footwork::Advance, false),
        Some(Premeditation::Sweep) => return choice(Footwork::Front, false),
        Some(Premeditation::Ramp) => return choice(Footwork::Stay, false),
        None => {}
    }
    let len = p.length_eff();
    let boundary =
        front_back_boundary(batter, p.vs_spin) + plan.map_or(0.0, FootPlan::boundary_shift);
    let unsure = exp(-((len - boundary) / 1.0).powi(2));
    let spin_doubt = if p.vs_spin {
        1.0 + 0.5 * (1.0 - n(batter.batting.vs_spin))
    } else {
        1.0
    };
    if rng.chance(clamp(
        (1.0 - t.decisiveness) * 0.4 * unsure * spin_doubt,
        0.0,
        0.6,
    )) {
        return choice(Footwork::Stay, true);
    }
    let judged = len + rng.gauss(0.0, 0.2 + 0.6 * (1.0 - t.decisiveness));
    let front = rng.chance(logistic((boundary - judged) / 0.3));
    choice(
        if front {
            Footwork::Front
        } else {
            Footwork::Back
        },
        false,
    )
}

/// Can this shot be played from these feet?
pub fn allows(fw: &FootworkChoice, shot: Shot) -> bool {
    use Shot::*;
    let advance_shots = matches!(
        shot,
        AdvanceLoft
            | LoftedDrive
            | StraightDrive
            | OnDrive
            | CoverDrive
            | InsideOut
            | ForwardDefence
            | Slog
            | Flick
            | Leave
    );
    match (fw.premeditated, fw.footwork) {
        (Some(Premeditation::Sweep), _) => {
            matches!(shot, Sweep | SlogSweep | ReverseSweep | ForwardDefence)
        }
        (Some(Premeditation::Ramp), _) => matches!(shot, Scoop | Slog | Leave),
        (Some(Premeditation::Advance), _) | (_, Footwork::Advance) => advance_shots,
        (None, Footwork::Front) => {
            spec(shot).footwork == Footwork::Front || matches!(shot, Glance | Slog | Leave)
        }
        (None, Footwork::Back) => {
            spec(shot).footwork == Footwork::Back || matches!(shot, Glance | Slog | Leave)
        }
        (None, Footwork::Stay) => !matches!(shot, AdvanceLoft | Scoop),
    }
}

/// Did the feet go the wrong way for the ball that actually arrived?
/// `true_len_eff` is the true pace-equivalent pitching length.
pub fn wrong_foot(footwork: Footwork, true_len_eff: Option<f64>) -> bool {
    match (footwork, true_len_eff) {
        (Footwork::Back, Some(l)) => l < 5.0,
        (Footwork::Back, None) => true,
        (Footwork::Front, Some(l)) => l > 9.0,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{build_player, BatArchetype, PlayerSpec, TechniqueSpec};
    use crate::geometry::Handedness;

    fn batter(technique: TechniqueSpec) -> Player {
        let spec = PlayerSpec {
            name: "Footwork Test".into(),
            bats: Handedness::Right,
            overseas: false,
            keeper: false,
            batting: BatArchetype::Anchor,
            batting_tier: 70.0,
            bowling: None,
            fielding_tier: 60.0,
            technique: Some(technique),
            height_m: None,
        };
        build_player(&spec, 1)
    }

    #[test]
    fn long_strides_and_forward_presses_play_forward_to_more_balls() {
        let short = batter(TechniqueSpec {
            stride: Some(0.1),
            trigger: Some(-0.8),
            ..Default::default()
        });
        let long = batter(TechniqueSpec {
            stride: Some(0.9),
            trigger: Some(0.8),
            ..Default::default()
        });
        for spin in [false, true] {
            assert!(front_back_boundary(&long, spin) > front_back_boundary(&short, spin) + 1.0);
        }
    }

    #[test]
    fn shots_need_the_right_feet() {
        let fw = |footwork, premeditated| FootworkChoice {
            footwork,
            premeditated,
            caught_on_crease: false,
        };
        assert!(allows(&fw(Footwork::Front, None), Shot::CoverDrive));
        assert!(!allows(&fw(Footwork::Front, None), Shot::Pull));
        assert!(allows(&fw(Footwork::Back, None), Shot::SquareCut));
        assert!(!allows(&fw(Footwork::Back, None), Shot::Sweep));
        assert!(!allows(&fw(Footwork::Back, None), Shot::CoverDrive));
        // Committed to the sweep: no leaving it, no driving.
        let sweep = fw(Footwork::Front, Some(Premeditation::Sweep));
        assert!(
            allows(&sweep, Shot::SlogSweep)
                && !allows(&sweep, Shot::Leave)
                && !allows(&sweep, Shot::CoverDrive)
        );
        // Down the pitch: drive or loft, never cut.
        let charge = fw(Footwork::Advance, Some(Premeditation::Advance));
        assert!(allows(&charge, Shot::AdvanceLoft) && !allows(&charge, Shot::SquareCut));
        // The ramp is only ever premeditated.
        assert!(!allows(&fw(Footwork::Stay, None), Shot::Scoop));
        for s in crate::batting::SHOTS {
            assert!(
                !allows(&fw(Footwork::Front, None), s.shot)
                    || spec(s.shot).footwork != Footwork::Back,
                "{:?} off the front foot",
                s.shot
            );
        }
    }

    #[test]
    fn wrong_foot_is_judged_on_the_true_length() {
        assert!(wrong_foot(Footwork::Back, Some(3.0)));
        assert!(!wrong_foot(Footwork::Back, Some(8.0)));
        assert!(wrong_foot(Footwork::Front, Some(11.0)));
        assert!(!wrong_foot(Footwork::Front, Some(2.0)));
        assert!(!wrong_foot(Footwork::Stay, Some(3.0)));
    }

    #[test]
    fn premeditation_follows_the_bowler_type_and_repertoire() {
        let finisher = {
            let mut p = batter(TechniqueSpec::default());
            p.mental.aggression = 95.0;
            for c in &mut p.technique.repertoire {
                c.comfort = 1.0;
            }
            p
        };
        let mut rng = Rng::from_seed(9);
        let draws: Vec<_> = (0..4000)
            .map(|_| premeditate(&finisher, 1.0, None, true, &mut rng))
            .collect();
        assert!(
            draws.contains(&Some(Premeditation::Advance))
                && draws.contains(&Some(Premeditation::Sweep))
        );
        assert!(
            draws.iter().all(|d| *d != Some(Premeditation::Ramp)),
            "nobody ramps a spinner"
        );
        let vs_pace: Vec<_> = (0..4000)
            .map(|_| premeditate(&finisher, 1.0, None, false, &mut rng))
            .collect();
        assert!(vs_pace
            .iter()
            .all(|d| matches!(d, None | Some(Premeditation::Ramp))));
        // Without the shots in their game, nothing is premeditated.
        let mut anchor = finisher.clone();
        anchor.technique.repertoire.retain(|c| {
            !matches!(
                c.shot,
                Shot::AdvanceLoft
                    | Shot::Sweep
                    | Shot::SlogSweep
                    | Shot::ReverseSweep
                    | Shot::Scoop
            )
        });
        assert!((0..2000).all(
            |_| premeditate(&anchor, 1.0, None, true, &mut rng).is_none()
                && premeditate(&anchor, 1.0, None, false, &mut rng).is_none()
        ));
    }
}
