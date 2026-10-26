//! Innings state and validated transitions (MASTER_SPEC §6.1, §4.5).
//!
//! Every change to the score goes through [`Innings::apply`], which takes an
//! [`Adjudication`] from the rules engine. Invariants (score never decreases,
//! legal balls advance the over, innings ends only on a terminal condition)
//! are checked in debug builds and by property tests.

use super::{Adjudication, DismissalKind, Extras, Ruleset, Wicket};
use crate::players::PlayerId;
use crate::running::RunEnd;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatterCard {
    pub id: PlayerId,
    pub runs: u32,
    pub balls: u32,
    pub fours: u32,
    pub sixes: u32,
    pub dots: u32,
    pub out: Option<Wicket>,
    pub bowler: Option<PlayerId>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BowlerCard {
    pub id: PlayerId,
    pub legal_balls: u32,
    pub runs: u32,
    pub wickets: u32,
    pub wides: u32,
    pub no_balls: u32,
    pub dots: u32,
    pub maidens: u32,
    pub fours: u32,
    pub sixes: u32,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FallOfWicket {
    pub runs: u32,
    pub wickets: u32,
    pub legal_balls: u32,
    pub batter: PlayerId,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Innings {
    pub batting: usize,
    pub bowling: usize,
    pub order: Vec<PlayerId>,
    pub runs: u32,
    pub wickets: u32,
    pub legal_balls: u32,
    pub extras: Extras,
    pub batters: Vec<BatterCard>,
    pub bowlers: Vec<BowlerCard>,
    pub striker: PlayerId,
    pub non_striker: PlayerId,
    #[serde(skip)]
    next_in: usize,
    pub bowler: Option<PlayerId>,
    pub last_over_bowler: Option<PlayerId>,
    pub over_legal: u32,
    pub over_bouncers: u32,
    #[serde(skip)]
    over_bowler_runs: u32,
    pub free_hit: bool,
    pub target: Option<u32>,
    pub fall: Vec<FallOfWicket>,
    pub partnership_runs: u32,
    pub partnership_balls: u32,
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct ApplyOutcome {
    pub over_complete: bool,
    pub innings_complete: bool,
    pub new_batter: Option<PlayerId>,
}

impl Innings {
    pub fn new(
        batting: usize,
        bowling: usize,
        order: Vec<PlayerId>,
        target: Option<u32>,
    ) -> Innings {
        let card = |id| BatterCard {
            id,
            runs: 0,
            balls: 0,
            fours: 0,
            sixes: 0,
            dots: 0,
            out: None,
            bowler: None,
        };
        Innings {
            batting,
            bowling,
            striker: order[0],
            non_striker: order[1],
            batters: vec![card(order[0]), card(order[1])],
            next_in: 2,
            order,
            runs: 0,
            wickets: 0,
            legal_balls: 0,
            extras: Extras::default(),
            bowlers: Vec::new(),
            bowler: None,
            last_over_bowler: None,
            over_legal: 0,
            over_bouncers: 0,
            over_bowler_runs: 0,
            free_hit: false,
            target,
            fall: Vec::new(),
            partnership_runs: 0,
            partnership_balls: 0,
            complete: false,
        }
    }

    pub fn over_index(&self) -> u32 {
        self.legal_balls / 6
    }

    pub fn overs_str(&self) -> String {
        format!("{}.{}", self.legal_balls / 6, self.legal_balls % 6)
    }

    pub fn batter(&self, id: PlayerId) -> &BatterCard {
        self.batters
            .iter()
            .find(|b| b.id == id)
            .expect("batter has a card")
    }

    fn batter_mut(&mut self, id: PlayerId) -> &mut BatterCard {
        self.batters
            .iter_mut()
            .find(|b| b.id == id)
            .expect("batter has a card")
    }

    pub fn bowler_card(&self, id: PlayerId) -> Option<&BowlerCard> {
        self.bowlers.iter().find(|b| b.id == id)
    }

    fn bowler_mut(&mut self, id: PlayerId) -> &mut BowlerCard {
        if let Some(i) = self.bowlers.iter().position(|b| b.id == id) {
            return &mut self.bowlers[i];
        }
        self.bowlers.push(BowlerCard {
            id,
            legal_balls: 0,
            runs: 0,
            wickets: 0,
            wides: 0,
            no_balls: 0,
            dots: 0,
            maidens: 0,
            fours: 0,
            sixes: 0,
        });
        self.bowlers.last_mut().unwrap()
    }

    pub fn overs_bowled_by(&self, id: PlayerId) -> u32 {
        self.bowler_card(id).map(|b| b.legal_balls / 6).unwrap_or(0)
    }

    pub fn balls_remaining(&self, rules: &Ruleset) -> u32 {
        rules.overs * rules.balls_per_over - self.legal_balls
    }

    pub fn runs_needed(&self) -> Option<u32> {
        self.target.map(|t| t.saturating_sub(self.runs))
    }

    /// Players who have not batted yet, in batting order.
    pub fn yet_to_bat(&self) -> &[PlayerId] {
        &self.order[self.next_in.min(self.order.len())..]
    }

    /// The batter who has just walked in and not yet faced, if any.
    pub fn incoming(&self) -> Option<PlayerId> {
        let last = self.batters.last()?;
        (self.batters.len() > 2 && last.balls == 0 && last.out.is_none()).then_some(last.id)
    }

    /// Send `batter` in instead of the batter who has just walked in.
    /// Returns the batter who goes back to the pavilion.
    pub fn replace_incoming(&mut self, batter: PlayerId) -> Result<PlayerId, String> {
        let old = self
            .incoming()
            .ok_or("no batter is waiting to take guard")?;
        if old == batter {
            return Ok(old);
        }
        let j = self
            .yet_to_bat()
            .iter()
            .position(|&p| p == batter)
            .ok_or(format!(
                "player {batter} has already batted or is not in the side"
            ))?
            + self.next_in;
        self.order.swap(self.next_in - 1, j);
        self.batters.last_mut().unwrap().id = batter;
        for end in [&mut self.striker, &mut self.non_striker] {
            if *end == old {
                *end = batter;
            }
        }
        Ok(old)
    }

    pub fn start_over(&mut self, bowler: PlayerId) {
        self.bowler = Some(bowler);
        self.over_legal = 0;
        self.over_bouncers = 0;
        self.over_bowler_runs = 0;
        self.bowler_mut(bowler);
    }

    /// Take back [`Innings::start_over`] before the over's first delivery,
    /// dropping the bowler's card if starting the over created it.
    pub fn undo_start_over(&mut self, bowler: PlayerId, new_card: bool) {
        self.bowler = None;
        if new_card {
            self.bowlers.retain(|b| b.id != bowler);
        }
    }

    /// Apply an adjudicated delivery. `run_out_end` says at which end a run-out wicket fell.
    pub fn apply(
        &mut self,
        rules: &Ruleset,
        adj: &Adjudication,
        run_out_end: Option<RunEnd>,
    ) -> ApplyOutcome {
        debug_assert!(!self.complete, "delivery applied to a completed innings");
        let before = (self.runs, self.legal_balls, self.wickets);
        let bowler = self.bowler.expect("an over is in progress");
        let striker = self.striker;
        let mut out = ApplyOutcome::default();

        self.runs += adj.total_runs();
        self.extras.add(&adj.extras);
        self.partnership_runs += adj.total_runs();
        if adj.legal {
            self.legal_balls += 1;
            self.over_legal += 1;
            self.partnership_balls += 1;
        }
        if adj.counts_as_bouncer {
            self.over_bouncers += 1;
        }
        self.over_bowler_runs += adj.bowler_runs();

        {
            let b = self.batter_mut(striker);
            if adj.wide.is_none() {
                b.balls += 1;
                if adj.batter_runs == 0 {
                    b.dots += 1;
                }
            }
            b.runs += adj.batter_runs;
            if adj.boundary == Some(4) && adj.batter_runs > 0 {
                b.fours += 1;
            }
            if adj.boundary == Some(6) && adj.batter_runs > 0 {
                b.sixes += 1;
            }
        }
        {
            let bc = self.bowler_mut(bowler);
            bc.runs += adj.bowler_runs();
            bc.wides += (adj.wide.is_some()) as u32;
            bc.no_balls += (adj.no_ball.is_some()) as u32;
            if adj.legal {
                bc.legal_balls += 1;
                if adj.bowler_runs() == 0 {
                    bc.dots += 1;
                }
            }
            if adj.batter_runs > 0 && adj.boundary == Some(4) {
                bc.fours += 1;
            }
            if adj.batter_runs > 0 && adj.boundary == Some(6) {
                bc.sixes += 1;
            }
            if adj.wicket.is_some_and(|w| w.bowler_credited) {
                bc.wickets += 1;
            }
        }

        if adj.swap_strike {
            std::mem::swap(&mut self.striker, &mut self.non_striker);
        }
        self.free_hit = adj.free_hit_next;

        if let Some(w) = adj.wicket {
            self.wickets += 1;
            {
                let b = self.batter_mut(w.batter);
                b.out = Some(w);
                b.bowler = if w.bowler_credited {
                    Some(bowler)
                } else {
                    None
                };
            }
            self.fall.push(FallOfWicket {
                runs: self.runs,
                wickets: self.wickets,
                legal_balls: self.legal_balls,
                batter: w.batter,
            });
            self.partnership_runs = 0;
            self.partnership_balls = 0;
            let survivor = if w.batter == self.striker {
                self.non_striker
            } else {
                self.striker
            };
            if self.wickets < 10 && self.next_in < self.order.len() {
                let newb = self.order[self.next_in];
                self.next_in += 1;
                self.batters.push(BatterCard {
                    id: newb,
                    runs: 0,
                    balls: 0,
                    fours: 0,
                    sixes: 0,
                    dots: 0,
                    out: None,
                    bowler: None,
                });
                out.new_batter = Some(newb);
                // Caught: new batter faces (Law 18.11). Run out: new batter takes the end where the wicket fell.
                let new_on_strike = match w.kind {
                    DismissalKind::RunOut => run_out_end != Some(RunEnd::Bowler),
                    _ => true,
                };
                if new_on_strike {
                    self.striker = newb;
                    self.non_striker = survivor;
                } else {
                    self.striker = survivor;
                    self.non_striker = newb;
                }
            }
        }

        if self.over_legal == rules.balls_per_over {
            out.over_complete = true;
            if self.over_bowler_runs == 0 {
                self.bowler_mut(bowler).maidens += 1;
            }
            std::mem::swap(&mut self.striker, &mut self.non_striker);
            self.last_over_bowler = Some(bowler);
            self.bowler = None;
        }

        let all_out = self.wickets >= 10 || self.next_in > self.order.len();
        let overs_done = self.legal_balls >= rules.overs * rules.balls_per_over;
        let chased = self.target.is_some_and(|t| self.runs >= t);
        if all_out || overs_done || chased {
            self.complete = true;
            out.innings_complete = true;
        }

        debug_assert!(
            self.runs >= before.0 && self.legal_balls >= before.1 && self.wickets >= before.2
        );
        debug_assert!(self.legal_balls - before.1 == adj.legal as u32);
        debug_assert!(self.striker != self.non_striker);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::{adjudicate, DeliveryFacts, DismissalFact};
    use super::*;
    use crate::rng::Rng;

    fn order() -> Vec<PlayerId> {
        (1..=11).collect()
    }

    /// Property test: random legal fact streams never violate the innings invariants.
    #[test]
    fn random_deliveries_keep_invariants() {
        let rules = Ruleset::ipl();
        for seed in 0..300 {
            let mut rng = Rng::from_seed(seed);
            let mut inn = Innings::new(0, 1, order(), if seed % 2 == 0 { Some(160) } else { None });
            let mut over = 0;
            while !inn.complete {
                inn.start_over(100 + over % 5);
                over += 1;
                loop {
                    let mut f = DeliveryFacts {
                        runs_completed: rng.below(4) as u32,
                        bat_contact: rng.chance(0.7),
                        ..Default::default()
                    };
                    if rng.chance(0.05) {
                        f.wide_line = Some(super::super::WideReason::OffSide);
                        f.bat_contact = false;
                    }
                    if rng.chance(0.02) {
                        f.front_foot_no_ball = true;
                    }
                    if rng.chance(0.08) {
                        f.boundary = Some(if rng.chance(0.6) { 4 } else { 6 });
                    }
                    if rng.chance(0.05) {
                        let kind = [
                            DismissalKind::Bowled,
                            DismissalKind::Caught,
                            DismissalKind::RunOut,
                        ][rng.below(3)];
                        let batter = if kind == DismissalKind::RunOut && rng.chance(0.5) {
                            inn.non_striker
                        } else {
                            inn.striker
                        };
                        f.dismissal = Some(DismissalFact {
                            kind,
                            batter,
                            fielder: None,
                        });
                    }
                    let runs_before = inn.runs;
                    let adj = adjudicate(&rules, &f, inn.free_hit, inn.over_bouncers);
                    let end = if rng.chance(0.5) {
                        RunEnd::Keeper
                    } else {
                        RunEnd::Bowler
                    };
                    let o = inn.apply(&rules, &adj, Some(end));
                    assert!(inn.runs >= runs_before);
                    assert!(inn.wickets <= 10);
                    assert!(inn.legal_balls <= 120);
                    assert_ne!(inn.striker, inn.non_striker);
                    if o.over_complete || o.innings_complete {
                        break;
                    }
                }
            }
            let card_runs: u32 =
                inn.batters.iter().map(|b| b.runs).sum::<u32>() + inn.extras.total();
            assert_eq!(card_runs, inn.runs, "scorecard must add up");
            let bowler_runs: u32 = inn.bowlers.iter().map(|b| b.runs).sum();
            assert_eq!(
                bowler_runs + inn.extras.byes + inn.extras.leg_byes,
                inn.runs
            );
        }
    }
}
