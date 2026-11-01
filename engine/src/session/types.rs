//! The public data contract of a match session.
//!
//! Every type here is plain data (serde, and TypeScript via the `ts` feature)
//! so the same API works in-process, across a Web Worker boundary, or over a
//! network. Enums are internally tagged with a `type` field; fields are
//! `snake_case`, matching the event records.

use crate::batting::decision::{Elevation, ScoringArea};
use crate::batting::footwork::FootPlan;
use crate::content::{TeamSheet, TeamSpec};
use crate::delivery::{DeliveryFamily, DeliveryIntent, LengthBand, LineBand};
use crate::environment::Weather;
use crate::events::DeliveryRecord;
use crate::fielding::FieldSetting;
use crate::geometry::{End, Handedness};
use crate::ground::GroundSpec;
use crate::math::Vec2;
use crate::pitch::PitchProfile;
use crate::players::{BowlingArm, BowlingStyle, Player, PlayerId};
use crate::rules::state::Innings;
use crate::rules::substitution::{Substitution, SubstitutionRequest, SubstitutionWindow};
use crate::rules::Ruleset;
use crate::sim::MatchResult;
use crate::tactics::Phase;
use crate::timeline::Timeline;
use crate::tracking::DeliveryTracking;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Bumped on any breaking change to these types.
pub const API_VERSION: u32 = 2;

/// Index of a team in [`MatchConfig::teams`]: 0 or 1.
pub type TeamIndex = usize;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Controller {
    /// Decisions come from [`Command`]s.
    Human,
    /// The engine's AI decides.
    Ai,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchConfig {
    /// Same seed + same config + same commands ⇒ the same match.
    pub seed: u32,
    pub teams: [TeamSpec; 2],
    pub controllers: [Controller; 2],
    pub ground: GroundSpec,
    pub pitch: PitchProfile,
    /// Defaults to a warm subcontinental evening with some dew.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<Weather>", optional))]
    pub weather: Weather,
    /// Defaults to IPL playing conditions. Under rules that pick the XI after
    /// the toss, each team's `players` is the suggested XI and `reserves` the
    /// rest of the squad.
    #[serde(default = "Ruleset::ipl")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Ruleset>", optional))]
    pub rules: Ruleset,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Perspective {
    /// What one side may see: only its own pending decisions.
    Team { team: TeamIndex },
    /// Everything that is public, plus every pending decision.
    Spectator,
}

// ── Decisions ────────────────────────────────────────────────────────────

/// A decision the match is waiting for from a human-controlled side. Each
/// carries the legal options and the AI's recommendation.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
// A transport type: built a few times per ball, so variant size does not matter.
#[allow(clippy::large_enum_variant)]
pub enum Decision {
    /// Won the toss: bat or bowl first? Answer with [`Command::Toss`].
    Toss {
        team: TeamIndex,
        recommended_bat_first: bool,
    },
    /// The toss is decided: name the XI and substitutes from the squad
    /// (`MatchView.teams[team]`, players and bench). Answer with
    /// [`Command::TeamSheet`]. The other side's sheet stays hidden until both
    /// are in.
    TeamSheet {
        team: TeamIndex,
        bat_first: bool,
        squad: Vec<PlayerId>,
        /// Most substitutes the sheet may name.
        substitutes: u32,
        recommended: TeamSheet,
    },
    /// Pick the bowler for the next over, or to finish an interrupted one.
    /// Answer with [`Command::ChooseBowler`].
    ChooseBowler {
        team: TeamIndex,
        eligible: Vec<BowlerOption>,
        recommended: PlayerId,
        /// The over was interrupted: the chosen bowler finishes it.
        resuming: bool,
        impact_player: Option<ImpactOptions>,
    },
    /// A wicket fell: `incoming` is next in the order; any of `candidates`
    /// may go in instead. Answer with [`Command::ChooseBatter`].
    ChooseBatter {
        team: TeamIndex,
        incoming: PlayerId,
        candidates: Vec<PlayerId>,
        impact_player: Option<ImpactOptions>,
    },
    /// Field and delivery for the next ball. Answer with [`Command::Bowl`].
    /// Before the over's first delivery, [`Command::ChooseBowler`] with one
    /// of `change_bowler` hands the over to someone else instead.
    Bowl {
        team: TeamIndex,
        bowler: PlayerId,
        striker: PlayerId,
        striker_hand: Handedness,
        options: BowlingOptions,
        recommended: BowlingOrders,
        previous: Option<BowlingOrders>,
        /// Who could take this over instead; empty once a ball has been bowled in it.
        change_bowler: Vec<BowlerOption>,
        impact_player: Option<ImpactOptions>,
    },
    /// Batting intent for the next ball. Answer with [`Command::Bat`].
    Bat {
        team: TeamIndex,
        striker: PlayerId,
        options: BattingOptions,
        recommended: BattingOrders,
        previous: Option<BattingOrders>,
        impact_player: Option<ImpactOptions>,
    },
}

/// The side may bring on its Impact Player now, alongside the decision it
/// carries. Answer with [`Command::Substitute`] before answering the decision.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImpactOptions {
    pub window: SubstitutionWindow,
    /// Players who may leave the match now.
    pub out: Vec<PlayerId>,
    /// Named substitutes who may come on.
    pub player_in: Vec<PlayerId>,
    /// What the AI captain would do now, if anything.
    pub recommended: Option<SubstitutionRequest>,
}

impl Decision {
    pub fn team(&self) -> TeamIndex {
        match self {
            Decision::Toss { team, .. }
            | Decision::TeamSheet { team, .. }
            | Decision::ChooseBowler { team, .. }
            | Decision::ChooseBatter { team, .. }
            | Decision::Bowl { team, .. }
            | Decision::Bat { team, .. } => *team,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Decision::Toss { .. } => "toss",
            Decision::TeamSheet { .. } => "team_sheet",
            Decision::ChooseBowler { .. } => "choose_bowler",
            Decision::ChooseBatter { .. } => "choose_batter",
            Decision::Bowl { .. } => "bowl",
            Decision::Bat { .. } => "bat",
        }
    }

    /// The Impact Player options carried by this decision, if any.
    pub fn impact_player(&self) -> Option<&ImpactOptions> {
        match self {
            Decision::ChooseBowler { impact_player, .. }
            | Decision::ChooseBatter { impact_player, .. }
            | Decision::Bowl { impact_player, .. }
            | Decision::Bat { impact_player, .. } => impact_player.as_ref(),
            Decision::Toss { .. } | Decision::TeamSheet { .. } => None,
        }
    }

    /// Does `command` answer this decision?
    pub fn answered_by(&self, command: &Command) -> bool {
        if self.team() != command.team() {
            return false;
        }
        match (self, command) {
            (_, Command::Substitute { .. }) => self.impact_player().is_some(),
            (Decision::Bowl { change_bowler, .. }, Command::ChooseBowler { .. }) => {
                !change_bowler.is_empty()
            }
            _ => self.kind() == command.kind(),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlerOption {
    pub player: PlayerId,
    pub name: String,
    /// e.g. "RA fast", "LA orthodox".
    pub style: String,
    pub legal_balls: u32,
    pub runs: u32,
    pub wickets: u32,
    pub overs_left: u32,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingOptions {
    /// Deliveries this bowler can bowl.
    pub repertoire: Vec<DeliveryFamily>,
    /// Named targets and settings for this bowler's plans.
    pub menu: BowlingMenu,
    /// Named fields that are legal for this ball.
    pub presets: Vec<FieldSetting>,
    pub max_outside_circle: usize,
    pub max_behind_square_leg: usize,
    /// Short-pitched deliveries still allowed this over.
    pub bouncers_left: u32,
    pub free_hit: bool,
}

/// The vocabulary for planning a delivery: every target and setting a captain
/// would name, with the engine value it stands for. Lengths are this kind of
/// bowler's lengths (a spinner's good length is fuller than a quick's).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingMenu {
    pub arm: BowlingArm,
    pub style: BowlingStyle,
    /// The repertoire, named as this bowler's deliveries are called ("googly", "off-cutter").
    pub families: Vec<FamilyChoice>,
    pub lengths: Vec<LengthChoice>,
    pub lines: Vec<LineChoice>,
    /// From tight to the stumps to wide of the crease, including where this bowler naturally delivers from.
    pub creases: Vec<SettingChoice>,
    /// The bowler's natural crease position; bowling away from it costs accuracy.
    pub natural_crease: f64,
    pub efforts: Vec<SettingChoice>,
    /// Spinners only; empty for pace.
    pub flights: Vec<SettingChoice>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FamilyChoice {
    pub family: DeliveryFamily,
    pub label: String,
    /// Disguised: the batter has to read it out of the hand.
    pub variation: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LengthChoice {
    pub band: LengthBand,
    pub label: String,
    /// Metres from the striker's stumps.
    pub length_m: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineChoice {
    pub band: LineBand,
    pub label: String,
    /// At the stumps, off side positive.
    pub line_m: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingChoice {
    pub label: String,
    pub value: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldOrder {
    /// Let the AI captain set the field.
    Auto,
    Set {
        field: FieldSetting,
    },
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeliveryOrder {
    /// Let the AI choose the delivery.
    Auto,
    Plan {
        intent: DeliveryIntent,
    },
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlingOrders {
    pub field: FieldOrder,
    pub delivery: DeliveryOrder,
}

/// The vocabulary for a batting plan against the current bowler, named as a
/// coach would say it. Footwork plans that do not fit this kind of bowler
/// (a ramp to a spinner) are left out.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BattingOptions {
    pub bowler: PlayerId,
    pub vs_spin: bool,
    pub areas: Vec<AreaChoice>,
    pub elevations: Vec<ElevationChoice>,
    pub feet: Vec<FootPlanChoice>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaChoice {
    pub area: ScoringArea,
    pub label: String,
    /// Batter-frame arc in degrees (0 = straight, off side positive).
    pub from_deg: f64,
    pub to_deg: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElevationChoice {
    pub elevation: Elevation,
    pub label: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootPlanChoice {
    pub plan: FootPlan,
    pub label: String,
}

/// Batting intent; `None` leaves that dimension to the AI. The area,
/// elevation and footwork plan are preferences the batter leans towards, not
/// shots forced on every ball.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BattingOrders {
    /// 0 = survive, 1 = all-out attack. Shapes shot selection, never adds runs.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub aggression: Option<f64>,
    /// 0 = only safe runs, 1 = take on every fielder.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub running: Option<f64>,
    /// Where to look for runs.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub area: Option<ScoringArea>,
    /// Along the ground or over the top.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub elevation: Option<Elevation>,
    /// Footwork plan; one that does not fit the bowler is ignored.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub feet: Option<FootPlan>,
}

// ── Commands ─────────────────────────────────────────────────────────────

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Toss {
        team: TeamIndex,
        bat_first: bool,
    },
    TeamSheet {
        team: TeamIndex,
        sheet: TeamSheet,
    },
    ChooseBowler {
        team: TeamIndex,
        bowler: PlayerId,
    },
    ChooseBatter {
        team: TeamIndex,
        batter: PlayerId,
    },
    Bowl {
        team: TeamIndex,
        orders: BowlingOrders,
    },
    Bat {
        team: TeamIndex,
        orders: BattingOrders,
    },
    /// Bring on the Impact Player. Applies at once and is public.
    Substitute {
        team: TeamIndex,
        substitution: SubstitutionRequest,
    },
}

impl Command {
    pub fn team(&self) -> TeamIndex {
        match self {
            Command::Toss { team, .. }
            | Command::TeamSheet { team, .. }
            | Command::Substitute { team, .. }
            | Command::ChooseBowler { team, .. }
            | Command::ChooseBatter { team, .. }
            | Command::Bowl { team, .. }
            | Command::Bat { team, .. } => *team,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Command::Toss { .. } => "toss",
            Command::TeamSheet { .. } => "team_sheet",
            Command::Substitute { .. } => "substitute",
            Command::ChooseBowler { .. } => "choose_bowler",
            Command::ChooseBatter { .. } => "choose_batter",
            Command::Bowl { .. } => "bowl",
            Command::Bat { .. } => "bat",
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandError {
    MatchComplete,
    UnknownTeam {
        team: TeamIndex,
    },
    NotHumanControlled {
        team: TeamIndex,
    },
    /// The command answers nothing the match is waiting for from this team.
    NotExpected {
        expected: Vec<String>,
    },
    IneligibleBowler {
        bowler: PlayerId,
        reason: String,
    },
    InvalidBatter {
        batter: PlayerId,
        reason: String,
    },
    IllegalField {
        reason: String,
    },
    InvalidDelivery {
        reason: String,
    },
    InvalidValue {
        field: String,
        reason: String,
    },
    InvalidTeamSheet {
        reason: String,
    },
    InvalidSubstitution {
        reason: String,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::MatchComplete => write!(f, "the match is over"),
            CommandError::UnknownTeam { team } => write!(f, "there is no team {team}"),
            CommandError::NotHumanControlled { team } => {
                write!(f, "team {team} is controlled by the AI")
            }
            CommandError::NotExpected { expected } if expected.is_empty() => {
                write!(f, "nothing is expected from this team right now")
            }
            CommandError::NotExpected { expected } => {
                write!(f, "expected one of: {}", expected.join(", "))
            }
            CommandError::IneligibleBowler { bowler, reason } => {
                write!(f, "player {bowler} cannot bowl: {reason}")
            }
            CommandError::InvalidBatter { batter, reason } => {
                write!(f, "player {batter} cannot bat now: {reason}")
            }
            CommandError::IllegalField { reason } => write!(f, "illegal field: {reason}"),
            CommandError::InvalidDelivery { reason } => write!(f, "invalid delivery: {reason}"),
            CommandError::InvalidValue { field, reason } => write!(f, "{field}: {reason}"),
            CommandError::InvalidTeamSheet { reason } => write!(f, "invalid team sheet: {reason}"),
            CommandError::InvalidSubstitution { reason } => {
                write!(f, "invalid substitution: {reason}")
            }
        }
    }
}

impl std::error::Error for CommandError {}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionError {
    InvalidConfig {
        reason: String,
    },
    /// A save from a different API or simulation model cannot be replayed faithfully.
    IncompatibleVersion {
        what: String,
        expected: String,
        found: String,
    },
    ReplayFailed {
        command_index: usize,
        error: CommandError,
    },
    ReplayDiverged {
        expected_hash: String,
        actual_hash: String,
    },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::InvalidConfig { reason } => write!(f, "invalid match config: {reason}"),
            SessionError::IncompatibleVersion {
                what,
                expected,
                found,
            } => write!(
                f,
                "incompatible {what}: this build is {expected}, the save is {found}"
            ),
            SessionError::ReplayFailed {
                command_index,
                error,
            } => write!(f, "replay failed at command {command_index}: {error}"),
            SessionError::ReplayDiverged {
                expected_hash,
                actual_hash,
            } => write!(
                f,
                "replay diverged: expected state {expected_hash}, got {actual_hash}"
            ),
        }
    }
}

impl std::error::Error for SessionError {}

// ── Events ───────────────────────────────────────────────────────────────

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreLine {
    pub innings: usize,
    pub runs: u32,
    pub wickets: u32,
    pub legal_balls: u32,
    /// e.g. "12.3"
    pub overs: String,
    pub target: Option<u32>,
    pub run_rate: f64,
    pub required_rate: Option<f64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeliveryEvent {
    pub record: DeliveryRecord,
    pub timeline: Timeline,
    /// Release to the stumps, as bowled and as intended, for ball-tracking views.
    pub tracking: DeliveryTracking,
    /// One line of commentary, generated only from recorded facts.
    pub commentary: String,
    pub score: ScoreLine,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    TossWon {
        team: TeamIndex,
    },
    Elected {
        team: TeamIndex,
        bat_first: bool,
    },
    InningsStarted {
        innings: usize,
        batting: TeamIndex,
        bowling: TeamIndex,
        target: Option<u32>,
    },
    /// Both sides' sheets, revealed together once both are in.
    TeamSheets {
        sheets: [TeamSheet; 2],
    },
    OverStarted {
        innings: usize,
        over: u32,
        bowler: PlayerId,
        striker_end: End,
        /// Finishing an over another bowler started.
        resumed: bool,
    },
    /// A substitute came on; `captain` is the side's captain afterwards.
    Substitution {
        substitution: Substitution,
        captain: PlayerId,
    },
    /// A batter walked in; `replaced` is set when the batting side changed the order.
    BatterIn {
        innings: usize,
        batter: PlayerId,
        replaced: Option<PlayerId>,
    },
    Delivery {
        delivery: Box<DeliveryEvent>,
    },
    OverCompleted {
        innings: usize,
        over: u32,
        bowler: PlayerId,
        runs: u32,
        wickets: u32,
    },
    InningsCompleted {
        innings: usize,
        score: ScoreLine,
    },
    MatchCompleted {
        result: MatchResult,
        summary: String,
    },
}

/// What one call to `step` produced.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub events: Vec<Event>,
    /// Decisions now awaited from human-controlled sides.
    pub waiting: Vec<Decision>,
    pub complete: bool,
}

// ── Views ────────────────────────────────────────────────────────────────

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamView {
    pub index: TeamIndex,
    pub name: String,
    pub short: String,
    pub controller: Controller,
    pub captain: PlayerId,
    pub keeper: PlayerId,
    /// The side on the field, in batting order as named.
    pub players: Vec<Player>,
    /// The rest of the squad, including named substitutes and replaced players.
    pub bench: Vec<Player>,
    /// Named substitutes still able to come on.
    pub substitutes: Vec<PlayerId>,
}

/// Fixed geometry for drawing the ground, in the ground frame (see [`Timeline`]).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VenueView {
    pub ground: String,
    /// Display names of end A and end B.
    pub ends: [String; 2],
    /// Rope polygon, counter-clockwise.
    pub boundary: Vec<Vec2>,
    pub pitch_length: f64,
    pub popping_crease: f64,
    pub inner_circle_radius: f64,
    pub pitch: PitchProfile,
    pub weather: Weather,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TossView {
    pub winner: TeamIndex,
    pub bat_first: Option<bool>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BallView {
    pub legal_deliveries: u32,
    pub shine: f64,
    pub rough: f64,
    pub wetness: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveView {
    pub innings: usize,
    pub batting: TeamIndex,
    pub bowling: TeamIndex,
    pub over: u32,
    /// Legal balls bowled in the current over.
    pub balls_this_over: u32,
    pub phase: Phase,
    pub striker: PlayerId,
    pub non_striker: PlayerId,
    pub bowler: Option<PlayerId>,
    pub striker_end: End,
    pub free_hit: bool,
    pub bouncers_this_over: u32,
    pub partnership_runs: u32,
    pub partnership_balls: u32,
    pub score: ScoreLine,
    pub ball: BallView,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchView {
    pub api_version: u32,
    pub perspective: Perspective,
    pub rules: Ruleset,
    pub teams: Vec<TeamView>,
    pub venue: VenueView,
    pub toss: TossView,
    pub innings: Vec<Innings>,
    pub substitutions: Vec<Substitution>,
    pub live: Option<LiveView>,
    pub result: Option<MatchResult>,
    pub waiting: Vec<Decision>,
}

/// A field resolved against the current batter and ground, for field editors.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldPreview {
    pub legal: bool,
    pub problem: Option<String>,
    pub outside_circle: usize,
    pub positions: Vec<FielderPosition>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FielderPosition {
    pub name: String,
    pub player: Option<PlayerId>,
    /// Batter-frame polar position actually used (rope positions resolved).
    pub angle: f64,
    pub dist: f64,
    /// Ground-frame position.
    pub ground: Vec2,
    pub inside_circle: bool,
}

/// A batter-frame spot (as used by [`crate::fielding::Placement`]).
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldSpot {
    pub angle: f64,
    pub dist: f64,
}

// ── Persistence ──────────────────────────────────────────────────────────

/// A save is the config plus every accepted command: replaying them
/// reproduces the match exactly (event sourcing). `state_hash` detects any
/// divergence.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedMatch {
    pub api_version: u32,
    pub engine_version: String,
    pub model_fingerprint: String,
    pub config: MatchConfig,
    pub commands: Vec<Command>,
    pub state_hash: String,
}
