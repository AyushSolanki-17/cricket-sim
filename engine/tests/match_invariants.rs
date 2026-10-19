//! Whole-match properties (MASTER_SPEC §4.5, §20.3): determinism, scorecards
//! that add up, bowling quotas, terminal conditions, and finite physics.

mod common;

use cts_engine::sim::{Match, MatchResult};

fn play(seed: u64, pitch: &str) -> Match {
    let mut m = Match::new(common::setup(seed, pitch)).unwrap();
    m.play();
    m
}

#[test]
fn same_seed_reproduces_the_match_exactly() {
    for (seed, pitch) in [(3, "flat"), (11, "turner")] {
        let a = serde_json::to_string(&play(seed, pitch).records).unwrap();
        let b = serde_json::to_string(&play(seed, pitch).records).unwrap();
        assert_eq!(a, b, "seed {seed} on {pitch} is not deterministic");
    }
    let a = serde_json::to_string(&play(3, "flat").records).unwrap();
    let c = serde_json::to_string(&play(4, "flat").records).unwrap();
    assert_ne!(a, c);
}

#[test]
fn matches_obey_the_laws_and_add_up() {
    for seed in 0..12 {
        let pitch = ["flat", "turner", "green", "bouncy"][seed as usize % 4];
        let m = play(seed, pitch);
        let rules = &m.setup.rules;
        assert_eq!(m.innings.len(), 2);
        for (i, inn) in m.innings.iter().enumerate() {
            // Scorecards add up.
            let bat: u32 = inn.batters.iter().map(|b| b.runs).sum();
            assert_eq!(
                bat + inn.extras.total(),
                inn.runs,
                "seed {seed} innings {i} batting card"
            );
            let bowl: u32 = inn.bowlers.iter().map(|b| b.runs).sum();
            assert_eq!(
                bowl + inn.extras.byes + inn.extras.leg_byes,
                inn.runs,
                "seed {seed} innings {i} bowling card"
            );
            let wk: u32 = inn.bowlers.iter().map(|b| b.wickets).sum();
            let run_outs = inn
                .batters
                .iter()
                .filter(|b| b.out.is_some_and(|w| !w.bowler_credited))
                .count() as u32;
            assert_eq!(wk + run_outs, inn.wickets);
            // Quotas.
            for b in &inn.bowlers {
                assert!(
                    b.legal_balls <= rules.max_overs_per_bowler * 6,
                    "seed {seed}: bowler over quota"
                );
            }
            // Terminal condition.
            let chased = inn.target.is_some_and(|t| inn.runs >= t);
            assert!(
                inn.wickets == 10 || inn.legal_balls == 120 || chased,
                "seed {seed} innings {i} ended early"
            );
            assert!(inn.legal_balls <= 120 && inn.wickets <= 10);
            // No bowler bowls consecutive overs; overs have six legal balls.
            let recs: Vec<_> = m.records.iter().filter(|r| r.innings == i).collect();
            let mut over_bowlers: Vec<(u32, u32)> =
                recs.iter().map(|r| (r.over, r.bowler)).collect();
            over_bowlers.dedup();
            for w in over_bowlers.windows(2) {
                assert_ne!(w[0].0, w[1].0, "one bowler per over");
                assert_ne!(
                    w[0].1, w[1].1,
                    "seed {seed}: consecutive overs by the same bowler"
                );
            }
            // Score after each delivery never decreases; free hits follow no-balls.
            for w in recs.windows(2) {
                assert!(w[1].score_after.0 >= w[0].score_after.0);
                if w[0].adjudication.no_ball.is_some() && rules.free_hit {
                    assert!(w[1].free_hit, "free hit must follow a no-ball");
                }
            }
            for r in &recs {
                assert!(r.release.pos.is_finite() && r.release.speed_kmh.is_finite());
                if let Some(w) = r.adjudication.wicket {
                    if r.free_hit || r.adjudication.no_ball.is_some() {
                        assert_eq!(
                            w.kind,
                            cts_engine::rules::DismissalKind::RunOut,
                            "only run outs off a free hit or no-ball"
                        );
                    }
                }
            }
        }
        let (a, b) = (&m.innings[0], &m.innings[1]);
        match m.result.clone().unwrap() {
            MatchResult::Won { winner, .. } if winner == b.batting => assert!(b.runs > a.runs),
            MatchResult::Won { .. } => assert!(a.runs > b.runs),
            MatchResult::Tie => assert_eq!(a.runs, b.runs),
        }
    }
}
