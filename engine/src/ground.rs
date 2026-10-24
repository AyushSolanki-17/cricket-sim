//! Stadium and boundary geometry (MASTER_SPEC §10.5–10.6).
//!
//! A ground is a boundary polygon in the fixed ground frame (origin at the
//! pitch centre, `+x` towards end B) plus outfield surface properties. The
//! engine queries it with world-frame points through [`GroundView`], which
//! applies the per-over end transform.

use crate::geometry::{ground_to_world, world_to_ground, End, HALF_PITCH};
use crate::math::{cos, sin, sqrt, Vec2, PI, TAU};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outfield {
    /// Rolling resistance as a deceleration, m/s². Lush/slow outfields are higher.
    pub rolling_decel: f64,
    /// Vertical coefficient of restitution of the outfield turf.
    pub restitution: f64,
    /// Sliding friction coefficient when the ball skids on landing.
    pub friction: f64,
}

impl Default for Outfield {
    fn default() -> Self {
        Outfield {
            rolling_decel: 1.9,
            restitution: 0.42,
            friction: 0.45,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundSpec {
    pub name: String,
    /// Boundary distance from the pitch centre straight behind end A / end B.
    pub straight_a: f64,
    pub straight_b: f64,
    /// Square boundary distances from the pitch centre on the ground +y / -y sides.
    pub square_pos: f64,
    pub square_neg: f64,
    #[serde(default)]
    pub outfield: Outfield,
    /// Display names of end A and end B (e.g. "Garware Pavilion End"); "End A" / "End B" when absent.
    #[serde(default)]
    pub end_a: Option<String>,
    #[serde(default)]
    pub end_b: Option<String>,
}

impl GroundSpec {
    /// Display names of end A and end B.
    pub fn end_names(&self) -> [String; 2] {
        [
            self.end_a.clone().unwrap_or_else(|| "End A".into()),
            self.end_b.clone().unwrap_or_else(|| "End B".into()),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ground {
    pub name: String,
    /// Rope polygon in the ground frame, counter-clockwise.
    pub boundary: Vec<Vec2>,
    pub outfield: Outfield,
    /// Display names of end A and end B.
    pub ends: [String; 2],
}

impl Ground {
    /// Build an asymmetric oval from four radii, blending each quadrant as an
    /// ellipse so straight and square distances can differ independently.
    pub fn from_spec(spec: &GroundSpec) -> Ground {
        const N: usize = 96;
        let mut boundary = Vec::with_capacity(N);
        for i in 0..N {
            let th = TAU * i as f64 / N as f64;
            let (c, s) = (cos(th), sin(th));
            let a = if c >= 0.0 {
                spec.straight_b
            } else {
                spec.straight_a
            };
            let b = if s >= 0.0 {
                spec.square_pos
            } else {
                spec.square_neg
            };
            let r = 1.0 / sqrt((c * c) / (a * a) + (s * s) / (b * b));
            boundary.push(Vec2::new(r * c, r * s));
        }
        Ground {
            name: spec.name.clone(),
            boundary,
            outfield: spec.outfield.clone(),
            ends: spec.end_names(),
        }
    }

    /// Point-in-polygon (ray casting), ground frame.
    pub fn contains(&self, p: Vec2) -> bool {
        let pts = &self.boundary;
        let mut inside = false;
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[j]);
            if (a.y > p.y) != (b.y > p.y) {
                let x_cross = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if p.x < x_cross {
                    inside = !inside;
                }
            }
            j = i;
        }
        inside
    }

    /// Distance along `dir` from `from` to the rope, ground frame.
    pub fn distance_to_rope(&self, from: Vec2, dir: Vec2) -> f64 {
        let d = dir.normalized();
        let mut best = f64::INFINITY;
        let pts = &self.boundary;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            let e = b - a;
            let denom = d.cross(e);
            if denom.abs() < 1e-12 {
                continue;
            }
            let w = a - from;
            let t = w.cross(e) / denom;
            let u = w.cross(d) / denom;
            if t >= 0.0 && (0.0..=1.0).contains(&u) && t < best {
                best = t;
            }
        }
        best
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.boundary.len() < 8 {
            return Err(format!("{}: boundary needs at least 8 vertices", self.name));
        }
        if self
            .boundary
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err(format!("{}: non-finite boundary vertex", self.name));
        }
        for &stumps in &[Vec2::new(-HALF_PITCH, 0.0), Vec2::new(HALF_PITCH, 0.0)] {
            for k in 0..16 {
                let dir = Vec2::from_angle(PI * 2.0 * k as f64 / 16.0);
                let d = self.distance_to_rope(stumps, dir);
                if !(40.0..=110.0).contains(&d) {
                    return Err(format!(
                        "{}: boundary {d:.1} m from a set of stumps is outside 40–110 m",
                        self.name
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A ground seen from the current striker's end.
#[derive(Clone, Copy)]
pub struct GroundView<'a> {
    pub ground: &'a Ground,
    pub striker_end: End,
}

impl<'a> GroundView<'a> {
    pub fn contains(&self, p_world: Vec2) -> bool {
        self.ground
            .contains(world_to_ground(p_world, self.striker_end))
    }

    pub fn distance_to_rope(&self, from_world: Vec2, dir_world: Vec2) -> f64 {
        let from = world_to_ground(from_world, self.striker_end);
        let dir = match self.striker_end {
            End::A => dir_world,
            End::B => -dir_world,
        };
        self.ground.distance_to_rope(from, dir)
    }

    /// Ground centre in the world frame.
    pub fn centre(&self) -> Vec2 {
        ground_to_world(Vec2::ZERO, self.striker_end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> GroundSpec {
        GroundSpec {
            name: "Test Oval".into(),
            straight_a: 72.0,
            straight_b: 70.0,
            square_pos: 64.0,
            square_neg: 60.0,
            outfield: Outfield::default(),
            end_a: None,
            end_b: None,
        }
    }

    #[test]
    fn oval_dimensions_and_containment() {
        let g = Ground::from_spec(&spec());
        g.validate().unwrap();
        assert!(g.contains(Vec2::new(0.0, 0.0)));
        assert!(g.contains(Vec2::new(69.0, 0.0)));
        assert!(!g.contains(Vec2::new(71.0, 0.0)));
        assert!(!g.contains(Vec2::new(0.0, -61.0)));
        let d = g.distance_to_rope(Vec2::ZERO, Vec2::new(0.0, 1.0));
        assert!((d - 64.0).abs() < 0.3, "{d}");
    }

    #[test]
    fn view_flips_with_ends() {
        let g = Ground::from_spec(&spec());
        // Straight hit from the striker: rope is behind the *bowler's* end.
        let a = GroundView {
            ground: &g,
            striker_end: End::A,
        };
        let b = GroundView {
            ground: &g,
            striker_end: End::B,
        };
        let da = a.distance_to_rope(Vec2::ZERO, Vec2::new(1.0, 0.0));
        let db = b.distance_to_rope(Vec2::ZERO, Vec2::new(1.0, 0.0));
        assert!((da - (70.0 + HALF_PITCH)).abs() < 0.3, "{da}");
        assert!((db - (72.0 + HALF_PITCH)).abs() < 0.3, "{db}");
    }
}
