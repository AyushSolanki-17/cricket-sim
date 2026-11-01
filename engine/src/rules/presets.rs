//! Playing conditions of the supported competitions.
//!
//! Each preset names the authority it follows. Values were checked against
//! public summaries of the current editions (2026-10); check the official
//! playing conditions before relying on one.

use super::{AboveHeadCall, FieldingPhase, ImpactPlayerRules, Ruleset, SheetTiming, SquadRules};
use crate::format::MatchFormat;

/// Fielding restrictions shared by men's T20 cricket: two fielders outside
/// the circle in the six-over powerplay, five afterwards.
fn t20_fielding() -> Vec<FieldingPhase> {
    vec![
        FieldingPhase {
            from_over: 0,
            to_over: 6,
            max_outside_circle: 2,
        },
        FieldingPhase {
            from_over: 6,
            to_over: 20,
            max_outside_circle: 5,
        },
    ]
}

/// IPL playing conditions (BCCI): two bouncers an over, four overseas
/// players, and the Impact Player picked from five substitutes named on the
/// team sheet after the toss. The Impact Player rule is confirmed to 2027.
pub fn ipl() -> Ruleset {
    Ruleset {
        key: "ipl".into(),
        name: "IPL-style T20".into(),
        version: "ipl-t20-2".into(),
        format: MatchFormat::T20,
        playable: true,
        overs: 20,
        balls_per_over: 6,
        max_overs_per_bowler: 4,
        powerplay_overs: 6,
        death_overs: 4,
        fielding_phases: t20_fielding(),
        max_behind_square_leg: 2,
        wide_runs: 1,
        no_ball_runs: 1,
        free_hit: true,
        bouncers_per_over: 2,
        above_head: AboveHeadCall::Wide,
        off_side_wide_line: 0.89,
        strict_leg_side_wides: true,
        squad: SquadRules {
            side_size: 11,
            max_overseas: Some(4),
            min_bowling_options: 5,
            team_sheet: SheetTiming::AfterToss,
            substitutes: 5,
            impact_player: Some(ImpactPlayerRules {
                per_team: 1,
                min_overs_per_side: 10,
            }),
        },
    }
}

/// ICC men's T20 International playing conditions: one bouncer an over, no
/// overseas limit, no Impact Player, the XI named before the toss. Not
/// playable yet.
pub fn t20i() -> Ruleset {
    Ruleset {
        key: "t20i".into(),
        name: "T20 International".into(),
        version: "t20i-1".into(),
        format: MatchFormat::T20,
        playable: false,
        bouncers_per_over: 1,
        squad: SquadRules {
            side_size: 11,
            max_overseas: None,
            min_bowling_options: 5,
            team_sheet: SheetTiming::BeforeToss,
            substitutes: 0,
            impact_player: None,
        },
        ..ipl()
    }
}

/// Every preset, playable or not, in display order.
pub fn all() -> Vec<Ruleset> {
    vec![ipl(), t20i()]
}

/// The preset with this key.
pub fn by_key(key: &str) -> Option<Ruleset> {
    all().into_iter().find(|r| r.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_distinct_keys_and_only_the_ipl_is_playable() {
        let all = all();
        let keys: Vec<&str> = all.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["ipl", "t20i"]);
        assert_eq!(
            all.iter()
                .filter(|r| r.playable)
                .map(|r| r.key.as_str())
                .collect::<Vec<_>>(),
            ["ipl"]
        );
        assert_eq!(by_key("t20i").unwrap().bouncers_per_over, 1);
        assert!(t20i().impact_player().is_none());
        assert!(ipl().impact_player().is_some());
    }

    #[test]
    fn the_powerplay_limits_fielders_for_six_overs() {
        let r = ipl();
        assert_eq!(r.max_outside_circle_at(0), 2);
        assert_eq!(r.max_outside_circle_at(5), 2);
        assert_eq!(r.max_outside_circle_at(6), 5);
        assert_eq!(r.max_outside_circle_at(19), 5);
    }

    #[test]
    fn the_impact_player_needs_ten_overs_a_side() {
        let mut r = ipl();
        r.overs = 9;
        assert!(r.impact_player().is_none());
    }
}
