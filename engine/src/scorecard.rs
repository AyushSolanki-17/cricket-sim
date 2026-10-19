//! Text scorecards.

use crate::content::Team;
use crate::rules::state::Innings;
use crate::rules::DismissalKind;

pub fn innings_card(inn: &Innings, batting: &Team, bowling: &Team) -> String {
    let mut s = String::new();
    s += &format!(
        "{} innings: {}/{} ({} overs)\n",
        batting.name,
        inn.runs,
        inn.wickets,
        inn.overs_str()
    );
    s += &format!(
        "  {:<22} {:<34} {:>4} {:>4} {:>3} {:>3} {:>7}\n",
        "Batter", "", "R", "B", "4s", "6s", "SR"
    );
    for b in &inn.batters {
        let p = batting.player(b.id);
        let how = match b.out {
            None => "not out".to_string(),
            Some(w) => {
                let bowler = b
                    .bowler
                    .map(|id| bowling.player(id).name.clone())
                    .unwrap_or_default();
                let fielder = w
                    .fielder
                    .map(|id| bowling.player(id).name.clone())
                    .unwrap_or_default();
                match w.kind {
                    DismissalKind::Bowled => format!("b {bowler}"),
                    DismissalKind::Lbw => format!("lbw b {bowler}"),
                    DismissalKind::Caught if fielder == bowler => format!("c & b {bowler}"),
                    DismissalKind::Caught => format!("c {fielder} b {bowler}"),
                    DismissalKind::Stumped => format!("st {fielder} b {bowler}"),
                    DismissalKind::RunOut => format!("run out ({fielder})"),
                    DismissalKind::HitWicket => format!("hit wicket b {bowler}"),
                }
            }
        };
        let sr = if b.balls > 0 {
            100.0 * b.runs as f64 / b.balls as f64
        } else {
            0.0
        };
        s += &format!(
            "  {:<22} {:<34} {:>4} {:>4} {:>3} {:>3} {:>7.1}\n",
            p.name, how, b.runs, b.balls, b.fours, b.sixes, sr
        );
    }
    let e = &inn.extras;
    s += &format!(
        "  Extras {} (w {}, nb {}, b {}, lb {})\n",
        e.total(),
        e.wides,
        e.no_balls,
        e.byes,
        e.leg_byes
    );
    if !inn.fall.is_empty() {
        let fow: Vec<String> = inn
            .fall
            .iter()
            .map(|f| {
                format!(
                    "{}-{} ({}, {}.{})",
                    f.runs,
                    f.wickets,
                    batting.player(f.batter).name,
                    f.legal_balls / 6,
                    f.legal_balls % 6
                )
            })
            .collect();
        s += &format!("  FoW: {}\n", fow.join(", "));
    }
    s += &format!(
        "  {:<22} {:<16} {:>4} {:>3} {:>4} {:>3} {:>6} {:>5} {:>4} {:>4}\n",
        "Bowler", "", "O", "M", "R", "W", "Econ", "Dots", "Wd", "Nb"
    );
    for b in &inn.bowlers {
        let p = bowling.player(b.id);
        let overs = format!("{}.{}", b.legal_balls / 6, b.legal_balls % 6);
        let econ = if b.legal_balls > 0 {
            6.0 * b.runs as f64 / b.legal_balls as f64
        } else {
            0.0
        };
        s += &format!(
            "  {:<22} {:<16} {:>4} {:>3} {:>4} {:>3} {:>6.2} {:>5} {:>4} {:>4}\n",
            p.name,
            p.bowling_label(),
            overs,
            b.maidens,
            b.runs,
            b.wickets,
            econ,
            b.dots,
            b.wides,
            b.no_balls
        );
    }
    s
}
