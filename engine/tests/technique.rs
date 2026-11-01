//! Technique shapes how batters get out (MASTER_SPEC §8): the same two XIs and
//! seeds, with one technical trait changed for every batter.

mod common;

use cts_engine::batting::technique::TechniqueFlaw;
use cts_engine::batting::Shot;
use cts_engine::commentary::dismissal_mode;
use cts_engine::players::BattingTechnique;
use cts_engine::rules::DismissalKind;
use cts_engine::sim::Match;
use std::collections::BTreeMap;

#[derive(Default)]
struct Tally {
    modes: BTreeMap<&'static str, u32>,
    kinds: BTreeMap<String, u32>,
    flaws: BTreeMap<String, u32>,
    shots: BTreeMap<String, u32>,
    balls: u32,
}

fn play_with(matches: u64, tweak: impl Fn(&mut BattingTechnique)) -> Tally {
    let mut t = Tally::default();
    for seed in 0..matches {
        let mut setup = common::setup_fixed_xi(100 + seed, "flat");
        for team in &mut setup.teams {
            for p in &mut team.players {
                tweak(&mut p.technique);
            }
        }
        let mut m = Match::new(setup).unwrap();
        m.play();
        for r in &m.records {
            t.balls += 1;
            *t.shots.entry(format!("{:?}", r.decision.shot)).or_default() += 1;
            if let Some(f) = r.contact.flaw {
                *t.flaws.entry(format!("{f:?}")).or_default() += 1;
            }
            if let Some(mode) = dismissal_mode(r) {
                *t.modes.entry(mode).or_default() += 1;
            }
            if let Some(w) = r.adjudication.wicket {
                *t.kinds.entry(format!("{:?}", w.kind)).or_default() += 1;
            }
        }
    }
    t
}

fn count(m: &BTreeMap<String, u32>, k: impl std::fmt::Debug) -> u32 {
    m.get(&format!("{k:?}")).copied().unwrap_or(0)
}

#[test]
fn a_head_that_falls_over_gets_trapped_lbw() {
    let upright = play_with(16, |t| t.head_fall = 0.0);
    let falls = play_with(16, |t| t.head_fall = 0.95);
    let lbw = |t: &Tally| count(&t.kinds, DismissalKind::Lbw);
    assert_eq!(count(&upright.flaws, TechniqueFlaw::FallingOver), 0);
    assert!(
        falls.modes.get("lbw, falling over").copied().unwrap_or(0) > 0,
        "{:?}",
        falls.modes
    );
    assert!(
        lbw(&falls) > lbw(&upright),
        "lbw upright {} vs falling over {}",
        lbw(&upright),
        lbw(&falls)
    );
}

#[test]
fn a_wide_gate_is_bowled_through_it() {
    let tight = play_with(16, |t| t.gate = 0.0);
    let open = play_with(16, |t| t.gate = 1.0);
    assert_eq!(tight.modes.get("bowled through the gate"), None);
    assert!(
        open.modes
            .get("bowled through the gate")
            .copied()
            .unwrap_or(0)
            >= 3,
        "{:?}",
        open.modes
    );
}

#[test]
fn a_poor_short_ball_method_fends_and_a_good_one_does_not() {
    let good = play_with(12, |t| t.short_ball = 1.0);
    let poor = play_with(12, |t| t.short_ball = 0.0);
    let fends = |t: &Tally| count(&t.flaws, TechniqueFlaw::ShortBall);
    assert_eq!(fends(&good), 0);
    assert!(fends(&poor) > 0);
}

#[test]
fn batters_never_play_shots_outside_their_game() {
    let t = play_with(10, |t| {
        t.repertoire
            .retain(|c| !matches!(c.shot, Shot::ReverseSweep | Shot::Scoop | Shot::Slog))
    });
    for s in ["ReverseSweep", "Scoop", "Slog"] {
        assert_eq!(t.shots.get(s), None, "{s} was played");
    }
    assert!(t.balls > 1500);
}
