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
        Decision::Toss {
            team,
            recommended_bat_first,
        } => Command::Toss {
            team: *team,
            bat_first: *recommended_bat_first,
        },
        Decision::ChooseBowler {
            team, recommended, ..
        } => Command::ChooseBowler {
            team: *team,
            bowler: *recommended,
        },
        Decision::ChooseBatter { team, incoming, .. } => Command::ChooseBatter {
            team: *team,
            batter: *incoming,
        },
        Decision::Bowl {
            team, recommended, ..
        } => Command::Bowl {
            team: *team,
            orders: recommended.clone(),
        },
        Decision::Bat {
            team, recommended, ..
        } => Command::Bat {
            team: *team,
            orders: recommended.clone(),
        },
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
        teams: [
            s.config.teams[0].build(0).unwrap(),
            s.config.teams[1].build(1).unwrap(),
        ],
        ground: Ground::from_spec(&s.config.ground),
        pitch: s.config.pitch.clone(),
        weather: Default::default(),
        batting_policy: Default::default(),
    })
    .unwrap();
    m.play();
    assert_eq!(
        serde_json::to_string(&m.records).unwrap(),
        serde_json::to_string(&s.m.records).unwrap()
    );
    let deliveries = events
        .iter()
        .filter(|e| matches!(e, Event::Delivery { .. }))
        .count();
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
    assert_eq!(
        serde_json::to_string(&ai.m.records).unwrap(),
        serde_json::to_string(&human.m.records).unwrap()
    );
}

#[test]
fn step_bowls_at_most_one_ball() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 3)).unwrap();
    for _ in 0..30 {
        let step = s.step();
        assert!(
            step.events
                .iter()
                .filter(|e| matches!(e, Event::Delivery { .. }))
                .count()
                <= 1
        );
    }
}

#[test]
fn commands_are_validated() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 4)).unwrap();
    // Nothing to do for the AI side, and nothing that is not pending.
    assert!(matches!(
        s.submit(Command::Bat {
            team: 1,
            orders: BattingOrders::default()
        }),
        Err(CommandError::NotHumanControlled { team: 1 })
    ));
    assert!(matches!(
        s.submit(Command::Toss {
            team: 7,
            bat_first: true
        }),
        Err(CommandError::UnknownTeam { .. })
    ));
    // Drive to the first human bowling or batting decision.
    let mut guard = 0;
    while !s
        .pending()
        .iter()
        .any(|d| matches!(d, Decision::Bowl { .. } | Decision::Bat { .. }))
    {
        let step = s.step();
        for d in step
            .waiting
            .iter()
            .filter(|d| !matches!(d, Decision::Bowl { .. } | Decision::Bat { .. }))
        {
            s.submit(auto_answer(d)).unwrap();
        }
        guard += 1;
        assert!(guard < 50);
    }
    let pending = s.pending();
    match &pending[0] {
        Decision::Bowl {
            team, recommended, ..
        } => {
            let mut bad = recommended.clone();
            if let FieldOrder::Set { field } = &mut bad.field {
                for f in field.fielders.iter_mut() {
                    f.dist = 0.0; // everyone on the rope
                }
            }
            assert!(matches!(
                s.submit(Command::Bowl {
                    team: *team,
                    orders: bad
                }),
                Err(CommandError::IllegalField { .. })
            ));
            let mut wrong = recommended.clone();
            if let DeliveryOrder::Plan { intent } = &mut wrong.delivery {
                intent.length_m = 99.0;
            }
            assert!(matches!(
                s.submit(Command::Bowl {
                    team: *team,
                    orders: wrong
                }),
                Err(CommandError::InvalidValue { .. })
            ));
            s.submit(Command::Bowl {
                team: *team,
                orders: recommended.clone(),
            })
            .unwrap();
            assert!(matches!(
                s.submit(Command::Bowl {
                    team: *team,
                    orders: recommended.clone()
                }),
                Err(CommandError::NotExpected { .. })
            ));
        }
        Decision::Bat { team, .. } => {
            let r = s.submit(Command::Bat {
                team: *team,
                orders: BattingOrders {
                    aggression: Some(1.5),
                    ..Default::default()
                },
            });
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
    let first_diff =
        s.m.records
            .iter()
            .zip(&restored.m.records)
            .position(|(a, b)| a != b);
    assert_eq!(
        first_diff,
        None,
        "diverged at record {first_diff:?} (save taken after {at_save}); lengths {} vs {}",
        s.m.records.len(),
        restored.m.records.len()
    );
}

#[test]
fn tampered_saves_are_rejected() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 6)).unwrap();
    s.run(30);
    let mut saved = s.save();
    saved.state_hash = "0000000000000000".into();
    assert!(matches!(
        MatchSession::load(saved.clone()),
        Err(SessionError::ReplayDiverged { .. })
    ));
    saved.model_fingerprint = "other".into();
    assert!(matches!(
        MatchSession::load(saved),
        Err(SessionError::IncompatibleVersion { .. })
    ));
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
                assert!(
                    t.ball.windows(2).all(|w| w[1].t >= w[0].t),
                    "keys in time order"
                );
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
fn the_bowler_can_be_changed_until_the_first_ball_of_the_over() {
    // Seed 4 with the human fielding first: drive to their first bowling decision.
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 4)).unwrap();
    let mut guard = 0;
    let (team, first, others) = loop {
        let step = s.step();
        if let Some(Decision::Bowl {
            team,
            bowler,
            change_bowler,
            ..
        }) = step.waiting.iter().find(|d| matches!(d, Decision::Bowl { .. }))
        {
            break (*team, *bowler, change_bowler.clone());
        }
        for d in &step.waiting {
            s.submit(auto_answer(d)).unwrap();
        }
        guard += 1;
        assert!(guard < 400, "no human bowling decision");
    };
    assert!(!others.is_empty());
    assert!(others.iter().all(|o| o.player != first));
    let had_bowled = s.m.records.iter().any(|r| r.bowler == first);
    let replacement = others[0].player;
    s.submit(Command::ChooseBowler {
        team,
        bowler: replacement,
    })
    .unwrap();
    let step = s.step();
    assert!(step.events.iter().any(|e| matches!(
        e,
        Event::OverStarted { bowler, .. } if *bowler == replacement
    )));
    let inn = s.m.current().unwrap();
    assert_eq!(inn.bowler, Some(replacement));
    // A bowler who had not bowled yet leaves no empty figures behind.
    assert_eq!(inn.bowler_card(first).is_some(), had_bowled);
    // The original bowler is offered back, and someone outside the options is refused.
    let Some(Decision::Bowl { change_bowler, .. }) =
        s.pending().into_iter().find(|d| matches!(d, Decision::Bowl { .. }))
    else {
        panic!("still planning the first ball");
    };
    assert!(change_bowler.iter().any(|o| o.player == first));
    assert!(matches!(
        s.submit(Command::ChooseBowler {
            team,
            bowler: replacement
        }),
        Err(CommandError::IneligibleBowler { .. })
    ));
    // Once a ball has been bowled the over must be finished.
    let balls = s.m.records.len();
    for _ in 0..20 {
        let pending = s.pending();
        if let Some(Decision::Bowl { change_bowler, .. }) =
            pending.iter().find(|d| matches!(d, Decision::Bowl { .. }))
        {
            if s.m.current().unwrap().bowler == Some(replacement) && s.m.records.len() > balls {
                assert!(change_bowler.is_empty());
                assert!(matches!(
                    s.submit(Command::ChooseBowler { team, bowler: first }),
                    Err(CommandError::NotExpected { .. })
                ));
                break;
            }
        }
        for d in &pending {
            s.submit(auto_answer(d)).unwrap();
        }
        s.step();
    }
    assert!(s.m.records.len() > balls);
    // The change is part of the command log, so saves replay it.
    let saved = s.save();
    let loaded = MatchSession::load(saved).unwrap();
    assert_eq!(loaded.m.digest, s.m.digest);
    assert_eq!(loaded.m.current().unwrap().bowler, s.m.current().unwrap().bowler);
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
                Decision::ChooseBatter {
                    team, candidates, ..
                } if !swapped && candidates.len() > 1 => {
                    swapped = true;
                    Command::ChooseBatter {
                        team: *team,
                        batter: *candidates.last().unwrap(),
                    }
                }
                Decision::Bowl { team, options, .. } if !custom_used => {
                    custom_used = true;
                    let field = options.presets[0].clone();
                    let preview = s.preview_field(&field).unwrap();
                    assert!(preview.legal && preview.positions.len() == 9);
                    let spot = s.field_spot(preview.positions[0].ground).unwrap();
                    assert!((spot.dist - preview.positions[0].dist).abs() < 1e-6);
                    Command::Bowl {
                        team: *team,
                        orders: BowlingOrders {
                            field: FieldOrder::Set { field },
                            delivery: DeliveryOrder::Auto,
                        },
                    }
                }
                d => auto_answer(d),
            };
            s.submit(cmd).unwrap();
        }
    }
    assert!(swapped && custom_used && s.is_complete());
}

#[test]
fn every_delivery_is_tracked_from_release_to_the_stumps() {
    use crate::rules::DismissalKind;
    use crate::tracking::{Interceptor, StumpsVerdict};
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 5)).unwrap();
    let events = play_out(&mut s);
    let mut lbws = 0;
    for e in &events {
        let Event::Delivery { delivery } = e else {
            continue;
        };
        let (rec, tr) = (&delivery.record, &delivery.tracking);
        for track in [&tr.actual, &tr.intended] {
            assert!(
                track.release.x > 16.0 && track.release.z > 1.5,
                "{:?}",
                track.release
            );
            assert!(track
                .path
                .windows(2)
                .all(|w| w[1].t > w[0].t && w[1].x < w[0].x));
            assert!(track.path.len() > 40);
        }
        // The actual track is the recorded flight.
        assert_eq!(
            tr.actual.pitched.map(|p| p.x),
            rec.flight.pitched_at.filter(|x| *x > 0.0)
        );
        assert_eq!(tr.actual.stumps.map(|s| s.off), rec.flight.line_at_stumps);
        // Broadcast-style angles agree in sign with the movement and stay small.
        let a = &tr.actual;
        assert_eq!(a.swing, rec.flight.air_movement);
        assert!(a.swing_deg * a.swing >= 0.0 && a.swing_deg.abs() < 6.0, "{a:?}");
        assert!(a.swing_curvature * a.swing >= 0.0);
        assert!(a.deviation_deg * a.deviation >= 0.0, "{a:?}");
        if a.pitched.is_some_and(|p| p.x > 2.0) {
            assert!(a.deviation_deg.abs() < 20.0, "{a:?}");
        }
        // The intended track lands on the target.
        if rec.intent.length_m > 0.5 {
            let p = tr.intended.pitched.expect("intended to pitch");
            assert!(
                (p.x - rec.intent.length_m).abs() < 0.1,
                "aimed {} landed {}",
                rec.intent.length_m,
                p.x
            );
            assert!((tr.intended.stumps.unwrap().off - rec.intent.line_m).abs() < 0.02);
        }
        assert_eq!(
            tr.actual.stopped.is_some_and(|i| i.by == Interceptor::Bat),
            rec.contact.kind.touched_bat()
        );
        match rec.facts.dismissal.map(|d| d.kind) {
            Some(DismissalKind::Lbw) => {
                lbws += 1;
                let stumps = tr.actual.stumps.unwrap();
                assert!(stumps.projected && stumps.verdict != StumpsVerdict::Missing);
                // Leg before wicket: pad, or any other part of the person (thigh, body).
                assert!(matches!(
                    tr.actual.stopped.unwrap().by,
                    Interceptor::Pad | Interceptor::Body
                ));
            }
            Some(DismissalKind::Bowled) if !rec.contact.kind.touched_bat() => {
                assert_ne!(tr.actual.stumps.unwrap().verdict, StumpsVerdict::Missing)
            }
            _ => {}
        }
    }
    assert!(
        lbws > 0
            || events
                .iter()
                .filter(|e| matches!(e, Event::Delivery { .. }))
                .count()
                > 200
    );
}

#[test]
fn delivery_previews_are_pure_and_private_to_the_bowling_side() {
    use crate::delivery::{DeliveryFamily, DeliveryIntent, LengthBand, SideOfWicket};
    use crate::tracking::PlanWarning;
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 11)).unwrap();
    // Play to the first ball the human side bowls.
    let (team, menu) = loop {
        let step = s.step();
        if let Some(Decision::Bowl { team, options, .. }) =
            step.waiting.iter().find(|d| d.kind() == "bowl")
        {
            break (*team, options.menu.clone());
        }
        for d in &step.waiting {
            s.submit(auto_answer(d)).unwrap();
        }
    };
    assert_eq!(menu.lengths.len(), 6);
    assert_eq!(menu.lines.len(), 7);
    assert_eq!(menu.flights.is_empty(), !menu.style.is_spin());
    let yorker = menu
        .lengths
        .iter()
        .find(|l| l.band == LengthBand::Yorker)
        .unwrap()
        .length_m;
    let intent = |length_m: f64, line_m: f64, crease: f64| DeliveryIntent {
        family: DeliveryFamily::stock_for(menu.style),
        side: SideOfWicket::Over,
        crease,
        length_m,
        line_m,
        effort: 0.95,
        flight: 0.5,
        label: "test".into(),
    };
    let hash = s.state_hash();
    let pending = s.pending();
    let a = s.preview_delivery(team, &intent(yorker, 0.0, 0.3)).unwrap();
    let b = s.preview_delivery(team, &intent(yorker, 0.0, 0.3)).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.length, Some(LengthBand::Yorker));
    assert!((a.track.pitched.unwrap().x - yorker).abs() < 0.1);
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
    assert_eq!(s.state_hash(), hash);
    assert_eq!(s.pending(), pending);

    // Wider on the crease changes the angle in, not the target.
    let wide = s
        .preview_delivery(team, &intent(yorker, 0.0, 0.85))
        .unwrap();
    assert!(wide.track.release.off.abs() > a.track.release.off.abs());
    assert!((wide.track.stumps.unwrap().off - a.track.stumps.unwrap().off).abs() < 0.02);
    assert!(s
        .preview_delivery(team, &intent(6.0, 1.2, 0.3))
        .unwrap()
        .warnings
        .contains(&PlanWarning::Wide));

    // Only the human bowling side, and only with a valid plan.
    assert!(matches!(
        s.preview_delivery(1 - team, &intent(6.0, 0.0, 0.3)),
        Err(CommandError::NotHumanControlled { .. })
    ));
    assert!(matches!(
        s.preview_delivery(team, &intent(30.0, 0.0, 0.3)),
        Err(CommandError::InvalidValue { .. })
    ));

    // Bowling exactly the previewed plan.
    let bowl = Command::Bowl {
        team,
        orders: BowlingOrders {
            field: FieldOrder::Auto,
            delivery: DeliveryOrder::Plan {
                intent: intent(yorker, 0.0, 0.3),
            },
        },
    };
    s.submit(bowl).unwrap();
    let step = s.step();
    let tracked = step
        .events
        .iter()
        .find_map(|e| {
            if let Event::Delivery { delivery } = e {
                Some(&delivery.tracking)
            } else {
                None
            }
        })
        .unwrap();
    assert!((tracked.intended.pitched.unwrap().x - yorker).abs() < 0.1);
}

#[test]
fn the_ai_field_is_previewed_before_the_ball_and_then_set() {
    // Before each AI ball, the previewed field is where the fielders set up
    // (ring fielders then walk in 1.5 m as the ball is bowled).
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 5)).unwrap();
    let mut checked = 0;
    for _ in 0..400 {
        let hash = s.state_hash();
        let preview = s.auto_field().map(|field| s.preview_field(&field).unwrap());
        assert_eq!(s.state_hash(), hash, "previewing changes nothing");
        let step = s.step();
        let delivery = step.events.iter().find_map(|e| match e {
            Event::Delivery { delivery } => Some(delivery),
            _ => None,
        });
        if let (Some(preview), Some(delivery)) = (preview, delivery) {
            assert!(preview.legal && preview.positions.len() == 9);
            for spot in &preview.positions {
                let found = delivery.timeline.fielders.iter().any(|f| {
                    f.position == spot.name
                        && (f.start.x - spot.ground.x).hypot(f.start.y - spot.ground.y) <= 1.51
                });
                assert!(found, "{} does not start where it was previewed", spot.name);
            }
            checked += 1;
        }
        if step.complete {
            break;
        }
    }
    assert!(checked > 100, "only {checked} balls checked");

    // A human side: while choosing the opening bowler a field is suggested,
    // for the bowler the AI recommends; once the ball is theirs to plan, the
    // field is their own order and nothing is previewed.
    let mut human = MatchSession::new(config([Controller::Human, Controller::Human], 5)).unwrap();
    let mut suggested = false;
    for _ in 0..50 {
        let step = human.step();
        for d in &step.waiting {
            match d {
                Decision::ChooseBowler { recommended, .. } => {
                    let hash = human.state_hash();
                    let field = human
                        .auto_field()
                        .expect("a field for the recommended bowler");
                    assert_eq!(field, human.m.ai_field_for(*recommended));
                    assert!(human.preview_field(&field).unwrap().legal);
                    assert_eq!(human.state_hash(), hash);
                    suggested = true;
                }
                Decision::Bowl { .. } => {
                    assert!(suggested, "a field was suggested before the first ball");
                    assert!(human.auto_field().is_none());
                    return;
                }
                _ => {}
            }
        }
        for d in &step.waiting {
            human.submit(auto_answer(d)).unwrap();
        }
    }
    panic!("no bowling decision reached");
}

/// Plays matches in which team 0 bats to `plan` (feet chosen from what the
/// decision offers), returning team 0's deliveries.
fn bat_to_plan(
    plan: impl Fn(&BattingOptions) -> BattingOrders,
    seeds: &[u32],
) -> Vec<crate::events::DeliveryRecord> {
    let mut records = Vec::new();
    for &seed in seeds {
        let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], seed)).unwrap();
        let mut batting = 0;
        for _ in 0..5000 {
            let step = s.step();
            for e in &step.events {
                match e {
                    Event::InningsStarted { batting: b, .. } => batting = *b,
                    Event::Delivery { delivery } if batting == 0 => {
                        records.push(delivery.record.clone())
                    }
                    _ => {}
                }
            }
            if step.complete {
                break;
            }
            for d in &step.waiting {
                let command = match d {
                    Decision::Bat { team, options, .. } => {
                        assert!(options.feet.iter().all(|f| f.plan.fits(options.vs_spin)));
                        Command::Bat {
                            team: *team,
                            orders: plan(options),
                        }
                    }
                    other => auto_answer(other),
                };
                s.submit(command).unwrap();
            }
        }
    }
    records
}

#[test]
fn batting_plans_lean_the_batter_without_forcing_every_ball() {
    let seeds = [3, 4, 5];
    let leg_ground_charge = bat_to_plan(
        |o| BattingOrders {
            aggression: Some(0.6),
            area: Some(ScoringArea::LegSide),
            elevation: Some(Elevation::Ground),
            feet: Some(if o.vs_spin {
                FootPlan::Advance
            } else {
                FootPlan::Forward
            }),
            ..Default::default()
        },
        &seeds,
    );
    let off_air_merit = bat_to_plan(
        |_| BattingOrders {
            aggression: Some(0.6),
            area: Some(ScoringArea::OffSide),
            elevation: Some(Elevation::Air),
            feet: Some(FootPlan::OnMerit),
            ..Default::default()
        },
        &seeds,
    );
    let share = |records: &[crate::events::DeliveryRecord],
                 f: &dyn Fn(&crate::events::DeliveryRecord) -> bool| {
        let hits: Vec<_> = records
            .iter()
            .filter(|r| r.decision.shot != crate::batting::Shot::Leave)
            .collect();
        hits.iter().filter(|r| f(r)).count() as f64 / hits.len().max(1) as f64
    };
    let leg_shot = |r: &crate::events::DeliveryRecord| {
        ScoringArea::LegSide.overlap(crate::batting::spec(r.decision.shot).arc) > 0.5
    };
    let lofted = |r: &crate::events::DeliveryRecord| crate::batting::spec(r.decision.shot).lofted;
    let (leg_a, leg_b) = (
        share(&leg_ground_charge, &leg_shot),
        share(&off_air_merit, &leg_shot),
    );
    assert!(
        leg_a > leg_b + 0.08,
        "leg-side shots: looking to leg {leg_a:.2}, looking to off {leg_b:.2}"
    );
    assert!(leg_a < 0.8, "the ball still decides: {leg_a:.2} to leg");
    let (loft_a, loft_b) = (
        share(&leg_ground_charge, &lofted),
        share(&off_air_merit, &lofted),
    );
    assert!(
        loft_b > 1.5 * loft_a && loft_a > 0.0,
        "lofted shots: on the ground {loft_a:.2}, over the top {loft_b:.2}"
    );
    let charges = |records: &[crate::events::DeliveryRecord]| {
        records
            .iter()
            .filter(|r| {
                r.decision.premeditated == Some(crate::batting::footwork::Premeditation::Advance)
            })
            .count()
    };
    assert!(charges(&leg_ground_charge) > 10, "told to use the feet");
    assert_eq!(
        charges(&off_air_merit),
        0,
        "on merit, nothing is premeditated"
    );
}

/// A finished human-vs-AI match saved under the current model. Saves and
/// exports from users are only replayable, and only comparable, if every change
/// to simulated outcomes also changes `model_fingerprint()`. Regenerate after
/// bumping `MODEL_VERSION` with
/// `UPDATE_MODEL_GUARD=1 cargo test --release model_guard`.
#[test]
fn model_guard_replays_under_the_current_fingerprint() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/model-guard.json");
    if std::env::var_os("UPDATE_MODEL_GUARD").is_some() {
        let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 7)).unwrap();
        play_out(&mut s);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string(&s.save()).unwrap() + "\n").unwrap();
    }
    let saved: SavedMatch =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    match MatchSession::load(saved) {
        Ok(s) => assert!(s.is_complete()),
        Err(SessionError::IncompatibleVersion { .. }) => panic!(
            "The model fingerprint changed. Regenerate the guard: \
             UPDATE_MODEL_GUARD=1 cargo test --release model_guard"
        ),
        Err(error) => panic!(
            "Simulated outcomes changed but the model fingerprint did not ({error:?}). \
             Bump MODEL_VERSION in engine/src/lib.rs, then regenerate the guard: \
             UPDATE_MODEL_GUARD=1 cargo test --release model_guard"
        ),
    }
}
