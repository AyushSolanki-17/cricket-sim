//! The AI captain's selection: the team sheet after the toss, and when to
//! bring on the Impact Player.
//!
//! Both follow the pattern IPL sides settled on: name substitutes that suit
//! the second innings, then use one at the innings break. The side defending
//! a total brings on a bowler for a batter whose work is done; the side
//! chasing brings on a batter for a bowler. No randomness: the same match
//! state always gives the same choice.

use super::{batting_quality, general_skill};
use crate::content::{Team, TeamSheet};
use crate::players::{Player, PlayerId};
use crate::rules::state::Innings;
use crate::rules::substitution::{SubstitutionRequest, SubstitutionWindow};
use crate::rules::Ruleset;

/// A captain's rating of a player for one job.
type Rating = fn(&Player) -> f64;

/// How much better (on the 0–100 skill scale) a substitute must be before a
/// captain spends the Impact Player on them.
const MIN_GAIN: f64 = 8.0;

/// A captain's view of a player's bowling; 0 for one who does not bowl.
pub fn bowling_value(p: &Player) -> f64 {
    p.bowling.as_ref().map_or(0.0, general_skill)
}

/// The best player by `value`, the earliest in `pool` on a tie.
fn best<'a>(
    pool: impl Iterator<Item = &'a Player>,
    value: impl Fn(&Player) -> f64,
) -> Option<&'a Player> {
    pool.fold(None, |best: Option<&Player>, p| match best {
        Some(b) if value(b) >= value(p) => Some(b),
        _ => Some(p),
    })
}

/// The worst player by `value`, the latest in `pool` on a tie.
fn worst<'a>(
    pool: impl Iterator<Item = &'a Player>,
    value: impl Fn(&Player) -> f64,
) -> Option<&'a Player> {
    pool.fold(None, |worst: Option<&Player>, p| match worst {
        Some(w) if value(w) < value(p) => Some(w),
        _ => Some(p),
    })
}

/// Can `p` come on as the Impact Player for a side whose XI had
/// `xi_overseas` overseas players?
pub fn may_come_on(rules: &Ruleset, xi_overseas: usize, p: &Player) -> bool {
    !p.overseas || rules.squad.max_overseas.is_none_or(|max| xi_overseas < max)
}

/// The sheet for `team`, whose provisional XI is the one its squad suggests.
/// The XI is kept; the substitutes are the bench players most useful in the
/// second innings: bowlers for a side batting first, batters for a chasing
/// side, then the best of the other kind.
pub fn team_sheet(rules: &Ruleset, team: &Team, bat_first: bool) -> TeamSheet {
    let xi_overseas = team.overseas_playing();
    let n = rules.squad.substitutes;
    let mut pool: Vec<&Player> = team
        .bench
        .iter()
        .filter(|p| may_come_on(rules, xi_overseas, p))
        .collect();
    let (first, second): (Rating, Rating) = if bat_first {
        (bowling_value, batting_quality)
    } else {
        (batting_quality, bowling_value)
    };
    let mut substitutes: Vec<PlayerId> = Vec::new();
    for (value, upto) in [(first, n.div_ceil(2)), (second, n)] {
        while substitutes.len() < upto {
            let Some(p) = best(pool.iter().copied(), value) else {
                break;
            };
            substitutes.push(p.id);
            pool.retain(|q| q.id != p.id);
        }
    }
    TeamSheet {
        players: team.players.iter().map(|p| p.id).collect(),
        substitutes,
        captain: team.captain,
        keeper: team.keeper,
    }
}

/// The Impact Player the AI brings on now, if any. Only at the start of the
/// second innings, and never for the captain or the wicketkeeper.
pub fn impact_player(
    rules: &Ruleset,
    team_index: usize,
    innings_index: usize,
    window: SubstitutionWindow,
    team: &Team,
    inn: &Innings,
    xi_overseas: usize,
) -> Option<SubstitutionRequest> {
    if window != SubstitutionWindow::InningsStart || innings_index != 1 {
        return None;
    }
    let subs = team
        .bench
        .iter()
        .filter(|p| team.substitutes.contains(&p.id) && may_come_on(rules, xi_overseas, p));
    let replaceable = |p: &&Player| p.id != team.keeper && p.id != team.captain;
    let batting = inn.batting == team_index;
    let (out, player_in, value): (&Player, &Player, Rating) = if batting {
        // Chasing: a batter for the weakest batter still to bat.
        let to_bat: Vec<&Player> = inn
            .yet_to_bat()
            .iter()
            .map(|&id| team.player(id))
            .filter(replaceable)
            .collect();
        (
            worst(to_bat.into_iter(), batting_quality)?,
            best(subs, batting_quality)?,
            batting_quality,
        )
    } else {
        // Defending: a bowler for the weakest bowler.
        (
            worst(team.players.iter().filter(replaceable), bowling_value)?,
            best(subs, bowling_value)?,
            bowling_value,
        )
    };
    if value(player_in) < value(out) + MIN_GAIN {
        return None;
    }
    let bat_at = batting.then(|| {
        let q = batting_quality(player_in);
        inn.yet_to_bat()
            .iter()
            .filter(|&&id| id != out.id)
            .position(|&id| batting_quality(team.player(id)) < q)
            .unwrap_or(inn.yet_to_bat().len() - 1) as u32
    });
    Some(SubstitutionRequest {
        out: out.id,
        player_in: player_in.id,
        captain: None,
        bat_at,
    })
}
