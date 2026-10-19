//! Pitch profile, spatially varying surface, and wear (MASTER_SPEC §10.1–10.2).
//!
//! The strip is a grid in the fixed ground frame so wear persists correctly as
//! ends change. Every property the bounce model needs is derived from the
//! profile plus the local cell state; there is no match-wide "pitch multiplier".

use crate::geometry::{world_to_ground, End, HALF_PITCH, PITCH_HALF_WIDTH};
use crate::math::{clamp, Vec2};
use crate::rng::{hash_key, Rng};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchProfile {
    pub name: String,
    /// 0 (soft, slow) .. 1 (rock hard, pace and bounce).
    pub hardness: f64,
    /// Live grass coverage 0..1; helps seam movement.
    pub grass: f64,
    /// Surface moisture 0..1; helps seam, deadens bounce.
    pub moisture: f64,
    /// Dry, dusty abrasiveness 0..1; spinners grip, ball scuffs.
    pub abrasiveness: f64,
    /// Cracks and inconsistency of bounce 0..1.
    pub unevenness: f64,
    /// How quickly the surface wears under play, 0..1.
    pub wear_rate: f64,
    /// User-authored local surface treatments in the fixed ground frame.
    #[serde(default)]
    pub patches: Vec<PitchPatch>,
}

/// A local, soft-edged oval preparation treatment. Coordinates are metres
/// from the ground centre; +x points towards end B and +y is ground-left.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchPatch {
    pub x_m: f64,
    pub y_m: f64,
    /// Half-length along the strip, in metres.
    pub radius_m: f64,
    /// Half-width across the strip, in metres. Defaults to the full pitch width
    /// for saved matches made before this field was introduced.
    #[serde(default = "default_patch_half_width")]
    pub half_width_m: f64,
    /// Target local properties (0..1), blended into the base profile at impact.
    pub hardness: f64,
    pub grass: f64,
    pub moisture: f64,
    pub abrasiveness: f64,
    pub unevenness: f64,
}

fn default_patch_half_width() -> f64 {
    PITCH_HALF_WIDTH
}

impl PitchProfile {
    pub fn flat_batting() -> PitchProfile {
        PitchProfile {
            name: "Flat batting deck".into(),
            hardness: 0.7,
            grass: 0.1,
            moisture: 0.05,
            abrasiveness: 0.25,
            unevenness: 0.05,
            wear_rate: 0.3,
            patches: Vec::new(),
        }
    }
    pub fn slow_turner() -> PitchProfile {
        PitchProfile {
            name: "Dry slow turner".into(),
            hardness: 0.4,
            grass: 0.02,
            moisture: 0.02,
            abrasiveness: 0.8,
            unevenness: 0.35,
            wear_rate: 0.8,
            patches: Vec::new(),
        }
    }
    pub fn green_seamer() -> PitchProfile {
        PitchProfile {
            name: "Green seamer".into(),
            hardness: 0.6,
            grass: 0.75,
            moisture: 0.45,
            abrasiveness: 0.15,
            unevenness: 0.15,
            wear_rate: 0.3,
            patches: Vec::new(),
        }
    }
    pub fn pace_and_bounce() -> PitchProfile {
        PitchProfile {
            name: "Hard, true pace and bounce".into(),
            hardness: 0.95,
            grass: 0.3,
            moisture: 0.1,
            abrasiveness: 0.2,
            unevenness: 0.1,
            wear_rate: 0.25,
            patches: Vec::new(),
        }
    }
    pub fn by_key(key: &str) -> Option<PitchProfile> {
        Some(match key {
            "flat" => Self::flat_batting(),
            "turner" => Self::slow_turner(),
            "green" => Self::green_seamer(),
            "bouncy" => Self::pace_and_bounce(),
            _ => return None,
        })
    }
}

/// Local physical response of the surface at a point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceProps {
    /// Vertical coefficient of restitution at a reference impact speed.
    pub restitution: f64,
    /// Sliding friction coefficient (drives spin turn, cut and pace loss).
    pub friction: f64,
    /// 0..1 responsiveness to the seam landing (lateral seam deviation).
    pub seam_response: f64,
    /// Standard deviation of surface-normal tilt, radians (variable bounce).
    pub tilt_sd: f64,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
struct Cell {
    wear: f64,
    footmark: f64,
}

const CELL: f64 = 0.2;
const STRIP_HALF_LEN: f64 = HALF_PITCH + 1.6;
const STRIP_HALF_WIDTH: f64 = PITCH_HALF_WIDTH + 0.3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchSurface {
    pub profile: PitchProfile,
    nx: usize,
    ny: usize,
    cells: Vec<Cell>,
    /// Seeds the fixed small-scale unevenness of each cell.
    texture_seed: u64,
}

impl PitchSurface {
    pub fn new(profile: PitchProfile, texture_seed: u64) -> PitchSurface {
        let nx = (2.0 * STRIP_HALF_LEN / CELL).ceil() as usize;
        let ny = (2.0 * STRIP_HALF_WIDTH / CELL).ceil() as usize;
        PitchSurface {
            profile,
            nx,
            ny,
            cells: vec![Cell::default(); nx * ny],
            texture_seed,
        }
    }

    fn index(&self, g: Vec2) -> Option<usize> {
        let ix = ((g.x + STRIP_HALF_LEN) / CELL).floor();
        let iy = ((g.y + STRIP_HALF_WIDTH) / CELL).floor();
        if ix < 0.0 || iy < 0.0 || ix as usize >= self.nx || iy as usize >= self.ny {
            return None;
        }
        Some(iy as usize * self.nx + ix as usize)
    }

    /// Profile-average response, used by bowlers and batters as their expectation.
    pub fn nominal_props(&self) -> SurfaceProps {
        self.props_for(&Cell::default())
    }

    fn props_for(&self, c: &Cell) -> SurfaceProps {
        let p = &self.profile;
        self.props_for_values(
            c,
            p.hardness,
            p.grass,
            p.moisture,
            p.abrasiveness,
            p.unevenness,
        )
    }

    fn props_for_values(
        &self,
        c: &Cell,
        hardness: f64,
        grass: f64,
        moisture: f64,
        abrasiveness: f64,
        unevenness: f64,
    ) -> SurfaceProps {
        SurfaceProps {
            restitution: clamp(
                0.50 + 0.18 * (hardness - 0.5) - 0.10 * moisture + 0.03 * grass - 0.06 * c.wear,
                0.3,
                0.7,
            ),
            friction: clamp(
                0.17 + 0.16 * abrasiveness + 0.16 * c.wear + 0.22 * c.footmark + 0.04 * grass
                    - 0.06 * moisture,
                0.12,
                0.7,
            ),
            seam_response: clamp(
                0.12 + 0.7 * grass * (0.6 + 0.4 * moisture) + 0.2 * moisture - 0.2 * c.wear,
                0.05,
                1.0,
            ),
            tilt_sd: 0.003 + 0.012 * unevenness + 0.02 * c.wear + 0.02 * c.footmark,
        }
    }

    /// Actual local response at a world-frame point.
    pub fn props_at(&self, p_world: Vec2, striker_end: End) -> SurfaceProps {
        let g = world_to_ground(p_world, striker_end);
        match self.index(g) {
            Some(i) => {
                let cell = self.cells[i].clone();
                let mut hardness = self.profile.hardness;
                let mut grass = self.profile.grass;
                let mut moisture = self.profile.moisture;
                let mut abrasiveness = self.profile.abrasiveness;
                let mut unevenness = self.profile.unevenness;
                for patch in &self.profile.patches {
                    // A prepared lane is a soft-edged oval across the strip,
                    // rather than a circular dab painted onto a map.
                    let dx = (g.x - patch.x_m) / patch.radius_m.max(0.05);
                    let dy = (g.y - patch.y_m) / patch.half_width_m.max(0.05);
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance < 1.0 {
                        let influence = (1.0 - distance).powi(2) * 0.9;
                        hardness += (patch.hardness - hardness) * influence;
                        grass += (patch.grass - grass) * influence;
                        moisture += (patch.moisture - moisture) * influence;
                        abrasiveness += (patch.abrasiveness - abrasiveness) * influence;
                        unevenness += (patch.unevenness - unevenness) * influence;
                    }
                }
                self.props_for_values(&cell, hardness, grass, moisture, abrasiveness, unevenness)
            }
            None => self.nominal_props(),
        }
    }

    /// Fixed small-scale tilt of the surface at a point (unit-normal x/y
    /// components). Deterministic per cell, so two balls pitching on the same
    /// crack behave alike. Returned in the world frame.
    pub fn local_tilt(&self, p_world: Vec2, striker_end: End) -> Vec2 {
        let g = world_to_ground(p_world, striker_end);
        let Some(i) = self.index(g) else {
            return Vec2::ZERO;
        };
        let sd = self.props_for(&self.cells[i]).tilt_sd;
        let mut r = Rng::from_seed(hash_key(self.texture_seed, &[i as u64]));
        let t = Vec2::new(r.normal() * sd, r.normal() * sd);
        match striker_end {
            End::A => t,
            End::B => -t,
        }
    }

    fn bump(&mut self, g: Vec2, radius: f64, f: impl Fn(&mut Cell, f64)) {
        let steps = (radius / CELL).ceil() as i32;
        for dx in -steps..=steps {
            for dy in -steps..=steps {
                let q = Vec2::new(g.x + dx as f64 * CELL, g.y + dy as f64 * CELL);
                let d = q.dist(g);
                if d > radius {
                    continue;
                }
                if let Some(i) = self.index(q) {
                    f(&mut self.cells[i], 1.0 - d / (radius + 1e-9));
                }
            }
        }
    }

    /// Ball impact wear at the landing point.
    pub fn record_impact(&mut self, p_world: Vec2, striker_end: End, normal_speed: f64) {
        let rate = self.profile.wear_rate;
        let g = world_to_ground(p_world, striker_end);
        let k = 0.0012 * rate * (normal_speed / 8.0);
        self.bump(g, 0.25, |c, w| c.wear = clamp(c.wear + k * w, 0.0, 1.0));
    }

    /// Bowler follow-through footmarks near the bowler's end, on the side the
    /// bowler runs down (`side_y_world`: sign of release lateral).
    pub fn record_footmarks(&mut self, side_y_world: f64, striker_end: End) {
        let rate = self.profile.wear_rate * (0.5 + self.profile.abrasiveness);
        // Follow-through lands roughly 1–4 m in front of the bowler's popping crease, 0.5–1.1 m wide.
        for &(x, y) in &[(17.2, 0.65), (15.8, 0.9), (14.6, 1.1)] {
            let p = Vec2::new(x, y * side_y_world.signum());
            let g = world_to_ground(p, striker_end);
            self.bump(g, 0.3, |c, w| {
                c.footmark = clamp(c.footmark + 0.002 * rate * w, 0.0, 1.0)
            });
        }
    }

    pub fn max_wear(&self) -> (f64, f64) {
        self.cells
            .iter()
            .fold((0.0, 0.0), |(w, f), c| (w.max(c.wear), f.max(c.footmark)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wear_persists_across_end_change() {
        let mut p = PitchSurface::new(PitchProfile::slow_turner(), 1);
        let before = p.props_at(Vec2::new(5.0, 0.3), End::A).friction;
        for _ in 0..200 {
            p.record_impact(Vec2::new(5.0, 0.3), End::A, 8.0);
        }
        let after_a = p.props_at(Vec2::new(5.0, 0.3), End::A).friction;
        // Same physical spot seen from the other end.
        let after_b = p.props_at(Vec2::new(20.12 - 5.0, -0.3), End::B).friction;
        assert!(after_a > before);
        assert!((after_a - after_b).abs() < 1e-12);
    }

    #[test]
    fn profiles_differ_where_expected() {
        let flat = PitchSurface::new(PitchProfile::flat_batting(), 0).nominal_props();
        let turner = PitchSurface::new(PitchProfile::slow_turner(), 0).nominal_props();
        let green = PitchSurface::new(PitchProfile::green_seamer(), 0).nominal_props();
        assert!(turner.friction > flat.friction);
        assert!(green.seam_response > flat.seam_response);
        assert!(flat.restitution > turner.restitution);
    }

    #[test]
    fn painted_patch_changes_only_its_local_ball_response() {
        let mut profile = PitchProfile::flat_batting();
        profile.patches.push(PitchPatch {
            x_m: 0.0,
            y_m: 0.0,
            radius_m: 1.2,
            half_width_m: 0.7,
            hardness: 0.35,
            grass: 0.0,
            moisture: 0.0,
            abrasiveness: 1.0,
            unevenness: 0.9,
        });
        let surface = PitchSurface::new(profile, 4);
        let painted = surface.props_at(Vec2::new(10.06, 0.0), End::A);
        let untouched = surface.props_at(Vec2::new(10.06, 1.4), End::A);
        assert!(painted.friction > untouched.friction);
        assert!(painted.tilt_sd > untouched.tilt_sd);
        assert!(painted.restitution < untouched.restitution);
    }
}
