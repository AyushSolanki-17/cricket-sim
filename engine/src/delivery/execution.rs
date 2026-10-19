//! From intent to actual release (MASTER_SPEC §7.2).
//!
//! `actual = execute(intent, skill, fatigue, pressure, conditions, rng)`:
//!
//! 1. **Release geometry.** Arm, side of the wicket and crease position put the
//!    hand at a lateral offset from the stumps; release height comes from the
//!    action. The front heel lands around the popping crease (no-ball when no
//!    part of it is behind the line) and the back foot must land inside the
//!    return crease, so going very wide of the crease carries a real risk.
//! 2. **Aim.** A shooting solve finds the release elevation and azimuth that
//!    would land the ball on the target length and pass the stumps on the
//!    target line *as the bowler imagines it*: nominal pitch, no seam luck.
//! 3. **Execution error.** Correlated speed/elevation errors plus azimuth,
//!    seam and spin errors, with spreads set by the length-specific skill
//!    (yorker, bouncer, accuracy, slower ball…), fatigue and pressure. A
//!    per-over rhythm bias gives consistent tendencies within an over and a
//!    small mixture component produces rare big misses (beamers, wides).

use super::{DeliveryFamily, DeliveryIntent, SideOfWicket};
use crate::ball::BallCondition;
use crate::ballistics::{simulate_delivery, Atmosphere, BallAero, BounceBall, SeamState, Surface};
use crate::geometry::{Handedness, BALL_RADIUS, BOWLER_POPPING_X, GRAVITY, RETURN_CREASE_HALF};
use crate::math::{asin, atan, clamp, cos, kmh_to_ms, ms_to_kmh, rad, rpm_to_rads, sin, Vec3};
use crate::pitch::SurfaceProps;
use crate::players::{n, BowlingArm, BowlingProfile, BowlingStyle};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Per-over bias in release angles: a bowler "in rhythm" or "falling away".
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Rhythm {
    pub elevation: f64,
    pub azimuth: f64,
}

impl Rhythm {
    pub fn draw(profile: &BowlingProfile, rng: &mut Rng) -> Rhythm {
        let s = &profile.skills;
        let (se, sa) = base_sigmas(profile.style, s.accuracy, s.spin_control);
        let k = 0.35 + 0.25 * (1.0 - n(s.consistency));
        Rhythm {
            elevation: rad(se) * k * rng.normal(),
            azimuth: rad(sa) * k * rng.normal(),
        }
    }
}

fn base_sigmas(style: BowlingStyle, accuracy: f64, spin_control: f64) -> (f64, f64) {
    let control = if style.is_spin() {
        spin_control
    } else {
        accuracy
    };
    (
        0.28 + 0.7 * (1.0 - n(control)),
        0.18 + 0.45 * (1.0 - n(control)),
    )
}

pub struct ExecutionInput<'a> {
    pub profile: &'a BowlingProfile,
    pub temperament: f64,
    pub intent: &'a DeliveryIntent,
    pub batter_hand: Handedness,
    pub ball: &'a BallCondition,
    pub atm: &'a Atmosphere,
    /// The bowler's expectation of the pitch.
    pub expected_surface: SurfaceProps,
    /// 0..1
    pub fatigue: f64,
    /// 0..1
    pub pressure: f64,
    pub rhythm: Rhythm,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub family: DeliveryFamily,
    pub pos: Vec3,
    pub vel: Vec3,
    pub spin: Vec3,
    pub seam: SeamState,
    pub speed_kmh: f64,
    pub spin_rpm: f64,
    /// World-y direction the ball will turn off the pitch (spin/cutters).
    pub turn_sign: f64,
    /// The bowler set the seam expecting reverse swing.
    pub reverse_grip: bool,
    pub front_heel_x: f64,
    pub back_foot_lateral: f64,
    pub front_foot_no_ball: bool,
    pub back_foot_no_ball: bool,
    pub aimed: (f64, f64),
    pub actual: (f64, f64),
    pub extreme_error: bool,
    /// The ball as aimed from this release point, before execution error.
    pub planned: Planned,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub vel: Vec3,
    pub spin: Vec3,
    pub seam: SeamState,
}

impl Release {
    pub fn aero(&self, ball: &BallCondition, cloud: f64) -> BallAero {
        // By convention the rough side is held on the seam side; see `ball`.
        BallAero::new(
            self.spin,
            self.seam,
            ball.rough,
            ball.smooth_side_rough(),
            ball.seam,
            cloud,
        )
    }

    pub fn planned_aero(&self, ball: &BallCondition, cloud: f64) -> BallAero {
        BallAero::new(
            self.planned.spin,
            self.planned.seam,
            ball.rough,
            ball.smooth_side_rough(),
            ball.seam,
            cloud,
        )
    }
}

pub fn bounce_ball(ball: &BallCondition) -> BounceBall {
    BounceBall {
        hardness: ball.hardness,
        wetness: ball.wetness,
        seam_prominence: ball.seam,
    }
}

/// Lateral release position (world y) for an arm/side/crease combination.
pub fn release_lateral(profile: &BowlingProfile, side: SideOfWicket, crease: f64) -> (f64, f64) {
    let side_sign = -profile.arm.sign()
        * if side == SideOfWicket::Over {
            1.0
        } else {
            -1.0
        };
    let body = 0.45 + 0.75 * clamp(crease, 0.0, 1.0);
    let hand = match side {
        SideOfWicket::Over => (body - profile.action.arm_offset_m).max(0.08),
        SideOfWicket::Around => body + profile.action.arm_offset_m,
    };
    (side_sign * hand, side_sign * (body + 0.1))
}

/// Spin vector for a family given the release heading azimuth.
pub fn spin_vector(
    family: DeliveryFamily,
    profile: &BowlingProfile,
    azimuth: f64,
    rads: f64,
) -> (Vec3, f64) {
    let rcp = family.spin_recipe();
    let turn_sign = family.turn_sign(profile.arm, profile.style);
    let f = Vec3::new(-cos(azimuth), sin(azimuth), 0.0);
    let l = Vec3::Z.cross(f);
    let dir =
        (f * (turn_sign * rcp.turn) + l * rcp.top + Vec3::Z * (turn_sign * rcp.side)).normalized();
    (dir * rads, turn_sign)
}

fn nominal_speed_kmh(profile: &BowlingProfile, intent: &DeliveryIntent, fatigue: f64) -> f64 {
    let mut kmh = profile.skills.pace_kmh
        * intent.family.pace_factor()
        * (0.9 + 0.1 * clamp(intent.effort, 0.0, 1.0));
    if profile.style.is_spin() {
        kmh *= 1.0 - 0.08 * clamp(intent.flight, 0.0, 1.0);
    }
    kmh * (1.0 - 0.05 * fatigue)
}

fn nominal_rpm(profile: &BowlingProfile, intent: &DeliveryIntent, ball: &BallCondition) -> f64 {
    let s = &profile.skills;
    let rcp = intent.family.spin_recipe();
    let mut rpm = s.spin_rpm * rcp.rpm;
    match intent.family {
        DeliveryFamily::OffCutter | DeliveryFamily::LegCutter => rpm *= 0.6 + 0.4 * n(s.cutters),
        _ if profile.style.is_spin() => {
            rpm *= (1.0 + 0.1 * clamp(intent.flight, 0.0, 1.0)) * (1.0 - 0.12 * ball.wetness);
        }
        _ => {}
    }
    rpm
}

/// Intended seam presentation, and whether the bowler is gripping for reverse.
/// Without `rng` this is the plan: no doubt about reverse, no wobble-seam scatter.
fn seam_intent(
    inp: &ExecutionInput,
    speed_ms: f64,
    mut rng: Option<&mut Rng>,
) -> (SeamState, bool) {
    let mut gauss = |sd: f64| rng.as_mut().map_or(0.0, |r| r.gauss(0.0, sd));
    use DeliveryFamily::*;
    let s = &inp.profile.skills;
    let off_left = -inp.batter_hand.off_sign();
    let swing_wobble = 0.05 + 0.35 * (1.0 - n(s.swing));
    match inp.intent.family {
        Outswinger | Inswinger => {
            let want = if inp.intent.family == Outswinger {
                off_left
            } else {
                -off_left
            };
            // Does the bowler expect this ball to reverse at this pace?
            let probe = BallAero::new(
                Vec3::ZERO,
                SeamState {
                    azimuth: 0.35,
                    wobble: 0.0,
                },
                inp.ball.rough,
                inp.ball.smooth_side_rough(),
                inp.ball.seam,
                0.0,
            );
            let believed_v_rev =
                probe.reverse_speed() + gauss(0.5 + 2.5 * (1.0 - n(s.reverse_swing)));
            let reverse = 0.93 * speed_ms > believed_v_rev;
            let dir = if reverse { -want } else { want };
            (
                SeamState {
                    azimuth: dir * rad(20.0),
                    wobble: swing_wobble,
                },
                reverse,
            )
        }
        SeamUp => {
            // The wrist's natural shape: positive moves away from a batter of the bowler's own hand.
            let own = if inp.profile.arm == BowlingArm::Right {
                Handedness::Right
            } else {
                Handedness::Left
            };
            let away = -own.off_sign();
            (
                SeamState {
                    azimuth: away * rad(7.0) * inp.profile.technique.natural_swing,
                    wobble: 0.08 + 0.3 * (1.0 - n(s.seam)),
                },
                false,
            )
        }
        WobbleSeam => (
            SeamState {
                azimuth: gauss(rad(15.0)),
                wobble: 0.75,
            },
            false,
        ),
        OffCutter | LegCutter => (
            SeamState {
                azimuth: 0.0,
                wobble: 0.5,
            },
            false,
        ),
        KnuckleBall => (
            SeamState {
                azimuth: 0.0,
                wobble: 0.6,
            },
            false,
        ),
        BackOfHand => (
            SeamState {
                azimuth: 0.0,
                wobble: 0.7,
            },
            false,
        ),
        Slider => (
            SeamState {
                azimuth: inp.profile.arm.sign() * rad(18.0),
                wobble: 0.2 + 0.3 * (1.0 - n(s.spin_control)),
            },
            false,
        ),
        StockSpin | Quicker | TopSpinner | WrongUn | Flipper => (
            SeamState {
                azimuth: 0.0,
                wobble: 0.9,
            },
            false,
        ),
    }
}

/// Where a release would pitch and its lateral position at the stumps, under
/// the given (expected) surface.
#[allow(clippy::too_many_arguments)]
fn landing(
    pos: Vec3,
    speed: f64,
    elev: f64,
    az: f64,
    aero: &BallAero,
    atm: &Atmosphere,
    bb: BounceBall,
    surface: SurfaceProps,
    stop_x: f64,
) -> (f64, f64) {
    let vel = velocity(speed, elev, az);
    let path = simulate_delivery(
        pos,
        vel,
        *aero,
        atm,
        bb,
        &mut Surface::Expected(surface),
        stop_x,
        0.004,
    );
    let pitch_x = match path.first_bounce() {
        Some(b) => b.pos.x,
        None => {
            let l = path.last();
            if l.vel.z < -1e-6 {
                l.pos.x + (BALL_RADIUS - l.pos.z) * (l.vel.x / l.vel.z)
            } else {
                l.pos.x - 20.0
            }
        }
    };
    let y0 = path.at_x(0.0).map(|s| s.pos.y).unwrap_or(path.last().pos.y);
    (pitch_x, y0)
}

/// Shooting solve for the release (elevation, azimuth) that pitches at
/// `target_len` and passes the stumps at world `target_y`.
#[allow(clippy::too_many_arguments)]
pub fn solve_aim(
    pos: Vec3,
    speed: f64,
    aero: &BallAero,
    atm: &Atmosphere,
    bb: BounceBall,
    surface: SurfaceProps,
    target_len: f64,
    target_y: f64,
) -> (f64, f64) {
    let d = (pos.x - target_len).max(1.0);
    let t = d / speed;
    let mut e = asin(clamp(
        (BALL_RADIUS - pos.z + 0.5 * GRAVITY * t * t) / (speed * t),
        -0.9,
        0.9,
    ));
    let mut a = atan((target_y - pos.y) / pos.x);
    let stop_x = (target_len - 2.0).min(-0.3);
    let f = |e: f64, a: f64| {
        let (px, y) = landing(pos, speed, e, a, aero, atm, bb, surface, stop_x);
        (px - target_len, y - target_y)
    };
    for _ in 0..8 {
        let (f1, f2) = f(e, a);
        if f1.abs() < 0.01 && f2.abs() < 0.003 {
            break;
        }
        let h = 2e-4;
        let (e1, e2) = f(e + h, a);
        let (a1, a2) = f(e, a + h);
        let (j11, j21) = ((e1 - f1) / h, (e2 - f2) / h);
        let (j12, j22) = ((a1 - f1) / h, (a2 - f2) / h);
        let det = j11 * j22 - j12 * j21;
        if det.abs() < 1e-12 {
            break;
        }
        let de = (f1 * j22 - j12 * f2) / det;
        let da = (j11 * f2 - j21 * f1) / det;
        e -= clamp(de, -0.05, 0.05);
        a -= clamp(da, -0.05, 0.05);
    }
    (e, a)
}

/// The release the bowler *means*: the intended crease position, their usual
/// stride and release height, and the aim solve, with no execution error.
/// Flown over the pitch they expect, it is the delivery they are trying to bowl.
pub fn plan(inp: &ExecutionInput) -> Release {
    let prof = inp.profile;
    let (lat, back_foot) =
        release_lateral(prof, inp.intent.side, clamp(inp.intent.crease, 0.0, 1.0));
    let heel_x = BOWLER_POPPING_X + prof.action.front_foot_margin_m;
    let pos = Vec3::new(
        heel_x - release_ahead(prof.style),
        lat,
        prof.action.release_height_m,
    );
    let a = aim(inp, pos, None);
    let (spin, turn_sign) = spin_vector(inp.intent.family, prof, a.az, rpm_to_rads(a.rpm));
    let vel = velocity(a.speed, a.elev, a.az);
    Release {
        family: inp.intent.family,
        pos,
        vel,
        spin,
        seam: a.seam,
        speed_kmh: ms_to_kmh(a.speed),
        spin_rpm: a.rpm,
        turn_sign,
        reverse_grip: a.reverse_grip,
        front_heel_x: heel_x,
        back_foot_lateral: back_foot,
        front_foot_no_ball: heel_x <= BOWLER_POPPING_X,
        back_foot_no_ball: back_foot.abs() >= RETURN_CREASE_HALF,
        aimed: (a.elev, a.az),
        actual: (a.elev, a.az),
        extreme_error: false,
        planned: Planned {
            vel,
            spin,
            seam: a.seam,
        },
    }
}

/// How far ahead of the front heel the ball leaves the hand.
fn release_ahead(style: BowlingStyle) -> f64 {
    if style.is_spin() {
        0.3
    } else {
        0.45
    }
}

fn velocity(speed: f64, elev: f64, az: f64) -> Vec3 {
    Vec3::new(
        -speed * cos(elev) * cos(az),
        speed * cos(elev) * sin(az),
        speed * sin(elev),
    )
}

struct Aim {
    speed: f64,
    rpm: f64,
    seam: SeamState,
    reverse_grip: bool,
    elev: f64,
    az: f64,
}

/// Intended speed, spin and seam, and the release angles that land them on target.
fn aim(inp: &ExecutionInput, pos: Vec3, rng: Option<&mut Rng>) -> Aim {
    let (prof, intent) = (inp.profile, inp.intent);
    let speed = kmh_to_ms(nominal_speed_kmh(prof, intent, inp.fatigue));
    let rpm = nominal_rpm(prof, intent, inp.ball);
    let (seam, reverse_grip) = seam_intent(inp, speed, rng);
    let target_y = crate::geometry::off_to_y(intent.line_m, inp.batter_hand);
    let az_guess = atan((target_y - pos.y) / pos.x);
    let (spin0, _) = spin_vector(intent.family, prof, az_guess, rpm_to_rads(rpm));
    let aero0 = BallAero::new(
        spin0,
        seam,
        inp.ball.rough,
        inp.ball.smooth_side_rough(),
        inp.ball.seam,
        inp.atm.cloud,
    );
    let (elev, az) = solve_aim(
        pos,
        speed,
        &aero0,
        inp.atm,
        bounce_ball(inp.ball),
        inp.expected_surface,
        intent.length_m,
        target_y,
    );
    Aim {
        speed,
        rpm,
        seam,
        reverse_grip,
        elev,
        az,
    }
}

pub fn execute(inp: &ExecutionInput, rng: &mut Rng) -> Release {
    let prof = inp.profile;
    let s = &prof.skills;
    let intent = inp.intent;
    let is_spin = prof.style.is_spin();

    // 1. Release geometry.
    let crease = clamp(intent.crease + rng.gauss(0.0, 0.04), 0.0, 1.0);
    let (lat, back_foot) = release_lateral(prof, intent.side, crease);
    let back_foot = back_foot + rng.gauss(0.0, 0.035);
    let heel_x =
        BOWLER_POPPING_X + rng.gauss(prof.action.front_foot_margin_m, 0.045 + 0.04 * inp.fatigue);
    let pos = Vec3::new(
        heel_x - release_ahead(prof.style),
        lat + rng.gauss(0.0, 0.02),
        prof.action.release_height_m + rng.gauss(0.0, 0.015),
    );

    // 2. Aim with the intended speed, spin and seam.
    let Aim {
        speed,
        rpm,
        seam,
        reverse_grip,
        elev: aim_e,
        az: aim_a,
    } = aim(inp, pos, Some(rng));
    let planned = Planned {
        vel: velocity(speed, aim_e, aim_a),
        spin: spin_vector(intent.family, prof, aim_a, rpm_to_rads(rpm)).0,
        seam,
    };

    // 3. Execution error.
    let len = intent.length_m;
    let precision = if is_spin {
        s.spin_control
    } else if len < 2.4 {
        s.yorker
    } else if len > 9.5 {
        s.bouncer
    } else {
        s.accuracy
    };
    let precision = match intent.family {
        DeliveryFamily::KnuckleBall | DeliveryFamily::BackOfHand => {
            0.5 * (precision + s.slower_ball)
        }
        DeliveryFamily::OffCutter | DeliveryFamily::LegCutter => 0.5 * (precision + s.cutters),
        _ => precision,
    };
    let (_, sigma_az) = base_sigmas(prof.style, s.accuracy, s.spin_control);
    let sigma_el = 0.28 + 0.7 * (1.0 - n(precision));
    let natural_side = if intent.side == SideOfWicket::Over {
        1.0
    } else {
        1.12
    };
    let mut mult = (1.0 + 0.7 * inp.fatigue)
        * (1.0 + 0.6 * inp.pressure * (1.0 - n(inp.temperament)))
        * (1.0 + 0.35 * (crease - prof.action.natural_crease).abs())
        * (1.0
            + if is_spin {
                0.3 * inp.ball.wetness
            } else {
                0.1 * inp.ball.wetness
            })
        * natural_side;
    let p_extreme = 0.002
        + 0.010 * (1.0 - n(s.consistency))
        + 0.008 * inp.fatigue
        + if len < 2.4 || intent.family.is_slower_ball() {
            0.004
        } else {
            0.0
        };
    let extreme = rng.chance(p_extreme);
    if extreme {
        mult *= 3.0;
    }
    let (z_speed, z_el) = rng.correlated_pair(-0.3);
    let elev = aim_e + rad(sigma_el) * mult * z_el + inp.rhythm.elevation;
    let az = aim_a + rad(sigma_az) * mult * rng.normal() + inp.rhythm.azimuth;
    let sigma_speed = 0.010 + 0.022 * (1.0 - n(s.consistency)) + 0.01 * inp.fatigue;
    let speed = speed * (1.0 + clamp(sigma_speed * mult.min(2.0) * z_speed, -0.12, 0.08));

    let rpm = rpm * (1.0 + rng.gauss(0.0, 0.04 + 0.08 * (1.0 - n(s.spin_control)))).max(0.0);
    let (spin_dir, turn_sign) = spin_vector(intent.family, prof, az, rpm_to_rads(rpm));
    let jitter = 0.03 + 0.12 * (1.0 - n(s.spin_control));
    let spin = (spin_dir
        + Vec3::new(rng.normal(), rng.normal(), rng.normal()) * (jitter * spin_dir.len()))
    .normalized()
        * spin_dir.len();
    let seam_sd = if intent.family.is_pace() {
        rad(3.0 + 9.0 * (1.0 - n(s.swing)))
    } else {
        rad(4.0)
    };
    let seam = SeamState {
        azimuth: seam.azimuth + rng.gauss(0.0, seam_sd),
        wobble: clamp(seam.wobble + rng.gauss(0.0, 0.05), 0.0, 1.0),
    };

    let vel = velocity(speed, elev, az);
    Release {
        family: intent.family,
        pos,
        vel,
        spin,
        seam,
        speed_kmh: ms_to_kmh(speed),
        spin_rpm: rpm,
        turn_sign,
        reverse_grip,
        front_heel_x: heel_x,
        back_foot_lateral: back_foot,
        front_foot_no_ball: heel_x <= BOWLER_POPPING_X,
        back_foot_no_ball: back_foot.abs() >= RETURN_CREASE_HALF,
        aimed: (aim_e, aim_a),
        actual: (elev, az),
        extreme_error: extreme,
        planned,
    }
}
