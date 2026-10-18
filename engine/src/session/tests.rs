use super::*;
use crate::content::catalog;

fn config(controllers: [Controller; 2], seed: u32) -> MatchConfig {
    let c = catalog();
    MatchConfig {
        seed,
        teams: [c.teams[0].clone(), c.teams[1].clone()],
        controllers,
        ground: c.grounds[0].clone(),
        pitch: c.pitches[0].profile.clone(),
        weather: Default::default(),
        rules: crate::rules::Ruleset::ipl(),
    }
}

/// A human who always takes the recommendation (or the previous orders).
fn auto_answer(d: &Decision) -> Command {
    match d {
        Decision::Toss { team, recommended_bat_first } => Command::Toss { team: *team, bat_first: *recommended_bat_first },
        Decision::ChooseBowler { team, recommended, .. } => Command::ChooseBowler { team: *team, bowler: *recommended },
        Decision::ChooseBatter { team, incoming, .. } => Command::ChooseBatter { team: *team, batter: *incoming },
        Decision::Bowl { team, recommended, .. } => Command::Bowl { team: *team, orders: recommended.clone() },
        Decision::Bat { team, recommended, .. } => Command::Bat { team: *team, orders: recommended.clone() },
    }
}

fn play_out(s: &mut MatchSession) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..5000 {
        let mut step = s.step();
        events.append(&mut step.events);
        if step.complete {
            return events;
        }
        for d in &step.waiting {
            s.submit(auto_answer(d)).unwrap();
        }
    }
    panic!("match did not finish");
}

#[test]
fn ai_vs_ai_session_matches_the_headless_engine() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 9)).unwrap();
    let events = play_out(&mut s);
    let mut m = Match::new(MatchSetup {
        seed: 9,
        rules: crate::rules::Ruleset::ipl(),
        teams: [s.config.teams[0].build(0).unwrap(), s.config.teams[1].build(1).unwrap()],
        ground: Ground::from_spec(&s.config.ground),
        pitch: s.config.pitch.clone(),
        weather: Default::default(),
        batting_policy: Default::default(),
    })
    .unwrap();
    m.play();
    assert_eq!(serde_json::to_string(&m.records).unwrap(), serde_json::to_string(&s.m.records).unwrap());
    let deliveries = events.iter().filter(|e| matches!(e, Event::Delivery { .. })).count();
    assert_eq!(deliveries, s.m.records.len());
    assert!(matches!(events.first(), Some(Event::TossWon { .. })));
    assert!(matches!(events.last(), Some(Event::MatchCompleted { .. })));
}

#[test]
fn a_human_taking_every_recommendation_plays_the_same_match_as_the_ai() {
    let mut ai = MatchSession::new(config([Controller::Ai, Controller::Ai], 21)).unwrap();
    play_out(&mut ai);
    let mut human = MatchSession::new(config([Controller::Human, Controller::Human], 21)).unwrap();
    play_out(&mut human);
    assert_eq!(serde_json::to_string(&ai.m.records).unwrap(), serde_json::to_string(&human.m.records).unwrap());
}

#[test]
fn step_bowls_at_most_one_ball() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 3)).unwrap();
    for _ in 0..30 {
        let step = s.step();
        assert!(step.events.iter().filter(|e| matches!(e, Event::Delivery { .. })).count() <= 1);
    }
}

#[test]
fn commands_are_validated() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 4)).unwrap();
    // Nothing to do for the AI side, and nothing that is not pending.
    assert!(matches!(s.submit(Command::Bat { team: 1, orders: BattingOrders::default() }), Err(CommandError::NotHumanControlled { team: 1 })));
    assert!(matches!(s.submit(Command::Toss { team: 7, bat_first: true }), Err(CommandError::UnknownTeam { .. })));
    // Drive to the first human bowling or batting decision.
    let mut guard = 0;
    while !s.pending().iter().any(|d| matches!(d, Decision::Bowl { .. } | Decision::Bat { .. })) {
        let step = s.step();
        for d in step.waiting.iter().filter(|d| !matches!(d, Decision::Bowl { .. } | Decision::Bat { .. })) {
            s.submit(auto_answer(d)).unwrap();
        }
        guard += 1;
        assert!(guard < 50);
    }
    let pending = s.pending();
    match &pending[0] {
        Decision::Bowl { team, recommended, .. } => {
            let mut bad = recommended.clone();
            if let FieldOrder::Set { field } = &mut bad.field {
                for f in field.fielders.iter_mut() {
                    f.dist = 0.0; // everyone on the rope
                }
            }
            assert!(matches!(s.submit(Command::Bowl { team: *team, orders: bad }), Err(CommandError::IllegalField { .. })));
            let mut wrong = recommended.clone();
            if let DeliveryOrder::Plan { intent } = &mut wrong.delivery {
                intent.length_m = 99.0;
            }
            assert!(matches!(s.submit(Command::Bowl { team: *team, orders: wrong }), Err(CommandError::InvalidValue { .. })));
            s.submit(Command::Bowl { team: *team, orders: recommended.clone() }).unwrap();
            assert!(matches!(s.submit(Command::Bowl { team: *team, orders: recommended.clone() }), Err(CommandError::NotExpected { .. })));
        }
        Decision::Bat { team, .. } => {
            let r = s.submit(Command::Bat { team: *team, orders: BattingOrders { aggression: Some(1.5), running: None } });
            assert!(matches!(r, Err(CommandError::InvalidValue { .. })));
        }
        _ => unreachable!(),
    }
}

#[test]
fn save_and_load_round_trip_mid_match() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 5)).unwrap();
    for _ in 0..140 {
        let step = s.step();
        for d in &step.waiting {
            s.submit(auto_answer(d)).unwrap();
        }
    }
    let saved = s.save();
    let json = serde_json::to_string(&saved).unwrap();
    let mut restored = MatchSession::load(serde_json::from_str(&json).unwrap()).unwrap();
    assert_eq!(restored.state_hash(), s.state_hash());
    assert_eq!(restored.pending(), s.pending());
    // And both continue identically.
    let at_save = s.m.records.len();
    play_out(&mut s);
    play_out(&mut restored);
    let first_diff = s.m.records.iter().zip(&restored.m.records).position(|(a, b)| a != b);
    assert_eq!(first_diff, None, "diverged at record {first_diff:?} (save taken after {at_save}); lengths {} vs {}", s.m.records.len(), restored.m.records.len());
}

#[test]
fn tampered_saves_are_rejected() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 6)).unwrap();
    s.run(30);
    let mut saved = s.save();
    saved.state_hash = "0000000000000000".into();
    assert!(matches!(MatchSession::load(saved.clone()), Err(SessionError::ReplayDiverged { .. })));
    saved.model_fingerprint = "other".into();
    assert!(matches!(MatchSession::load(saved), Err(SessionError::IncompatibleVersion { .. })));
}

#[test]
fn views_hide_the_other_sides_decisions_and_timelines_are_sane() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Human], 8)).unwrap();
    let mut seen_delivery = false;
    for _ in 0..40 {
        let step = s.step();
        for e in &step.events {
            if let Event::Delivery { delivery } = e {
                seen_delivery = true;
                let t = &delivery.timeline;
                assert!(t.ball.len() >= 5 && t.duration > 0.4);
                assert!(t.ball.windows(2).all(|w| w[1].t >= w[0].t), "keys in time order");
                assert_eq!(t.fielders.len(), 11);
                assert_eq!(t.batters.len(), 2);
                // Release happens near one set of stumps in the ground frame.
                assert!((t.ball[0].x.abs() - 8.5).abs() < 1.5, "{}", t.ball[0].x);
            }
        }
        let all = s.view(Perspective::Spectator).waiting;
        for team in 0..2 {
            let mine = s.view(Perspective::Team { team }).waiting;
            assert!(mine.iter().all(|d| d.team() == team));
            assert_eq!(mine.len(), all.iter().filter(|d| d.team() == team).count());
        }
        for d in &step.waiting {
            s.submit(auto_answer(d)).unwrap();
        }
    }
    assert!(seen_delivery);
}

#[test]
fn humans_can_change_the_batting_order_and_set_custom_fields() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 2)).unwrap();
    let mut swapped = false;
    let mut custom_used = false;
    for _ in 0..3000 {
        let step = s.step();
        if step.complete {
            break;
        }
        for d in &step.waiting {
            let cmd = match d {
                Decision::ChooseBatter { team, candidates, .. } if !swapped && candidates.len() > 1 => {
                    swapped = true;
                    Command::ChooseBatter { team: *team, batter: *candidates.last().unwrap() }
                }
                Decision::Bowl { team, options, .. } if !custom_used => {
                    custom_used = true;
                    let field = options.presets[0].clone();
                    let preview = s.preview_field(&field).unwrap();
                    assert!(preview.legal && preview.positions.len() == 9);
                    let spot = s.field_spot(preview.positions[0].ground).unwrap();
                    assert!((spot.dist - preview.positions[0].dist).abs() < 1e-6);
                    Command::Bowl { team: *team, orders: BowlingOrders { field: FieldOrder::Set { field }, delivery: DeliveryOrder::Auto } }
                }
                d => auto_answer(d),
            };
            s.submit(cmd).unwrap();
        }
    }
    assert!(swapped && custom_used && s.is_complete());
}
