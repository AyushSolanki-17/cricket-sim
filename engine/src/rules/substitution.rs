//! Substitutions that change who is playing (the IPL's Impact Player).
//!
//! The rules here say when a side may make one and what it does to the
//! innings; [`crate::sim::Match::substitute`] checks the match state against
//! them and applies the change.

use crate::players::PlayerId;
use serde::{Deserialize, Serialize};

/// The moment at which a substitution may be made.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstitutionWindow {
    /// Before the first ball of an innings.
    InningsStart,
    /// Between overs, before the next over's first delivery.
    OverEnd,
    /// After a wicket, before the next delivery. A fielding side may then
    /// replace the bowler mid-over; someone else finishes that over.
    Wicket,
}

/// A substitution as asked for by a side.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstitutionRequest {
    /// The player who leaves the match.
    pub out: PlayerId,
    /// The named substitute who comes on.
    pub player_in: PlayerId,
    /// The new captain, required when the captain leaves.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub captain: Option<PlayerId>,
    /// Where the substitute bats among those still to bat (0 = next in). By
    /// default they take the place of the player they replace.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub bat_at: Option<u32>,
}

/// A substitution that was made.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substitution {
    pub team: usize,
    pub out: PlayerId,
    pub player_in: PlayerId,
    pub innings: usize,
    /// Legal balls bowled in the innings when it was made.
    pub legal_balls: u32,
    pub window: SubstitutionWindow,
    /// Set when the replaced player was bowling an unfinished over.
    pub over_interrupted: bool,
}
