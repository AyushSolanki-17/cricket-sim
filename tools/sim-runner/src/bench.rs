//! `bench`: the AI batting against the owner's own bowling.
//!
//! Each fixture in `data/bench/human/` is a match the human won, cut down
//! from a web export. The bench re-plays it under many seeds: the
//! human side bowls the plans and fields it actually used, chosen by bowler
//! and over, and the AI bats as it would today. It reports how the AI's
//! batting fares, beside the same fixtures played AI against AI. This is the
//! number the AI-strength work has to move.

use cts_engine::batting::contact::ContactKind;
use cts_engine::content::TeamSheet;
use cts_engine::events::DeliveryRecord;
use cts_engine::model_fingerprint;
use cts_engine::session::{
    BowlingOrders, Command, Controller, Decision, DeliveryOrder, Event, FieldOrder, MatchConfig,
    MatchSession,
};
use cts_engine::sim::MatchResult;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// A fixture: the original config and what the human did, each bowling
/// order tagged with the over and bowler it was given for (from the export's
/// ball-by-ball records, so it survives model changes that alter the match).
#[derive(Deserialize)]
struct Fixture {
    label: String,
    config: MatchConfig,
    human: usize,
    toss_bat_first: Option<bool>,
    sheet: Option<TeamSheet>,
    plans: Vec<RecordedPlan>,
}

#[derive(Deserialize)]
struct RecordedPlan {
    over: u32,
    bowler: u32,
    orders: BowlingOrders,
}

/// A bowling order the human gave, and where in the match it was given.
struct Plan {
    over: u32,
    bowler: u32,
    spin: bool,
    orders: BowlingOrders,
}

/// What the human did in the original match.
struct HumanPlay {
    toss_bat_first: Option<bool>,
    sheet: Option<TeamSheet>,
    /// The bowler the human chose for each over of their bowling innings.
    bowler_by_over: Vec<Option<u32>>,
    plans: Vec<Plan>,
}

fn is_spin(session: &MatchSession, team: usize, id: u32) -> bool {
    session.state().setup.teams[team]
        .player(id)
        .bowling
        .as_ref()
        .is_some_and(|b| b.style.is_spin())
}

fn human_play(f: &Fixture) -> Result<HumanPlay, String> {
    let session =
        MatchSession::new(f.config.clone()).map_err(|e| format!("invalid config: {e:?}"))?;
    let team = f.human;
    let mut bowler_by_over = vec![None; 20];
    for p in &f.plans {
        if let Some(slot) = bowler_by_over.get_mut(p.over as usize) {
            slot.get_or_insert(p.bowler);
        }
    }
    Ok(HumanPlay {
        toss_bat_first: f.toss_bat_first,
        sheet: f.sheet.clone(),
        bowler_by_over,
        plans: f
            .plans
            .iter()
            .map(|p| Plan {
                over: p.over,
                bowler: p.bowler,
                spin: is_spin(&session, team, p.bowler),
                orders: p.orders.clone(),
            })
            .collect(),
    })
}

/// The human's order for this bowler nearest this over, taking the balls of
/// that over in turn. Falls back to the same kind of bowler, then to none.
fn pick_plan<'a>(
    play: &'a HumanPlay,
    bowler: u32,
    spin: bool,
    over: u32,
    ball: usize,
) -> Option<&'a BowlingOrders> {
    let pick = |pred: &dyn Fn(&Plan) -> bool| -> Option<&'a BowlingOrders> {
        let near = play
            .plans
            .iter()
            .filter(|p| pred(p))
            .map(|p| p.over.abs_diff(over))
            .min()?;
        let at: Vec<&Plan> = play
            .plans
            .iter()
            .filter(|p| pred(p) && p.over.abs_diff(over) == near)
            .collect();
        Some(&at[ball % at.len()].orders)
    };
    pick(&|p| p.bowler == bowler).or_else(|| pick(&|p| p.spin == spin))
}

#[derive(Default, Clone)]
struct Tally {
    innings: u32,
    runs: u32,
    wickets: u32,
    legal: u32,
    ai_wins: u32,
    matches: u32,
    middled: u32,
    middled_runs: u32,
    middled_boundaries: u32,
    to_bowler_or_keeper: u32,
    failed: u32,
    fallbacks: u32,
    /// The human's side batting, with the AI's batting orders.
    other_runs: u32,
    other_innings: u32,
    /// Balls, runs and wickets by "pace|spin shot".
    shots: std::collections::BTreeMap<String, (u32, u32, u32)>,
    /// Wickets by "shot contact → how out".
    outs: std::collections::BTreeMap<String, u32>,
}

impl Tally {
    fn add_innings(&mut self, records: &[&DeliveryRecord], runs: u32, wickets: u32, legal: u32) {
        self.innings += 1;
        self.runs += runs;
        self.wickets += wickets;
        self.legal += legal;
        for r in records {
            let kind = if r.release.speed_kmh < 108.0 {
                "spin"
            } else {
                "pace"
            };
            let e = self
                .shots
                .entry(format!("{kind} {:?}", r.decision.shot))
                .or_default();
            e.0 += 1;
            e.1 += r.adjudication.batter_runs;
            if let Some(w) = &r.adjudication.wicket {
                e.2 += 1;
                *self
                    .outs
                    .entry(format!(
                        "{kind} {:?} {:?} -> {:?} {} dir{:.0}",
                        r.decision.shot,
                        r.contact.kind,
                        w.kind,
                        r.fielding.last().map_or("", |f| f.position.as_str()),
                        (r.contact.direction.unwrap_or(0.0) / 15.0).round() * 15.0
                    ))
                    .or_default() += 1;
            }
            if r.contact.kind != ContactKind::Middle {
                continue;
            }
            self.middled += 1;
            self.middled_runs += r.adjudication.batter_runs;
            self.middled_boundaries += r.adjudication.boundary.is_some() as u32;
            if r.fielding
                .first()
                .is_some_and(|f| f.position == "bowler" || f.position == "wicketkeeper")
            {
                self.to_bowler_or_keeper += 1;
            }
        }
    }

    fn print(&self, name: &str) {
        let i = self.innings.max(1) as f64;
        let m = self.middled.max(1) as f64;
        println!(
            "  {name:<15} AI bats {:>6.1}/{:<4.1} in {:>5.1} balls (other side {:>5.1}) | AI wins {:>3.0}% | middled: {:.2} runs, {:>4.1}% boundaries, {:>4.1}% to bowler/keeper{}",
            self.runs as f64 / i,
            self.wickets as f64 / i,
            self.legal as f64 / i,
            self.other_runs as f64 / self.other_innings.max(1) as f64,
            100.0 * self.ai_wins as f64 / self.matches.max(1) as f64,
            self.middled_runs as f64 / m,
            100.0 * self.middled_boundaries as f64 / m,
            100.0 * self.to_bowler_or_keeper as f64 / m,
            if self.failed + self.fallbacks > 0 {
                format!(" ({} failed, {} balls with no usable human plan)", self.failed, self.fallbacks)
            } else {
                String::new()
            }
        );
    }
}

/// Plays one fixture under `seed`. With `play` the human side bowls its
/// recorded plans; without it both sides are AI.
fn run_one(f: &Fixture, play: Option<&HumanPlay>, seed: u32, t: &mut Tally) -> Result<(), String> {
    let mut config = f.config.clone();
    config.seed = seed;
    let ai_team = 1 - f.human;
    if play.is_none() {
        config.controllers = [Controller::Ai, Controller::Ai];
    }
    let mut session = MatchSession::new(config).map_err(|e| format!("{e:?}"))?;
    let mut records: Vec<DeliveryRecord> = Vec::new();
    let mut ball_in_over = 0usize;
    for _ in 0..20_000 {
        let step = session.step();
        for e in step.events {
            if let Event::Delivery { delivery } = e {
                records.push(delivery.record);
            }
        }
        if step.complete {
            break;
        }
        let Some(play) = play else { continue };
        for decision in step.waiting {
            let team = decision.team();
            let command = match &decision {
                Decision::Toss { .. } => Command::Toss {
                    team,
                    bat_first: play.toss_bat_first.unwrap_or(false),
                },
                Decision::TeamSheet { recommended, .. } => match &play.sheet {
                    Some(sheet)
                        if session
                            .submit(Command::TeamSheet {
                                team,
                                sheet: sheet.clone(),
                            })
                            .is_ok() =>
                    {
                        continue
                    }
                    _ => Command::TeamSheet {
                        team,
                        sheet: recommended.clone(),
                    },
                },
                Decision::ChooseBowler {
                    eligible,
                    recommended,
                    ..
                } => {
                    let over = session.state().current().map_or(0, |i| i.over_index()) as usize;
                    let wanted = play.bowler_by_over.get(over).copied().flatten();
                    let bowler = wanted
                        .filter(|w| eligible.iter().any(|e| e.player == *w))
                        .unwrap_or(*recommended);
                    ball_in_over = 0;
                    Command::ChooseBowler { team, bowler }
                }
                Decision::ChooseBatter { incoming, .. } => Command::ChooseBatter {
                    team,
                    batter: *incoming,
                },
                Decision::Bat { recommended, .. } => Command::Bat {
                    team,
                    orders: recommended.clone(),
                },
                Decision::Bowl {
                    bowler,
                    recommended,
                    ..
                } => {
                    let over = session.state().current().map_or(0, |i| i.over_index());
                    let spin = is_spin(&session, team, *bowler);
                    let ball = ball_in_over;
                    ball_in_over += 1;
                    match pick_plan(play, *bowler, spin, over, ball) {
                        Some(orders) => {
                            let tries = [
                                orders.clone(),
                                BowlingOrders {
                                    field: recommended.field.clone(),
                                    delivery: orders.delivery.clone(),
                                },
                            ];
                            if tries.iter().any(|o| {
                                session
                                    .submit(Command::Bowl {
                                        team,
                                        orders: o.clone(),
                                    })
                                    .is_ok()
                            }) {
                                continue;
                            }
                            t.fallbacks += 1;
                            Command::Bowl {
                                team,
                                orders: BowlingOrders {
                                    field: FieldOrder::Auto,
                                    delivery: DeliveryOrder::Auto,
                                },
                            }
                        }
                        None => Command::Bowl {
                            team,
                            orders: recommended.clone(),
                        },
                    }
                }
            };
            session
                .submit(command)
                .map_err(|e| format!("bench command rejected: {e:?}"))?;
        }
    }
    if !session.is_complete() {
        return Err("match did not finish".into());
    }
    let m = session.state();
    for (i, inn) in m.innings.iter().enumerate() {
        if inn.batting != ai_team {
            t.other_runs += inn.runs;
            t.other_innings += 1;
            continue;
        }
        let recs: Vec<&DeliveryRecord> = records.iter().filter(|r| r.innings == i).collect();
        t.add_innings(&recs, inn.runs, inn.wickets, inn.legal_balls);
    }
    t.matches += 1;
    if matches!(m.result, Some(MatchResult::Won { winner, .. }) if winner == ai_team) {
        t.ai_wins += 1;
    }
    Ok(())
}

fn fixtures(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    Ok(files)
}

pub fn bench(dir: &Path, n: u32, seed: u64, verbose: bool) -> Result<(), String> {
    println!(
        "bench: AI batting v the human's recorded bowling plans, {n} seeds per fixture (engine {})",
        model_fingerprint()
    );
    let (mut human_all, mut ai_all) = (Tally::default(), Tally::default());
    for path in fixtures(dir)? {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let f: Fixture =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let play = human_play(&f).map_err(|e| format!("{}: {e}", f.label))?;
        let (mut h, mut a) = (Tally::default(), Tally::default());
        for k in 0..n {
            let s = (seed as u32).wrapping_mul(7919).wrapping_add(k);
            if run_one(&f, Some(&play), s, &mut h).is_err() {
                h.failed += 1;
            }
            if run_one(&f, None, s, &mut a).is_err() {
                a.failed += 1;
            }
        }
        println!("{} ({} human plans)", f.label, play.plans.len());
        h.print("v human plans");
        a.print("v AI captain");
        for (all, one) in [(&mut human_all, &h), (&mut ai_all, &a)] {
            all.innings += one.innings;
            all.runs += one.runs;
            all.wickets += one.wickets;
            all.legal += one.legal;
            all.ai_wins += one.ai_wins;
            all.matches += one.matches;
            all.middled += one.middled;
            all.middled_runs += one.middled_runs;
            all.middled_boundaries += one.middled_boundaries;
            all.to_bowler_or_keeper += one.to_bowler_or_keeper;
            all.failed += one.failed;
            all.fallbacks += one.fallbacks;
            all.other_runs += one.other_runs;
            for (k, v) in &one.shots {
                let e = all.shots.entry(k.clone()).or_default();
                e.0 += v.0;
                e.1 += v.1;
                e.2 += v.2;
            }
            for (k, v) in &one.outs {
                *all.outs.entry(k.clone()).or_default() += v;
            }
            all.other_innings += one.other_innings;
        }
    }
    println!("all fixtures");
    human_all.print("v human plans");
    ai_all.print("v AI captain");
    if verbose {
        for (name, t) in [("v human plans", &human_all), ("v AI captain", &ai_all)] {
            println!("AI batting {name}: shots (balls, runs/ball, outs/ball)");
            let mut shots: Vec<_> = t.shots.iter().collect();
            shots.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
            for (k, v) in shots.iter().take(16) {
                let b = v.0.max(1) as f64;
                println!(
                    "  {k:<24}{:>6} {:>5.2} {:>6.3}",
                    v.0,
                    v.1 as f64 / b,
                    v.2 as f64 / b
                );
            }
            println!("  dismissals:");
            let mut outs: Vec<_> = t.outs.iter().collect();
            outs.sort_by_key(|(_, v)| std::cmp::Reverse(**v));
            for (k, v) in outs.iter().take(16) {
                println!("    {k:<48}{v:>5}");
            }
        }
    }
    Ok(())
}
