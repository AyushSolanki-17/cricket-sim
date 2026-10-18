//! Match orchestration: toss, innings, overs, bowler workload, and applying
//! each resolved delivery to the authoritative state.

pub mod delivery;

use crate::ball::BallCondition;
use crate::content::Team;
use crate::delivery::execution::Rhythm;
use crate::environment::Weather;
use crate::events::DeliveryRecord;
use crate::geometry::End;
use crate::ground::Ground;
use crate::math::clamp;
use crate::pitch::{PitchProfile, PitchSurface};
use crate::players::{n, PlayerId};
use crate::rng::{hash_key, MatchSeed, Stream};
use crate::rules::state::Innings;
use crate::rules::Ruleset;
use crate::tactics::choose_bowler;
use delivery::{resolve_delivery, DeliveryContext};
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchSetup {
    pub seed: u64,
    pub rules: Ruleset,
    pub teams: [Team; 2],
    pub ground: Ground,
    pub pitch: PitchProfile,
    pub weather: Weather,
    #[serde(default)]
    pub batting_policy: BattingPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchResult {
    Won { winner: usize, margin: String },
    Tie,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Spell {
    /// Overs in the current spell.
    current: u32,
    last_over: Option<u32>,
}

pub struct Match {
    pub setup: MatchSetup,
    seed: MatchSeed,
    pub pitch: PitchSurface,
    pub ball: BallCondition,
    pub innings: Vec<Innings>,
    pub records: Vec<DeliveryRecord>,
    pub toss_winner: usize,
    pub batting_first: usize,
    pub result: Option<MatchResult>,
    spells: BTreeMap<PlayerId, Spell>,
    zones: BTreeMap<PlayerId, crate::tactics::ScoringZones>,
}

impl Match {
    pub fn new(setup: MatchSetup) -> Result<Match, String> {
        setup.ground.validate()?;
        let seed = MatchSeed(setup.seed);
        let mut toss = seed.rng(Stream::Toss, &[]);
        let toss_winner = toss.below(2);
        // Under lights with dew about, captains usually prefer to chase.
        let bat_first = if toss.chance(0.3 - 0.2 * setup.weather.dew) { toss_winner } else { 1 - toss_winner };
        let pitch = PitchSurface::new(setup.pitch.clone(), hash_key(setup.seed, &[0x5049_5443]));
        Ok(Match {
            setup,
            seed,
            pitch,
            ball: BallCondition::new_white(),
            innings: Vec::new(),
            records: Vec::new(),
            toss_winner,
            batting_first: bat_first,
            result: None,
            spells: BTreeMap::new(),
            zones: BTreeMap::new(),
        })
    }

    pub fn play(&mut self) -> MatchResult {
        self.play_innings(None);
        let target = self.innings[0].runs + 1;
        self.play_innings(Some(target));
        let (a, b) = (&self.innings[0], &self.innings[1]);
        let result = if b.runs >= target {
            let wkts = 10 - b.wickets;
            let balls = b.balls_remaining(&self.setup.rules);
            MatchResult::Won { winner: b.batting, margin: format!("{wkts} wicket{} ({balls} balls left)", if wkts == 1 { "" } else { "s" }) }
        } else if b.runs + 1 == target {
            MatchResult::Tie
        } else {
            let runs = a.runs - b.runs;
            MatchResult::Won { winner: a.batting, margin: format!("{runs} run{}", if runs == 1 { "" } else { "s" }) }
        };
        self.result = Some(result.clone());
        result
    }

    fn play_innings(&mut self, target: Option<u32>) {
        let idx = self.innings.len();
        let batting = if idx == 0 { self.batting_first } else { 1 - self.batting_first };
        let order = self.setup.teams[batting].players.iter().map(|p| p.id).collect();
        self.innings.push(Innings::new(batting, 1 - batting, order, target));
        self.ball = BallCondition::new_white();
        self.spells.clear();
        self.zones.clear();
        let mut seq = 0u32;
        while !self.innings[idx].complete {
            self.play_over(idx, &mut seq);
        }
    }

    fn fatigue(&self, id: PlayerId, idx: usize) -> f64 {
        let team = &self.setup.teams[self.innings[idx].bowling];
        let stamina = team.player(id).bowling.as_ref().map(|b| b.skills.stamina).unwrap_or(50.0);
        let spell = self.spells.get(&id).map(|s| s.current).unwrap_or(0) as f64;
        let total = self.innings[idx].overs_bowled_by(id) as f64;
        clamp((0.06 * (spell - 1.0).max(0.0) + 0.02 * total) * (1.3 - n(stamina)), 0.0, 0.6)
    }

    fn play_over(&mut self, idx: usize, seq: &mut u32) {
        let rules = &self.setup.rules;
        let inn = &self.innings[idx];
        let over = inn.over_index();
        let batting = &self.setup.teams[inn.batting];
        let bowling = &self.setup.teams[inn.bowling];
        let striker = batting.player(inn.striker);
        let mut trng = self.seed.rng(Stream::Tactics, &[idx as u64, over as u64, 0]);
        let bowler = choose_bowler(rules, inn, bowling, striker, &mut trng);
        let spell = self.spells.entry(bowler).or_default();
        spell.current = if spell.last_over.is_some_and(|l| l + 2 == over) { spell.current + 1 } else { 1 };
        spell.last_over = Some(over);
        self.innings[idx].start_over(bowler);
        let profile = bowling.player(bowler).bowling.clone().expect("bowler");
        let rhythm = Rhythm::draw(&profile, &mut self.seed.rng(Stream::Execution, &[idx as u64, over as u64, 0x5248]));
        let fatigue = self.fatigue(bowler, idx);
        // First over of each innings is bowled from end B, so the striker is at end A.
        let striker_end = if over.is_multiple_of(2) { End::A } else { End::B };

        loop {
            *seq += 1;
            let outcome = {
                let ctx = DeliveryContext {
                    rules: &self.setup.rules,
                    seed: self.seed,
                    innings_index: idx,
                    seq: *seq,
                    inn: &self.innings[idx],
                    batting: &self.setup.teams[self.innings[idx].batting],
                    bowling: &self.setup.teams[self.innings[idx].bowling],
                    ground: &self.setup.ground,
                    pitch: &self.pitch,
                    weather: &self.setup.weather,
                    ball: &self.ball,
                    striker_end,
                    rhythm,
                    fatigue,
                    explore: self.setup.batting_policy == BattingPolicy::Explore,
                    zones: self.zones.get(&self.innings[idx].striker).copied().unwrap_or_default(),
                };
                resolve_delivery(&ctx)
            };
            let mut rec = outcome.record;
            if let (Some(h), true) = (&rec.hit, rec.adjudication.batter_runs > 0) {
                self.zones.entry(rec.striker).or_default()[crate::tactics::sector_of(h.region_angle)] += rec.adjudication.batter_runs as f64;
            }
            let applied = self.innings[idx].apply(&self.setup.rules, &rec.adjudication, outcome.run_out_end);
            let inn = &self.innings[idx];
            rec.score_after = (inn.runs, inn.wickets, inn.legal_balls);

            for (p, vn) in &outcome.wear.pitch_impacts {
                self.pitch.record_impact(*p, striker_end, *vn);
            }
            self.pitch.record_footmarks(outcome.wear.footmark_side, striker_end);
            // Dew settles as the evening goes on: more in the second innings.
            let dew = self.setup.weather.dew * if idx == 0 { 0.4 } else { 1.0 };
            self.ball.after_delivery(rec.adjudication.legal, self.pitch.profile.abrasiveness, outcome.wear.outfield_contacts, dew);
            self.records.push(rec);
            if applied.over_complete || applied.innings_complete {
                break;
            }
        }
    }
}
