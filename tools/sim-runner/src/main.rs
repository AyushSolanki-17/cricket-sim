//! Headless runner: play one match with commentary, or run a batch and print
//! the aggregate statistics used to calibrate the engine.
//!
//! ```text
//! cargo run --release -p sim-runner -- play  [--seed N] [--pitch flat|turner|green|bouncy] [--ground chinnaswamy|wankhede|chepauk] [--rules ipl|t20i] [--quiet] [--json FILE]
//! cargo run --release -p sim-runner -- batch [--n 200] [--seed N] [--pitch ...] [--ground ...] [--rules ...] [--fixed-xi] [--short-ball]
//! cargo run --release -p sim-runner -- learn [--n 5000] [--seed N]
//! cargo run --release -p sim-runner -- ingest [--dir exports/archive] [--json FILE]
//! cargo run --release -p sim-runner -- bench [--n 20] [--seed N] [--dir data/bench/human]
//! ```

use cts_engine::batting::contact::ContactKind;
use cts_engine::batting::Shot;
use cts_engine::commentary::{dismissal_mode, line_for};
use cts_engine::content::TeamSpec;
use cts_engine::delivery::DeliveryIntent;
use cts_engine::delivery::LengthBand;
use cts_engine::environment::Weather;
use cts_engine::ground::{Ground, GroundSpec};
use cts_engine::pitch::PitchProfile;
use cts_engine::rng::Rng;
use cts_engine::rules::{presets, SheetTiming};
use cts_engine::scorecard::innings_card;
use cts_engine::sim::{Match, MatchResult, MatchSetup, Next};
use cts_engine::tactics::Phase;
use cts_engine::tracking::{
    deviation_degrees, standard_swing_degrees, swing_curvature, swing_degrees, STANDARD_FLIGHT,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

mod bench;
mod ingest;

struct Args {
    cmd: String,
    seed: u64,
    n: u32,
    pitch: String,
    ground: String,
    /// Ruleset preset key (`ipl`, `t20i`).
    rules: String,
    /// Keep the configured XIs: no team sheets and no Impact Player.
    fixed_xi: bool,
    quiet: bool,
    explore: bool,
    /// `batch`: the chasing side's pace bowlers bowl every ball short (10 m)
    /// at middle stump at full effort, the plan that beat the AI in play.
    short_ball: bool,
    json: Option<PathBuf>,
    data: PathBuf,
    /// Archive files for `ingest`, as written by `pnpm archive:fetch`.
    dir: PathBuf,
    /// Human-play fixtures for `bench`.
    bench_dir: PathBuf,
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        cmd: it.next().unwrap_or_else(|| "play".into()),
        seed: 1,
        n: 200,
        pitch: "flat".into(),
        ground: "chinnaswamy".into(),
        rules: "ipl".into(),
        fixed_xi: false,
        quiet: false,
        explore: false,
        short_ball: false,
        json: None,
        data: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../exports/archive"),
        bench_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/bench/human"),
    };
    while let Some(flag) = it.next() {
        let mut val = || it.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--seed" => a.seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--n" => a.n = val()?.parse().map_err(|e| format!("--n: {e}"))?,
            "--pitch" => a.pitch = val()?,
            "--ground" => a.ground = val()?,
            "--rules" => a.rules = val()?,
            "--json" => a.json = Some(PathBuf::from(val()?)),
            "--data" => a.data = PathBuf::from(val()?),
            "--dir" => {
                a.dir = PathBuf::from(val()?);
                a.bench_dir = a.dir.clone();
            }
            "--quiet" => a.quiet = true,
            "--fixed-xi" => a.fixed_xi = true,
            "--explore" => a.explore = true,
            "--short-ball" => a.short_ball = true,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(a)
}

fn load<T: serde::de::DeserializeOwned>(path: PathBuf) -> Result<T, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn setup(a: &Args, seed: u64) -> Result<MatchSetup, String> {
    let t1: TeamSpec = load(a.data.join("teams/rcb.json"))?;
    let t2: TeamSpec = load(a.data.join("teams/mi.json"))?;
    let gfile = match a.ground.as_str() {
        g @ ("chinnaswamy" | "wankhede" | "chepauk") => g,
        g => return Err(format!("unknown ground {g}")),
    };
    let gspec: GroundSpec = load(a.data.join(format!("grounds/{gfile}.json")))?;
    let pitch = PitchProfile::by_key(&a.pitch).ok_or(format!("unknown pitch {}", a.pitch))?;
    // Presets that are not playable in the game can still be simulated here.
    let mut rules = presets::by_key(&a.rules).ok_or(format!("unknown rules {}", a.rules))?;
    if a.fixed_xi {
        rules.squad.team_sheet = SheetTiming::BeforeToss;
        rules.squad.substitutes = 0;
        rules.squad.impact_player = None;
    }
    MatchSetup::new(
        seed,
        rules,
        [t1, t2],
        Ground::from_spec(&gspec),
        pitch,
        Weather::default(),
    )
}

/// Plays a match like [`Match::play`], except that `bowl` picks every
/// delivery (it may start from `m.ai_delivery()`).
fn play_with(m: &mut Match, mut bowl: impl FnMut(&Match) -> DeliveryIntent) -> MatchResult {
    loop {
        match m.next() {
            Next::Toss => {
                let choice = m.ai_toss_choice();
                m.elect(choice).expect("toss pending");
            }
            Next::TeamSheets => {
                let sheets = [m.ai_team_sheet(0), m.ai_team_sheet(1)];
                m.submit_sheets(sheets).expect("AI sheets are valid");
            }
            Next::Bowler => {
                m.ai_substitutions(&[0, 1]);
                if m.next() != Next::Bowler {
                    continue;
                }
                let b = m.ai_bowler();
                m.start_over(b).expect("AI picks an eligible bowler");
            }
            Next::Delivery => {
                m.ai_substitutions(&[0, 1]);
                if m.next() != Next::Delivery {
                    continue;
                }
                let (bi, running) = m.ai_batting();
                let intent = bowl(m);
                m.deliver(m.ai_field(), intent, bi, running);
            }
            Next::Complete => return m.result.clone().expect("complete"),
        }
    }
}

/// The plan that beat the AI in play: in the second innings every pace ball
/// is short (10 m) at middle stump at full effort. Spinners bowl as usual.
fn short_ball_plan(m: &Match) -> DeliveryIntent {
    let mut intent = m.ai_delivery();
    if m.innings.len() == 2 && intent.family.is_pace() {
        intent.length_m = 10.0;
        intent.line_m = 0.0;
        intent.effort = 1.0;
        intent.label = "short at middle stump".into();
    }
    intent
}

/// Share of `learn` deliveries bowled at a random length and line.
const EXPLORE_BOWLING: f64 = 0.4;

/// `learn`'s bowling: mostly the AI's plan, but often a random length and
/// line, so that every cell of the table sees balls. AI bowlers alone almost
/// never pitch it 9.5–11.5 m, which left batters guessing against it.
fn explore_bowling(m: &Match, rng: &mut Rng) -> DeliveryIntent {
    let mut intent = m.ai_delivery();
    if rng.f64() < EXPLORE_BOWLING {
        intent.length_m = if intent.family.is_pace() {
            rng.uniform(1.0, 14.0)
        } else {
            // Spin lengths are scaled by 1.4 in the table: 1–12.6 m pace-equivalent.
            rng.uniform(0.7, 9.0)
        };
        intent.line_m = rng.uniform(-0.5, 0.7);
        intent.label = "explore".into();
    }
    intent
}

fn play(a: &Args) -> Result<(), String> {
    let mut s = setup(a, a.seed)?;
    if a.explore {
        s.batting_policy = cts_engine::sim::BattingPolicy::Explore;
    }
    let mut m = Match::new(s)?;
    let t0 = Instant::now();
    let result = if a.short_ball {
        play_with(&mut m, short_ball_plan)
    } else {
        m.play()
    };
    let elapsed = t0.elapsed();
    let teams = &m.setup.teams;
    println!(
        "{} v {} at {} — {}, seed {}",
        teams[0].name, teams[1].name, m.setup.ground.name, m.setup.pitch.name, a.seed
    );
    println!(
        "{} won the toss; {} batted first.\n",
        teams[m.toss_winner].name,
        teams[m.batting_first.unwrap()].name
    );
    for (i, inn) in m.innings.iter().enumerate() {
        let (bat, bowl) = (&teams[inn.batting], &teams[inn.bowling]);
        if !a.quiet {
            println!("── {} innings ──", bat.name);
            let mut last_over = u32::MAX;
            for r in m.records.iter().filter(|r| r.innings == i) {
                if r.over != last_over {
                    let b = bowl.player(r.bowler);
                    println!("  Over {} — {} ({})", r.over + 1, b.name, b.bowling_label());
                    last_over = r.over;
                }
                println!("    {}", line_for(r, bat, bowl));
            }
            println!();
        }
        println!("{}", innings_card(inn, bat, bowl));
    }
    match result {
        MatchResult::Won { winner, margin } => println!("{} won by {margin}.", teams[winner].name),
        MatchResult::Tie => println!("Match tied (super over not yet modelled)."),
    }
    let (w, f) = m.pitch.max_wear();
    println!(
        "Pitch at the end: peak wear {:.2}, footmarks {:.2}. Ball: rough side {:.2}, shine {:.2}.",
        w, f, m.ball.rough, m.ball.shine
    );
    println!(
        "Simulated {} deliveries in {:.0} ms.",
        m.records.len(),
        elapsed.as_secs_f64() * 1000.0
    );
    if let Some(path) = &a.json {
        let text = serde_json::to_string_pretty(&m.records).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())?;
        println!("Wrote event log to {}", path.display());
    }
    Ok(())
}

#[derive(Default)]
struct Agg {
    first: Vec<f64>,
    second: Vec<f64>,
    wickets: Vec<f64>,
    chase_wins: u32,
    ties: u32,
    /// Impact Player substitutions: (made, made by the chasing side).
    substitutions: (u32, u32),
    phase_runs: BTreeMap<&'static str, (f64, f64)>,
    legal: f64,
    dots: f64,
    fours: f64,
    sixes: f64,
    wides: f64,
    no_balls: f64,
    dismissals: BTreeMap<String, u32>,
    contact: BTreeMap<&'static str, u32>,
    deliveries: f64,
    leaves: f64,
    pace_speed: (f64, f64),
    swing: (f64, f64),
    turn: (f64, f64),
    seam: (f64, f64),
    /// "pace"/"spin" × phase → (|swing°|, |seam or turn°|, |curvature|, balls).
    angles: BTreeMap<String, [f64; 4]>,
    /// Delivery family → (|swing°|, |seam or turn°|, |curvature|, balls).
    family_angles: BTreeMap<String, [f64; 4]>,
    /// Pace: (|swing° over the standard flight|, balls).
    std_swing: (f64, f64),
    yorker_hits: (f64, f64),
    caught_chances: (f64, f64),
    /// Wicketkeeper: (clean takes, missed takes, catches, drops, byes, stumpings).
    keeper: [f64; 6],
    shots: BTreeMap<String, [f64; 6]>,
    /// Footwork → (balls, wickets).
    feet: BTreeMap<String, (f64, f64)>,
    modes: BTreeMap<&'static str, u32>,
    flaws: BTreeMap<String, (f64, f64)>,
    hit_pad: f64,
    /// Shot → balls per true length band (yorker … bouncer).
    shot_len: BTreeMap<String, [f64; 6]>,
    /// Pace balls passing outside off stump: (balls, slogged, contacts, contacts to leg).
    outside_off: [f64; 4],
    /// "pace"/"spin" × phase → (runs, legal balls, wickets).
    economy: BTreeMap<String, (f64, f64, f64)>,
    /// Liveliness the batters read → balls.
    reads: BTreeMap<String, f64>,
    /// `--short-ball`: the planted balls' shot → (balls, runs, outs).
    short_ball: BTreeMap<String, (f64, f64, f64)>,
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}
fn sd(v: &[f64]) -> f64 {
    let m = mean(v);
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len().max(2) - 1) as f64).sqrt()
}

fn batch(a: &Args) -> Result<(), String> {
    let mut g = Agg::default();
    let t0 = Instant::now();
    for i in 0..a.n {
        let mut m = Match::new(setup(
            a,
            a.seed.wrapping_mul(1_000_003).wrapping_add(i as u64),
        )?)?;
        let res = if a.short_ball {
            play_with(&mut m, short_ball_plan)
        } else {
            m.play()
        };
        g.first.push(m.innings[0].runs as f64);
        g.second.push(m.innings[1].runs as f64);
        g.wickets.push(m.innings[0].wickets as f64);
        g.wickets.push(m.innings[1].wickets as f64);
        for sub in &m.substitutions {
            g.substitutions.0 += 1;
            g.substitutions.1 += (sub.team == m.innings[1].batting) as u32;
        }
        match res {
            MatchResult::Won { winner, .. } if winner == m.innings[1].batting => g.chase_wins += 1,
            MatchResult::Tie => g.ties += 1,
            _ => {}
        }
        for inn in &m.innings {
            g.wides += inn.extras.wides as f64;
            g.no_balls += inn.extras.no_balls as f64;
            for b in &inn.batters {
                g.fours += b.fours as f64;
                g.sixes += b.sixes as f64;
                if let Some(w) = b.out {
                    *g.dismissals.entry(format!("{:?}", w.kind)).or_default() += 1;
                }
            }
        }
        for r in &m.records {
            if r.intent.label == "short at middle stump" {
                let target = m.innings[0].runs as f64 + 1.0;
                let (runs, _, balls) = r.score_after;
                let before = runs as f64 - r.adjudication.batter_runs as f64;
                let rrr = 6.0 * (target - before) / (120.0 - balls as f64 + 1.0).max(1.0);
                // The chase's required rate before the ball.
                let band = if rrr < 8.0 {
                    "rrr<8"
                } else if rrr < 11.0 {
                    "rrr8-11"
                } else if rrr < 14.0 {
                    "rrr11-14"
                } else {
                    "rrr14+"
                };
                let e = g
                    .short_ball
                    .entry(format!("{band} {:?}", r.decision.shot))
                    .or_default();
                e.0 += 1.0;
                e.1 += r.adjudication.batter_runs as f64;
                e.2 += r.adjudication.wicket.is_some_and(|w| w.batter == r.striker) as u32 as f64;
            }
            let teams = &m.setup.teams;
            let bowler = teams[m.innings[r.innings].bowling].player(r.bowler);
            let prof = bowler.bowling.as_ref().unwrap();
            let phase = match Phase::of(&m.setup.rules, r.over) {
                Phase::Powerplay => "1 powerplay (1-6)",
                Phase::Middle => "2 middle (7-16)",
                Phase::Death => "3 death (17-20)",
            };
            let e = g.phase_runs.entry(phase).or_default();
            e.0 += r.adjudication.total_runs() as f64;
            e.1 += r.adjudication.legal as u32 as f64;
            g.deliveries += 1.0;
            if r.adjudication.legal {
                g.legal += 1.0;
                if r.adjudication.total_runs() == 0 {
                    g.dots += 1.0;
                }
            }
            if r.decision.shot == Shot::Leave {
                g.leaves += 1.0;
            }
            let out = r.adjudication.wicket.is_some_and(|w| w.batter == r.striker) as u32 as f64;
            let spin = prof.style.is_spin();
            let d = &r.decision;
            let mut feet = vec![format!(
                "{}{:?}",
                if spin { "spin " } else { "pace " },
                d.footwork
            )];
            if let Some(p) = d.premeditated {
                feet.push(format!("premeditated {p:?}"));
            }
            if d.caught_on_crease {
                feet.push("caught on crease".into());
            }
            if d.wrong_foot {
                feet.push("wrong foot".into());
            }
            if r.bowler_reacted {
                feet.push("bowler saw it coming".into());
            }
            for k in feet {
                let e = g.feet.entry(k).or_default();
                e.0 += 1.0;
                e.1 += out;
            }
            if let Some(m) = dismissal_mode(r) {
                *g.modes.entry(m).or_default() += 1;
            }
            if let Some(f) = r.contact.flaw {
                let e = g.flaws.entry(format!("{f:?}")).or_default();
                e.0 += 1.0;
                e.1 += out;
            }
            if r.facts.hit_person {
                g.hit_pad += 1.0;
            }
            let band = r
                .flight
                .pitched_at
                .filter(|&p| p > 0.0)
                .map(|p| LengthBand::classify(p, spin) as usize)
                .unwrap_or(0);
            g.shot_len.entry(format!("{:?}", d.shot)).or_default()[band] += 1.0;
            if !spin
                && r.flight
                    .line_at_stumps
                    .is_some_and(|l| (0.17..0.6).contains(&l))
            {
                let o = &mut g.outside_off;
                o[0] += 1.0;
                o[1] += (d.shot == Shot::Slog) as u32 as f64;
                if let Some(dir) = r.contact.direction {
                    o[2] += 1.0;
                    o[3] += (dir < 0.0) as u32 as f64;
                }
            }
            let e = g
                .economy
                .entry(format!("{} {}", phase, if spin { "spin" } else { "pace" }))
                .or_default();
            e.0 += r.adjudication.total_runs() as f64;
            e.1 += r.adjudication.legal as u32 as f64;
            e.2 += r.adjudication.wicket.is_some() as u32 as f64;
            *g.reads
                .entry(format!(
                    "{} {}",
                    if spin { "spin" } else { "pace" },
                    r.perception.conditions.liveliness(spin).name()
                ))
                .or_default() += 1.0;
            let k = match r.contact.kind {
                ContactKind::Middle => "middled",
                ContactKind::OutsideEdge | ContactKind::InsideEdge => "edged (in/out)",
                ContactKind::LeadingEdge => "leading edge",
                ContactKind::TopEdge | ContactKind::BottomEdge => "edged (top/bottom)",
                ContactKind::Glove => "gloved",
                ContactKind::Miss => "missed",
                ContactKind::NoShot => "no shot",
            };
            *g.contact.entry(k).or_default() += 1;
            let e = g
                .shots
                .entry(format!(
                    "{} {:?}",
                    if prof.style.is_spin() { "spin" } else { "pace" },
                    r.decision.shot
                ))
                .or_default();
            e[0] += 1.0;
            match r.contact.kind {
                ContactKind::Middle => e[1] += 1.0,
                ContactKind::Miss => e[3] += 1.0,
                ContactKind::NoShot => {}
                _ => e[2] += 1.0,
            }
            e[4] += r.adjudication.batter_runs as f64;
            e[5] += r.adjudication.wicket.is_some() as u32 as f64;
            let pitched = r.flight.pitched_at.filter(|&p| p > -0.5);
            let e = g
                .angles
                .entry(format!(
                    "{} {}",
                    if prof.style.is_spin() { "spin" } else { "pace" },
                    phase
                ))
                .or_default();
            e[0] += swing_degrees(r.release.pos.x, pitched, r.flight.air_movement).abs();
            e[1] += deviation_degrees(pitched, r.flight.pitch_movement).abs();
            e[2] += swing_curvature(r.release.pos.x, pitched, r.flight.air_movement).abs();
            e[3] += 1.0;
            if !prof.style.is_spin() {
                g.std_swing.0 += standard_swing_degrees(swing_curvature(
                    r.release.pos.x,
                    pitched,
                    r.flight.air_movement,
                ))
                .abs();
                g.std_swing.1 += 1.0;
            }
            let f = g
                .family_angles
                .entry(format!("{:?}", r.intent.family))
                .or_default();
            f[0] += swing_degrees(r.release.pos.x, pitched, r.flight.air_movement).abs();
            f[1] += deviation_degrees(pitched, r.flight.pitch_movement).abs();
            f[2] += swing_curvature(r.release.pos.x, pitched, r.flight.air_movement).abs();
            f[3] += 1.0;
            if prof.style.is_spin() {
                g.turn.0 += r.flight.pitch_movement.abs();
                g.turn.1 += 1.0;
            } else {
                g.pace_speed.0 += r.release.speed_kmh;
                g.pace_speed.1 += 1.0;
                g.swing.0 += r.flight.air_movement.abs();
                g.swing.1 += 1.0;
                g.seam.0 += r.flight.pitch_movement.abs();
                g.seam.1 += 1.0;
                if r.intent.length_m < 2.0 {
                    g.yorker_hits.1 += 1.0;
                    if r.flight
                        .pitched_at
                        .is_some_and(|p| (0.4..=2.2).contains(&p))
                    {
                        g.yorker_hits.0 += 1.0;
                    }
                }
            }
            for f in &r.fielding {
                use cts_engine::events::FieldingEventKind::*;
                let keeper = f.position == "wicketkeeper";
                match f.kind {
                    Caught => {
                        g.caught_chances.0 += 1.0;
                        g.caught_chances.1 += 1.0;
                        if keeper {
                            g.keeper[2] += 1.0;
                        }
                    }
                    Dropped => {
                        g.caught_chances.1 += 1.0;
                        if keeper {
                            g.keeper[3] += 1.0;
                        }
                    }
                    KeeperTake => g.keeper[0] += 1.0,
                    KeeperMiss => g.keeper[1] += 1.0,
                    _ => {}
                }
            }
            g.keeper[4] += r.adjudication.extras.byes as f64;
            if r.adjudication
                .wicket
                .as_ref()
                .is_some_and(|w| w.kind == cts_engine::rules::DismissalKind::Stumped)
            {
                g.keeper[5] += 1.0;
            }
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    let inns = 2.0 * a.n as f64;
    println!(
        "{} matches ({} pitch, {} ground) in {:.1}s — {:.1} ms/match\n",
        a.n,
        a.pitch,
        a.ground,
        secs,
        1000.0 * secs / a.n as f64
    );
    println!(
        "1st innings: mean {:.1}, sd {:.1}, min {:.0}, max {:.0}",
        mean(&g.first),
        sd(&g.first),
        g.first.iter().cloned().fold(f64::MAX, f64::min),
        g.first.iter().cloned().fold(0.0, f64::max)
    );
    println!(
        "2nd innings: mean {:.1}   chasing side won {:.0}%  ties {}",
        mean(&g.second),
        100.0 * g.chase_wins as f64 / a.n as f64,
        g.ties
    );
    println!(
        "Impact Player: {:.2} substitutions per match ({} by the chasing side)",
        g.substitutions.0 as f64 / a.n as f64,
        g.substitutions.1
    );
    println!("wickets per innings: {:.2}", mean(&g.wickets));
    println!(
        "per innings: 4s {:.1}, 6s {:.1}, wides {:.1}, no-balls {:.2}",
        g.fours / inns,
        g.sixes / inns,
        g.wides / inns,
        g.no_balls / inns
    );
    println!(
        "dot balls {:.1}% of legal deliveries, leaves {:.1}% of deliveries",
        100.0 * g.dots / g.legal,
        100.0 * g.leaves / g.deliveries
    );
    println!("\nrun rate by phase:");
    for (p, (r, b)) in &g.phase_runs {
        println!("  {p:<20} {:.2} rpo", 6.0 * r / b.max(1.0));
    }
    let outs: u32 = g.dismissals.values().sum();
    println!("\ndismissals:");
    for (k, v) in &g.dismissals {
        println!("  {k:<10} {:>5.1}%", 100.0 * *v as f64 / outs as f64);
    }
    println!("\nhow wickets fell:");
    let mut modes: Vec<_> = g.modes.iter().collect();
    modes.sort_by(|a, b| b.1.cmp(a.1));
    for (k, v) in modes {
        println!("  {k:<34} {:>5.1}%", 100.0 * *v as f64 / outs as f64);
    }
    println!("\nfootwork:                          share   out%");
    for (k, (b, w)) in &g.feet {
        println!(
            "  {k:<32} {:>5.1}% {:>6.1}%",
            100.0 * b / g.deliveries,
            100.0 * w / b.max(1.0)
        );
    }
    println!("\ntechnique flaws shaping a ball:    per inns  out%");
    for (k, (b, w)) in &g.flaws {
        println!(
            "  {k:<32} {:>6.2} {:>6.1}%",
            b / inns,
            100.0 * w / b.max(1.0)
        );
    }
    println!(
        "  ball hit pad/body {:.1}% of deliveries",
        100.0 * g.hit_pad / g.deliveries
    );
    println!("\nconditions as the batters read them (share of balls):");
    for (k, v) in &g.reads {
        println!("  {k:<32} {:>5.1}%", 100.0 * v / g.deliveries);
    }
    println!("\ncontact outcomes (all deliveries):");
    for (k, v) in &g.contact {
        println!("  {k:<20} {:>5.1}%", 100.0 * *v as f64 / g.deliveries);
    }
    println!(
        "\nshots: {:<16} {:>6} {:>8} {:>7} {:>7} {:>7} {:>7}",
        "", "share", "middled", "edged", "missed", "runs/b", "out%"
    );
    for (k, e) in &g.shots {
        println!(
            "       {k:<16} {:>5.1}% {:>7.0}% {:>6.0}% {:>6.0}% {:>7.2} {:>6.1}%",
            100.0 * e[0] / g.deliveries,
            100.0 * e[1] / e[0],
            100.0 * e[2] / e[0],
            100.0 * e[3] / e[0],
            e[4] / e[0],
            100.0 * e[5] / e[0]
        );
    }
    println!("\nshot by true length:   yorker   full   good   back  short bouncer");
    for (k, l) in &g.shot_len {
        let t: f64 = l.iter().sum();
        if t / g.deliveries < 0.01 {
            continue;
        }
        println!(
            "  {k:<18} {}",
            l.iter()
                .map(|v| format!("{:>6.0}%", 100.0 * v / t))
                .collect::<String>()
        );
    }
    let o = g.outside_off;
    println!(
        "pace outside off: slogged {:.1}% of balls, {:.0}% of contacts hit to the leg side",
        100.0 * o[1] / o[0].max(1.0),
        100.0 * o[3] / o[2].max(1.0)
    );
    if !g.short_ball.is_empty() {
        let (b, r, w) = g
            .short_ball
            .values()
            .fold((0.0, 0.0, 0.0), |a, v| (a.0 + v.0, a.1 + v.1, a.2 + v.2));
        println!(
            "short-ball plan: {b:.0} balls, {:.2} runs/ball, {:.3} outs/ball ({:.1} balls/wkt)",
            r / b,
            w / b,
            b / w.max(1.0)
        );
        let mut bands: BTreeMap<&str, (f64, f64, f64)> = BTreeMap::new();
        for (k, v) in &g.short_ball {
            let e = bands.entry(k.split(' ').next().unwrap_or(k)).or_default();
            e.0 += v.0;
            e.1 += v.1;
            e.2 += v.2;
        }
        for (k, (n, r, w)) in &bands {
            println!(
                "  {k:<10} balls {n:>6.0} runs/ball {:.2} out {:.3}",
                r / n,
                w / n
            );
        }
        let mut rows: Vec<_> = g.short_ball.iter().collect();
        rows.sort_by(|x, y| y.1 .0.total_cmp(&x.1 .0));
        for (shot, (n, r, w)) in rows.into_iter().take(10) {
            println!(
                "  {shot:<16} {:>5.1}%  runs/ball {:>4.2}  out {:>5.1}%",
                100.0 * n / b,
                r / n,
                100.0 * w / n
            );
        }
    }
    println!("\neconomy:                     rpo  balls/wkt");
    for (k, (r, b, w)) in &g.economy {
        println!(
            "  {k:<26} {:>5.2} {:>8.1}",
            6.0 * r / b.max(1.0),
            b / w.max(1.0)
        );
    }
    println!("\nphysics:");
    println!(
        "  pace release speed   {:.1} km/h",
        g.pace_speed.0 / g.pace_speed.1
    );
    println!(
        "  pace |swing| in air  {:.1} cm   |seam| off pitch {:.1} cm",
        100.0 * g.swing.0 / g.swing.1,
        100.0 * g.seam.0 / g.seam.1
    );
    println!(
        "  spin |movement| off pitch {:.1} cm",
        100.0 * g.turn.0 / g.turn.1.max(1.0)
    );
    println!(
        "  pace |swing| over a {STANDARD_FLIGHT} m flight {:.2}°",
        g.std_swing.0 / g.std_swing.1.max(1.0)
    );
    println!("  movement angles:            |air|°  |pitch|°  |curvature| 1/km");
    for (k, a) in &g.angles {
        let b = a[3].max(1.0);
        println!(
            "    {k:<24} {:>6.2} {:>8.2} {:>10.2}",
            a[0] / b,
            a[1] / b,
            1000.0 * a[2] / b
        );
    }
    let total: f64 = g.family_angles.values().map(|a| a[3]).sum();
    println!("  by delivery family:   share  |air|°  |pitch|°  |curvature| 1/km");
    for (k, a) in &g.family_angles {
        let b = a[3].max(1.0);
        println!(
            "    {k:<16} {:>5.1}% {:>6.2} {:>8.2} {:>10.2}",
            100.0 * a[3] / total.max(1.0),
            a[0] / b,
            a[1] / b,
            1000.0 * a[2] / b
        );
    }
    println!(
        "  yorkers landing 0.4–2.2 m: {:.0}% of attempts",
        100.0 * g.yorker_hits.0 / g.yorker_hits.1.max(1.0)
    );
    println!(
        "  catches held {:.0}% of chances",
        100.0 * g.caught_chances.0 / g.caught_chances.1.max(1.0)
    );
    let k = &g.keeper;
    println!(
        "  keeper: takes missed {:.2}% of {:.0} per innings, byes {:.2} per innings, catches held {:.0}% ({:.2} per innings), stumpings {:.2} per innings",
        100.0 * k[1] / (k[0] + k[1]).max(1.0),
        (k[0] + k[1]) / inns,
        k[4] / inns,
        100.0 * k[2] / (k[2] + k[3]).max(1.0),
        k[2] / inns,
        k[5] / inns
    );
    Ok(())
}

/// Bowl many deliveries at a fixed intent with no batter and report where they land.
fn probe(a: &Args) -> Result<(), String> {
    use cts_engine::ball::BallCondition;
    use cts_engine::ballistics::{simulate_delivery, Atmosphere, Surface};
    use cts_engine::delivery::execution::{bounce_ball, execute, ExecutionInput, Rhythm};
    use cts_engine::delivery::{line, DeliveryFamily, DeliveryIntent, LengthBand, SideOfWicket};
    use cts_engine::geometry::{y_to_off, End, Handedness};
    use cts_engine::pitch::PitchSurface;
    use cts_engine::rng::Rng;
    let s = setup(a, a.seed)?;
    let w = &s.weather;
    let atm = Atmosphere {
        rho: w.air_density(),
        wind: w.wind_world(End::A),
        cloud: w.cloud_cover,
    };
    let pitch = PitchSurface::new(s.pitch.clone(), 9);
    let ball = BallCondition::new_white();
    let cases: Vec<(&str, &str, DeliveryFamily, LengthBand, f64)> = vec![
        (
            "Josh Hazlewood",
            "yorker",
            DeliveryFamily::SeamUp,
            LengthBand::Yorker,
            line::MIDDLE,
        ),
        (
            "Josh Hazlewood",
            "good length",
            DeliveryFamily::SeamUp,
            LengthBand::Good,
            line::FOURTH_STUMP,
        ),
        (
            "Josh Hazlewood",
            "bouncer",
            DeliveryFamily::SeamUp,
            LengthBand::Bouncer,
            line::MIDDLE,
        ),
        (
            "Bhuvneshwar Kumar",
            "outswinger full",
            DeliveryFamily::Outswinger,
            LengthBand::Full,
            line::FOURTH_STUMP,
        ),
        (
            "Romario Shepherd",
            "knuckle ball",
            DeliveryFamily::KnuckleBall,
            LengthBand::Good,
            line::OFF_STUMP,
        ),
        (
            "Suyash Sharma",
            "leg-break",
            DeliveryFamily::StockSpin,
            LengthBand::Good,
            line::OFF_STUMP,
        ),
        (
            "Suyash Sharma",
            "googly",
            DeliveryFamily::WrongUn,
            LengthBand::Good,
            line::OFF_STUMP,
        ),
        (
            "Krunal Pandya",
            "orthodox",
            DeliveryFamily::StockSpin,
            LengthBand::Good,
            line::OFF_STUMP,
        ),
    ];
    let team = &s.teams[0];
    println!(
        "{:<22} {:<16} {:>7} {:>13} {:>13} {:>8} {:>8} {:>6}",
        "bowler", "intent", "km/h", "length m", "line@stumps", "air cm", "pitch cm", "NB%"
    );
    for (who, label, fam, band, ln) in cases {
        let p = team
            .players
            .iter()
            .find(|p| p.name == who)
            .ok_or(format!("no {who}"))?;
        let prof = p.bowling.as_ref().unwrap();
        let spin = prof.style.is_spin();
        let intent = DeliveryIntent {
            family: fam,
            side: SideOfWicket::Over,
            crease: prof.action.natural_crease,
            length_m: band.metres(spin),
            line_m: ln,
            effort: 1.0,
            flight: 0.5,
            label: label.into(),
        };
        let (mut lens, mut lines, mut speeds, mut air, mut pm) =
            (vec![], vec![], vec![], vec![], vec![]);
        let mut nb = 0;
        for i in 0..a.n {
            let mut rng = Rng::from_seed(1000 + i as u64);
            let rhythm = Rhythm::draw(prof, &mut rng);
            let inp = ExecutionInput {
                profile: prof,
                temperament: p.mental.temperament,
                intent: &intent,
                batter_hand: Handedness::Right,
                ball: &ball,
                atm: &atm,
                expected_surface: pitch.nominal_props(),
                fatigue: 0.0,
                pressure: 0.2,
                rhythm,
            };
            let rel = execute(&inp, &mut rng);
            nb += rel.front_foot_no_ball as u32;
            let path = simulate_delivery(
                rel.pos,
                rel.vel,
                rel.aero(&ball, atm.cloud),
                &atm,
                bounce_ball(&ball),
                &mut Surface::Actual {
                    pitch: &pitch,
                    end: End::A,
                    rng: &mut rng,
                },
                -1.0,
                0.001,
            );
            speeds.push(rel.speed_kmh);
            if let Some(b) = path.first_bounce() {
                lens.push(b.pos.x);
                let proj = rel.pos.y + rel.vel.y / rel.vel.x * (b.pos.x - rel.pos.x);
                air.push(100.0 * y_to_off(b.pos.y - proj, Handedness::Right));
                if let Some(st) = path.at_x(0.0) {
                    let proj2 = b.pos.y + b.vel_in.y / b.vel_in.x * (0.0 - b.pos.x);
                    if b.pos.x > 0.0 {
                        pm.push(100.0 * y_to_off(st.pos.y - proj2, Handedness::Right));
                    }
                }
            }
            if let Some(st) = path.at_x(0.0) {
                lines.push(y_to_off(st.pos.y, Handedness::Right));
            }
        }
        println!(
            "{:<22} {:<16} {:>7.1} {:>6.2}±{:<5.2} {:>6.2}±{:<5.2} {:>8.1} {:>8.1} {:>6.1}",
            who,
            label,
            mean(&speeds),
            mean(&lens),
            sd(&lens),
            mean(&lines),
            sd(&lines),
            mean(&air),
            mean(&pm),
            100.0 * nb as f64 / a.n as f64
        );
    }
    Ok(())
}

/// Generate shot knowledge: innings with random shot selection, every delivery
/// recorded against the *true* ball it was played at, across all pitches and grounds.
fn learn(a: &Args) -> Result<(), String> {
    use cts_engine::batting::knowledge::{ShotKnowledge, LEN_NAMES, LINE_NAMES};
    use cts_engine::rules::DismissalKind;
    use cts_engine::sim::BattingPolicy;
    let mut k = ShotKnowledge::empty();
    let t0 = Instant::now();
    let pitches = ["flat", "turner", "green", "bouncy"];
    let grounds = ["chinnaswamy", "wankhede", "chepauk"];
    for i in 0..a.n {
        let mut args = Args {
            cmd: a.cmd.clone(),
            seed: a.seed,
            n: a.n,
            pitch: pitches[i as usize % 4].into(),
            ground: grounds[(i as usize / 4) % 3].into(),
            rules: a.rules.clone(),
            fixed_xi: a.fixed_xi,
            quiet: true,
            explore: true,
            short_ball: false,
            json: None,
            data: a.data.clone(),
            dir: a.dir.clone(),
            bench_dir: a.bench_dir.clone(),
        };
        args.seed = a.seed.wrapping_mul(7_919).wrapping_add(i as u64);
        let mut s = setup(&args, args.seed)?;
        s.batting_policy = BattingPolicy::Explore;
        let mut m = Match::new(s)?;
        let mut rng = Rng::from_seed(args.seed ^ 0xB0_71_5E_ED);
        play_with(&mut m, |m| explore_bowling(m, &mut rng));
        for r in &m.records {
            let bowler = m.setup.teams[m.innings[r.innings].bowling].player(r.bowler);
            let spin = bowler.bowling.as_ref().unwrap().style.is_spin();
            let len = r.flight.pitched_at.filter(|&p| p > 0.0).unwrap_or(0.0)
                * if spin { 1.4 } else { 1.0 };
            let Some(line) = r.flight.line_at_stumps else {
                continue;
            };
            let out = r
                .adjudication
                .wicket
                .is_some_and(|w| w.batter == r.striker && w.kind != DismissalKind::RunOut);
            let runs = r.adjudication.total_runs() as f64 - r.adjudication.extras.no_balls as f64;
            k.record(
                spin,
                r.perception.conditions.liveliness(spin),
                len,
                line,
                r.decision.shot,
                runs,
                out,
            );
        }
    }
    let path = a.data.join("knowledge/shots.json");
    std::fs::write(&path, serde_json::to_string(&k).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let total: f64 = k.cells.iter().map(|c| c.n).sum();
    println!(
        "Learned from {total} deliveries in {:.1}s -> {}",
        t0.elapsed().as_secs_f64(),
        path.display()
    );
    // A readable slice of the table: the same balls on a dead and a lively surface.
    use cts_engine::conditions::Liveliness;
    let slices = [(false, 2, 2), (false, 1, 1), (true, 2, 2)]
        .into_iter()
        .flat_map(|s| [Liveliness::Benign, Liveliness::Lively].map(move |c| (s, c)));
    for ((spin, len, line), cond) in slices {
        println!(
            "\n{} / {} / {} / conditions {}:",
            if spin { "spin" } else { "pace" },
            LEN_NAMES[len],
            LINE_NAMES[line],
            cond.name()
        );
        let mut rows: Vec<(String, f64, f64, f64)> = cts_engine::batting::SHOTS
            .iter()
            .map(|s| {
                let c = k.cell(spin, cond, len, line, s.shot);
                (
                    s.name.to_string(),
                    c.n,
                    c.runs / c.n.max(1.0),
                    c.outs / c.n.max(1.0),
                )
            })
            .filter(|r| r.1 >= 15.0)
            .collect();
        rows.sort_by(|a, b| (b.2 - 25.0 * b.3).total_cmp(&(a.2 - 25.0 * a.3)));
        for (name, cnt, runs, out) in rows.iter().take(6) {
            println!(
                "  {name:<28} n={cnt:<6.0} runs/ball {runs:>5.2}  out {:>5.1}%",
                100.0 * out
            );
        }
    }
    println!("\nRebuild to embed the new table: cargo build --release");
    Ok(())
}

fn main() {
    let result = parse().and_then(|a| match a.cmd.as_str() {
        "play" => play(&a),
        "batch" => batch(&a),
        "probe" => probe(&a),
        "learn" => learn(&a),
        "ingest" => ingest::ingest(&a.dir, a.json.as_deref()),
        "bench" => bench::bench(&a.bench_dir, a.n, a.seed, !a.quiet),
        c => Err(format!(
            "unknown command {c} (expected play, batch, probe, learn, ingest or bench)"
        )),
    });
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
