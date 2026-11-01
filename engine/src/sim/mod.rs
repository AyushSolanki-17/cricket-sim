//! The authoritative match state machine.
//!
//! [`Match`] owns the state and exposes explicit transitions — elect at the
//! toss, start an over with a bowler, deliver a ball with given orders,
//! replace the incoming batter — plus *advisors* that produce the AI's choice
//! for each of those decisions. Humans and the AI therefore drive exactly the
//! same code path; [`crate::session`] layers turn-taking, validation and
//! persistence on top. [`Match::play`] runs a whole match with the AI making
//! every decision.

pub mod delivery;

use crate::ball::BallCondition;
use crate::batting::decision::BattingIntent;
use crate::conditions::ConditionsRead;
use crate::content::{Team, TeamSheet, TeamSpec};
use crate::delivery::execution::Rhythm;
use crate::delivery::DeliveryIntent;
use crate::environment::Weather;
use crate::events::DeliveryRecord;
use crate::fielding::FieldSetting;
use crate::format;
use crate::geometry::{polar_to_world, End};
use crate::ground::{Ground, GroundView};
use crate::math::{clamp, Vec2};
use crate::pitch::{PitchProfile, PitchSurface};
use crate::players::{n, PlayerId};
use crate::rng::{hash_key, MatchSeed, Stream};
use crate::rules::state::Innings;
use crate::rules::substitution::{Substitution, SubstitutionRequest, SubstitutionWindow};
use crate::rules::{Ruleset, SheetTiming};
use crate::tactics::{
    batting_intent, batting_quality, choose_bowler, choose_field, eligible_bowlers, plan_delivery,
    sector_of, selection, OverWatch, RecentBall, ScoringZones, Situation,
};
use crate::timeline::Timeline;
use crate::tracking::{DeliveryPreview, DeliveryTracking};
use delivery::{preview_delivery, resolve_delivery, DeliveryContext, DeliveryOrders, PlanInput};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattingPolicy {
    /// Choose shots from learned shot knowledge.
    #[default]
    Learned,
    /// Choose shots uniformly at random, to generate shot knowledge.
    Explore,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchSetup {
    pub seed: u64,
    pub rules: Ruleset,
    pub teams: [Team; 2],
    pub ground: Ground,
    pub pitch: PitchProfile,
    pub weather: Weather,
    #[serde(default)]
    pub batting_policy: BattingPolicy,
    /// The squads the sides pick from after the toss, when the rules say so.
    #[serde(default)]
    pub squads: Option<[TeamSpec; 2]>,
}

impl MatchSetup {
    /// Build both sides from their specs under `rules`. When the rules pick
    /// the XI after the toss, each spec's `players` is the provisional XI.
    pub fn new(
        seed: u64,
        rules: Ruleset,
        specs: [TeamSpec; 2],
        ground: Ground,
        pitch: PitchProfile,
        weather: Weather,
    ) -> Result<MatchSetup, String> {
        let teams = [specs[0].build(0, &rules)?, specs[1].build(1, &rules)?];
        let squads = (rules.squad.team_sheet == SheetTiming::AfterToss).then_some(specs);
        Ok(MatchSetup {
            seed,
            rules,
            teams,
            ground,
            pitch,
            weather,
            batting_policy: BattingPolicy::default(),
            squads,
        })
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MatchResult {
    Won { winner: usize, margin: String },
    Tie,
}

/// What the match needs next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The toss winner must choose to bat or bowl.
    Toss,
    /// Both sides name their XI and substitutes.
    TeamSheets,
    /// The fielding side must pick a bowler for the next over.
    Bowler,
    /// Orders for the next ball.
    Delivery,
    Complete,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
struct Spell {
    /// Overs in the current spell.
    current: u32,
    last_over: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct OverState {
    rhythm: Rhythm,
    fatigue: f64,
    striker_end: End,
}

/// The result of one ball, with what changed around it.
pub struct Resolved {
    pub record: DeliveryRecord,
    pub timeline: Timeline,
    pub tracking: DeliveryTracking,
    /// A new batter walked in (after a wicket).
    pub new_batter: Option<PlayerId>,
    pub over_complete: bool,
    pub innings_complete: bool,
    pub match_complete: bool,
}

pub struct Match {
    pub setup: MatchSetup,
    seed: MatchSeed,
    pub pitch: PitchSurface,
    pub ball: BallCondition,
    pub innings: Vec<Innings>,
    pub records: Vec<DeliveryRecord>,
    pub toss_winner: usize,
    /// Set once the toss winner has elected.
    pub batting_first: Option<usize>,
    pub result: Option<MatchResult>,
    /// Rolling hash of every delivery record, for replay verification.
    pub digest: u64,
    spells: BTreeMap<PlayerId, Spell>,
    zones: BTreeMap<PlayerId, ScoringZones>,
    seq: u32,
    over: Option<OverState>,
    /// How to take back the over just started, until its first delivery.
    over_undo: Option<OverUndo>,
    /// The sheets both sides named after the toss.
    pub sheets: Option<[TeamSheet; 2]>,
    pub substitutions: Vec<Substitution>,
    /// Players who may not bowl the rest of this over (an Impact Player
    /// who came on mid-over).
    over_barred: Vec<PlayerId>,
}

/// What [`Match::start_over`] changed, so a captain can still change their
/// mind before the first delivery of the over.
#[derive(Clone, Debug)]
struct OverUndo {
    bowler: PlayerId,
    spell: Option<Spell>,
    new_card: bool,
}

impl Match {
    pub fn new(setup: MatchSetup) -> Result<Match, String> {
        setup.ground.validate()?;
        if !setup.rules.format.supported() {
            return Err(format!(
                "{} cricket is not modelled yet",
                setup.rules.format.label()
            ));
        }
        let seed = MatchSeed(setup.seed);
        let toss_winner = seed.rng(Stream::Toss, &[]).below(2);
        let pitch = PitchSurface::new(setup.pitch.clone(), hash_key(setup.seed, &[0x5049_5443]));
        Ok(Match {
            setup,
            seed,
            pitch,
            ball: BallCondition::new_white(),
            innings: Vec::new(),
            records: Vec::new(),
            toss_winner,
            batting_first: None,
            result: None,
            digest: 0,
            spells: BTreeMap::new(),
            zones: BTreeMap::new(),
            seq: 0,
            over: None,
            over_undo: None,
            sheets: None,
            substitutions: Vec::new(),
            over_barred: Vec::new(),
        })
    }

    // ── State queries ────────────────────────────────────────────────────

    pub fn next(&self) -> Next {
        if self.result.is_some() {
            Next::Complete
        } else if self.batting_first.is_none() {
            Next::Toss
        } else if self.innings.is_empty() {
            Next::TeamSheets
        } else if self.over.is_none() {
            Next::Bowler
        } else {
            Next::Delivery
        }
    }

    /// The innings in progress.
    pub fn current(&self) -> Option<&Innings> {
        self.innings.last().filter(|i| !i.complete)
    }

    fn current_index(&self) -> usize {
        self.innings.len() - 1
    }

    pub fn situation(&self) -> Option<Situation> {
        self.current()
            .map(|inn| Situation::from(&self.setup.rules, inn))
    }

    /// The end the striker is at for the current (or next) over.
    pub fn striker_end(&self) -> End {
        let over = self.current().map(|i| i.over_index()).unwrap_or(0);
        if over.is_multiple_of(2) {
            End::A
        } else {
            End::B
        }
    }

    pub fn batting_team(&self) -> Option<usize> {
        self.current().map(|i| i.batting)
    }

    pub fn bowling_team(&self) -> Option<usize> {
        self.current().map(|i| i.bowling)
    }

    /// Distance from the striker's stumps to the rope at a batter-frame angle.
    pub fn rope(&self, angle: f64) -> f64 {
        let hand = self
            .current()
            .map(|i| self.setup.teams[i.batting].player(i.striker).bats)
            .unwrap_or(crate::geometry::Handedness::Right);
        GroundView {
            ground: &self.setup.ground,
            striker_end: self.striker_end(),
        }
        .distance_to_rope(Vec2::ZERO, polar_to_world(angle, 1.0, hand))
    }

    /// Bowlers who may bowl the next over without making the rest of the innings impossible to complete.
    pub fn eligible_bowlers(&self) -> Vec<PlayerId> {
        match self.current() {
            Some(inn) => eligible_bowlers(
                &self.setup.rules,
                inn,
                &self.setup.teams[inn.bowling],
                &self.over_barred,
            ),
            None => Vec::new(),
        }
    }

    /// Is this field legal for the next ball (count, circle, leg side restrictions)?
    pub fn check_field(&self, field: &FieldSetting) -> Result<(), String> {
        let inn = self.current().ok_or("no innings in progress")?;
        let hand = self.setup.teams[inn.batting].player(inn.striker).bats;
        let rope = |a: f64| self.rope(a);
        field.check(
            hand,
            &rope,
            self.setup.rules.max_outside_circle_at(inn.over_index()),
            self.setup.rules.max_behind_square_leg,
        )
    }

    // ── AI advisors ──────────────────────────────────────────────────────

    /// Whether the toss winner, left to the AI, bats first.
    pub fn ai_toss_choice(&self) -> bool {
        // Under lights with dew about, captains usually prefer to chase.
        self.seed
            .rng(Stream::Toss, &[1])
            .chance(0.3 - 0.2 * self.setup.weather.dew)
    }

    pub fn ai_bowler(&self) -> PlayerId {
        let inn = self.current().expect("innings in progress");
        let team = &self.setup.teams[inn.bowling];
        let striker = self.setup.teams[inn.batting].player(inn.striker);
        let mut rng = self.seed.rng(
            Stream::Tactics,
            &[self.current_index() as u64, inn.over_index() as u64, 0],
        );
        choose_bowler(&self.setup.rules, inn, team, striker, &self.over_barred, &mut rng)
    }

    pub fn ai_field(&self) -> FieldSetting {
        let inn = self.current().expect("innings in progress");
        self.ai_field_for(inn.bowler.expect("over in progress"))
    }

    /// The field the AI would set for `bowler` against the current striker.
    pub fn ai_field_for(&self, bowler: PlayerId) -> FieldSetting {
        let inn = self.current().expect("innings in progress");
        let bowler = self.setup.teams[inn.bowling].player(bowler);
        let striker = self.setup.teams[inn.batting].player(inn.striker);
        let zones = self.zones.get(&inn.striker).copied().unwrap_or_default();
        let rope = |a: f64| self.rope(a);
        choose_field(
            &self.setup.rules,
            &Situation::from(&self.setup.rules, inn),
            bowler.bowling.as_ref().unwrap(),
            striker,
            &rope,
            &zones,
            &self.over_watch(),
        )
    }

    /// What the fielding captain has seen so far this over.
    fn over_watch(&self) -> OverWatch {
        let inn = self.current().expect("innings in progress");
        let batters = &self.setup.teams[inn.batting];
        let idx = self.current_index();
        let over = inn.over_index();
        let boundaries = if self.over.is_some() {
            self.records
                .iter()
                .rev()
                .take_while(|r| r.innings == idx && r.over == over)
                .filter(|r| r.striker == inn.striker && r.facts.boundary.is_some())
                .filter_map(|r| r.hit.as_ref().map(|h| h.region_angle))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        } else {
            Vec::new()
        };
        OverWatch {
            boundaries,
            striker_balls: inn.batter(inn.striker).balls,
            balls_this_over: inn.over_legal,
            striker_quality: batting_quality(batters.player(inn.striker)),
            partner_quality: batting_quality(batters.player(inn.non_striker)),
        }
    }

    pub fn ai_delivery(&self) -> DeliveryIntent {
        let inn = self.current().expect("innings in progress");
        let bowler = self.setup.teams[inn.bowling].player(inn.bowler.expect("over in progress"));
        let striker = self.setup.teams[inn.batting].player(inn.striker);
        let mut rng = self.seed.rng(
            Stream::Tactics,
            &[self.current_index() as u64, self.seq as u64 + 1, 1],
        );
        plan_delivery(
            &Situation::from(&self.setup.rules, inn),
            bowler,
            striker,
            &self.conditions_read(),
            &self.recent_balls(),
            &mut rng,
        )
    }

    /// What both sides believe the conditions are doing: the look of the
    /// pitch, the sky and the ball, revised by every ball bowled on this pitch
    /// (seam and turn) and with this ball (swing).
    pub fn conditions_read(&self) -> ConditionsRead {
        let mut read =
            ConditionsRead::from_look(&self.pitch.profile, &self.setup.weather, &self.ball);
        let current = self.innings.len().saturating_sub(1);
        for r in &self.records {
            let spin = self.setup.teams[self.innings[r.innings].bowling]
                .player(r.bowler)
                .bowling
                .as_ref()
                .is_some_and(|b| b.style.is_spin());
            if r.flight.pitched_at.is_some_and(|x| x > 0.0) {
                read.observe_surface(spin, r.deviation_deg());
            }
            if !spin && r.innings == current {
                read.observe_swing(r.standard_swing_deg());
            }
        }
        read
    }

    /// The current bowler's balls this innings, most recent first, as the
    /// current striker saw them (swing in their own off-positive frame).
    pub fn recent_balls(&self) -> Vec<RecentBall> {
        let Some(inn) = self.current() else {
            return Vec::new();
        };
        let (Some(bowler), idx) = (inn.bowler, self.current_index()) else {
            return Vec::new();
        };
        let team = &self.setup.teams[inn.batting];
        let hand = team.player(inn.striker).bats;
        self.records
            .iter()
            .rev()
            .take_while(|r| r.innings == idx)
            .filter(|r| r.bowler == bowler)
            .take(8)
            .map(|r| {
                let same = team.player(r.striker).bats == hand;
                RecentBall {
                    family: r.intent.family,
                    swing: if same {
                        r.flight.air_movement
                    } else {
                        -r.flight.air_movement
                    },
                    faced: r.striker == inn.striker,
                }
            })
            .collect()
    }

    /// The current bowler's plan as they imagine it: bowled with no error on
    /// the pitch they expect. `None` between overs. Changes nothing.
    pub fn preview_delivery(&self, intent: &DeliveryIntent) -> Option<DeliveryPreview> {
        let over = self.over?;
        let inn = self.current()?;
        Some(preview_delivery(&PlanInput {
            rules: &self.setup.rules,
            bowler: self.setup.teams[inn.bowling].player(inn.bowler?),
            striker: self.setup.teams[inn.batting].player(inn.striker),
            intent,
            pitch: &self.pitch,
            weather: &self.setup.weather,
            ball: &self.ball,
            striker_end: over.striker_end,
            fatigue: over.fatigue,
            bouncers_left: self
                .setup
                .rules
                .bouncers_per_over
                .saturating_sub(inn.over_bouncers),
        }))
    }

    /// AI batting intent and running appetite for the next ball.
    pub fn ai_batting(&self) -> (BattingIntent, f64) {
        let inn = self.current().expect("innings in progress");
        let spin = inn
            .bowler
            .and_then(|b| self.setup.teams[inn.bowling].player(b).bowling.as_ref())
            .is_some_and(|b| b.style.is_spin());
        let lively = self.conditions_read().liveliness_index(spin);
        let bi = batting_intent(
            &self.setup.rules,
            &Situation::from(&self.setup.rules, inn),
            inn.batter(inn.striker).balls,
            lively,
        );
        (bi, bi.aggression)
    }

    // ── Transitions ──────────────────────────────────────────────────────

    /// The toss winner elects to bat (`true`) or bowl first.
    pub fn elect(&mut self, bat_first: bool) -> Result<(), String> {
        if self.batting_first.is_some() {
            return Err("the toss has already been decided".into());
        }
        let batting = if bat_first {
            self.toss_winner
        } else {
            1 - self.toss_winner
        };
        self.batting_first = Some(batting);
        if !self.picks_sheets() {
            self.start_innings(batting, None);
        }
        Ok(())
    }

    fn start_innings(&mut self, batting: usize, target: Option<u32>) {
        let order = self.setup.teams[batting]
            .players
            .iter()
            .map(|p| p.id)
            .collect();
        self.innings.push(Innings::new(
            batting,
            1 - batting,
            order,
            target,
            &self.setup.rules,
        ));
        self.ball = BallCondition::new_white();
        self.spells.clear();
        self.zones.clear();
        self.seq = 0;
        self.over = None;
        self.over_undo = None;
        self.over_barred.clear();
    }

    pub fn start_over(&mut self, bowler: PlayerId) -> Result<(), String> {
        if self.next() != Next::Bowler {
            return Err("not waiting for a bowler".into());
        }
        if !self.eligible_bowlers().contains(&bowler) {
            return Err(format!("player {bowler} cannot bowl the next over"));
        }
        let idx = self.current_index();
        let over = self.innings[idx].over_index();
        // Finishing an interrupted over: the captain cannot take it back.
        let resuming = self.innings[idx].over_interrupted();
        self.over_undo = (!resuming).then(|| OverUndo {
            bowler,
            spell: self.spells.get(&bowler).cloned(),
            new_card: self.innings[idx].bowler_card(bowler).is_none(),
        });
        let spell = self.spells.entry(bowler).or_default();
        spell.current = if spell.last_over.is_some_and(|l| l + 2 == over) {
            spell.current + 1
        } else {
            1
        };
        spell.last_over = Some(over);
        if resuming {
            self.innings[idx].resume_over(bowler);
        } else {
            self.innings[idx].start_over(bowler);
        }
        let team = &self.setup.teams[self.innings[idx].bowling];
        let profile = team
            .player(bowler)
            .bowling
            .clone()
            .expect("eligible bowlers can bowl");
        let key: &[u64] = if resuming {
            &[idx as u64, over as u64, 0x5248, bowler as u64]
        } else {
            &[idx as u64, over as u64, 0x5248]
        };
        let rhythm = Rhythm::draw(&profile, &mut self.seed.rng(Stream::Execution, key));
        let stamina = profile.skills.stamina;
        let spell_overs = spell_overs(&self.spells, bowler) as f64;
        let total = self.innings[idx].overs_bowled_by(bowler) as f64;
        let fatigue = clamp(
            (0.06 * (spell_overs - 1.0).max(0.0) + 0.02 * total) * (1.3 - n(stamina)),
            0.0,
            0.6,
        );
        self.over = Some(OverState {
            rhythm,
            fatigue,
            striker_end: self.striker_end(),
        });
        Ok(())
    }

    /// Has an over started without a delivery yet (wides and no-balls count)?
    /// Until then the captain may still hand the over to someone else.
    pub fn can_change_bowler(&self) -> bool {
        self.over.is_some() && self.over_undo.is_some()
    }

    /// Bowlers who could take the over instead of the one who has the ball,
    /// while [`Match::can_change_bowler`] holds.
    pub fn replacement_bowlers(&self) -> Vec<PlayerId> {
        match (&self.over_undo, self.current()) {
            (Some(undo), Some(_)) if self.over.is_some() => self
                .eligible_bowlers()
                .into_iter()
                .filter(|&id| id != undo.bowler)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Give the over that has not yet had a delivery to another bowler.
    pub fn change_bowler(&mut self, bowler: PlayerId) -> Result<(), String> {
        if !self.can_change_bowler() {
            return Err("the over has started".into());
        }
        if !self.replacement_bowlers().contains(&bowler) {
            return Err(format!("player {bowler} cannot take this over"));
        }
        let undo = self.over_undo.take().expect("checked above");
        match undo.spell {
            Some(spell) => self.spells.insert(undo.bowler, spell),
            None => self.spells.remove(&undo.bowler),
        };
        let idx = self.current_index();
        self.innings[idx].undo_start_over(undo.bowler, undo.new_card);
        self.over = None;
        self.start_over(bowler)
    }

    /// Send in someone other than the next batter in the order, before they face a ball.
    pub fn swap_incoming(&mut self, batter: PlayerId) -> Result<PlayerId, String> {
        let idx = self
            .innings
            .len()
            .checked_sub(1)
            .ok_or("no innings in progress")?;
        self.innings[idx].replace_incoming(batter)
    }

    /// Bowl one ball with the given orders.
    pub fn deliver(
        &mut self,
        field: FieldSetting,
        intent: DeliveryIntent,
        batting: BattingIntent,
        running: f64,
    ) -> Resolved {
        let over = self.over.expect("deliver() needs an over in progress");
        self.over_undo = None;
        let idx = self.current_index();
        self.seq += 1;
        let orders = DeliveryOrders {
            field,
            intent,
            batting,
            running,
        };
        let recent = self.recent_balls();
        let conditions = self.conditions_read();
        let outcome = {
            let inn = &self.innings[idx];
            let ctx = DeliveryContext {
                rules: &self.setup.rules,
                seed: self.seed,
                innings_index: idx,
                seq: self.seq,
                inn,
                batting: &self.setup.teams[inn.batting],
                bowling: &self.setup.teams[inn.bowling],
                ground: &self.setup.ground,
                pitch: &self.pitch,
                weather: &self.setup.weather,
                ball: &self.ball,
                striker_end: over.striker_end,
                rhythm: over.rhythm,
                fatigue: over.fatigue,
                explore: self.setup.batting_policy == BattingPolicy::Explore,
                orders: &orders,
                recent: &recent,
                conditions: &conditions,
            };
            resolve_delivery(&ctx)
        };
        let mut rec = outcome.record;
        if let (Some(h), true) = (&rec.hit, rec.adjudication.batter_runs > 0) {
            self.zones.entry(rec.striker).or_default()[sector_of(h.region_angle)] +=
                rec.adjudication.batter_runs as f64;
        }
        let applied =
            self.innings[idx].apply(&self.setup.rules, &rec.adjudication, outcome.run_out_end);
        let inn = &self.innings[idx];
        rec.score_after = (inn.runs, inn.wickets, inn.legal_balls);

        for (p, vn) in &outcome.wear.pitch_impacts {
            self.pitch.record_impact(*p, over.striker_end, *vn);
        }
        self.pitch
            .record_footmarks(outcome.wear.footmark_side, over.striker_end);
        // Dew settles as the evening goes on: more in the second innings.
        let dew = self.setup.weather.dew * if idx == 0 { 0.4 } else { 1.0 };
        self.ball.after_delivery(
            rec.adjudication.legal,
            self.pitch.profile.abrasiveness,
            outcome.wear.outfield_contacts,
            dew,
        );
        let bytes = serde_json::to_vec(&rec).expect("records serialise");
        self.digest = bytes
            .iter()
            .fold(self.digest ^ 0xCBF2_9CE4_8422_2325, |h, b| {
                (h ^ *b as u64).wrapping_mul(0x0100_0000_01B3)
            });
        self.records.push(rec.clone());

        if applied.over_complete || applied.innings_complete {
            self.over = None;
            self.over_barred.clear();
        }
        let mut match_complete = false;
        if applied.innings_complete {
            match format::next_innings(&self.setup.rules, &self.innings) {
                Some((batting, target)) => self.start_innings(batting, target),
                None => {
                    self.result = Some(format::result(&self.setup.rules, &self.innings));
                    match_complete = true;
                }
            }
        }
        Resolved {
            record: rec,
            timeline: outcome.timeline,
            tracking: outcome.tracking,
            new_batter: if applied.innings_complete {
                None
            } else {
                applied.new_batter
            },
            over_complete: applied.over_complete,
            innings_complete: applied.innings_complete,
            match_complete,
        }
    }

    // ── Team sheets and substitutes ──────────────────────────────────────

    /// Do the sides name their XI after the toss?
    fn picks_sheets(&self) -> bool {
        self.setup.squads.is_some() && self.setup.rules.squad.team_sheet == SheetTiming::AfterToss
    }

    /// Check one side's sheet without applying it.
    pub fn check_sheet(&self, team: usize, sheet: &TeamSheet) -> Result<(), String> {
        let squads = self.setup.squads.as_ref().ok_or("this match has no team sheets")?;
        squads[team]
            .build_sheet(team as u32, &self.setup.rules, sheet)
            .map(|_| ())
    }

    /// Both sides' sheets, revealed together; the first innings starts.
    pub fn submit_sheets(&mut self, sheets: [TeamSheet; 2]) -> Result<(), String> {
        if self.next() != Next::TeamSheets {
            return Err("not waiting for team sheets".into());
        }
        let squads = self.setup.squads.as_ref().expect("sheets are picked from squads");
        let teams = [
            squads[0].build_sheet(0, &self.setup.rules, &sheets[0])?,
            squads[1].build_sheet(1, &self.setup.rules, &sheets[1])?,
        ];
        self.setup.teams = teams;
        self.sheets = Some(sheets);
        let batting = self.batting_first.expect("toss decided");
        self.start_innings(batting, None);
        Ok(())
    }

    /// The sheet the AI names for `team`, knowing whether it bats first.
    pub fn ai_team_sheet(&self, team: usize) -> TeamSheet {
        let bat_first = self.batting_first == Some(team);
        selection::team_sheet(&self.setup.rules, &self.setup.teams[team], bat_first)
    }

    /// Overseas players in `team`'s XI as named on its sheet.
    fn sheet_overseas(&self, team: usize) -> usize {
        let t = &self.setup.teams[team];
        match &self.sheets {
            Some(sheets) => sheets[team]
                .players
                .iter()
                .filter(|&&id| t.player(id).overseas)
                .count(),
            None => t.overseas_playing(),
        }
    }

    /// May this named substitute come on, given the overseas limit?
    pub fn substitute_allowed(&self, team: usize, player: PlayerId) -> bool {
        let t = &self.setup.teams[team];
        t.substitutes.contains(&player)
            && selection::may_come_on(&self.setup.rules, self.sheet_overseas(team), t.player(player))
    }

    /// When `team` may bring on a substitute now, if at all.
    pub fn substitution_window(&self, team: usize) -> Option<SubstitutionWindow> {
        let ip = self.setup.rules.impact_player()?;
        let used = self.substitutions.iter().filter(|s| s.team == team).count();
        if used >= ip.per_team as usize || self.setup.teams[team].substitutes.is_empty() {
            return None;
        }
        let inn = self.current()?;
        let idx = self.current_index();
        let last = self.records.last().filter(|r| r.innings == idx);
        let fresh_over =
            (self.over.is_none() && !inn.over_interrupted()) || self.over_undo.is_some();
        match last {
            None => Some(SubstitutionWindow::InningsStart),
            Some(_) if fresh_over => Some(SubstitutionWindow::OverEnd),
            Some(r) if r.adjudication.wicket.is_some() => Some(SubstitutionWindow::Wicket),
            Some(_) => None,
        }
    }

    /// Bring on a named substitute in place of a player in the XI, who takes
    /// no further part. A bowler replaced mid-over leaves the over to be
    /// finished by someone else, but not by the substitute.
    pub fn substitute(
        &mut self,
        team: usize,
        req: &SubstitutionRequest,
    ) -> Result<Substitution, String> {
        let window = self.substitution_window(team).ok_or(
            "a substitute can come on only before an innings, between overs or after a wicket",
        )?;
        let rules = &self.setup.rules;
        let idx = self.current_index();
        let t = &self.setup.teams[team];
        if !t.substitutes.contains(&req.player_in) {
            return Err(format!("player {} is not a named substitute", req.player_in));
        }
        if !t.is_playing(req.out) {
            return Err(format!("player {} is not playing", req.out));
        }
        let (out, player_in) = (t.player(req.out), t.player(req.player_in));
        if !selection::may_come_on(rules, self.sheet_overseas(team), player_in) {
            return Err(format!(
                "{} named {} overseas players in the XI, so {} cannot come on",
                t.name,
                self.sheet_overseas(team),
                player_in.name
            ));
        }
        if out.id == t.keeper && !player_in.is_keeper() {
            return Err("the wicketkeeper can only be replaced by a wicketkeeper".into());
        }
        let captain = match (out.id == t.captain, req.captain) {
            (true, None) => return Err(format!("{} is captain: name a new captain", out.name)),
            (true, Some(c)) if c == out.id || !t.is_playing(c) => {
                return Err(format!("player {c} cannot captain: they are not playing"))
            }
            (true, Some(c)) => c,
            (false, Some(c)) if c != t.captain => {
                return Err("the captain can change only when the captain leaves".into())
            }
            (false, _) => t.captain,
        };
        let inn = &self.innings[idx];
        let batting = inn.batting == team;
        if batting
            && [inn.striker, inn.non_striker].contains(&out.id)
            && window != SubstitutionWindow::InningsStart
            && inn.incoming() != Some(out.id)
        {
            return Err(format!("{} is batting", out.name));
        }
        let bowling_now = !batting && inn.bowler == Some(out.id);
        let mid_over = bowling_now && self.over_undo.is_none();
        // The fielding side must still be able to bowl its overs.
        if !batting {
            let mut side = t.clone();
            side.replace(out.id, player_in.id);
            let mut after = inn.clone();
            if bowling_now {
                after.interrupt_over();
            }
            let barred: &[PlayerId] = if mid_over { &[req.player_in] } else { &[] };
            if eligible_bowlers(rules, &after, &side, barred).is_empty() {
                return Err(format!(
                    "without {} nobody could bowl the next over",
                    out.name
                ));
            }
        }
        if batting {
            self.innings[idx].substitute(req.out, req.player_in, req.bat_at)?;
        }
        if bowling_now && mid_over {
            self.innings[idx].interrupt_over();
            self.over = None;
            self.over_barred = vec![req.player_in];
        } else if bowling_now {
            // The over had not started: take back its start, as a bowling change does.
            let undo = self.over_undo.take().expect("over not started");
            match undo.spell {
                Some(spell) => self.spells.insert(undo.bowler, spell),
                None => self.spells.remove(&undo.bowler),
            };
            self.innings[idx].undo_start_over(undo.bowler, undo.new_card);
            self.over = None;
        }
        let t = &mut self.setup.teams[team];
        t.replace(req.out, req.player_in);
        t.captain = captain;
        if req.out == t.keeper {
            t.keeper = req.player_in;
        }
        let sub = Substitution {
            team,
            out: req.out,
            player_in: req.player_in,
            innings: idx,
            legal_balls: self.innings[idx].legal_balls,
            window,
            over_interrupted: bowling_now && mid_over,
        };
        self.substitutions.push(sub.clone());
        Ok(sub)
    }

    /// The substitution the AI would make for `team` now, if any.
    pub fn ai_substitution(&self, team: usize) -> Option<SubstitutionRequest> {
        let window = self.substitution_window(team)?;
        let inn = self.current()?;
        selection::impact_player(
            &self.setup.rules,
            team,
            self.current_index(),
            window,
            &self.setup.teams[team],
            inn,
            self.sheet_overseas(team),
        )
    }

    /// Make the AI's substitutions for these sides, in order.
    pub fn ai_substitutions(&mut self, teams: &[usize]) -> Vec<Substitution> {
        let mut made = Vec::new();
        for &team in teams {
            if let Some(req) = self.ai_substitution(team) {
                made.push(self.substitute(team, &req).expect("AI substitutions are legal"));
            }
        }
        made
    }

    /// Play the rest of the match with the AI making every decision.
    pub fn play(&mut self) -> MatchResult {
        loop {
            match self.next() {
                Next::Toss => {
                    let choice = self.ai_toss_choice();
                    self.elect(choice).expect("toss pending");
                }
                Next::TeamSheets => {
                    let sheets = [self.ai_team_sheet(0), self.ai_team_sheet(1)];
                    self.submit_sheets(sheets).expect("AI sheets are valid");
                }
                Next::Bowler => {
                    self.ai_substitutions(&[0, 1]);
                    if self.next() != Next::Bowler {
                        continue;
                    }
                    let b = self.ai_bowler();
                    self.start_over(b).expect("AI picks an eligible bowler");
                }
                Next::Delivery => {
                    self.ai_substitutions(&[0, 1]);
                    if self.next() != Next::Delivery {
                        continue;
                    }
                    let (bi, running) = self.ai_batting();
                    self.deliver(self.ai_field(), self.ai_delivery(), bi, running);
                }
                Next::Complete => return self.result.clone().expect("complete"),
            }
        }
    }
}

fn spell_overs(spells: &BTreeMap<PlayerId, Spell>, id: PlayerId) -> u32 {
    spells.get(&id).map(|s| s.current).unwrap_or(0)
}
