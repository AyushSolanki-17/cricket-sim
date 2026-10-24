//! Ball flight, pitch impact and outfield roll (MASTER_SPEC §9).
//!
//! # Forces in flight
//! `m·dv/dt = m·g + F_drag + F_magnus + F_swing`, with all aerodynamic forces
//! computed from the velocity relative to the air (wind included):
//!
//! - **Drag**: `½ρ C_d A |v|v`, `C_d ≈ 0.42–0.48` rising with surface roughness.
//! - **Magnus** (spin lift/drift): `½ρ C_L A |v|² (ω̂ × v̂)` with
//!   `C_L = 0.12·S/(S+0.25)`, `S = Rω/|v|`. Back-spin on seamers holds the ball
//!   up; top-spin makes spinners dip; side-spin makes them drift.
//! - **Swing**: a lateral force along `n̂ = ẑ × v̂` (left of travel),
//!   `½ρ C_s A |v|²`. `C_s` is a phenomenological fit to the qualitative
//!   behaviour reported in the swing literature (Mehta): conventional swing
//!   towards the seam needs the seam to trip the boundary layer (> ~18 m/s)
//!   while the other side stays laminar; above a critical speed — lowered by
//!   roughness on the seam side — the regime flips and the ball reverses,
//!   moving away from the seam. Magnitudes are tuning parameters, not measured
//!   constants.
//!
//! # Pitch impact
//! Rigid-sphere impact with Coulomb friction (Brody/Cross): normal restitution
//! `e`, then a tangential impulse that either stops the contact point slipping
//! (grip, `J = 2/7·m·|v_c|`) or is capped at `μ·J_n` (slide). Spin therefore
//! turns the ball by acting through friction — more on abrasive or worn
//! surfaces, more for loopier deliveries that land with more normal impulse —
//! and seamers lose pace off the surface the same way. Seam movement is a
//! lateral kick whose spread depends on seam presentation and grass/moisture.

use crate::geometry::End;
use crate::geometry::{BALL_AREA, BALL_MASS, BALL_RADIUS, GRAVITY};
use crate::ground::{GroundView, Outfield};
use crate::math::{clamp, exp, smoothstep, Vec2, Vec3};
use crate::pitch::{PitchSurface, SurfaceProps};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub struct Atmosphere {
    pub rho: f64,
    pub wind: Vec3,
    /// 0..1 cloud cover. Feeds a small, explicitly speculative boost to
    /// conventional swing; the humidity/cloud–swing link is disputed.
    pub cloud: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeamState {
    /// Seam angle relative to the direction of travel, radians. Positive means
    /// the seam points to the left of travel (`ẑ × v̂`).
    pub azimuth: f64,
    /// 0 = rock-steady seam, 1 = fully scrambled.
    pub wobble: f64,
}

/// Everything aerodynamic about a ball in flight, with the per-flight
/// constants of the swing model precomputed.
#[derive(Clone, Copy, Debug)]
pub struct BallAero {
    pub spin: Vec3,
    pub seam: SeamState,
    cd: f64,
    /// Signed seam-angle × stability gain for swing.
    seam_gain: f64,
    trip_gain: f64,
    conv_gain: f64,
    rev_gain: f64,
    v_rev: f64,
}

impl BallAero {
    /// `rough_seam_side` is the roughness on the side the seam points to, the
    /// other side is the maintained, shinier side.
    pub fn new(
        spin: Vec3,
        seam: SeamState,
        rough_seam_side: f64,
        rough_other: f64,
        seam_prominence: f64,
        cloud: f64,
    ) -> BallAero {
        const SIGMA_OPT: f64 = 0.35; // ≈ 20°, strongest conventional swing
                                     // Roughly linear in seam angle up to the optimum, then falling away.
        let r = seam.azimuth.abs() / SIGMA_OPT;
        let f_seam = if r <= 1.0 { r } else { exp(-0.9 * (r - 1.0)) };
        let stability = 1.0 - 0.85 * clamp(seam.wobble, 0.0, 1.0);
        let asym = clamp(rough_seam_side - rough_other, 0.0, 1.0);
        BallAero {
            spin,
            seam,
            cd: 0.42 + 0.06 * 0.5 * (rough_seam_side + rough_other),
            seam_gain: seam.azimuth.signum() * f_seam * stability,
            trip_gain: 0.55 + 0.45 * seam_prominence,
            conv_gain: 0.30 * (1.0 - 0.6 * rough_other) * (1.0 + 0.12 * cloud),
            rev_gain: 0.28 * (0.35 + 0.65 * asym),
            v_rev: 43.0 - 12.0 * rough_seam_side - 3.0 * rough_other,
        }
    }

    /// A hit ball: spin and seam no longer organised, only drag matters.
    pub fn plain(spin: Vec3) -> BallAero {
        BallAero {
            spin,
            seam: SeamState {
                azimuth: 0.0,
                wobble: 1.0,
            },
            cd: 0.45,
            seam_gain: 0.0,
            trip_gain: 0.0,
            conv_gain: 0.0,
            rev_gain: 0.0,
            v_rev: 99.0,
        }
    }

    /// Signed swing coefficient at airspeed `s`; positive pushes towards `ẑ × v̂`.
    pub fn swing_coefficient(&self, s: f64) -> f64 {
        if self.seam_gain == 0.0 {
            return 0.0;
        }
        let conv = self.conv_gain
            * self.trip_gain
            * smoothstep(15.0, 23.0, s)
            * (1.0 - smoothstep(self.v_rev - 7.0, self.v_rev, s));
        let rev = self.rev_gain * smoothstep(self.v_rev - 1.0, self.v_rev + 4.0, s);
        self.seam_gain * (conv - rev)
    }

    /// Critical speed above which this ball reverses, m/s.
    pub fn reverse_speed(&self) -> f64 {
        self.v_rev
    }
}

/// Acceleration of the ball for velocity `vel`.
pub fn accel(vel: Vec3, aero: &BallAero, atm: &Atmosphere) -> Vec3 {
    let g = Vec3::new(0.0, 0.0, -GRAVITY);
    let v_rel = vel - atm.wind;
    let s = v_rel.len();
    if s < 1e-6 {
        return g;
    }
    let k = 0.5 * atm.rho * BALL_AREA / BALL_MASS;
    let mut a = g + v_rel * (-k * aero.cd * s);
    let w = aero.spin.len();
    if w > 1e-6 {
        let sp = BALL_RADIUS * w / s;
        let cl = 0.12 * sp / (sp + 0.25);
        a += aero.spin.cross(v_rel).normalized() * (k * cl * s * s);
    }
    let cs = aero.swing_coefficient(s);
    if cs != 0.0 {
        a += Vec3::Z.cross(v_rel).normalized() * (k * cs * s * s);
    }
    a
}

fn rk4(pos: Vec3, vel: Vec3, dt: f64, aero: &BallAero, atm: &Atmosphere) -> (Vec3, Vec3) {
    let a1 = accel(vel, aero, atm);
    let v2 = vel + a1 * (0.5 * dt);
    let a2 = accel(v2, aero, atm);
    let v3 = vel + a2 * (0.5 * dt);
    let a3 = accel(v3, aero, atm);
    let v4 = vel + a3 * dt;
    let a4 = accel(v4, aero, atm);
    let new_pos = pos + (vel + v2 * 2.0 + v3 * 2.0 + v4) * (dt / 6.0);
    let new_vel = vel + (a1 + a2 * 2.0 + a3 * 2.0 + a4) * (dt / 6.0);
    (new_pos, new_vel)
}

/// Rigid-sphere impact with Coulomb friction on a surface with unit normal
/// `normal`. Returns outgoing `(velocity, spin)`.
pub fn impact(vel: Vec3, spin: Vec3, normal: Vec3, e: f64, mu: f64) -> (Vec3, Vec3) {
    let n = normal.normalized();
    let vn = vel.dot(n);
    if vn >= 0.0 {
        return (vel, spin);
    }
    let v_t = vel - n * vn;
    let r_c = n * (-BALL_RADIUS);
    let mut v_c = v_t + spin.cross(r_c);
    v_c -= n * v_c.dot(n);
    let slip = v_c.len();
    let j_n = (1.0 + e) * (-vn); // per unit mass
    let mut vel_out = v_t - n * (e * vn);
    let mut spin_out = spin;
    if slip > 1e-9 {
        let j_t = (mu * j_n).min(2.0 / 7.0 * slip);
        let j = v_c * (-j_t / slip);
        vel_out += j;
        spin_out += r_c.cross(j) / (0.4 * BALL_RADIUS * BALL_RADIUS);
    }
    (vel_out, spin_out)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathSample {
    pub t: f64,
    pub pos: Vec3,
    pub vel: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BounceEvent {
    pub t: f64,
    pub pos: Vec3,
    pub vel_in: Vec3,
    pub vel_out: Vec3,
    pub props: SurfaceProps,
    /// Lateral seam kick applied, m/s (left of travel positive).
    pub seam_kick: f64,
}

/// How the delivery simulation treats the pitch.
pub enum Surface<'a> {
    /// Noise-free, profile-average pitch: how bowlers and batters imagine it.
    Expected(SurfaceProps),
    /// The real strip: local wear, fixed unevenness and random seam deviation.
    Actual {
        pitch: &'a PitchSurface,
        end: End,
        rng: &'a mut Rng,
    },
}

/// Ball-specific inputs to a bounce.
#[derive(Clone, Copy, Debug)]
pub struct BounceBall {
    pub hardness: f64,
    pub wetness: f64,
    pub seam_prominence: f64,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct DeliveryPath {
    pub samples: Vec<PathSample>,
    pub bounces: Vec<BounceEvent>,
}

impl DeliveryPath {
    pub fn first_bounce(&self) -> Option<&BounceEvent> {
        self.bounces.first()
    }

    /// State where the ball first crosses the plane `x = x_plane` travelling towards the striker.
    pub fn at_x(&self, x_plane: f64) -> Option<PathSample> {
        for w in self.samples.windows(2) {
            let (a, b) = (w[0], w[1]);
            if a.pos.x >= x_plane && b.pos.x < x_plane {
                let f = (a.pos.x - x_plane) / (a.pos.x - b.pos.x);
                return Some(PathSample {
                    t: a.t + (b.t - a.t) * f,
                    pos: a.pos + (b.pos - a.pos) * f,
                    vel: a.vel + (b.vel - a.vel) * f,
                });
            }
        }
        None
    }

    /// State at time `t` (clamped to the simulated range).
    pub fn at_time(&self, t: f64) -> PathSample {
        let s = &self.samples;
        if t <= s[0].t {
            return s[0];
        }
        for w in s.windows(2) {
            if t <= w[1].t {
                let f = (t - w[0].t) / (w[1].t - w[0].t);
                return PathSample {
                    t,
                    pos: w[0].pos + (w[1].pos - w[0].pos) * f,
                    vel: w[0].vel + (w[1].vel - w[0].vel) * f,
                };
            }
        }
        *s.last().unwrap()
    }

    pub fn last(&self) -> PathSample {
        *self.samples.last().unwrap()
    }
}

/// Simulate a delivery from release until it passes `stop_x` (behind the
/// striker's stumps), comes to rest, or 3 s elapse.
#[allow(clippy::too_many_arguments)]
pub fn simulate_delivery(
    pos0: Vec3,
    vel0: Vec3,
    aero: BallAero,
    atm: &Atmosphere,
    ball: BounceBall,
    surface: &mut Surface,
    stop_x: f64,
    dt: f64,
) -> DeliveryPath {
    let mut path = DeliveryPath {
        samples: Vec::with_capacity(1 + (1.2 / dt) as usize),
        bounces: Vec::new(),
    };
    let mut aero = aero;
    let (mut t, mut pos, mut vel) = (0.0, pos0, vel0);
    let mut rolling = false;
    path.samples.push(PathSample { t, pos, vel });

    while t < 3.0 && pos.x > stop_x {
        if rolling {
            // Skidding/rolling along the surface after a shooter or a ball that died.
            let h = vel.xy();
            let sp = h.len();
            if sp < 0.05 {
                break;
            }
            let decel = 2.5 * dt;
            let new_h = if sp > decel {
                h * ((sp - decel) / sp)
            } else {
                Vec2::ZERO
            };
            pos = Vec3::new(pos.x + h.x * dt, pos.y + h.y * dt, BALL_RADIUS);
            vel = new_h.extend(0.0);
            t += dt;
            path.samples.push(PathSample { t, pos, vel });
            continue;
        }

        let (np, nv) = rk4(pos, vel, dt, &aero, atm);
        if np.z <= BALL_RADIUS && nv.z < 0.0 {
            let f = clamp((pos.z - BALL_RADIUS) / (pos.z - np.z), 0.0, 1.0);
            let t_hit = t + dt * f;
            let p_hit = Vec3::new(
                pos.x + (np.x - pos.x) * f,
                pos.y + (np.y - pos.y) * f,
                BALL_RADIUS,
            );
            let v_in = vel + (nv - vel) * f;
            let (v_out, spin_out, ev) = bounce_on_pitch(p_hit, v_in, &aero, ball, surface);
            path.bounces.push(BounceEvent { t: t_hit, ..ev });
            aero.spin = spin_out;
            // Once on the ground the seam is no longer presented consistently.
            aero = BallAero {
                seam: SeamState {
                    wobble: 1.0,
                    ..aero.seam
                },
                seam_gain: 0.0,
                ..aero
            };
            t = t_hit;
            pos = p_hit;
            vel = v_out;
            if vel.z < 0.4 || path.bounces.len() >= 6 {
                rolling = true;
                vel.z = 0.0;
            }
            path.samples.push(PathSample { t, pos, vel });
            continue;
        }
        t += dt;
        pos = np;
        vel = nv;
        path.samples.push(PathSample { t, pos, vel });
    }
    path
}

fn bounce_on_pitch(
    p: Vec3,
    v_in: Vec3,
    aero: &BallAero,
    ball: BounceBall,
    surface: &mut Surface,
) -> (Vec3, Vec3, BounceEvent) {
    let (props, tilt, seam_noise, bounce_var) = match surface {
        Surface::Expected(props) => (*props, Vec2::ZERO, 0.0, 1.0),
        Surface::Actual { pitch, end, rng } => {
            let props = pitch.props_at(p.xy(), *end);
            let fixed = pitch.local_tilt(p.xy(), *end);
            // Fresh randomness on top of the fixed texture: where exactly the seam and ball land,
            // and how much the surface gives under this particular impact.
            let jitter = Vec2::new(rng.normal(), rng.normal()) * (0.35 * props.tilt_sd);
            let var = 1.0 + rng.gauss(0.0, 0.03 + 2.5 * props.tilt_sd);
            (props, fixed + jitter, rng.normal(), var)
        }
    };
    let normal = Vec3::new(-tilt.x, -tilt.y, 1.0).normalized();
    let vn = -v_in.z;
    let e = clamp(
        props.restitution * bounce_var * (1.0 - 0.015 * (vn - 7.0)),
        0.2,
        0.8,
    ) * (0.9 + 0.1 * ball.hardness);
    let upright = 1.0 - 0.7 * aero.seam.wobble;
    let mu = props.friction * (1.0 - 0.3 * ball.wetness) * (0.85 + 0.15 * upright);
    let (mut v_out, spin_out) = impact(v_in, aero.spin, normal, e, mu);

    // Seam movement: lateral kick, mostly random in sign, slightly biased towards where the seam points.
    let sd = 0.12 * vn * props.seam_response * ball.seam_prominence * upright;
    let kick = sd
        * (seam_noise
            + 0.3 * aero.seam.azimuth.signum() * (aero.seam.azimuth.abs() > 0.05) as i32 as f64);
    let lateral = Vec3::Z.cross(Vec3::new(v_in.x, v_in.y, 0.0)).normalized();
    v_out += lateral * kick;

    let ev = BounceEvent {
        t: 0.0,
        pos: p,
        vel_in: v_in,
        vel_out: v_out,
        props,
        seam_kick: kick,
    };
    (v_out, spin_out, ev)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitSample {
    pub t: f64,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Has not yet touched the ground since leaving the bat.
    pub airborne: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RopeCrossing {
    pub t: f64,
    pub pos: Vec3,
    /// Crossed without touching the ground first (six).
    pub on_the_full: bool,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct HitPath {
    pub samples: Vec<HitSample>,
    pub first_landing: Option<PathSample>,
    pub rope: Option<RopeCrossing>,
    pub ground_contacts: u32,
    pub max_height: f64,
}

impl HitPath {
    pub fn at_time(&self, t: f64) -> HitSample {
        let s = &self.samples;
        if t <= s[0].t {
            return s[0];
        }
        for w in s.windows(2) {
            if t <= w[1].t {
                let f = (t - w[0].t) / (w[1].t - w[0].t);
                return HitSample {
                    t,
                    pos: w[0].pos + (w[1].pos - w[0].pos) * f,
                    vel: w[0].vel + (w[1].vel - w[0].vel) * f,
                    airborne: w[1].airborne,
                };
            }
        }
        *s.last().unwrap()
    }

    pub fn end(&self) -> HitSample {
        *self.samples.last().unwrap()
    }
}

/// Simulate a ball after it leaves the bat (or a pad, or a fumble) until it
/// stops, crosses the rope, or 12 s pass.
pub fn simulate_hit(
    pos0: Vec3,
    vel0: Vec3,
    t0: f64,
    atm: &Atmosphere,
    outfield: &Outfield,
    ground: GroundView,
    dt: f64,
) -> HitPath {
    let aero = BallAero::plain(Vec3::ZERO);
    let mut path = HitPath {
        samples: Vec::with_capacity(512),
        ..Default::default()
    };
    let (mut t, mut pos, mut vel) = (t0, pos0, vel0);
    let mut airborne = true;
    let mut rolling = pos.z <= BALL_RADIUS + 1e-6 && vel.z.abs() < 0.4;
    if rolling {
        airborne = false;
        vel.z = 0.0;
        pos.z = BALL_RADIUS;
    }
    path.samples.push(HitSample {
        t,
        pos,
        vel,
        airborne,
    });

    while t - t0 < 12.0 {
        if rolling {
            let h = vel.xy();
            let sp = h.len();
            if sp < 0.05 {
                break;
            }
            let k = 0.5 * atm.rho * BALL_AREA / BALL_MASS * 0.45;
            let decel = (outfield.rolling_decel + k * sp * sp) * dt;
            let new_h = if sp > decel {
                h * ((sp - decel) / sp)
            } else {
                Vec2::ZERO
            };
            pos = Vec3::new(pos.x + h.x * dt, pos.y + h.y * dt, BALL_RADIUS);
            vel = new_h.extend(0.0);
            t += dt;
        } else {
            let (np, nv) = rk4(pos, vel, dt, &aero, atm);
            if np.z <= BALL_RADIUS && nv.z < 0.0 {
                let f = clamp((pos.z - BALL_RADIUS) / (pos.z - np.z), 0.0, 1.0);
                t += dt * f;
                pos = Vec3::new(
                    pos.x + (np.x - pos.x) * f,
                    pos.y + (np.y - pos.y) * f,
                    BALL_RADIUS,
                );
                let v_in = vel + (nv - vel) * f;
                if path.first_landing.is_none() {
                    path.first_landing = Some(PathSample { t, pos, vel: v_in });
                }
                // Turf absorbs more of a steep, hard landing.
                let e = clamp(
                    outfield.restitution * (1.0 - 0.012 * (-v_in.z - 5.0)),
                    0.12,
                    0.6,
                );
                let (v_out, _) = impact(v_in, Vec3::ZERO, Vec3::Z, e, outfield.friction);
                vel = v_out;
                airborne = false;
                path.ground_contacts += 1;
                if vel.z < 0.5 {
                    rolling = true;
                    vel.z = 0.0;
                }
            } else {
                t += dt;
                pos = np;
                vel = nv;
            }
        }
        path.max_height = path.max_height.max(pos.z);
        path.samples.push(HitSample {
            t,
            pos,
            vel,
            airborne,
        });
        if path.rope.is_none() && !ground.contains(pos.xy()) {
            path.rope = Some(RopeCrossing {
                t,
                pos,
                on_the_full: airborne,
            });
            break;
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{deg, kmh_to_ms, rad};

    fn atm() -> Atmosphere {
        Atmosphere {
            rho: 1.17,
            wind: Vec3::ZERO,
            cloud: 0.0,
        }
    }

    fn ball() -> BounceBall {
        BounceBall {
            hardness: 1.0,
            wetness: 0.0,
            seam_prominence: 1.0,
        }
    }

    fn props() -> SurfaceProps {
        SurfaceProps {
            restitution: 0.52,
            friction: 0.28,
            seam_response: 0.3,
            tilt_sd: 0.0,
        }
    }

    fn release(speed_kmh: f64, elev_deg: f64) -> (Vec3, Vec3) {
        let s = kmh_to_ms(speed_kmh);
        let e = rad(elev_deg);
        (
            Vec3::new(18.6, -0.3, 2.2),
            Vec3::new(-s * crate::math::cos(e), 0.0, s * crate::math::sin(e)),
        )
    }

    #[test]
    fn energy_conserving_impact_without_friction() {
        let (v, _) = impact(Vec3::new(-30.0, 0.0, -8.0), Vec3::ZERO, Vec3::Z, 1.0, 0.0);
        assert!((v.z - 8.0).abs() < 1e-12 && (v.x + 30.0).abs() < 1e-12);
    }

    #[test]
    fn friction_slows_seamers_off_the_pitch() {
        let (v, _) = impact(Vec3::new(-35.0, 0.0, -8.0), Vec3::ZERO, Vec3::Z, 0.5, 0.3);
        assert!(v.x > -35.0 && v.x < -30.0, "{v:?}");
        assert!((v.z - 4.0).abs() < 1e-9);
    }

    #[test]
    fn grip_turns_spin_the_right_way() {
        // Spin component along the direction of travel (-x) turns the ball to the right of travel (+y).
        let (v, _) = impact(
            Vec3::new(-22.0, 0.0, -5.0),
            Vec3::new(-150.0, 0.0, 0.0),
            Vec3::Z,
            0.5,
            0.35,
        );
        assert!(v.y > 0.5, "{v:?}");
    }

    #[test]
    fn good_length_delivery_is_plausible() {
        let (p, v) = release(140.0, -6.6);
        let aero = BallAero::new(
            Vec3::new(0.0, 120.0, 0.0),
            SeamState {
                azimuth: 0.0,
                wobble: 0.1,
            },
            0.05,
            0.0,
            1.0,
            0.0,
        );
        let path = simulate_delivery(
            p,
            v,
            aero,
            &atm(),
            ball(),
            &mut Surface::Expected(props()),
            -1.0,
            0.001,
        );
        let b = path.first_bounce().expect("pitches");
        assert!(b.pos.x > 3.0 && b.pos.x < 10.0, "pitched at {}", b.pos.x);
        let at = path.at_x(0.0).unwrap();
        // Arrival takes ~0.5 s and the ball loses 10–20 % of its speed.
        assert!(at.t > 0.42 && at.t < 0.6, "{}", at.t);
        let loss = 1.0 - at.vel.len() / v.len();
        assert!(loss > 0.08 && loss < 0.25, "speed loss {loss}");
    }

    #[test]
    fn swing_direction_follows_seam_then_reverses_when_rough_and_fast() {
        let run = |az: f64, rough: f64, kmh: f64| {
            let (p, v) = release(kmh, -6.0);
            let aero = BallAero::new(
                Vec3::new(0.0, 120.0, 0.0),
                SeamState {
                    azimuth: az,
                    wobble: 0.0,
                },
                rough,
                0.05,
                1.0,
                0.0,
            );
            let path = simulate_delivery(
                p,
                v,
                aero,
                &atm(),
                ball(),
                &mut Surface::Expected(props()),
                0.0,
                0.001,
            );
            path.first_bounce().unwrap().pos.y - p.y
        };
        // Seam pointing left of travel (−y for a ball heading −x): new ball swings left.
        let conv = run(rad(20.0), 0.05, 125.0);
        assert!(conv < -0.08, "conventional {conv}");
        // Same grip, rough old ball, express pace: reverses to the right.
        let rev = run(rad(20.0), 0.85, 148.0);
        assert!(rev > 0.05, "reverse {rev}");
    }

    #[test]
    fn lofted_hit_carries_a_realistic_distance() {
        let g = crate::ground::Ground::from_spec(&crate::ground::GroundSpec {
            name: "big".into(),
            straight_a: 150.0,
            straight_b: 150.0,
            square_pos: 150.0,
            square_neg: 150.0,
            outfield: Outfield::default(),
            end_a: None,
            end_b: None,
        });
        let view = GroundView {
            ground: &g,
            striker_end: End::A,
        };
        let s = 45.0;
        let a = rad(32.0);
        let path = simulate_hit(
            Vec3::new(1.5, 0.0, 0.8),
            Vec3::new(s * crate::math::cos(a), 0.0, s * crate::math::sin(a)),
            0.0,
            &atm(),
            &Outfield::default(),
            view,
            0.01,
        );
        let land = path.first_landing.unwrap();
        let carry = land.pos.xy().len();
        assert!(carry > 70.0 && carry < 110.0, "carry {carry} m");
        let _ = deg(a);
    }
}
