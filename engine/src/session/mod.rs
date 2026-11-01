//! The game API: a match between any mix of human and AI sides.
//!
//! ```text
//! let mut s = MatchSession::new(config)?;
//! loop {
//!     let step = s.step();               // AI decisions + at most one ball
//!     render(step.events);               // toss, overs, deliveries (with timelines)…
//!     if step.complete { break }
//!     for decision in step.waiting {     // what the human sides must decide
//!         s.submit(ask_player(decision))?;
//!     }
//! }
//! ```
//!
//! - **Turn-taking.** [`MatchSession::pending`] lists the decisions awaited from
//!   human sides, each with its legal options and the AI's recommendation.
//!   [`MatchSession::submit`] validates a [`Command`] against them and either
//!   applies it (toss, bowler, batter) or holds it until the ball is bowled
//!   (field, delivery, batting intent — so neither side sees the other's plan).
//! - **Pacing.** [`MatchSession::step`] performs everything that needs no human
//!   input and resolves at most one ball, so a UI can animate ball by ball even
//!   in AI-vs-AI matches. [`MatchSession::run`] goes further in one call.
//! - **Information.** [`MatchSession::view`] gives each perspective only what it
//!   may see.
//! - **Persistence.** A [`SavedMatch`] is the config plus the accepted commands;
//!   loading replays them and checks the state hash.

mod types;

pub use types::*;

use crate::batting::decision::{Elevation, ScoringArea};
use crate::batting::footwork::FootPlan;
use crate::commentary::line_for;
use crate::delivery::{DeliveryFamily, DeliveryIntent, LengthBand, LineBand};
use crate::fielding::FieldSetting;
use crate::geometry::{
    ground_to_world, inside_inner_circle, polar_to_world, world_to_ground, world_to_polar,
    INNER_CIRCLE_RADIUS, PITCH_LENGTH, POPPING_CREASE,
};
use crate::ground::Ground;
use crate::math::Vec2;
use crate::players::PlayerId;
use crate::rng::hash_key;
use crate::content::TeamSheet;
use crate::rules::state::Innings;
use crate::rules::substitution::{Substitution, SubstitutionWindow};
use crate::sim::{Match, MatchSetup, Next, Resolved};
use crate::tactics::{field_presets, Phase};
use crate::tracking::DeliveryPreview;

pub struct MatchSession {
    config: MatchConfig,
    m: Match,
    log: Vec<Command>,
    outbox: Vec<types::Event>,
    toss_announced: bool,
    /// A human batting side may change the incoming batter before they face.
    awaiting_batter: Option<PlayerId>,
    bowl_orders: Option<BowlingOrders>,
    bat_orders: Option<BattingOrders>,
    last_bowl: [Option<BowlingOrders>; 2],
    last_bat: [Option<BattingOrders>; 2],
    /// A human side's team sheet, held until both sides have named theirs.
    sheets: [Option<TeamSheet>; 2],
}

impl MatchSession {
    pub fn new(config: MatchConfig) -> Result<MatchSession, SessionError> {
        let invalid = |reason: String| SessionError::InvalidConfig { reason };
        if config.teams[0].name == config.teams[1].name {
            return Err(invalid("the two teams must be different".into()));
        }
        if !config.rules.playable {
            return Err(invalid(format!("{} is not available yet", config.rules.name)));
        }
        let setup = MatchSetup::new(
            config.seed as u64,
            config.rules.clone(),
            config.teams.clone(),
            Ground::from_spec(&config.ground),
            config.pitch.clone(),
            config.weather.clone(),
        )
        .map_err(invalid)?;
        let m = Match::new(setup).map_err(invalid)?;
        Ok(MatchSession {
            config,
            m,
            log: Vec::new(),
            outbox: Vec::new(),
            toss_announced: false,
            awaiting_batter: None,
            bowl_orders: None,
            bat_orders: None,
            last_bowl: [None, None],
            last_bat: [None, None],
            sheets: [None, None],
        })
    }

    pub fn config(&self) -> &MatchConfig {
        &self.config
    }

    /// Read-only access to the authoritative state, for native consumers.
    pub fn state(&self) -> &Match {
        &self.m
    }

    pub fn is_complete(&self) -> bool {
        self.m.result.is_some()
    }

    fn human(&self, team: usize) -> bool {
        self.config.controllers[team] == Controller::Human
    }

    // ── Decisions ────────────────────────────────────────────────────────

    /// Decisions currently awaited from human-controlled sides.
    pub fn pending(&self) -> Vec<Decision> {
        let m = &self.m;
        match m.next() {
            Next::Complete => vec![],
            Next::Toss => {
                if self.human(m.toss_winner) {
                    vec![Decision::Toss {
                        team: m.toss_winner,
                        recommended_bat_first: m.ai_toss_choice(),
                    }]
                } else {
                    vec![]
                }
            }
            Next::TeamSheets => (0..2)
                .filter(|&team| self.human(team) && self.sheets[team].is_none())
                .map(|team| {
                    let t = &m.setup.teams[team];
                    Decision::TeamSheet {
                        team,
                        bat_first: m.batting_first == Some(team),
                        squad: t.players.iter().chain(&t.bench).map(|p| p.id).collect(),
                        substitutes: m.setup.rules.squad.substitutes as u32,
                        recommended: m.ai_team_sheet(team),
                    }
                })
                .collect(),
            Next::Bowler | Next::Delivery => {
                let inn = m.current().expect("innings in progress");
                if let Some(incoming) = self.awaiting_batter {
                    return vec![Decision::ChooseBatter {
                        team: inn.batting,
                        incoming,
                        candidates: inn.yet_to_bat().to_vec(),
                        impact_player: self.impact_options(inn.batting),
                    }];
                }
                if m.next() == Next::Bowler {
                    return if self.human(inn.bowling) {
                        vec![self.bowler_decision(inn)]
                    } else {
                        vec![]
                    };
                }
                let mut out = Vec::new();
                if self.human(inn.bowling) && self.bowl_orders.is_none() {
                    out.push(self.bowl_decision(inn));
                }
                if self.human(inn.batting) && self.bat_orders.is_none() {
                    let (bi, running) = m.ai_batting();
                    out.push(Decision::Bat {
                        team: inn.batting,
                        striker: inn.striker,
                        options: self.batting_options(inn),
                        recommended: BattingOrders {
                            aggression: Some(bi.aggression),
                            running: Some(running),
                            area: bi.area,
                            elevation: bi.elevation,
                            feet: bi.feet,
                        },
                        previous: self.last_bat[inn.batting].clone(),
                        impact_player: self.impact_options(inn.batting),
                    });
                }
                out
            }
        }
    }

    /// What `team` may do with its Impact Player now, if it is human and a
    /// substitution is allowed.
    fn impact_options(&self, team: TeamIndex) -> Option<ImpactOptions> {
        let m = &self.m;
        let window = m.substitution_window(team)?;
        let inn = m.current()?;
        let t = &m.setup.teams[team];
        let at_crease = |id: PlayerId| {
            inn.batting == team
                && [inn.striker, inn.non_striker].contains(&id)
                && window != SubstitutionWindow::InningsStart
                && inn.incoming() != Some(id)
        };
        let player_in = t
            .substitutes
            .iter()
            .copied()
            .filter(|&id| m.substitute_allowed(team, id))
            .collect::<Vec<_>>();
        if player_in.is_empty() {
            return None;
        }
        Some(ImpactOptions {
            window,
            out: t.players.iter().map(|p| p.id).filter(|&id| !at_crease(id)).collect(),
            player_in,
            recommended: m.ai_substitution(team),
        })
    }

    fn bowler_option(&self, inn: &Innings, id: PlayerId) -> BowlerOption {
        let p = self.m.setup.teams[inn.bowling].player(id);
        let card = inn.bowler_card(id);
        BowlerOption {
            player: id,
            name: p.name.clone(),
            style: p.bowling_label(),
            legal_balls: card.map(|c| c.legal_balls).unwrap_or(0),
            runs: card.map(|c| c.runs).unwrap_or(0),
            wickets: card.map(|c| c.wickets).unwrap_or(0),
            overs_left: {
                let rules = &self.m.setup.rules;
                let max = rules.max_overs_per_bowler * rules.balls_per_over;
                max.saturating_sub(inn.balls_bowled_by(id)) / rules.balls_per_over
            },
        }
    }

    fn bowler_decision(&self, inn: &Innings) -> Decision {
        let eligible = self
            .m
            .eligible_bowlers()
            .into_iter()
            .map(|id| self.bowler_option(inn, id))
            .collect();
        Decision::ChooseBowler {
            team: inn.bowling,
            eligible,
            recommended: self.m.ai_bowler(),
            resuming: inn.over_interrupted(),
            impact_player: self.impact_options(inn.bowling),
        }
    }

    fn batting_options(&self, inn: &Innings) -> BattingOptions {
        let bowler = inn.bowler.expect("over in progress");
        let vs_spin = self.m.setup.teams[inn.bowling]
            .player(bowler)
            .bowling
            .as_ref()
            .is_some_and(|b| b.style.is_spin());
        BattingOptions {
            bowler,
            vs_spin,
            areas: ScoringArea::ALL
                .iter()
                .map(|&area| {
                    let (from_deg, to_deg) = area.arc();
                    AreaChoice {
                        area,
                        label: area.label().into(),
                        from_deg,
                        to_deg,
                    }
                })
                .collect(),
            elevations: Elevation::ALL
                .iter()
                .map(|&elevation| ElevationChoice {
                    elevation,
                    label: elevation.label().into(),
                })
                .collect(),
            feet: FootPlan::ALL
                .iter()
                .filter(|p| p.fits(vs_spin))
                .map(|&plan| FootPlanChoice {
                    plan,
                    label: plan.label().into(),
                })
                .collect(),
        }
    }

    fn bowl_decision(&self, inn: &Innings) -> Decision {
        let rules = &self.m.setup.rules;
        let bowler_id = inn.bowler.expect("over in progress");
        let bowler = self.m.setup.teams[inn.bowling].player(bowler_id);
        let prof = bowler.bowling.as_ref().expect("bowler can bowl");
        let mut repertoire = prof.repertoire.clone();
        let stock = DeliveryFamily::stock_for(prof.style);
        if !repertoire.contains(&stock) {
            repertoire.insert(0, stock);
        }
        let presets = field_presets()
            .into_iter()
            .filter(|f| self.m.check_field(f).is_ok())
            .collect();
        Decision::Bowl {
            team: inn.bowling,
            bowler: bowler_id,
            striker: inn.striker,
            striker_hand: self.m.setup.teams[inn.batting].player(inn.striker).bats,
            options: BowlingOptions {
                menu: bowling_menu(prof, &repertoire),
                repertoire,
                presets,
                max_outside_circle: rules.max_outside_circle_at(inn.over_index()),
                max_behind_square_leg: rules.max_behind_square_leg,
                bouncers_left: rules.bouncers_per_over.saturating_sub(inn.over_bouncers),
                free_hit: inn.free_hit,
            },
            recommended: BowlingOrders {
                field: FieldOrder::Set {
                    field: self.m.ai_field(),
                },
                delivery: DeliveryOrder::Plan {
                    intent: self.m.ai_delivery(),
                },
            },
            previous: self.last_bowl[inn.bowling].clone(),
            change_bowler: self
                .m
                .replacement_bowlers()
                .into_iter()
                .map(|id| self.bowler_option(inn, id))
                .collect(),
            impact_player: self.impact_options(inn.bowling),
        }
    }

    /// Validate a command against the pending decisions and apply or hold it.
    pub fn submit(&mut self, command: Command) -> Result<(), CommandError> {
        if self.is_complete() {
            return Err(CommandError::MatchComplete);
        }
        let team = command.team();
        if team > 1 {
            return Err(CommandError::UnknownTeam { team });
        }
        if !self.human(team) {
            return Err(CommandError::NotHumanControlled { team });
        }
        let pending = self.pending();
        if !pending.iter().any(|d| d.answered_by(&command)) {
            return Err(CommandError::NotExpected {
                expected: pending
                    .iter()
                    .filter(|d| d.team() == team)
                    .map(|d| d.kind().to_string())
                    .collect(),
            });
        }
        match &command {
            Command::Toss { bat_first, .. } => {
                let mut events = Vec::new();
                self.apply_toss(*bat_first, &mut events);
                self.outbox.extend(events);
            }
            Command::TeamSheet { sheet, .. } => {
                self.m
                    .check_sheet(team, sheet)
                    .map_err(|reason| CommandError::InvalidTeamSheet { reason })?;
                self.sheets[team] = Some(sheet.clone());
            }
            Command::Substitute { substitution, .. } => {
                let sub = self
                    .m
                    .substitute(team, substitution)
                    .map_err(|reason| CommandError::InvalidSubstitution { reason })?;
                self.after_substitution(sub);
            }
            Command::ChooseBowler { bowler, .. } => {
                // Before the first ball of an over the captain may still
                // change their mind; afterwards the over must be finished.
                let changing = self.m.next() == Next::Delivery;
                if changing {
                    self.m.change_bowler(*bowler)
                } else {
                    self.m.start_over(*bowler)
                }
                .map_err(|reason| CommandError::IneligibleBowler {
                    bowler: *bowler,
                    reason,
                })?;
                if changing {
                    self.bowl_orders = None;
                }
                self.announce_over();
            }
            Command::ChooseBatter { batter, .. } => {
                let old = self.m.swap_incoming(*batter).map_err(|reason| {
                    CommandError::InvalidBatter {
                        batter: *batter,
                        reason,
                    }
                })?;
                if old != *batter {
                    let innings = self.m.innings.len() - 1;
                    self.outbox.push(types::Event::BatterIn {
                        innings,
                        batter: *batter,
                        replaced: Some(old),
                    });
                }
                self.awaiting_batter = None;
            }
            Command::Bowl { orders, .. } => {
                self.validate_bowling(orders)?;
                self.bowl_orders = Some(orders.clone());
            }
            Command::Bat { orders, .. } => {
                for (name, v) in [
                    ("aggression", orders.aggression),
                    ("running", orders.running),
                ] {
                    if let Some(v) = v {
                        if !(0.0..=1.0).contains(&v) {
                            return Err(CommandError::InvalidValue {
                                field: name.into(),
                                reason: format!("{v} is outside 0..1"),
                            });
                        }
                    }
                }
                self.bat_orders = Some(orders.clone());
            }
        }
        self.log.push(command);
        Ok(())
    }

    fn validate_bowling(&self, orders: &BowlingOrders) -> Result<(), CommandError> {
        let inn = self.m.current().expect("innings in progress");
        if let FieldOrder::Set { field } = &orders.field {
            self.m
                .check_field(field)
                .map_err(|reason| CommandError::IllegalField { reason })?;
            let team = &self.m.setup.teams[inn.bowling];
            let mut seen = Vec::new();
            for id in field.fielders.iter().filter_map(|p| p.player) {
                let reason = if !team.players.iter().any(|p| p.id == id) {
                    Some("is not in the fielding side")
                } else if id == team.keeper().id {
                    Some("is keeping wicket")
                } else if Some(id) == inn.bowler {
                    Some("is bowling")
                } else if seen.contains(&id) {
                    Some("is placed twice")
                } else {
                    None
                };
                if let Some(r) = reason {
                    return Err(CommandError::IllegalField {
                        reason: format!("player {id} {r}"),
                    });
                }
                seen.push(id);
            }
        }
        if let DeliveryOrder::Plan { intent } = &orders.delivery {
            self.validate_intent(intent)?;
        }
        Ok(())
    }

    fn validate_intent(&self, intent: &DeliveryIntent) -> Result<(), CommandError> {
        let inn = self.m.current().expect("innings in progress");
        let prof = self.m.setup.teams[inn.bowling]
            .player(inn.bowler.expect("over in progress"))
            .bowling
            .as_ref()
            .expect("bowler");
        let invalid = |reason: String| Err(CommandError::InvalidDelivery { reason });
        if intent.family.is_pace() == prof.style.is_spin() {
            return invalid(format!(
                "{:?} is not a {} delivery",
                intent.family,
                if prof.style.is_spin() { "spin" } else { "pace" }
            ));
        }
        if intent.family != DeliveryFamily::stock_for(prof.style)
            && !prof.repertoire.contains(&intent.family)
        {
            return invalid(format!(
                "{:?} is not in this bowler's repertoire",
                intent.family
            ));
        }
        let ranges = [
            ("length_m", intent.length_m, -1.0, 16.0),
            ("line_m", intent.line_m, -1.5, 1.5),
            ("crease", intent.crease, 0.0, 1.0),
            ("effort", intent.effort, 0.0, 1.0),
            ("flight", intent.flight, 0.0, 1.0),
        ];
        for (name, v, lo, hi) in ranges {
            if !v.is_finite() || v < lo || v > hi {
                return Err(CommandError::InvalidValue {
                    field: name.into(),
                    reason: format!("{v} is outside {lo}..{hi}"),
                });
            }
        }
        if intent.label.len() > 80 {
            return Err(CommandError::InvalidValue {
                field: "label".into(),
                reason: "longer than 80 characters".into(),
            });
        }
        Ok(())
    }

    // ── Advancing ────────────────────────────────────────────────────────

    /// Make every decision that needs no human input and bowl at most one ball.
    pub fn step(&mut self) -> Step {
        let mut events = std::mem::take(&mut self.outbox);
        let mut bowled = false;
        if !self.toss_announced {
            self.toss_announced = true;
            events.insert(
                0,
                types::Event::TossWon {
                    team: self.m.toss_winner,
                },
            );
        }
        loop {
            if matches!(self.m.next(), Next::Bowler | Next::Delivery) {
                let ai: Vec<TeamIndex> = (0..2).filter(|&t| !self.human(t)).collect();
                let made = self.m.ai_substitutions(&ai);
                if !made.is_empty() {
                    for sub in made {
                        self.after_substitution(sub);
                    }
                    events.append(&mut self.outbox);
                    continue;
                }
            }
            match self.m.next() {
                Next::Complete => break,
                Next::Toss => {
                    if self.human(self.m.toss_winner) {
                        break;
                    }
                    let choice = self.m.ai_toss_choice();
                    self.apply_toss(choice, &mut events);
                }
                Next::TeamSheets => {
                    if (0..2).any(|t| self.human(t) && self.sheets[t].is_none()) {
                        break;
                    }
                    let sheets = [0, 1].map(|t| {
                        self.sheets[t]
                            .take()
                            .unwrap_or_else(|| self.m.ai_team_sheet(t))
                    });
                    self.m
                        .submit_sheets(sheets.clone())
                        .expect("sheets were checked when submitted");
                    events.push(types::Event::TeamSheets { sheets });
                    self.announce_innings(&mut events);
                }
                Next::Bowler => {
                    let bowling = self.m.bowling_team().expect("innings in progress");
                    if self.awaiting_batter.is_some() || self.human(bowling) {
                        break;
                    }
                    let b = self.m.ai_bowler();
                    self.m.start_over(b).expect("AI picks an eligible bowler");
                    self.announce_over();
                    events.append(&mut self.outbox);
                }
                Next::Delivery => {
                    let inn = self.m.current().expect("innings in progress");
                    let (batting, bowling) = (inn.batting, inn.bowling);
                    let waiting = self.awaiting_batter.is_some()
                        || (self.human(bowling) && self.bowl_orders.is_none())
                        || (self.human(batting) && self.bat_orders.is_none());
                    if bowled || waiting {
                        break;
                    }
                    self.bowl_ball(&mut events);
                    bowled = true;
                }
            }
        }
        Step {
            events,
            waiting: self.pending(),
            complete: self.is_complete(),
        }
    }

    /// Step repeatedly until a human decision is needed, the match ends, or
    /// `max_deliveries` balls have been bowled.
    pub fn run(&mut self, max_deliveries: u32) -> Step {
        let mut events = Vec::new();
        let mut balls = 0;
        loop {
            let mut s = self.step();
            let bowled = s
                .events
                .iter()
                .any(|e| matches!(e, types::Event::Delivery { .. }));
            balls += bowled as u32;
            events.append(&mut s.events);
            if s.complete || !s.waiting.is_empty() || balls >= max_deliveries || !bowled {
                return Step {
                    events,
                    waiting: s.waiting,
                    complete: s.complete,
                };
            }
        }
    }

    fn apply_toss(&mut self, bat_first: bool, events: &mut Vec<types::Event>) {
        self.m.elect(bat_first).expect("toss pending");
        events.push(types::Event::Elected {
            team: self.m.toss_winner,
            bat_first,
        });
        if !self.m.innings.is_empty() {
            self.announce_innings(events);
        }
    }

    /// Announce a substitution and drop anything it made stale: held orders
    /// that may name the player who left, and an incoming batter who was
    /// replaced.
    fn after_substitution(&mut self, sub: Substitution) {
        let inn = self.m.current().expect("innings in progress");
        if inn.bowling == sub.team {
            self.bowl_orders = None;
        }
        if self.awaiting_batter == Some(sub.out) {
            self.awaiting_batter = Some(sub.player_in);
        }
        let captain = self.m.setup.teams[sub.team].captain;
        self.outbox.push(types::Event::Substitution {
            substitution: sub,
            captain,
        });
    }

    fn announce_innings(&self, events: &mut Vec<types::Event>) {
        let inn = self.m.innings.last().expect("innings started");
        events.push(types::Event::InningsStarted {
            innings: self.m.innings.len() - 1,
            batting: inn.batting,
            bowling: inn.bowling,
            target: inn.target,
        });
    }

    fn announce_over(&mut self) {
        let inn = self.m.current().expect("innings in progress");
        let resumed = inn.over_legal > 0 && inn.over_legal < self.m.setup.rules.balls_per_over;
        self.outbox.push(types::Event::OverStarted {
            innings: self.m.innings.len() - 1,
            over: inn.over_index(),
            bowler: inn.bowler.expect("over started"),
            striker_end: self.m.striker_end(),
            resumed,
        });
    }

    fn bowl_ball(&mut self, events: &mut Vec<types::Event>) {
        let inn = self.m.current().expect("innings in progress");
        let (batting, bowling) = (inn.batting, inn.bowling);
        let idx = self.m.innings.len() - 1;

        let (field, intent) = match self.bowl_orders.take() {
            Some(orders) => {
                let field = match &orders.field {
                    FieldOrder::Auto => self.m.ai_field(),
                    FieldOrder::Set { field } => field.clone(),
                };
                let intent = match &orders.delivery {
                    DeliveryOrder::Auto => self.m.ai_delivery(),
                    DeliveryOrder::Plan { intent } => intent.clone(),
                };
                self.last_bowl[bowling] = Some(orders);
                (field, intent)
            }
            None => (self.m.ai_field(), self.m.ai_delivery()),
        };
        let (mut bi, mut running) = self.m.ai_batting();
        if let Some(orders) = self.bat_orders.take() {
            bi.aggression = orders.aggression.unwrap_or(bi.aggression);
            bi.area = orders.area.or(bi.area);
            bi.elevation = orders.elevation.or(bi.elevation);
            bi.feet = orders.feet.or(bi.feet);
            running = orders.running.unwrap_or(running);
            self.last_bat[batting] = Some(orders);
        }

        let r: Resolved = self.m.deliver(field, intent, bi, running);
        let teams = &self.m.setup.teams;
        let commentary = line_for(&r.record, &teams[batting], &teams[bowling]);
        let score = score_line(&self.m, idx);
        let (over, bowler) = (r.record.over, r.record.bowler);
        events.push(types::Event::Delivery {
            delivery: Box::new(DeliveryEvent {
                record: r.record,
                timeline: r.timeline,
                tracking: r.tracking,
                commentary,
                score: score.clone(),
            }),
        });
        if let Some(b) = r.new_batter {
            events.push(types::Event::BatterIn {
                innings: idx,
                batter: b,
                replaced: None,
            });
            if self.human(batting) {
                self.awaiting_batter = Some(b);
            }
        }
        if r.over_complete {
            let balls = self
                .m
                .records
                .iter()
                .filter(|d| d.innings == idx && d.over == over);
            let (runs, wickets) = balls.fold((0, 0), |(r, w), d| {
                (
                    r + d.adjudication.total_runs(),
                    w + d.adjudication.wicket.is_some() as u32,
                )
            });
            events.push(types::Event::OverCompleted {
                innings: idx,
                over,
                bowler,
                runs,
                wickets,
            });
        }
        if r.innings_complete {
            events.push(types::Event::InningsCompleted {
                innings: idx,
                score,
            });
            if !r.match_complete {
                self.announce_innings(events);
            }
        }
        if let Some(result) = self.m.result.clone() {
            let summary = match &result {
                crate::sim::MatchResult::Won { winner, margin } => {
                    format!("{} won by {margin}", teams[*winner].name)
                }
                crate::sim::MatchResult::Tie => "Match tied".to_string(),
            };
            events.push(types::Event::MatchCompleted { result, summary });
        }
    }

    // ── Views ────────────────────────────────────────────────────────────

    pub fn view(&self, perspective: Perspective) -> MatchView {
        let m = &self.m;
        let teams = m
            .setup
            .teams
            .iter()
            .enumerate()
            .map(|(i, t)| TeamView {
                index: i,
                name: t.name.clone(),
                short: t.short.clone(),
                controller: self.config.controllers[i],
                captain: t.captain,
                keeper: t.keeper,
                players: t.players.clone(),
                bench: t.bench.clone(),
                substitutes: t.substitutes.clone(),
            })
            .collect();
        let venue = VenueView {
            ground: m.setup.ground.name.clone(),
            ends: m.setup.ground.ends.clone(),
            boundary: m.setup.ground.boundary.clone(),
            pitch_length: PITCH_LENGTH,
            popping_crease: POPPING_CREASE,
            inner_circle_radius: INNER_CIRCLE_RADIUS,
            pitch: m.setup.pitch.clone(),
            weather: m.setup.weather.clone(),
        };
        let live = m.current().map(|inn| {
            let idx = m.innings.len() - 1;
            LiveView {
                innings: idx,
                batting: inn.batting,
                bowling: inn.bowling,
                over: inn.over_index(),
                balls_this_over: inn.over_legal,
                phase: Phase::of(&m.setup.rules, inn.over_index()),
                striker: inn.striker,
                non_striker: inn.non_striker,
                bowler: inn.bowler,
                striker_end: m.striker_end(),
                free_hit: inn.free_hit,
                bouncers_this_over: inn.over_bouncers,
                partnership_runs: inn.partnership_runs,
                partnership_balls: inn.partnership_balls,
                score: score_line(m, idx),
                ball: BallView {
                    legal_deliveries: m.ball.legal_deliveries,
                    shine: m.ball.shine,
                    rough: m.ball.rough,
                    wetness: m.ball.wetness,
                },
            }
        });
        let waiting = self
            .pending()
            .into_iter()
            .filter(|d| {
                matches!(perspective, Perspective::Spectator)
                    || matches!(perspective, Perspective::Team { team } if d.team() == team)
            })
            .collect();
        MatchView {
            api_version: API_VERSION,
            perspective,
            rules: m.setup.rules.clone(),
            teams,
            venue,
            toss: TossView {
                winner: m.toss_winner,
                bat_first: m.batting_first.map(|b| b == m.toss_winner),
            },
            innings: m.innings.clone(),
            substitutions: m.substitutions.clone(),
            live,
            result: m.result.clone(),
            waiting,
        }
    }

    /// The bowling side's plan as they imagine it: the path it takes from
    /// release to the stumps if bowled with no error on the pitch they expect,
    /// with any legality warnings. Allowed for a human bowling side while the
    /// ball is theirs to plan. Pure: it changes nothing and draws no random
    /// numbers, so it can be called on every change of a control.
    pub fn preview_delivery(
        &self,
        team: TeamIndex,
        intent: &DeliveryIntent,
    ) -> Result<DeliveryPreview, CommandError> {
        if self.is_complete() {
            return Err(CommandError::MatchComplete);
        }
        if team > 1 {
            return Err(CommandError::UnknownTeam { team });
        }
        if !self.human(team) {
            return Err(CommandError::NotHumanControlled { team });
        }
        let planning = self.m.next() == Next::Delivery
            && self.awaiting_batter.is_none()
            && self.m.current().is_some_and(|inn| inn.bowling == team);
        if !planning {
            return Err(CommandError::NotExpected {
                expected: self
                    .pending()
                    .iter()
                    .filter(|d| d.team() == team)
                    .map(|d| d.kind().to_string())
                    .collect(),
            });
        }
        self.validate_intent(intent)?;
        Ok(self.m.preview_delivery(intent).expect("over in progress"))
    }

    /// Resolve a field against the current striker, end and ground, with its legality.
    pub fn preview_field(&self, field: &FieldSetting) -> Option<FieldPreview> {
        let inn = self.m.current()?;
        let hand = self.m.setup.teams[inn.batting].player(inn.striker).bats;
        let end = self.m.striker_end();
        let rope = |a: f64| self.m.rope(a);
        let world = field.world_positions(hand, &rope);
        let positions: Vec<FielderPosition> = field
            .fielders
            .iter()
            .zip(&world)
            .map(|(p, w)| {
                let (angle, dist) = world_to_polar(*w, hand);
                FielderPosition {
                    name: p.name.clone(),
                    player: p.player,
                    angle,
                    dist,
                    ground: world_to_ground(*w, end),
                    inside_circle: inside_inner_circle(*w),
                }
            })
            .collect();
        let check = self.m.check_field(field);
        Some(FieldPreview {
            legal: check.is_ok(),
            problem: check.err(),
            outside_circle: positions.iter().filter(|p| !p.inside_circle).count(),
            positions,
        })
    }

    /// The field the AI expects for the next ball, so it can be shown before
    /// the ball is bowled (resolve it with [`Self::preview_field`]):
    /// - before an AI side's ball, the field it will set;
    /// - while a bowler is chosen for the next over, the AI's field for the
    ///   bowler it recommends (a suggestion for a human side).
    ///
    /// `None` otherwise: a human side's field for a ball is their own order,
    /// and after a wicket the incoming striker is not known yet. Pure: it
    /// changes nothing and draws no random numbers.
    pub fn auto_field(&self) -> Option<FieldSetting> {
        let inn = self.m.current()?;
        if self.awaiting_batter.is_some() {
            return None;
        }
        match self.m.next() {
            Next::Delivery if !self.human(inn.bowling) => Some(self.m.ai_field()),
            Next::Bowler => Some(self.m.ai_field_for(self.m.ai_bowler())),
            _ => None,
        }
    }

    /// Convert a ground-frame point (e.g. where a fielder was dropped in an
    /// editor) to the batter-frame spot used by field placements.
    pub fn field_spot(&self, ground: Vec2) -> Option<FieldSpot> {
        let inn = self.m.current()?;
        let hand = self.m.setup.teams[inn.batting].player(inn.striker).bats;
        let w = ground_to_world(ground, self.m.striker_end());
        let (angle, dist) = world_to_polar(w, hand);
        Some(FieldSpot { angle, dist })
    }

    /// Ground-frame position of a batter-frame spot for the current striker.
    pub fn spot_to_ground(&self, spot: FieldSpot) -> Option<Vec2> {
        let inn = self.m.current()?;
        let hand = self.m.setup.teams[inn.batting].player(inn.striker).bats;
        Some(world_to_ground(
            polar_to_world(spot.angle, spot.dist, hand),
            self.m.striker_end(),
        ))
    }

    // ── Persistence ──────────────────────────────────────────────────────

    /// Hash of the authoritative state, for saves and desync detection.
    pub fn state_hash(&self) -> String {
        let m = &self.m;
        // Two sides substituting at the same moment may do so in either order
        // (an AI side before a human one is asked): the match is the same.
        let mut substitutions: Vec<_> = m.substitutions.iter().collect();
        substitutions.sort_by_key(|s| (s.innings, s.legal_balls, s.team));
        let summary = (
            &m.innings,
            m.records.len(),
            &m.ball,
            m.batting_first,
            &m.result,
            (&m.sheets, substitutions),
        );
        let bytes = serde_json::to_vec(&summary).expect("state serialises");
        let h = bytes.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, b| {
            (h ^ *b as u64).wrapping_mul(0x0100_0000_01B3)
        });
        format!("{:016x}", hash_key(h, &[m.records.len() as u64, m.digest]))
    }

    pub fn save(&self) -> SavedMatch {
        SavedMatch {
            api_version: API_VERSION,
            engine_version: crate::ENGINE_VERSION.into(),
            model_fingerprint: crate::model_fingerprint(),
            config: self.config.clone(),
            commands: self.log.clone(),
            state_hash: self.state_hash(),
        }
    }

    /// Rebuild a session by replaying a save's commands.
    pub fn load(saved: SavedMatch) -> Result<MatchSession, SessionError> {
        if saved.api_version != API_VERSION {
            return Err(SessionError::IncompatibleVersion {
                what: "API version".into(),
                expected: API_VERSION.to_string(),
                found: saved.api_version.to_string(),
            });
        }
        let fingerprint = crate::model_fingerprint();
        if saved.model_fingerprint != fingerprint {
            return Err(SessionError::IncompatibleVersion {
                what: "simulation model".into(),
                expected: fingerprint,
                found: saved.model_fingerprint,
            });
        }
        let mut s = MatchSession::new(saved.config)?;
        for (i, cmd) in saved.commands.into_iter().enumerate() {
            loop {
                if s.pending().iter().any(|d| d.answered_by(&cmd)) {
                    s.submit(cmd).map_err(|error| SessionError::ReplayFailed {
                        command_index: i,
                        error,
                    })?;
                    break;
                }
                let before = s.m.records.len();
                let step = s.step();
                if step.complete || (s.m.records.len() == before && step.events.is_empty()) {
                    return Err(SessionError::ReplayFailed {
                        command_index: i,
                        error: CommandError::NotExpected {
                            expected: step.waiting.iter().map(|d| d.kind().to_string()).collect(),
                        },
                    });
                }
            }
        }
        // Catch up to where the save was taken.
        while s.state_hash() != saved.state_hash && !s.is_complete() {
            let before = s.m.records.len();
            s.step();
            if s.m.records.len() == before {
                break;
            }
        }
        let actual = s.state_hash();
        if actual != saved.state_hash {
            return Err(SessionError::ReplayDiverged {
                expected_hash: saved.state_hash,
                actual_hash: actual,
            });
        }
        // Events from the replay already happened; announce only what comes next.
        s.outbox.clear();
        s.toss_announced = true;
        Ok(s)
    }
}

fn score_line(m: &Match, idx: usize) -> ScoreLine {
    let inn = &m.innings[idx];
    let balls_left = inn.balls_remaining(&m.setup.rules);
    ScoreLine {
        innings: idx,
        runs: inn.runs,
        wickets: inn.wickets,
        legal_balls: inn.legal_balls,
        overs: inn.overs_str(),
        target: inn.target,
        run_rate: if inn.legal_balls > 0 {
            6.0 * inn.runs as f64 / inn.legal_balls as f64
        } else {
            0.0
        },
        required_rate: inn
            .runs_needed()
            .filter(|_| balls_left > 0)
            .map(|r| 6.0 * r as f64 / balls_left as f64),
    }
}

#[cfg(test)]
mod tests;

/// Named targets and settings for a bowler's plans.
fn bowling_menu(
    prof: &crate::players::BowlingProfile,
    repertoire: &[DeliveryFamily],
) -> BowlingMenu {
    let spin = prof.style.is_spin();
    let setting = |label: &str, value: f64| SettingChoice {
        label: label.into(),
        value,
    };
    BowlingMenu {
        arm: prof.arm,
        style: prof.style,
        families: repertoire
            .iter()
            .map(|&f| FamilyChoice {
                family: f,
                label: f.label(prof.style, prof.arm).into(),
                variation: f.is_variation(),
            })
            .collect(),
        lengths: LengthBand::ALL
            .iter()
            .map(|&b| LengthChoice {
                band: b,
                label: b.name().into(),
                length_m: b.metres(spin),
            })
            .collect(),
        lines: LineBand::ALL
            .iter()
            .map(|&b| LineChoice {
                band: b,
                label: b.name().into(),
                line_m: b.metres(),
            })
            .collect(),
        creases: vec![
            setting("close to the stumps", 0.0),
            setting("natural", prof.action.natural_crease),
            setting("wide of the crease", 0.85),
        ],
        natural_crease: prof.action.natural_crease,
        efforts: vec![
            setting("within themselves", 0.7),
            setting("stock", 0.95),
            setting("everything", 1.0),
        ],
        flights: if spin {
            vec![
                setting("flat and quick", 0.15),
                setting("stock", 0.5),
                setting("tossed up", 0.9),
            ]
        } else {
            vec![]
        },
    }
}
