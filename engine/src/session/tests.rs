use super::*;
use crate::content::{catalog, TeamSheet};
use crate::rules::substitution::{SubstitutionRequest, SubstitutionWindow};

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
        Decision::TeamSheet {
            team, recommended, ..
        } => Command::TeamSheet {
            team: *team,
            sheet: recommended.clone(),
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

/// Answer every waiting decision as the AI would, making the AI's
/// substitution first when a decision recommends one.
fn answer_all(s: &mut MatchSession, mut waiting: Vec<Decision>) {
    while let Some(d) = waiting.first() {
        if let Some(sub) = d.impact_player().and_then(|ip| ip.recommended.clone()) {
            let team = d.team();
            s.submit(Command::Substitute {
                team,
                substitution: sub,
            })
            .unwrap();
            waiting = s.pending();
            continue;
        }
        s.submit(auto_answer(d)).unwrap();
        waiting.remove(0);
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
        answer_all(s, step.waiting);
    }
    panic!("match did not finish");
}

#[test]
fn ai_vs_ai_session_matches_the_headless_engine() {
    let mut s = MatchSession::new(config([Controller::Ai, Controller::Ai], 9)).unwrap();
    let events = play_out(&mut s);
    let mut m = Match::new(
        MatchSetup::new(
            9,
            crate::rules::Ruleset::ipl(),
            s.config.teams.clone(),
            Ground::from_spec(&s.config.ground),
            s.config.pitch.clone(),
            Default::default(),
        )
        .unwrap(),
    )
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
    assert!(!human.m.substitutions.is_empty());
    assert_eq!(ai.state_hash(), human.state_hash());
    // One human side: the AI side substitutes before the human is asked.
    let mut mixed = MatchSession::new(config([Controller::Human, Controller::Ai], 21)).unwrap();
    play_out(&mut mixed);
    assert_eq!(ai.state_hash(), mixed.state_hash());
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


// ── Team sheets and the Impact Player ────────────────────────────────────

/// Step, answering as the AI would but without its substitutions, until `done`.
fn advance_until(s: &mut MatchSession, done: impl Fn(&MatchSession) -> bool) {
    for _ in 0..5000 {
        if done(s) {
            return;
        }
        let step = s.step();
        assert!(!step.complete, "the match ended first");
        for d in &step.waiting {
            if done(s) {
                return;
            }
            s.submit(auto_answer(d)).unwrap();
        }
    }
    panic!("never reached");
}

fn sheet_decision(s: &MatchSession, team: usize) -> Option<(bool, TeamSheet)> {
    s.pending().into_iter().find_map(|d| match d {
        Decision::TeamSheet {
            team: t,
            bat_first,
            recommended,
            ..
        } if t == team => Some((bat_first, recommended)),
        _ => None,
    })
}

#[test]
fn ipl_sides_name_their_sheets_after_the_toss_and_both_are_revealed_together() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Human], 5)).unwrap();
    advance_until(&mut s, |s| sheet_decision(s, 0).is_some());
    let (bat_first_0, sheet_0) = sheet_decision(&s, 0).unwrap();
    let (bat_first_1, sheet_1) = sheet_decision(&s, 1).unwrap();
    assert_ne!(bat_first_0, bat_first_1);
    assert_eq!(sheet_0.players.len(), 11);
    assert_eq!(sheet_0.substitutes.len(), 5);
    assert!(s.m.innings.is_empty(), "no innings before the sheets are in");

    s.submit(Command::TeamSheet { team: 0, sheet: sheet_0.clone() }).unwrap();
    let step = s.step();
    assert!(!step.events.iter().any(|e| matches!(e, Event::TeamSheets { .. })));
    // Side 1 still sees only its own decision, and nothing of side 0's sheet.
    let view = s.view(Perspective::Team { team: 1 });
    assert!(view.waiting.iter().all(|d| d.team() == 1 && d.kind() == "team_sheet"));
    assert!(view.teams[0].substitutes.is_empty());

    s.submit(Command::TeamSheet { team: 1, sheet: sheet_1.clone() }).unwrap();
    let events = s.step().events;
    let sheets = events.iter().position(|e| matches!(e, Event::TeamSheets { .. })).unwrap();
    let started = events.iter().position(|e| matches!(e, Event::InningsStarted { .. })).unwrap();
    assert!(sheets < started);
    let view = s.view(Perspective::Spectator);
    assert_eq!(view.teams[0].substitutes, sheet_0.substitutes);
    assert_eq!(view.teams[1].players.iter().map(|p| p.id).collect::<Vec<_>>(), sheet_1.players);
}

#[test]
fn invalid_team_sheets_are_rejected() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 5)).unwrap();
    advance_until(&mut s, |s| sheet_decision(s, 0).is_some());
    let (_, good) = sheet_decision(&s, 0).unwrap();
    let view = s.view(Perspective::Spectator);
    let squad = &view.teams[0];
    let reject = |s: &mut MatchSession, sheet: TeamSheet, needle: &str| {
        match s.submit(Command::TeamSheet { team: 0, sheet }) {
            Err(CommandError::InvalidTeamSheet { reason }) => {
                assert!(reason.contains(needle), "{reason:?} should mention {needle:?}")
            }
            other => panic!("expected a rejection mentioning {needle:?}, got {other:?}"),
        }
    };
    let mut short = good.clone();
    short.players.pop();
    reject(&mut s, short, "needs 11 players");
    let mut twice = good.clone();
    twice.substitutes[0] = twice.players[3];
    reject(&mut s, twice, "named twice");
    let mut many = good.clone();
    many.substitutes = squad
        .bench
        .iter()
        .map(|p| p.id)
        .filter(|id| !good.players.contains(id))
        .take(6)
        .collect();
    reject(&mut s, many, "at most 5 substitutes");
    let mut stranger = good.clone();
    stranger.substitutes[0] = 999;
    reject(&mut s, stranger, "not in the squad");
    let mut no_keeper = good.clone();
    no_keeper.keeper = good.substitutes[0];
    reject(&mut s, no_keeper, "wicketkeeper");
    // A fifth overseas player in the XI.
    let overseas = |id: PlayerId| squad.players.iter().chain(&squad.bench).any(|p| p.id == id && p.overseas);
    let xi_overseas = good.players.iter().filter(|&&id| overseas(id)).count();
    if xi_overseas == 4 {
        let extra = squad.bench.iter().find(|p| p.overseas).unwrap().id;
        let local = *good
            .players
            .iter()
            .find(|&&id| !overseas(id) && id != good.keeper && id != good.captain)
            .unwrap();
        let mut five = good.clone();
        five.players = good.players.iter().map(|&id| if id == local { extra } else { id }).collect();
        five.substitutes.retain(|&id| id != extra);
        reject(&mut s, five, "5 overseas players");
    }
    s.submit(Command::TeamSheet { team: 0, sheet: good }).unwrap();
}

/// The first decision of `team` that offers the Impact Player in `window`.
fn impact_offer(s: &MatchSession, team: usize) -> Option<ImpactOptions> {
    s.pending()
        .iter()
        .filter(|d| d.team() == team)
        .find_map(|d| d.impact_player().cloned())
}

#[test]
fn a_human_side_brings_on_its_impact_player_once() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 11)).unwrap();
    advance_until(&mut s, |s| {
        s.m.innings.len() == 2 && impact_offer(s, 0).is_some()
    });
    let offer = impact_offer(&s, 0).unwrap();
    assert_eq!(offer.window, SubstitutionWindow::InningsStart);
    let team = &s.m.setup.teams[0];
    let out = *offer
        .out
        .iter()
        .find(|&&id| id != team.keeper && id != team.captain)
        .unwrap();
    let player_in = offer.player_in[0];
    s.submit(Command::Substitute {
        team: 0,
        substitution: SubstitutionRequest { out, player_in, captain: None, bat_at: None },
    })
    .unwrap();
    let team = &s.m.setup.teams[0];
    assert!(team.is_playing(player_in) && !team.is_playing(out));
    assert!(team.bench.iter().any(|p| p.id == out));
    assert!(impact_offer(&s, 0).is_none(), "one Impact Player per side");
    let again = s.submit(Command::Substitute {
        team: 0,
        substitution: SubstitutionRequest { out: player_in, player_in: out, captain: None, bat_at: None },
    });
    assert!(again.is_err());

    let from = s.m.records.len();
    play_out(&mut s);
    let inn = &s.m.innings[1];
    for r in &s.m.records[from..] {
        assert_ne!(r.bowler, out, "the replaced player bowled");
        assert!(r.striker != out && r.non_striker != out, "the replaced player batted");
    }
    if inn.batting == 0 {
        assert!(inn.order.contains(&player_in) && !inn.yet_to_bat().contains(&out));
    }
    let subs: Vec<_> = s.m.substitutions.iter().filter(|x| x.team == 0).collect();
    assert_eq!(subs.len(), 1);
}

#[test]
fn the_captain_must_be_handed_over_when_the_captain_leaves() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 11)).unwrap();
    advance_until(&mut s, |s| impact_offer(s, 0).is_some());
    let offer = impact_offer(&s, 0).unwrap();
    let team = &s.m.setup.teams[0];
    let (captain, player_in) = (team.captain, offer.player_in[0]);
    assert!(offer.out.contains(&captain), "the captain can leave before the innings");
    let req = |c| SubstitutionRequest { out: captain, player_in, captain: c, bat_at: None };
    let err = s.submit(Command::Substitute { team: 0, substitution: req(None) });
    assert!(matches!(err, Err(CommandError::InvalidSubstitution { reason }) if reason.contains("new captain")));
    let deputy = *offer.out.iter().find(|&&id| id != captain).unwrap();
    s.submit(Command::Substitute { team: 0, substitution: req(Some(deputy)) }).unwrap();
    assert_eq!(s.m.setup.teams[0].captain, deputy);
}

#[test]
fn an_overseas_substitute_cannot_join_an_xi_of_four_overseas_players() {
    let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], 11)).unwrap();
    advance_until(&mut s, |s| sheet_decision(s, 0).is_some());
    let (_, mut sheet) = sheet_decision(&s, 0).unwrap();
    let team = &s.m.setup.teams[0];
    let overseas = |id| team.player(id).overseas;
    assert_eq!(sheet.players.iter().filter(|&&id| overseas(id)).count(), 4);
    let foreign = team.bench.iter().find(|p| p.overseas).unwrap().id;
    sheet.substitutes[0] = foreign;
    s.submit(Command::TeamSheet { team: 0, sheet }).unwrap();
    advance_until(&mut s, |s| impact_offer(s, 0).is_some());
    let offer = impact_offer(&s, 0).unwrap();
    assert!(!offer.player_in.contains(&foreign));
    let out = *offer.out.iter().find(|&&id| id != s.m.setup.teams[0].captain && id != s.m.setup.teams[0].keeper).unwrap();
    let err = s.submit(Command::Substitute {
        team: 0,
        substitution: SubstitutionRequest { out, player_in: foreign, captain: None, bat_at: None },
    });
    assert!(matches!(err, Err(CommandError::InvalidSubstitution { reason }) if reason.contains("overseas")));
}

/// A human fielding side replaces its bowler after a wicket mid-over.
fn interrupted_over() -> (MatchSession, PlayerId, PlayerId) {
    for seed in 1..40 {
        let mut s = MatchSession::new(config([Controller::Human, Controller::Ai], seed)).unwrap();
        let mid_over_wicket = |s: &MatchSession| {
            let Some(inn) = s.m.current() else { return false };
            inn.bowling == 0
                && inn.over_legal > 0
                && inn.over_legal < 6
                && impact_offer(s, 0).is_some_and(|o| o.window == SubstitutionWindow::Wicket)
                && s.pending().iter().any(|d| matches!(d, Decision::Bowl { .. }))
        };
        let mut found = false;
        for _ in 0..5000 {
            if mid_over_wicket(&s) {
                found = true;
                break;
            }
            let step = s.step();
            if step.complete {
                break;
            }
            for d in &step.waiting {
                if mid_over_wicket(&s) {
                    break;
                }
                s.submit(auto_answer(d)).unwrap();
            }
        }
        if !found {
            continue;
        }
        let bowler = s.m.current().unwrap().bowler.unwrap();
        let offer = impact_offer(&s, 0).unwrap();
        let player_in = *offer
            .player_in
            .iter()
            .find(|&&id| s.m.setup.teams[0].player(id).bowling.is_some())
            .unwrap_or(&offer.player_in[0]);
        let captain = (bowler == s.m.setup.teams[0].captain)
            .then(|| *offer.out.iter().find(|&&id| id != bowler).unwrap());
        s.submit(Command::Substitute {
            team: 0,
            substitution: SubstitutionRequest { out: bowler, player_in, captain, bat_at: None },
        })
        .unwrap();
        return (s, bowler, player_in);
    }
    panic!("no mid-over wicket with the human side bowling");
}

#[test]
fn a_bowler_replaced_mid_over_leaves_the_over_to_someone_else() {
    let (mut s, out, player_in) = interrupted_over();
    let inn = s.m.current().unwrap();
    let (over, before) = (inn.over_index(), inn.over_legal);
    let previous = inn.last_over_bowler;
    assert!(inn.over_interrupted());
    let decision = s.pending().into_iter().find(|d| d.kind() == "choose_bowler").unwrap();
    let Decision::ChooseBowler { eligible, resuming, recommended, .. } = decision else {
        unreachable!()
    };
    assert!(resuming);
    let ids: Vec<PlayerId> = eligible.iter().map(|b| b.player).collect();
    assert!(!ids.contains(&out) && !ids.contains(&player_in));
    assert!(previous.is_none_or(|p| !ids.contains(&p)));
    s.submit(Command::ChooseBowler { team: 0, bowler: recommended }).unwrap();
    let inn = s.m.current().unwrap();
    assert_eq!((inn.over_index(), inn.over_legal), (over, before), "the over carries on");

    let innings = s.m.innings.len() - 1;
    let finished = |s: &MatchSession| {
        s.m.innings.len() - 1 != innings || s.m.current().is_none_or(|i| i.over_index() > over)
    };
    advance_until(&mut s, |s| finished(s) || s.pending().iter().any(|d| d.kind() == "choose_bowler"));
    let over_balls: Vec<_> = s
        .m
        .records
        .iter()
        .filter(|r| r.innings == innings && r.over == over)
        .collect();
    let bowlers: std::collections::BTreeSet<_> = over_balls.iter().map(|r| r.bowler).collect();
    assert_eq!(bowlers, [out, recommended].into_iter().collect(), "two bowlers shared the over");
    let legal = over_balls.iter().filter(|r| r.adjudication.legal).count();
    let inn = &s.m.innings[innings];
    if inn.complete {
        assert!(legal <= 6);
    } else {
        assert_eq!(legal, 6, "the over was completed");
        // The finisher cannot bowl the next over.
        let Some(Decision::ChooseBowler { eligible, resuming, .. }) =
            s.pending().into_iter().find(|d| d.kind() == "choose_bowler")
        else {
            panic!("the next over needs a bowler");
        };
        assert!(!resuming);
        assert!(eligible.iter().all(|b| b.player != recommended && b.player != out));
        assert_eq!(inn.last_over_bowler, Some(recommended));
    }
    eprintln!("interrupted over {over}: {before} balls by {out}, finished by {recommended}");
}

#[test]
fn saves_replay_team_sheets_substitutions_and_interrupted_overs() {
    let (mut s, _, _) = interrupted_over();
    play_out(&mut s);
    let saved = s.save();
    assert!(saved.commands.iter().any(|c| c.kind() == "substitute"));
    assert!(saved.commands.iter().any(|c| c.kind() == "team_sheet"));
    let loaded = MatchSession::load(saved.clone()).unwrap();
    assert_eq!(loaded.state_hash(), saved.state_hash);
}

#[test]
fn formats_that_are_not_playable_are_rejected_and_fixed_xis_skip_the_sheets() {
    let mut c = config([Controller::Human, Controller::Ai], 3);
    c.rules = crate::rules::presets::t20i();
    assert!(matches!(
        MatchSession::new(c.clone()),
        Err(SessionError::InvalidConfig { reason }) if reason.contains("not available yet")
    ));
    // Under T20I conditions the configured XI plays and nobody substitutes.
    c.rules.playable = true;
    let mut s = MatchSession::new(c).unwrap();
    for _ in 0..5000 {
        let step = s.step();
        if step.complete {
            break;
        }
        for d in &step.waiting {
            assert_ne!(d.kind(), "team_sheet");
            assert!(d.impact_player().is_none());
            s.submit(auto_answer(d)).unwrap();
        }
    }
    assert!(s.is_complete() && s.m.substitutions.is_empty() && s.m.sheets.is_none());
    assert!(s.m.records.iter().all(|r| r.adjudication.no_ball
        != Some(crate::rules::NoBallReason::BouncerLimit) || r.adjudication.counts_as_bouncer));
}
