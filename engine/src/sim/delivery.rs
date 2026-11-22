//! Resolving one delivery end to end (MASTER_SPEC §5, §28.1).
//!
//! plan → execute → true flight → perception → decision → contact →
//! (hit flight → fielding → running) or (pad/stumps/keeper) → facts → rules.
//!
//! Each stage draws from its own keyed random stream so the chain is
//! reproducible and a change to one stage does not reshuffle the others.
//!
//! Decisions (field, delivery plan, batting intent) arrive as
//! [`DeliveryOrders`]; whether a human or the AI made them is invisible here.

use crate::ball::BallCondition;
use crate::ballistics::{
    simulate_delivery, simulate_hit, Atmosphere, DeliveryPath, HitPath, PathSample, Surface,
};
use crate::batting::contact::{resolve as resolve_contact, ContactInput, ContactKind};
use crate::batting::decision::{decide, BattingIntent, DecisionInput, FielderSpot};
use crate::batting::footwork::{self, commit, premeditate};
use crate::batting::knowledge::ShotKnowledge;
use crate::batting::perception::{perceive, PerceptionInput};
use crate::batting::technique::{self as technique, TechniqueFlaw};
use crate::batting::{spec, BatPlane, Footwork, Shot};
use crate::conditions::ConditionsRead;
use crate::content::Team;
use crate::delivery::execution::{bounce_ball, execute, plan, ExecutionInput, Release, Rhythm};
use crate::delivery::{line, DeliveryIntent, LengthBand};
use crate::environment::Weather;
use crate::events::*;
use crate::fielding::FieldSetting;
use crate::fielding::{
    catch_probability, direct_hit_probability, find_interception, label_for, named_spots,
    pickup_probability, spill_velocity, throw_time, time_to_cover, Fielder, InterceptKind,
};
use crate::geometry::*;
use crate::ground::{Ground, GroundView};
use crate::math::{clamp, deg, Vec2, Vec3};
use crate::pitch::PitchSurface;
use crate::players::{n, Player, PlayerId};
use crate::rng::{MatchSeed, Rng, Stream};
use crate::rules::state::Innings;
use crate::rules::{adjudicate, DeliveryFacts, DismissalFact, DismissalKind, Ruleset, WideReason};
use crate::running::{self, BallReturn, RunContext, RunEnd};
use crate::tactics::{expected_swing, react_to_early_movement, Phase, RecentBall, Situation};
use crate::timeline::{MoveAction, Timeline, Trace};
use crate::tracking::{
    self, stumps_verdict, DeliveryPreview, DeliveryTracking, Interceptor, PlanWarning,
    StumpsVerdict,
};

pub struct DeliveryContext<'a> {
    pub rules: &'a Ruleset,
    pub seed: MatchSeed,
    pub innings_index: usize,
    pub seq: u32,
    pub inn: &'a Innings,
    pub batting: &'a Team,
    pub bowling: &'a Team,
    pub ground: &'a Ground,
    pub pitch: &'a PitchSurface,
    pub weather: &'a Weather,
    pub ball: &'a BallCondition,
    pub striker_end: End,
    pub rhythm: Rhythm,
    pub fatigue: f64,
    pub explore: bool,
    pub orders: &'a DeliveryOrders,
    /// This bowler's recent balls in the innings, most recent first.
    pub recent: &'a [RecentBall],
    /// What both sides believe the conditions are doing.
    pub conditions: &'a ConditionsRead,
}

/// Everything decided before the ball is bowled.
#[derive(Clone, Debug)]
pub struct DeliveryOrders {
    pub field: FieldSetting,
    pub intent: DeliveryIntent,
    pub batting: BattingIntent,
    /// 0..1 appetite for risk between the wickets.
    pub running: f64,
}

/// Physical side effects for the match to apply after the delivery.
pub struct Wear {
    pub pitch_impacts: Vec<(Vec2, f64)>,
    pub footmark_side: f64,
    pub outfield_contacts: u32,
}

pub struct DeliveryOutcome {
    pub record: DeliveryRecord,
    pub timeline: Timeline,
    pub tracking: DeliveryTracking,
    pub run_out_end: Option<RunEnd>,
    pub wear: Wear,
}

/// Where the ball ended up after fielding.
struct FieldPlay {
    caught_by: Option<usize>,
    hold: Option<(usize, f64, Vec2)>,
    boundary: Option<(u32, f64)>,
    events: Vec<FieldingEvent>,
    contacts: u32,
    end: Vec3,
}

const KEEPER: usize = 9;
const BOWLER: usize = 10;
/// How fast (m/s) and how far (m) the keeper shuffles across to the line.
const KEEPER_SHUFFLE_MS: f64 = 3.0;
const KEEPER_SHUFFLE_MAX: f64 = 1.5;

fn build_fielders<'a>(
    field: &FieldSetting,
    positions: &[Vec2],
    spots: &[(&'static str, Vec2)],
    team: &'a Team,
    keeper_pos: Vec2,
    bowler: &'a Player,
    bowler_pos: Vec2,
) -> Vec<Fielder<'a>> {
    let keeper = team.keeper();
    let assigned = |id: PlayerId| field.fielders.iter().any(|f| f.player == Some(id));
    let mut pool = team
        .players
        .iter()
        .filter(|p| p.id != keeper.id && p.id != bowler.id && !assigned(p.id));
    let mut fs: Vec<Fielder> = field
        .fielders
        .iter()
        .zip(positions)
        .map(|(place, pos)| {
            let p = place
                .player
                .and_then(|id| team.players.iter().find(|p| p.id == id))
                .unwrap_or_else(|| pool.next().expect("nine fielders"));
            // Named for the spot they stand on, not the placement's name,
            // which goes stale when the captain drags a fielder.
            let label = label_for(&place.name, *pos, spots);
            // Fielders in the ring walk in as the ball is bowled: closer and already moving.
            let walk_in = pos.len() > 12.0 && inside_inner_circle(*pos);
            let pos = if walk_in {
                *pos - pos.normalized() * 1.5
            } else {
                *pos
            };
            Fielder {
                id: p.id,
                label,
                pos,
                skills: &p.fielding,
                physical: &p.physical,
                is_keeper: false,
                is_bowler: false,
                delay: if walk_in { -0.1 } else { 0.0 },
            }
        })
        .collect();
    fs.push(Fielder {
        id: keeper.id,
        label: "wicketkeeper".into(),
        pos: keeper_pos,
        skills: &keeper.fielding,
        physical: &keeper.physical,
        is_keeper: true,
        is_bowler: false,
        delay: 0.0,
    });
    // Still finishing the follow-through: no head start on the ball.
    fs.push(Fielder {
        id: bowler.id,
        label: "bowler".into(),
        pos: bowler_pos,
        skills: &bowler.fielding,
        physical: &bowler.physical,
        is_keeper: false,
        is_bowler: true,
        delay: 0.05,
    });
    fs
}

fn ball_return(f: &Fielder, idx: usize, t_hold: f64, at: Vec2) -> BallReturn {
    let k = Vec2::ZERO;
    let b = Vec2::new(PITCH_LENGTH, 0.0);
    let mut throw = [throw_time(f, at, k), throw_time(f, at, b)];
    if idx == KEEPER && at.dist(k) < 3.0 {
        throw[0] = 0.1 + at.dist(k) / 5.0;
    }
    if idx == BOWLER && at.dist(b) < 3.0 {
        throw[1] = 0.1 + at.dist(b) / 5.0;
    }
    let (dk, db) = (at.dist(k), at.dist(b));
    BallReturn {
        t_hold,
        throw,
        gather: [0.25, 0.35],
        direct_hit: [direct_hit_probability(f, dk), direct_hit_probability(f, db)],
        can_shy: dk.min(db) < 30.0,
    }
}

/// Chase the ball with the fielders until someone holds it or it reaches the rope.
fn field_ball(
    mut path: HitPath,
    fielders: &mut [Fielder],
    gv: GroundView,
    atm: &Atmosphere,
    rng: &mut Rng,
    trace: &mut Trace,
) -> FieldPlay {
    let mut play = FieldPlay {
        caught_by: None,
        hold: None,
        boundary: None,
        events: Vec::new(),
        contacts: path.ground_contacts,
        end: path.end().pos,
    };
    let mut touched = false;
    for _ in 0..5 {
        let t_start = path.samples[0].t;
        let ic = find_interception(&path, fielders, &[], t_start);
        let rope_t = path.rope.map(|r| r.t);
        match ic {
            Some(ic) if rope_t.is_none_or(|rt| ic.t < rt) => {
                trace.ball_path(path.samples.iter().map(|s| (s.t, s.pos)), ic.t, 0.03);
                let f = &fielders[ic.fielder];
                let (t0, t1) = (t_start + f.reaction().max(0.0), ic.t - ic.margin.max(0.0));
                let mv = |trace: &mut Trace, action| {
                    trace.fielder_move(ic.fielder, t0, t1, ic.ball.xy(), action)
                };
                if ic.kind == InterceptKind::Catch && !touched {
                    let out = ic.ball.xy() + path.at_time(ic.t).vel.xy().normalized() * 1.5;
                    let near_rope = !gv.contains(out);
                    let p = catch_probability(&ic, f, near_rope, ic.t - t_start);
                    if rng.chance(p) {
                        mv(trace, MoveAction::Catch);
                        play.events.push(FieldingEvent {
                            fielder: f.id,
                            position: f.label.clone(),
                            kind: FieldingEventKind::Caught,
                            t: ic.t,
                            difficulty: 1.0 - p,
                        });
                        play.caught_by = Some(ic.fielder);
                        play.hold = Some((ic.fielder, ic.t, ic.ball.xy()));
                        play.end = ic.ball;
                        return play;
                    }
                    mv(trace, MoveAction::Drop);
                    play.events.push(FieldingEvent {
                        fielder: f.id,
                        position: f.label.clone(),
                        kind: FieldingEventKind::Dropped,
                        t: ic.t,
                        difficulty: 1.0 - p,
                    });
                } else {
                    let p = pickup_probability(&ic, f);
                    if rng.chance(p) {
                        mv(
                            trace,
                            if ic.dive {
                                MoveAction::Dive
                            } else {
                                MoveAction::Field
                            },
                        );
                        let kind = if ic.dive {
                            FieldingEventKind::DiveStop
                        } else {
                            FieldingEventKind::Fielded
                        };
                        play.events.push(FieldingEvent {
                            fielder: f.id,
                            position: f.label.clone(),
                            kind,
                            t: ic.t,
                            difficulty: 1.0 - p,
                        });
                        let gather = if ic.dive { 0.6 } else { 0.12 };
                        play.hold = Some((ic.fielder, ic.t + gather, ic.ball.xy()));
                        play.end = ic.ball;
                        return play;
                    }
                    mv(trace, MoveAction::Misfield);
                    play.events.push(FieldingEvent {
                        fielder: f.id,
                        position: f.label.clone(),
                        kind: FieldingEventKind::Misfield,
                        t: ic.t,
                        difficulty: 1.0 - p,
                    });
                }
                // Dropped or fumbled: the ball squirts away from the fielder.
                touched = true;
                let incoming = path.at_time(ic.t).vel;
                let spill = if ic.dive && ic.kind == InterceptKind::Ground {
                    incoming * 0.45
                } else {
                    spill_velocity(rng, incoming)
                };
                let i = ic.fielder;
                fielders[i].pos = ic.ball.xy();
                fielders[i].delay = 0.7;
                path = simulate_hit(
                    Vec3::new(ic.ball.x, ic.ball.y, ic.ball.z.max(BALL_RADIUS)),
                    spill,
                    ic.t,
                    atm,
                    &gv.ground.outfield,
                    gv,
                    0.01,
                );
                play.contacts += path.ground_contacts;
            }
            _ => {
                if let Some(r) = path.rope {
                    trace.ball_path(path.samples.iter().map(|s| (s.t, s.pos)), r.t, 0.03);
                    let runs = if r.on_the_full && !touched { 6 } else { 4 };
                    play.boundary = Some((runs, r.t));
                    play.end = r.pos;
                    return play;
                }
                // The ball stopped short of everyone: nearest fielder walks to it.
                let end = path.end();
                let (i, t) = fielders
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        (
                            i,
                            end.t.max(
                                path.samples[0].t
                                    + f.reaction()
                                    + time_to_cover(
                                        f.pos.dist(end.pos.xy()),
                                        f.physical.accel_ms2,
                                        f.physical.sprint_ms,
                                    ),
                            ),
                        )
                    })
                    .fold((0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
                trace.ball_path(path.samples.iter().map(|s| (s.t, s.pos)), end.t, 0.04);
                trace.fielder_move(
                    i,
                    path.samples[0].t + fielders[i].reaction().max(0.0),
                    t,
                    end.pos.xy(),
                    MoveAction::Field,
                );
                play.events.push(FieldingEvent {
                    fielder: fielders[i].id,
                    position: fielders[i].label.clone(),
                    kind: FieldingEventKind::Fielded,
                    t,
                    difficulty: 0.0,
                });
                play.hold = Some((i, t + 0.2, end.pos.xy()));
                play.end = end.pos;
                return play;
            }
        }
    }
    // Pathological chain of fumbles: whoever is nearest finally gathers it.
    let end = path.end();
    trace.ball_path(path.samples.iter().map(|s| (s.t, s.pos)), end.t, 0.04);
    play.hold = Some((KEEPER, end.t + 1.0, end.pos.xy()));
    play.end = end.pos;
    play
}

#[derive(Default)]
struct PlayState {
    dismissal: Option<DismissalFact>,
    events: Vec<FieldingEvent>,
    ret: Option<BallReturn>,
    holder: Option<PlayerId>,
    holder_index: Option<usize>,
    hold_at: Vec2,
    boundary_t: Option<f64>,
    contacts: u32,
}

fn apply_play(
    play: FieldPlay,
    fielders: &[Fielder],
    striker: PlayerId,
    st: &mut PlayState,
    facts: &mut DeliveryFacts,
) -> Vec3 {
    st.events.extend(play.events);
    st.contacts += play.contacts;
    if let Some(i) = play.caught_by {
        st.dismissal = Some(DismissalFact {
            kind: DismissalKind::Caught,
            batter: striker,
            fielder: Some(fielders[i].id),
        });
    }
    if let Some((runs, t)) = play.boundary {
        facts.boundary = Some(runs);
        st.boundary_t = Some(t);
    }
    if let Some((i, t, at)) = play.hold {
        st.ret = Some(ball_return(&fielders[i], i, t, at));
        st.holder = Some(fielders[i].id);
        st.holder_index = Some(i);
        st.hold_at = at;
    }
    play.end
}

/// Did a ball deflected off the bat run back into the stumps?
fn played_on(hit: &HitPath) -> bool {
    for w in hit.samples.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.pos.x > 0.0 && b.pos.x <= 0.0 {
            let f = a.pos.x / (a.pos.x - b.pos.x);
            let p = a.pos + (b.pos - a.pos) * f;
            return p.y.abs() <= WICKET_HALF_WIDTH + BALL_RADIUS
                && p.z <= BAIL_TOP + BALL_RADIUS * 0.5;
        }
        if b.t - hit.samples[0].t > 0.6 {
            break;
        }
    }
    false
}

fn hits_stumps(path: &DeliveryPath) -> bool {
    path.at_x(0.0)
        .is_some_and(|s| stumps_verdict(&s) != StumpsVerdict::Missing)
}

/// Legality facts that follow from the ball's flight alone.
struct FlightFacts {
    beamer: bool,
    short_pitched: bool,
    above_head: bool,
    wide_line: Option<WideReason>,
}

fn flight_facts(
    path: &DeliveryPath,
    hand: Handedness,
    height: f64,
    rules: &Ruleset,
) -> FlightFacts {
    let h = height;
    let at_crease = path.at_x(POPPING_CREASE);
    let pitched_before_crease = path
        .first_bounce()
        .is_some_and(|b| b.pos.x >= POPPING_CREASE);
    let crease_z = at_crease.map(|s| s.pos.z).unwrap_or(0.0);
    let crease_off = at_crease.map(|s| y_to_off(s.pos.y, hand)).unwrap_or(0.0);
    FlightFacts {
        // Approximate waist height (52% of standing height), evaluated at the
        // popping crease. A shorter batter therefore has a lower beamer limit.
        beamer: !pitched_before_crease && crease_z > 0.52 * h,
        // Shoulder height is approximately 80% of standing height.
        short_pitched: pitched_before_crease && crease_z > 0.80 * h,
        above_head: pitched_before_crease && crease_z > h + 0.05,
        wide_line: if crease_off > rules.off_side_wide_line {
            Some(WideReason::OffSide)
        } else if crease_off < -(WICKET_HALF_WIDTH + BALL_RADIUS + 0.02) {
            Some(WideReason::DownLeg)
        } else {
            None
        },
    }
}

/// A release flown as the bowler aimed it, over the pitch they expect.
fn fly_intended(r: &Release, inp: &ExecutionInput) -> DeliveryPath {
    simulate_delivery(
        r.pos,
        r.planned.vel,
        r.planned_aero(inp.ball, inp.atm.cloud),
        inp.atm,
        bounce_ball(inp.ball),
        &mut Surface::Expected(inp.expected_surface),
        -0.5,
        0.002,
    )
}

/// Everything needed to preview a planned delivery.
pub struct PlanInput<'a> {
    pub rules: &'a Ruleset,
    pub bowler: &'a Player,
    pub striker: &'a Player,
    pub intent: &'a DeliveryIntent,
    pub pitch: &'a PitchSurface,
    pub weather: &'a Weather,
    pub ball: &'a BallCondition,
    pub striker_end: End,
    pub fatigue: f64,
    pub bouncers_left: u32,
}

/// What a planned delivery does if bowled exactly as meant, on the pitch the
/// bowler expects. Pure: no random draws, no state.
pub fn preview_delivery(p: &PlanInput) -> DeliveryPreview {
    let prof = p
        .bowler
        .bowling
        .as_ref()
        .expect("previewed bowler can bowl");
    let hand = p.striker.bats;
    let atm = Atmosphere {
        rho: p.weather.air_density(),
        wind: p.weather.wind_world(p.striker_end),
        cloud: p.weather.cloud_cover,
    };
    let inp = ExecutionInput {
        profile: prof,
        temperament: p.bowler.mental.temperament,
        intent: p.intent,
        batter_hand: hand,
        ball: p.ball,
        atm: &atm,
        expected_surface: p.pitch.nominal_props(),
        fatigue: p.fatigue,
        pressure: 0.0,
        rhythm: Rhythm::default(),
    };
    let release = plan(&inp);
    let path = fly_intended(&release, &inp);
    let track = tracking::track(&path, release.pos, release.vel, hand, None);
    let ff = flight_facts(&path, hand, p.striker.physical.height_m, p.rules);
    let back_foot_margin = RETURN_CREASE_HALF - release.back_foot_lateral.abs();
    let mut warnings = Vec::new();
    if ff.wide_line.is_some() {
        warnings.push(PlanWarning::Wide);
    }
    if ff.above_head {
        warnings.push(PlanWarning::AboveHead);
    }
    if ff.beamer {
        warnings.push(PlanWarning::Beamer);
    }
    if ff.short_pitched {
        warnings.push(if p.bouncers_left == 0 {
            PlanWarning::BouncerLimit
        } else {
            PlanWarning::UsesBouncer
        });
    }
    if release.back_foot_no_ball {
        warnings.push(PlanWarning::BackFootNoBall);
    } else if back_foot_margin < 0.08 {
        warnings.push(PlanWarning::BackFootRisk);
    }
    if track.pitched.is_none() {
        warnings.push(PlanWarning::FullToss);
    }
    DeliveryPreview {
        length: track
            .pitched
            .map(|b| LengthBand::classify(b.x, prof.style.is_spin())),
        line: line::describe(track.stumps.map(|s| s.off).unwrap_or(p.intent.line_m)).to_string(),
        back_foot_margin,
        warnings,
        track,
    }
}

/// Where the batter's legs and body are for this shot, and whether the ball hits them.
fn body_contact(
    path: &DeliveryPath,
    (pad_x, pad_c): (f64, f64),
    ducking: bool,
    height: f64,
    hand: Handedness,
) -> Option<(PathSample, bool)> {
    let p = path.at_x(pad_x)?;
    let off = y_to_off(p.pos.y, hand);
    let top = if ducking { 1.0 } else { 0.92 * height };
    if p.pos.z <= 0.6 && (off - pad_c).abs() <= 0.10 + BALL_RADIUS {
        return Some((p, true));
    }
    if p.pos.z > 0.6 && p.pos.z <= top && (off - (pad_c - 0.08)).abs() <= 0.16 + BALL_RADIUS {
        return Some((p, false));
    }
    None
}

/// LBW under the Laws, using the simulated unobstructed path as the ball's
/// projection, decided the way on-field umpire + ball-tracking review play out:
/// clearly hitting is out; merely clipping is "umpire's call", out only about
/// half the time.
fn lbw(
    path: &DeliveryPath,
    impact: &PathSample,
    hand: Handedness,
    shot_attempted: bool,
    rng: &mut Rng,
) -> bool {
    let edge = WICKET_HALF_WIDTH + BALL_RADIUS;
    if let Some(b) = path.first_bounce() {
        if b.pos.x > impact.pos.x && y_to_off(b.pos.y, hand) < -edge {
            return false; // pitched outside leg
        }
    }
    let off = y_to_off(impact.pos.y, hand);
    if off < -edge || (off > edge && shot_attempted) {
        return false;
    }
    match path.at_x(0.0).map(|s| stumps_verdict(&s)) {
        Some(StumpsVerdict::Hitting) => true,
        Some(StumpsVerdict::Clipping) => rng.chance(0.5),
        _ => false,
    }
}

pub fn resolve_delivery(ctx: &DeliveryContext) -> DeliveryOutcome {
    let rules = ctx.rules;
    let inn = ctx.inn;
    let striker = ctx.batting.player(inn.striker);
    let non_striker = ctx.batting.player(inn.non_striker);
    let bowler = ctx.bowling.player(inn.bowler.expect("over in progress"));
    let prof = bowler.bowling.as_ref().expect("selected bowler can bowl");
    let sit = Situation::from(rules, inn);
    let hand = striker.bats;
    let gv = GroundView {
        ground: ctx.ground,
        striker_end: ctx.striker_end,
    };
    let rope = |angle: f64| gv.distance_to_rope(Vec2::ZERO, polar_to_world(angle, 1.0, hand));
    let atm = Atmosphere {
        rho: ctx.weather.air_density(),
        wind: ctx.weather.wind_world(ctx.striker_end),
        cloud: ctx.weather.cloud_cover,
    };
    let nominal = ctx.pitch.nominal_props();
    let key = |s: Stream, extra: u64| {
        ctx.seed
            .rng(s, &[ctx.innings_index as u64, ctx.seq as u64, extra])
    };

    // 1. The orders for this ball. A batter may have made their mind up before
    // the ball is bowled; a bowler who sees them move early can change the ball.
    let field = &ctx.orders.field;
    let bi = ctx.orders.batting;
    let mut frw = key(Stream::Footwork, 0);
    let premeditated = premeditate(
        striker,
        bi.aggression,
        bi.feet,
        prof.style.is_spin(),
        &mut frw,
    );
    let reaction =
        premeditated.and_then(|p| react_to_early_movement(&ctx.orders.intent, p, bowler, &mut frw));
    let bowler_reacted = reaction.is_some();
    let intent = reaction.as_ref().unwrap_or(&ctx.orders.intent);

    // 2. Execution and true flight.
    let bowler_pressure = 0.25 + if sit.phase == Phase::Death { 0.35 } else { 0.0 };
    let exec = ExecutionInput {
        profile: prof,
        temperament: bowler.mental.temperament,
        intent,
        batter_hand: hand,
        ball: ctx.ball,
        atm: &atm,
        expected_surface: nominal,
        fatigue: ctx.fatigue,
        pressure: bowler_pressure,
        rhythm: ctx.rhythm,
    };
    let release = execute(&exec, &mut key(Stream::Execution, 0));
    let mut prng = key(Stream::Pitch, 0);
    let aero = release.aero(ctx.ball, atm.cloud);
    let path = simulate_delivery(
        release.pos,
        release.vel,
        aero,
        &atm,
        bounce_ball(ctx.ball),
        &mut Surface::Actual {
            pitch: ctx.pitch,
            end: ctx.striker_end,
            rng: &mut prng,
        },
        -22.0,
        0.001,
    );

    // 3. Batter: premeditate, perceive, commit the feet, choose and play the shot.
    let faced = inn.batter(striker.id).balls;
    let perception = perceive(
        &PerceptionInput {
            release: &release,
            true_path: &path,
            bowler: prof,
            effort: intent.effort,
            batter: striker,
            ball: ctx.ball,
            atm: &atm,
            expected_surface: nominal,
            pressure: sit.pressure(),
            settled: clamp(faced as f64 / 15.0, 0.0, 1.0),
            expected_swing: expected_swing(ctx.recent),
        },
        &mut key(Stream::Perception, 0),
    );
    let feet = commit(&perception, striker, premeditated, bi.feet, &mut frw);
    let field_world = field.world_positions(hand, &rope);
    let named = named_spots(hand, &rope);
    let keeper_up = field.keeper_up || prof.style.is_spin();
    let keeper_pos = if keeper_up {
        polar_to_world(178.0, 0.8, hand)
    } else {
        polar_to_world(
            176.0,
            clamp(10.0 + (release.speed_kmh - 110.0) * 0.22, 8.0, 19.0),
            hand,
        )
    };
    // By the time the ball reaches the bat the bowler's follow-through has carried them down the pitch.
    let follow = if prof.style.is_spin() { 17.0 } else { 14.5 };
    let bowler_pos = Vec2::new(follow, release.pos.y.signum() * 1.0);
    // The batter sees the keeper and the bowler too, not just the nine.
    let spots: Vec<FielderSpot> = field_world
        .iter()
        .chain([keeper_pos, bowler_pos].iter())
        .map(|p| world_to_polar(*p, hand))
        .map(|(angle, dist)| FielderSpot { angle, dist })
        .collect();
    let mut decision = decide(
        &DecisionInput {
            perception: &perception,
            footwork: &feet,
            batter: striker,
            intent: bi,
            field: &spots,
            rope: &rope,
            knowledge: ShotKnowledge::builtin(),
            conditions: ctx.conditions.liveliness(prof.style.is_spin()),
            explore: ctx.explore,
        },
        &mut key(Stream::Decision, 0),
    );
    let true_len_eff = path
        .first_bounce()
        .filter(|b| b.pos.x > 0.0)
        .map(|b| b.pos.x * if prof.style.is_spin() { 1.4 } else { 1.0 });
    decision.wrong_foot =
        decision.shot != Shot::Leave && footwork::wrong_foot(decision.footwork, true_len_eff);
    let mut contact = resolve_contact(
        &ContactInput {
            decision: &decision,
            perception: &perception,
            true_path: &path,
            batter: striker,
            ball_hardness: ctx.ball.hardness,
        },
        &mut key(Stream::Contact, 0),
    );
    let shot_attempted = decision.shot != Shot::Leave;

    // 4. Legality geometry.
    let h = striker.physical.height_m;
    let ff = flight_facts(&path, hand, h, rules);
    let mut facts = DeliveryFacts {
        front_foot_no_ball: release.front_foot_no_ball,
        back_foot_no_ball: release.back_foot_no_ball,
        beamer: ff.beamer,
        short_pitched: ff.short_pitched,
        above_head: ff.above_head,
        wide_line: ff.wide_line,
        bat_contact: contact.kind.touched_bat(),
        shot_attempted,
        ..Default::default()
    };

    // 5. What happens to the ball.
    let mut fielders = build_fielders(
        field,
        &field_world,
        &named,
        ctx.bowling,
        keeper_pos,
        bowler,
        bowler_pos,
    );
    let mut frng = key(Stream::Fielding, 0);
    let mut trace = Trace::new(ctx.striker_end);
    for f in &fielders {
        trace.fielder(f.id, &f.label, f.pos);
    }
    // The keeper reads the line from the bowler's hand and shuffles across to
    // it while the ball is in the air, so takes and edges start from there.
    let in_line = {
        let at = path.at_x(keeper_pos.x).unwrap_or_else(|| path.last());
        let start = fielders[KEEPER].reaction();
        let reach = clamp((at.t - start) * KEEPER_SHUFFLE_MS, 0.0, KEEPER_SHUFFLE_MAX);
        let dy = clamp(at.pos.y - keeper_pos.y, -reach, reach);
        let to = Vec2::new(keeper_pos.x, keeper_pos.y + dy);
        let end = start + dy.abs() / KEEPER_SHUFFLE_MS;
        if dy.abs() > 0.05 {
            trace.fielder_move(KEEPER, start, end, to, MoveAction::Gather);
        }
        fielders[KEEPER].pos = to;
        end
    };
    for b in path.bounces.iter().filter(|b| b.pos.x > -2.0) {
        trace.bounce(b.t, b.pos.xy());
    }
    let delivery_keys = |trace: &mut Trace, until: f64| {
        trace.ball_path(path.samples.iter().map(|s| (s.t, s.pos)), until, 0.02)
    };

    let mut st = PlayState::default();
    let mut hit_summary = None;
    let mut runs_possible = true;
    let t_contact = contact
        .ball_at_plane
        .map(|s| s.t)
        .unwrap_or_else(|| path.last().t);
    let mut striker_delay = if spec(decision.shot).attacking {
        0.55
    } else {
        0.3
    };
    let mut stopped = None;

    if let Some(exit) = contact.exit {
        stopped = Some((
            PathSample {
                t: exit.t,
                pos: exit.pos,
                vel: exit.vel,
            },
            Interceptor::Bat,
        ));
        delivery_keys(&mut trace, exit.t);
        trace.contact(exit.t, exit.pos, contact.kind);
        let hit = simulate_hit(
            exit.pos,
            exit.vel,
            exit.t,
            &atm,
            &ctx.ground.outfield,
            gv,
            0.01,
        );
        let max_h = hit.max_height;
        let carry = hit.first_landing.map(|l| l.pos.xy().len());
        let reached_rope = hit.rope.is_some();
        let on_full = hit.rope.is_some_and(|r| r.on_the_full);
        if played_on(&hit) {
            trace.ball_path(hit.samples.iter().map(|s| (s.t, s.pos)), exit.t + 0.6, 0.02);
            st.dismissal = Some(DismissalFact {
                kind: DismissalKind::Bowled,
                batter: striker.id,
                fielder: None,
            });
            runs_possible = false;
            let end = hit.end().pos;
            let (a, d) = world_to_polar(end.xy(), hand);
            hit_summary = Some(HitSummary {
                carry,
                max_height: max_h,
                reached_rope,
                on_the_full: on_full,
                region_angle: a,
                distance: d,
            });
        } else {
            let play = field_ball(hit, &mut fielders, gv, &atm, &mut frng, &mut trace);
            let end = apply_play(play, &fielders, striker.id, &mut st, &mut facts);
            let (a, d) = world_to_polar(end.xy(), hand);
            hit_summary = Some(HitSummary {
                carry,
                max_height: max_h,
                reached_rope: reached_rope && facts.boundary.is_some(),
                on_the_full: on_full && facts.boundary == Some(6),
                region_angle: a,
                distance: d,
            });
            if st.dismissal.is_some() {
                runs_possible = false;
            }
        }
    } else {
        let believed_line = perception
            .believed_at(1.6)
            .map(|b| b.0)
            .unwrap_or(perception.line_at_stumps);
        let ducking = decision.shot == Shot::Leave
            && perception.height_at_stumps > striker.physical.height_m * 0.70;
        let pads = technique::pad(
            decision.shot,
            decision.footwork,
            believed_line,
            contact.bat_line,
            contact.plane_x,
            &striker.technique,
        );
        let body = if contact.kind == ContactKind::Miss || contact.kind == ContactKind::NoShot {
            body_contact(&path, pads, ducking, h, hand)
        } else {
            None
        };
        if let Some(c) = contact
            .ball_at_plane
            .filter(|_| contact.kind == ContactKind::Miss)
        {
            trace.contact(c.t, c.pos, ContactKind::Miss);
        }
        if let Some((impact, pad)) = body {
            stopped = Some((
                impact,
                if pad {
                    Interceptor::Pad
                } else {
                    Interceptor::Body
                },
            ));
            delivery_keys(&mut trace, impact.t);
            facts.hit_person = true;
            if lbw(&path, &impact, hand, shot_attempted, &mut frng) {
                st.dismissal = Some(DismissalFact {
                    kind: DismissalKind::Lbw,
                    batter: striker.id,
                    fielder: None,
                });
                runs_possible = false;
            } else {
                let base = if y_to_off(impact.pos.y, hand) < 0.0 {
                    -70.0
                } else {
                    30.0
                };
                let dir = base + frng.gauss(0.0, 40.0);
                let sp = impact.vel.len() * frng.uniform(0.1, 0.3);
                let d = polar_to_world(dir, 1.0, hand).normalized();
                let vel = Vec3::new(d.x * sp, d.y * sp, sp * 0.15);
                let defl = simulate_hit(
                    impact.pos,
                    vel,
                    impact.t,
                    &atm,
                    &ctx.ground.outfield,
                    gv,
                    0.01,
                );
                let play = field_ball(defl, &mut fielders, gv, &atm, &mut frng, &mut trace);
                apply_play(play, &fielders, striker.id, &mut st, &mut facts);
                runs_possible = shot_attempted;
                striker_delay = 0.6;
            }
        } else if hits_stumps(&path) {
            let s = path.at_x(0.0).unwrap();
            delivery_keys(&mut trace, s.t);
            let grazing =
                s.pos.y.abs() > WICKET_HALF_WIDTH + BALL_RADIUS - 0.01 || s.pos.z > STUMP_HEIGHT;
            if !(grazing && frng.chance(0.2)) {
                st.dismissal = Some(DismissalFact {
                    kind: DismissalKind::Bowled,
                    batter: striker.id,
                    fielder: None,
                });
                runs_possible = false;
                // Beaten on the inside with no pad behind the bat: through the gate.
                let inside = contact.kind == ContactKind::Miss && contact.across < 0.0;
                let forward_vertical = decision.footwork == Footwork::Front
                    && spec(decision.shot).plane == BatPlane::Vertical;
                if inside
                    && forward_vertical
                    && striker.technique.gate > 0.45
                    && contact.flaw.is_none()
                {
                    contact.flaw = Some(TechniqueFlaw::Gate);
                }
            }
        }
        if st.dismissal.is_none() && !facts.hit_person {
            // The ball goes through to the wicketkeeper.
            let keeper = &fielders[KEEPER];
            let take = path.at_x(keeper.pos.x).or_else(|| Some(path.last()));
            let s = take.unwrap();
            let lateral = (s.pos.y - keeper.pos.y).abs();
            let reachable = lateral <= 1.6 && s.pos.z <= 2.3;
            let skill = n(keeper.skills.keeping);
            delivery_keys(&mut trace, s.t);
            trace.fielder_move(
                KEEPER,
                (s.t - 0.3).max(in_line).min(s.t),
                s.t,
                Vec2::new(keeper.pos.x, s.pos.y),
                MoveAction::Gather,
            );
            let surprise = path
                .first_bounce()
                .map(|b| b.seam_kick.abs())
                .unwrap_or(0.0)
                + if keeper_up && prof.style.is_spin() {
                    0.4
                } else {
                    0.0
                };
            // Glovework scales how hard the take is: a good keeper rarely
            // misses one in line, but a stretch, seam or a low one still tests them.
            let difficulty = 0.01
                + 0.25 * (lateral > 0.6) as i32 as f64
                + 0.12 * surprise
                + 0.1 * (s.pos.z < 0.15) as i32 as f64;
            let p_clean = if reachable {
                clamp(1.0 - difficulty * (1.2 - skill), 0.1, 0.998)
            } else {
                0.0
            };
            if frng.chance(p_clean) {
                st.events.push(FieldingEvent {
                    fielder: keeper.id,
                    position: keeper.label.clone(),
                    kind: FieldingEventKind::KeeperTake,
                    t: s.t,
                    difficulty: 1.0 - p_clean,
                });
                st.ret = Some(ball_return(keeper, KEEPER, s.t + 0.1, keeper.pos));
                st.holder = Some(keeper.id);
                // Stumping: batter out of their ground when the keeper gathers.
                let advanced = decision.footwork == Footwork::Advance;
                let overbalanced = !advanced
                    && shot_attempted
                    && prof.style.is_spin()
                    && decision.footwork == Footwork::Front
                    && frng.chance(0.07);
                if keeper_up && shot_attempted && (advanced || overbalanced) {
                    let regain = if advanced {
                        (contact.plane_x - POPPING_CREASE + 0.4) / 3.2 + 0.3
                    } else {
                        0.35 + frng.uniform(0.0, 0.45)
                    };
                    let break_time = 0.22 + 0.25 * (1.0 - skill);
                    if regain > break_time {
                        st.dismissal = Some(DismissalFact {
                            kind: DismissalKind::Stumped,
                            batter: striker.id,
                            fielder: Some(keeper.id),
                        });
                        runs_possible = false;
                    }
                }
            } else {
                st.events.push(FieldingEvent {
                    fielder: keeper.id,
                    position: keeper.label.clone(),
                    kind: FieldingEventKind::KeeperMiss,
                    t: s.t,
                    difficulty: 1.0 - p_clean,
                });
                let vel = if reachable {
                    spill_velocity(&mut frng, s.vel) + s.vel * 0.15
                } else {
                    s.vel
                };
                fielders[KEEPER].delay = 0.6;
                fielders[KEEPER].pos = s.pos.xy();
                let byes = simulate_hit(
                    Vec3::new(s.pos.x, s.pos.y, s.pos.z.max(BALL_RADIUS)),
                    vel,
                    s.t,
                    &atm,
                    &ctx.ground.outfield,
                    gv,
                    0.01,
                );
                let play = field_ball(byes, &mut fielders, gv, &atm, &mut frng, &mut trace);
                apply_play(play, &fielders, striker.id, &mut st, &mut facts);
                if facts.boundary == Some(6) {
                    facts.boundary = Some(4);
                }
            }
        }
    }

    // 6. Running.
    let mut run_out_end = None;
    let running = if runs_possible && facts.boundary.is_none() {
        let rctx = RunContext {
            striker,
            non_striker,
            t_contact,
            striker_x: contact.plane_x.min(2.6),
            striker_delay,
            aggression: ctx.orders.running,
            boundary_t: st.boundary_t,
        };
        let rr = running::resolve(&rctx, st.ret.as_ref(), &mut key(Stream::Running, 0));
        if let Some(ro) = rr.run_out {
            st.dismissal = Some(DismissalFact {
                kind: DismissalKind::RunOut,
                batter: ro.batter,
                fielder: st.holder,
            });
            run_out_end = Some(ro.end);
        }
        facts.runs_completed = rr.runs;
        rr
    } else {
        running::RunResult::default()
    };
    facts.dismissal = st.dismissal;

    // Animation: the throw back and the batters' runs.
    let caught = st
        .dismissal
        .is_some_and(|d| d.kind == DismissalKind::Caught);
    if let (Some(r), Some(i), false) = (st.ret, st.holder_index, caught) {
        let end = running.throw_end.unwrap_or(RunEnd::Keeper);
        let target = if end == RunEnd::Keeper {
            Vec2::ZERO
        } else {
            Vec2::new(PITCH_LENGTH, 0.0)
        };
        let arrive = running
            .throw_arrival
            .unwrap_or(r.t_hold + r.throw[end as usize]);
        if !(i == KEEPER && end == RunEnd::Keeper) && st.hold_at.dist(target) > 2.0 {
            trace.throw(fielders[i].id, r.t_hold, arrive, st.hold_at, target);
        }
    }
    let lane = if release.pos.y >= 0.0 { -1.0 } else { 1.0 };
    let crease = |k: usize, lane_sign: f64, first_to_bowler: bool| {
        let to_bowler = (k % 2 == 1) == first_to_bowler;
        Vec2::new(
            if to_bowler {
                BOWLER_POPPING_X + 0.3
            } else {
                POPPING_CREASE - 0.3
            },
            1.8 * lane_sign,
        )
    };
    let legs = |start: f64, times: &[f64], lane_sign: f64, first_to_bowler: bool| {
        let mut out = Vec::new();
        let mut t0 = start;
        for (k, &t1) in times.iter().enumerate() {
            out.push((t0, t1, crease(k + 1, lane_sign, first_to_bowler)));
            t0 = t1;
        }
        out
    };
    let striker_start = Vec2::new(contact.plane_x.min(2.6), off_to_y(-0.35, hand));
    let non_striker_start = Vec2::new(BOWLER_POPPING_X - 1.0, 1.2 * lane);
    trace.batter(
        striker.id,
        striker_start,
        &legs(running.striker_start, &running.striker_times, -lane, true),
    );
    trace.batter(
        non_striker.id,
        non_striker_start,
        &legs(
            running.non_striker_start,
            &running.non_striker_times,
            lane,
            false,
        ),
    );
    if trace.is_empty() {
        delivery_keys(&mut trace, path.last().t);
    }

    // 7. Rules.
    let adj = adjudicate(rules, &facts, inn.free_hit, inn.over_bouncers);

    // 8. Record.
    let bounce = path.first_bounce().filter(|b| b.pos.x > -0.5);
    let (air, pitch_move) = tracking::movement(&path, release.pos, release.vel, hand);
    let at_stumps = path.at_x(0.0);
    let rec = DeliveryRecord {
        innings: ctx.innings_index,
        seq: ctx.seq,
        over: inn.over_index(),
        ball: inn.over_legal + 1,
        bowler: bowler.id,
        striker: striker.id,
        non_striker: non_striker.id,
        striker_end: ctx.striker_end,
        field: field.name.clone(),
        intent: intent.clone(),
        bowler_reacted,
        release: ReleaseSummary {
            speed_kmh: release.speed_kmh,
            spin_rpm: release.spin_rpm,
            pos: release.pos,
            front_heel_margin: release.front_heel_x - BOWLER_POPPING_X,
            seam_deg: deg(release.seam.azimuth),
            wobble: release.seam.wobble,
            reverse_grip: release.reverse_grip,
            extreme_error: release.extreme_error,
        },
        flight: FlightSummary {
            pitched_at: bounce.map(|b| b.pos.x),
            pitched_line: bounce.map(|b| y_to_off(b.pos.y, hand)),
            air_movement: air.unwrap_or(0.0),
            pitch_movement: pitch_move,
            line_at_stumps: at_stumps.map(|s| y_to_off(s.pos.y, hand)),
            height_at_stumps: at_stumps.map(|s| s.pos.z),
            would_hit_stumps: hits_stumps(&path),
            speed_at_bat_kmh: contact.ball_at_plane.map(|s| s.vel.len() * 3.6),
        },
        perception: PerceptionSummary {
            believed_family: perception.believed_family,
            read_variation: perception.read_variation,
            length_error: perception.err_len,
            line_error: perception.err_line,
            decision_time: perception.decision_time,
            quality: perception.quality,
            conditions: *ctx.conditions,
        },
        decision,
        contact: ContactSummary {
            kind: contact.kind,
            quality: contact.quality,
            timing_ms: contact.timing_ms,
            across_cm: contact.across * 100.0,
            late_correction: contact.late_correction,
            exit_speed_kmh: contact.exit.map(|e| e.speed * 3.6),
            direction: contact.exit.map(|e| e.direction),
            launch: contact.exit.map(|e| e.launch),
            flaw: contact.flaw,
        },
        hit: hit_summary,
        fielding: st.events,
        running,
        facts,
        adjudication: adj,
        free_hit: inn.free_hit,
        score_after: (0, 0, 0),
    };
    let impacts = path
        .bounces
        .iter()
        .filter(|b| b.pos.x > -1.0 && b.pos.x < PITCH_LENGTH)
        .map(|b| (b.pos.xy(), -b.vel_in.z))
        .collect();
    let tracking = DeliveryTracking {
        actual: tracking::track(&path, release.pos, release.vel, hand, stopped),
        intended: tracking::track(
            &fly_intended(&release, &exec),
            release.pos,
            release.planned.vel,
            hand,
            None,
        ),
    };
    DeliveryOutcome {
        record: rec,
        timeline: trace.finish(),
        tracking,
        run_out_end,
        wear: Wear {
            pitch_impacts: impacts,
            footmark_side: release.pos.y,
            outfield_contacts: st.contacts,
        },
    }
}
