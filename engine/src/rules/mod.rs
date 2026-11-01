//! Rules and adjudication (MASTER_SPEC §4).
//!
//! The simulation establishes *physical facts* about a delivery (where the
//! front foot landed, whether the ball touched the bat, how many runs the
//! batters completed, who caught it). The rules engine alone turns those facts
//! into legality, runs, extras and dismissals, so playing conditions can vary
//! by competition without touching the physics.

pub mod presets;
pub mod state;
pub mod substitution;

use crate::format::MatchFormat;
use crate::players::PlayerId;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AboveHeadCall {
    Wide,
    NoBall,
}

/// A span of overs with its own limit on fielders outside the inner circle
/// (a powerplay, or ODI's three phases).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldingPhase {
    /// First over of the phase (0-based).
    pub from_over: u32,
    /// The over after the last one in the phase.
    pub to_over: u32,
    pub max_outside_circle: usize,
}

/// When the sides name their playing XI.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetTiming {
    /// The XI in the match config plays.
    BeforeToss,
    /// Each side picks its XI and substitutes from its squad once the toss is
    /// decided (IPL).
    AfterToss,
}

/// The IPL's tactical substitute: one member of the XI may be replaced by
/// one of the named substitutes, who can then bat and bowl in full.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactPlayerRules {
    /// Replacements each side may make.
    pub per_team: u32,
    /// Not available in a match of fewer overs a side than this.
    pub min_overs_per_side: u32,
}

/// Who may play: team sheet size, its timing, overseas limits and substitutes.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SquadRules {
    pub side_size: usize,
    /// Overseas players allowed on the field at once; `None` for internationals.
    pub max_overseas: Option<usize>,
    /// Players who can bowl, needed to cover the innings with the quota.
    pub min_bowling_options: usize,
    pub team_sheet: SheetTiming,
    /// Substitutes named on the team sheet.
    pub substitutes: usize,
    pub impact_player: Option<ImpactPlayerRules>,
}

/// Competition playing conditions. Presets are in [`presets`]; each records
/// the authority it follows and should be checked against the current
/// edition before relying on it.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ruleset {
    /// Stable key of the preset, e.g. "ipl" or "t20i".
    pub key: String,
    pub name: String,
    pub version: String,
    pub format: MatchFormat,
    /// Whether matches can be played under these conditions yet.
    pub playable: bool,
    pub overs: u32,
    pub balls_per_over: u32,
    pub max_overs_per_bowler: u32,
    /// Overs counted as the powerplay by captains and batters.
    pub powerplay_overs: u32,
    /// Overs at the end of the innings counted as the death.
    pub death_overs: u32,
    /// In order; overs after the last phase use its limit.
    pub fielding_phases: Vec<FieldingPhase>,
    pub max_behind_square_leg: usize,
    pub wide_runs: u32,
    pub no_ball_runs: u32,
    pub free_hit: bool,
    /// Short-pitched deliveries (above the batter's shoulder) allowed per over.
    pub bouncers_per_over: u32,
    pub above_head: AboveHeadCall,
    /// Off-side wide guideline, metres from the middle stump.
    pub off_side_wide_line: f64,
    /// Limited-overs leg-side wide: anything passing outside leg stump untouched.
    pub strict_leg_side_wides: bool,
    pub squad: SquadRules,
}

impl Ruleset {
    pub fn ipl() -> Ruleset {
        presets::ipl()
    }

    pub fn max_outside_circle_at(&self, over_index: u32) -> usize {
        self.fielding_phases
            .iter()
            .find(|p| (p.from_over..p.to_over).contains(&over_index))
            .or(self.fielding_phases.last())
            .map_or(5, |p| p.max_outside_circle)
    }

    /// Balls in a full innings.
    pub fn innings_balls(&self) -> u32 {
        self.overs * self.balls_per_over
    }

    /// Wickets that end an innings (all out).
    pub fn wickets_per_innings(&self) -> u32 {
        self.squad.side_size as u32 - 1
    }

    /// Is the Impact Player in force for this match?
    pub fn impact_player(&self) -> Option<ImpactPlayerRules> {
        self.squad
            .impact_player
            .filter(|ip| ip.per_team > 0 && self.overs >= ip.min_overs_per_side)
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DismissalKind {
    Bowled,
    Caught,
    Lbw,
    Stumped,
    RunOut,
    HitWicket,
}

impl DismissalKind {
    pub fn credited_to_bowler(self) -> bool {
        !matches!(self, DismissalKind::RunOut)
    }
    /// Ways a batter can be out off a no-ball or a free hit.
    fn allowed_off_no_ball(self) -> bool {
        matches!(self, DismissalKind::RunOut)
    }
    fn allowed_off_wide(self) -> bool {
        matches!(
            self,
            DismissalKind::Stumped | DismissalKind::RunOut | DismissalKind::HitWicket
        )
    }
    /// Does the ball become dead immediately, so no runs count?
    fn kills_ball(self) -> bool {
        !matches!(self, DismissalKind::RunOut)
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoBallReason {
    FrontFoot,
    BackFoot,
    Beamer,
    AboveHead,
    BouncerLimit,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WideReason {
    OffSide,
    DownLeg,
    OverHead,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DismissalFact {
    pub kind: DismissalKind,
    pub batter: PlayerId,
    pub fielder: Option<PlayerId>,
}

/// What physically happened, as established by the simulation.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct DeliveryFacts {
    pub front_foot_no_ball: bool,
    pub back_foot_no_ball: bool,
    /// Full toss passing above waist height of the batter standing upright.
    pub beamer: bool,
    /// Passed above the batter's shoulder after pitching.
    pub short_pitched: bool,
    pub above_head: bool,
    /// Passed outside the wide guidelines without touching bat or person.
    pub wide_line: Option<WideReason>,
    pub bat_contact: bool,
    pub hit_person: bool,
    pub shot_attempted: bool,
    pub runs_completed: u32,
    /// 4 or 6.
    pub boundary: Option<u32>,
    pub dismissal: Option<DismissalFact>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extras {
    pub wides: u32,
    pub no_balls: u32,
    pub byes: u32,
    pub leg_byes: u32,
    pub penalty: u32,
}

impl Extras {
    pub fn total(&self) -> u32 {
        self.wides + self.no_balls + self.byes + self.leg_byes + self.penalty
    }
    pub fn add(&mut self, o: &Extras) {
        self.wides += o.wides;
        self.no_balls += o.no_balls;
        self.byes += o.byes;
        self.leg_byes += o.leg_byes;
        self.penalty += o.penalty;
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wicket {
    pub kind: DismissalKind,
    pub batter: PlayerId,
    pub fielder: Option<PlayerId>,
    pub bowler_credited: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adjudication {
    pub legal: bool,
    pub no_ball: Option<NoBallReason>,
    pub wide: Option<WideReason>,
    pub batter_runs: u32,
    pub extras: Extras,
    pub wicket: Option<Wicket>,
    /// A dismissal the physics produced but the rules disallow (e.g. caught off a no-ball).
    pub reprieve: Option<DismissalKind>,
    pub boundary: Option<u32>,
    pub free_hit_next: bool,
    pub swap_strike: bool,
    pub counts_as_bouncer: bool,
}

impl Adjudication {
    pub fn total_runs(&self) -> u32 {
        self.batter_runs + self.extras.total()
    }
    /// Runs charged to the bowler (byes and leg byes are not).
    pub fn bowler_runs(&self) -> u32 {
        self.batter_runs + self.extras.wides + self.extras.no_balls
    }
}

/// Apply the playing conditions to a delivery's facts.
pub fn adjudicate(
    rules: &Ruleset,
    f: &DeliveryFacts,
    free_hit: bool,
    bouncers_this_over: u32,
) -> Adjudication {
    let counts_as_bouncer = f.short_pitched && !f.above_head;
    let no_ball = if f.front_foot_no_ball {
        Some(NoBallReason::FrontFoot)
    } else if f.back_foot_no_ball {
        Some(NoBallReason::BackFoot)
    } else if f.beamer {
        Some(NoBallReason::Beamer)
    } else if f.above_head && rules.above_head == AboveHeadCall::NoBall {
        Some(NoBallReason::AboveHead)
    } else if counts_as_bouncer && bouncers_this_over >= rules.bouncers_per_over {
        Some(NoBallReason::BouncerLimit)
    } else {
        None
    };
    let touched = f.bat_contact || f.hit_person;
    let wide = if no_ball.is_some() || touched {
        None
    } else if f.above_head && rules.above_head == AboveHeadCall::Wide {
        Some(WideReason::OverHead)
    } else {
        match f.wide_line {
            Some(WideReason::DownLeg) if !rules.strict_leg_side_wides => None,
            w => w,
        }
    };
    let legal = no_ball.is_none() && wide.is_none();

    let mut wicket = None;
    let mut reprieve = None;
    if let Some(d) = f.dismissal {
        let allowed = if no_ball.is_some() || free_hit {
            d.kind.allowed_off_no_ball()
        } else if wide.is_some() {
            d.kind.allowed_off_wide()
        } else {
            true
        };
        if allowed {
            wicket = Some(Wicket {
                kind: d.kind,
                batter: d.batter,
                fielder: d.fielder,
                bowler_credited: d.kind.credited_to_bowler(),
            });
        } else {
            reprieve = Some(d.kind);
        }
    }

    let ball_killed = wicket.is_some_and(|w| w.kind.kills_ball());
    let from_play = if ball_killed {
        0
    } else {
        f.boundary.unwrap_or(f.runs_completed)
    };
    let boundary = if ball_killed { None } else { f.boundary };

    let mut extras = Extras::default();
    let mut batter_runs = 0;
    if wide.is_some() {
        extras.wides = rules.wide_runs + from_play;
    } else {
        if no_ball.is_some() {
            extras.no_balls = rules.no_ball_runs;
        }
        if f.bat_contact {
            batter_runs = from_play;
        } else if f.hit_person {
            // Leg byes only if the batter tried to play the ball or to avoid it.
            if f.shot_attempted {
                extras.leg_byes = from_play;
            }
        } else {
            extras.byes = from_play;
        }
    }
    let swap_strike = if boundary.is_some() {
        false
    } else {
        from_play % 2 == 1 && !(f.hit_person && !f.bat_contact && !f.shot_attempted)
    };
    Adjudication {
        legal,
        no_ball,
        wide,
        batter_runs,
        extras,
        wicket,
        reprieve,
        boundary,
        free_hit_next: rules.free_hit && (no_ball.is_some() || (free_hit && !legal)),
        swap_strike,
        counts_as_bouncer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> DeliveryFacts {
        DeliveryFacts::default()
    }

    #[test]
    fn caught_off_no_ball_is_a_reprieve_and_gives_a_free_hit() {
        let r = Ruleset::ipl();
        let f = DeliveryFacts {
            front_foot_no_ball: true,
            bat_contact: true,
            dismissal: Some(DismissalFact {
                kind: DismissalKind::Caught,
                batter: 1,
                fielder: Some(2),
            }),
            ..facts()
        };
        let a = adjudicate(&r, &f, false, 0);
        assert!(!a.legal && a.wicket.is_none() && a.reprieve == Some(DismissalKind::Caught));
        assert_eq!(a.extras.no_balls, 1);
        assert!(a.free_hit_next);
    }

    #[test]
    fn free_hit_only_allows_run_out_and_persists_through_wides() {
        let r = Ruleset::ipl();
        let bowled = DeliveryFacts {
            dismissal: Some(DismissalFact {
                kind: DismissalKind::Bowled,
                batter: 1,
                fielder: None,
            }),
            ..facts()
        };
        assert!(adjudicate(&r, &bowled, true, 0).wicket.is_none());
        let wide = DeliveryFacts {
            wide_line: Some(WideReason::OffSide),
            ..facts()
        };
        let a = adjudicate(&r, &wide, true, 0);
        assert!(a.free_hit_next && a.extras.wides == 1);
        let legal = adjudicate(&r, &facts(), true, 0);
        assert!(!legal.free_hit_next);
    }

    #[test]
    fn wide_not_called_when_ball_touches_bat_or_person() {
        let r = Ruleset::ipl();
        let f = DeliveryFacts {
            wide_line: Some(WideReason::OffSide),
            bat_contact: true,
            runs_completed: 1,
            ..facts()
        };
        let a = adjudicate(&r, &f, false, 0);
        assert!(a.legal && a.batter_runs == 1 && a.swap_strike);
    }

    #[test]
    fn third_bouncer_is_a_no_ball() {
        let r = Ruleset::ipl();
        let f = DeliveryFacts {
            short_pitched: true,
            ..facts()
        };
        assert!(adjudicate(&r, &f, false, 1).legal);
        assert_eq!(
            adjudicate(&r, &f, false, 2).no_ball,
            Some(NoBallReason::BouncerLimit)
        );
    }

    #[test]
    fn leg_byes_need_a_shot_and_byes_go_to_extras() {
        let r = Ruleset::ipl();
        let no_shot = DeliveryFacts {
            hit_person: true,
            runs_completed: 1,
            ..facts()
        };
        let a = adjudicate(&r, &no_shot, false, 0);
        assert_eq!(a.total_runs(), 0);
        let shot = DeliveryFacts {
            hit_person: true,
            shot_attempted: true,
            runs_completed: 2,
            ..facts()
        };
        assert_eq!(adjudicate(&r, &shot, false, 0).extras.leg_byes, 2);
        let byes = DeliveryFacts {
            boundary: Some(4),
            ..facts()
        };
        let a = adjudicate(&r, &byes, false, 0);
        assert_eq!((a.extras.byes, a.bowler_runs()), (4, 0));
    }

    #[test]
    fn stumped_off_a_wide_counts_and_bowled_off_a_wide_cannot_happen() {
        let r = Ruleset::ipl();
        let st = DeliveryFacts {
            wide_line: Some(WideReason::DownLeg),
            dismissal: Some(DismissalFact {
                kind: DismissalKind::Stumped,
                batter: 1,
                fielder: Some(9),
            }),
            ..facts()
        };
        let a = adjudicate(&r, &st, false, 0);
        assert!(a.wide.is_some() && a.wicket.is_some() && a.extras.wides == 1);
    }
}
