//! Match formats: the shape of a match, independent of any competition's
//! playing conditions (MASTER_SPEC §4).
//!
//! A format decides how many innings are played, in what order, what each
//! side chases, and how the result is read from the innings. Competition
//! details (overs, quotas, fielding limits, substitutes) live in
//! [`crate::rules::Ruleset`], which names its format.

use crate::rules::state::Innings;
use crate::rules::Ruleset;
use crate::sim::MatchResult;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchFormat {
    /// One innings a side of up to 20 overs.
    T20,
    /// One innings a side of up to 50 overs.
    Odi,
    /// Two innings a side over up to five days. Not modelled yet.
    Test,
}

impl MatchFormat {
    pub fn label(self) -> &'static str {
        match self {
            MatchFormat::T20 => "T20",
            MatchFormat::Odi => "ODI",
            MatchFormat::Test => "Test",
        }
    }

    /// Can the engine run this format? Test cricket (declarations, the
    /// follow-on, days and sessions) is not modelled yet.
    pub fn supported(self) -> bool {
        matches!(self, MatchFormat::T20 | MatchFormat::Odi)
    }
}

/// The innings that follows `played`, as `(batting side, target)`, or `None`
/// when the match is over.
pub fn next_innings(rules: &Ruleset, played: &[Innings]) -> Option<(usize, Option<u32>)> {
    match rules.format {
        MatchFormat::T20 | MatchFormat::Odi => match played {
            [first] => Some((first.bowling, Some(first.runs + 1))),
            _ => None,
        },
        MatchFormat::Test => unreachable!("Match::new rejects unsupported formats"),
    }
}

/// The result of a finished match.
pub fn result(rules: &Ruleset, innings: &[Innings]) -> MatchResult {
    match rules.format {
        MatchFormat::T20 | MatchFormat::Odi => limited_overs_result(rules, innings),
        MatchFormat::Test => unreachable!("Match::new rejects unsupported formats"),
    }
}

fn limited_overs_result(rules: &Ruleset, innings: &[Innings]) -> MatchResult {
    let (a, b) = (&innings[0], &innings[1]);
    let target = a.runs + 1;
    if b.runs >= target {
        let wkts = rules.wickets_per_innings() - b.wickets;
        let balls = b.balls_remaining(rules);
        MatchResult::Won {
            winner: b.batting,
            margin: format!(
                "{wkts} wicket{} ({balls} balls left)",
                if wkts == 1 { "" } else { "s" }
            ),
        }
    } else if b.runs == a.runs {
        MatchResult::Tie
    } else {
        let runs = a.runs - b.runs;
        MatchResult::Won {
            winner: a.batting,
            margin: format!("{runs} run{}", if runs == 1 { "" } else { "s" }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::presets;

    fn innings(batting: usize, runs: u32, wickets: u32, legal_balls: u32) -> Innings {
        let rules = presets::ipl();
        let mut inn = Innings::new(batting, 1 - batting, (1..=11).collect(), None, &rules);
        inn.runs = runs;
        inn.wickets = wickets;
        inn.legal_balls = legal_balls;
        inn.complete = true;
        inn
    }

    #[test]
    fn limited_overs_matches_have_two_innings_and_the_second_chases() {
        let rules = presets::ipl();
        let first = innings(1, 180, 6, 120);
        assert_eq!(next_innings(&rules, &[]), None);
        assert_eq!(
            next_innings(&rules, std::slice::from_ref(&first)),
            Some((0, Some(181)))
        );
        assert_eq!(
            next_innings(&rules, &[first.clone(), innings(0, 150, 10, 110)]),
            None
        );
    }

    #[test]
    fn results_count_wickets_in_hand_runs_and_ties() {
        let rules = presets::ipl();
        let first = innings(1, 180, 6, 120);
        assert_eq!(
            result(&rules, &[first.clone(), innings(0, 181, 3, 114)]),
            MatchResult::Won {
                winner: 0,
                margin: "7 wickets (6 balls left)".into()
            }
        );
        assert_eq!(
            result(&rules, &[first.clone(), innings(0, 179, 10, 117)]),
            MatchResult::Won {
                winner: 1,
                margin: "1 run".into()
            }
        );
        assert_eq!(
            result(&rules, &[first, innings(0, 180, 8, 120)]),
            MatchResult::Tie
        );
    }

    #[test]
    fn only_limited_overs_formats_are_supported() {
        assert!(MatchFormat::T20.supported() && MatchFormat::Odi.supported());
        assert!(!MatchFormat::Test.supported());
    }
}
