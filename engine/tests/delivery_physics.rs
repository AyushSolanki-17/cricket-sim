//! Scenario tests for bowling geometry and ball behaviour (MASTER_SPEC §20.4).
//! Each states an invariant about the physics, not a preferred narrative.

mod common;

use common::bowler;
use cts_engine::ball::BallCondition;
use cts_engine::ballistics::{simulate_delivery, Atmosphere, Surface};
use cts_engine::content::BowlArchetype;
use cts_engine::delivery::execution::{
    bounce_ball, execute, release_lateral, ExecutionInput, Rhythm,
};
use cts_engine::delivery::{DeliveryFamily, DeliveryIntent, SideOfWicket};
use cts_engine::geometry::{y_to_off, End, Handedness};
use cts_engine::math::Vec3;
use cts_engine::pitch::{PitchProfile, PitchSurface};
use cts_engine::players::{BowlingArm, Player};
use cts_engine::rng::Rng;

fn atm() -> Atmosphere {
    Atmosphere {
        rho: 1.17,
        wind: Vec3::ZERO,
        cloud: 0.0,
    }
}

fn intent(
    family: DeliveryFamily,
    side: SideOfWicket,
    crease: f64,
    len: f64,
    line: f64,
) -> DeliveryIntent {
    DeliveryIntent {
        family,
        side,
        crease,
        length_m: len,
        line_m: line,
        effort: 1.0,
        flight: 0.5,
        label: String::new(),
    }
}

/// Mean (pitching length, off-positive movement off the pitch, off-positive movement in the air) over `n` deliveries.
fn bowl(
    p: &Player,
    it: &DeliveryIntent,
    hand: Handedness,
    pitch: &PitchSurface,
    n: u64,
) -> (f64, f64, f64, Vec<f64>) {
    let prof = p.bowling.as_ref().unwrap();
    let ball = BallCondition::new_white();
    let (mut len, mut turn, mut air) = (0.0, 0.0, 0.0);
    let mut lengths = Vec::new();
    for i in 0..n {
        let mut rng = Rng::from_seed(i);
        let inp = ExecutionInput {
            profile: prof,
            temperament: 60.0,
            intent: it,
            batter_hand: hand,
            ball: &ball,
            atm: &atm(),
            expected_surface: pitch.nominal_props(),
            fatigue: 0.0,
            pressure: 0.0,
            rhythm: Rhythm::default(),
        };
        let rel = execute(&inp, &mut rng);
        let path = simulate_delivery(
            rel.pos,
            rel.vel,
            rel.aero(&ball, 0.0),
            &atm(),
            bounce_ball(&ball),
            &mut Surface::Actual {
                pitch,
                end: End::A,
                rng: &mut rng,
            },
            -1.0,
            0.001,
        );
        // A full toss never pitches before the stumps: count it at "length" -1.
        let Some(b) = path.first_bounce().filter(|b| b.pos.x > 0.0) else {
            lengths.push(-1.0);
            len -= 1.0;
            continue;
        };
        let s = path.at_x(0.0).unwrap();
        let proj = b.pos.y + b.vel_in.y / b.vel_in.x * (0.0 - b.pos.x);
        let proj_air = rel.pos.y + rel.vel.y / rel.vel.x * (b.pos.x - rel.pos.x);
        len += b.pos.x;
        lengths.push(b.pos.x);
        turn += y_to_off(s.pos.y - proj, hand);
        air += y_to_off(b.pos.y - proj_air, hand);
    }
    (len / n as f64, turn / n as f64, air / n as f64, lengths)
}

#[test]
fn release_side_follows_arm_and_side_of_wicket() {
    let ra = bowler(BowlingArm::Right, BowlArchetype::SwingNewBall, 75.0);
    let la = bowler(BowlingArm::Left, BowlArchetype::SwingNewBall, 75.0);
    let lat =
        |p: &Player, side, crease| release_lateral(p.bowling.as_ref().unwrap(), side, crease).0;
    // Right-arm over releases from the bowler's left (-y), around from the right.
    assert!(lat(&ra, SideOfWicket::Over, 0.2) < 0.0);
    assert!(lat(&ra, SideOfWicket::Around, 0.2) > 0.0);
    assert!(lat(&la, SideOfWicket::Over, 0.2) > 0.0);
    // Wide of the crease is wider; around the wicket is wider than over at the same crease.
    assert!(
        lat(&ra, SideOfWicket::Over, 0.9).abs() > lat(&ra, SideOfWicket::Over, 0.1).abs() + 0.4
    );
    assert!(lat(&ra, SideOfWicket::Around, 0.2).abs() > lat(&ra, SideOfWicket::Over, 0.2).abs());
}

#[test]
fn left_arm_over_angles_across_a_right_hander() {
    let la = bowler(BowlingArm::Left, BowlArchetype::SwingNewBall, 75.0);
    let prof = la.bowling.as_ref().unwrap();
    let ball = BallCondition::new_white();
    let pitch = PitchSurface::new(PitchProfile::flat_batting(), 1);
    let it = intent(DeliveryFamily::SeamUp, SideOfWicket::Over, 0.5, 6.0, 0.25);
    let inp = ExecutionInput {
        profile: prof,
        temperament: 60.0,
        intent: &it,
        batter_hand: Handedness::Right,
        ball: &ball,
        atm: &atm(),
        expected_surface: pitch.nominal_props(),
        fatigue: 0.0,
        pressure: 0.0,
        rhythm: Rhythm::default(),
    };
    let rel = execute(&inp, &mut Rng::from_seed(5));
    // Released on the right-hander's leg side, travelling towards the off side.
    assert!(y_to_off(rel.pos.y, Handedness::Right) < 0.0);
    assert!(y_to_off(rel.vel.y, Handedness::Right) > 0.0);
}

#[test]
fn spin_turns_the_right_way_for_each_variety() {
    let pitch = PitchSurface::new(PitchProfile::slow_turner(), 2);
    let off = bowler(BowlingArm::Right, BowlArchetype::FingerSpinner, 75.0);
    let leg = bowler(BowlingArm::Right, BowlArchetype::WristSpinner, 75.0);
    let orth = bowler(BowlingArm::Left, BowlArchetype::FingerSpinner, 75.0);
    let stock = |_: &Player| intent(DeliveryFamily::StockSpin, SideOfWicket::Over, 0.3, 4.3, 0.1);
    let rhb = Handedness::Right;
    let (_, t_off, _, _) = bowl(&off, &stock(&off), rhb, &pitch, 40);
    let (_, t_leg, _, _) = bowl(&leg, &stock(&leg), rhb, &pitch, 40);
    let (_, t_orth, _, _) = bowl(&orth, &stock(&orth), rhb, &pitch, 40);
    let (_, t_goog, _, _) = bowl(
        &leg,
        &intent(DeliveryFamily::WrongUn, SideOfWicket::Over, 0.3, 4.3, 0.1),
        rhb,
        &pitch,
        40,
    );
    assert!(
        t_off < -0.08,
        "off-break should turn into a right-hander: {t_off}"
    );
    assert!(t_leg > 0.08, "leg-break should turn away: {t_leg}");
    assert!(
        t_orth > 0.06,
        "left-arm orthodox should turn away from a right-hander: {t_orth}"
    );
    assert!(
        t_goog < -0.06,
        "googly should turn into a right-hander: {t_goog}"
    );
    // Same off-break to a left-hander turns away.
    let (_, t_off_lhb, _, _) = bowl(&off, &stock(&off), Handedness::Left, &pitch, 40);
    assert!(t_off_lhb > 0.08, "{t_off_lhb}");
}

#[test]
fn a_turner_turns_more_than_a_flat_deck() {
    let off = bowler(BowlingArm::Right, BowlArchetype::FingerSpinner, 75.0);
    let it = intent(DeliveryFamily::StockSpin, SideOfWicket::Over, 0.3, 4.3, 0.1);
    let (_, flat, _, _) = bowl(
        &off,
        &it,
        Handedness::Right,
        &PitchSurface::new(PitchProfile::flat_batting(), 3),
        40,
    );
    let (_, turner, _, _) = bowl(
        &off,
        &it,
        Handedness::Right,
        &PitchSurface::new(PitchProfile::slow_turner(), 3),
        40,
    );
    assert!(
        turner.abs() > flat.abs() * 1.2,
        "flat {flat}, turner {turner}"
    );
}

#[test]
fn outswinger_swings_away_and_inswinger_in() {
    let p = bowler(BowlingArm::Right, BowlArchetype::SwingNewBall, 85.0);
    let pitch = PitchSurface::new(PitchProfile::green_seamer(), 4);
    let (_, _, out, _) = bowl(
        &p,
        &intent(
            DeliveryFamily::Outswinger,
            SideOfWicket::Over,
            0.2,
            4.0,
            0.25,
        ),
        Handedness::Right,
        &pitch,
        30,
    );
    let (_, _, inn, _) = bowl(
        &p,
        &intent(DeliveryFamily::Inswinger, SideOfWicket::Over, 0.2, 4.0, 0.0),
        Handedness::Right,
        &pitch,
        30,
    );
    assert!(out > 0.05, "outswing {out}");
    assert!(inn < -0.05, "inswing {inn}");
}

#[test]
fn yorker_skill_shows_in_execution() {
    let pitch = PitchSurface::new(PitchProfile::flat_batting(), 5);
    let good = bowler(BowlingArm::Right, BowlArchetype::DeathSpecialist, 90.0);
    let poor = bowler(BowlingArm::Right, BowlArchetype::PartTimeMedium, 35.0);
    let it = intent(DeliveryFamily::SeamUp, SideOfWicket::Over, 0.3, 1.25, 0.0);
    let hit = |p: &Player| {
        let (mean, _, _, ls) = bowl(p, &it, Handedness::Right, &pitch, 200);
        (
            mean,
            ls.iter().filter(|&&l| (0.4..=2.2).contains(&l)).count() as f64 / ls.len() as f64,
        )
    };
    let (gm, g) = hit(&good);
    let (_, p) = hit(&poor);
    assert!((gm - 1.25).abs() < 0.35, "aim is unbiased: {gm}");
    assert!(g > p + 0.1, "death specialist {g} vs part-timer {p}");
}

#[test]
fn overstepping_bowlers_bowl_no_balls() {
    let mut p = bowler(BowlingArm::Right, BowlArchetype::ExpressPace, 80.0);
    p.bowling.as_mut().unwrap().action.front_foot_margin_m = 0.0;
    let prof = p.bowling.as_ref().unwrap();
    let ball = BallCondition::new_white();
    let pitch = PitchSurface::new(PitchProfile::flat_batting(), 1);
    let it = intent(DeliveryFamily::SeamUp, SideOfWicket::Over, 0.2, 6.0, 0.2);
    let nb = (0..400)
        .filter(|&i| {
            let inp = ExecutionInput {
                profile: prof,
                temperament: 60.0,
                intent: &it,
                batter_hand: Handedness::Right,
                ball: &ball,
                atm: &atm(),
                expected_surface: pitch.nominal_props(),
                fatigue: 0.0,
                pressure: 0.0,
                rhythm: Rhythm::default(),
            };
            execute(&inp, &mut Rng::from_seed(i)).front_foot_no_ball
        })
        .count();
    // Landing centred on the line: about half are no-balls.
    assert!((120..=280).contains(&nb), "{nb}");
}

#[test]
fn painted_rough_zone_adds_turn_to_spin_deliveries_landing_there() {
    let spinner = bowler(BowlingArm::Right, BowlArchetype::WristSpinner, 85.0);
    let it = intent(DeliveryFamily::StockSpin, SideOfWicket::Over, 0.4, 6.0, 0.0);
    let bare = PitchSurface::new(PitchProfile::flat_batting(), 3);
    let mut prepared = PitchProfile::flat_batting();
    prepared.patches.push(cts_engine::pitch::PitchPatch {
        x_m: -4.0,
        y_m: 0.0,
        radius_m: 3.0,
        half_width_m: 1.32,
        hardness: 0.38,
        grass: 0.02,
        moisture: 0.02,
        abrasiveness: 0.98,
        unevenness: 0.72,
    });
    let rough = PitchSurface::new(prepared, 3);
    let (_, bare_turn, _, _) = bowl(&spinner, &it, Handedness::Right, &bare, 200);
    let (_, rough_turn, _, _) = bowl(&spinner, &it, Handedness::Right, &rough, 200);
    assert!(
        rough_turn.abs() > bare_turn.abs() + 0.02,
        "painted rough should grip more: bare {bare_turn}, rough {rough_turn}"
    );
}
