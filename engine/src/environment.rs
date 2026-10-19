//! Weather and atmosphere (MASTER_SPEC §10.4).

use crate::geometry::{ground_dir_to_world, End};
use crate::math::{cos, exp, rad, sin, Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weather {
    pub temperature_c: f64,
    pub pressure_hpa: f64,
    /// Relative humidity, 0..1.
    pub humidity: f64,
    /// Cloud cover, 0..1.
    pub cloud_cover: f64,
    pub wind_speed_ms: f64,
    /// Direction the wind blows *towards*, in the ground frame (0° = towards end B, 90° = ground +y).
    pub wind_toward_deg: f64,
    /// Evening dew intensity, 0..1. Wets the ball and the outfield as the match goes on.
    pub dew: f64,
}

impl Default for Weather {
    /// A warm, slightly humid evening at a subcontinental venue.
    fn default() -> Self {
        Weather {
            temperature_c: 29.0,
            pressure_hpa: 1008.0,
            humidity: 0.62,
            cloud_cover: 0.15,
            wind_speed_ms: 3.0,
            wind_toward_deg: 40.0,
            dew: 0.35,
        }
    }
}

impl Weather {
    /// Moist-air density in kg/m³ (Tetens saturation pressure).
    pub fn air_density(&self) -> f64 {
        let tc = self.temperature_c;
        let tk = tc + 273.15;
        let p_sat = 610.78 * exp(17.27 * tc / (tc + 237.3));
        let p_v = self.humidity * p_sat;
        let p_d = self.pressure_hpa * 100.0 - p_v;
        p_d / (287.058 * tk) + p_v / (461.495 * tk)
    }

    /// Wind velocity in the world frame for the given striker end.
    pub fn wind_world(&self, striker_end: End) -> Vec3 {
        let a = rad(self.wind_toward_deg);
        let g = Vec2::new(cos(a), sin(a)) * self.wind_speed_ms;
        ground_dir_to_world(g, striker_end).extend(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_density_is_plausible() {
        let w = Weather {
            temperature_c: 15.0,
            pressure_hpa: 1013.25,
            humidity: 0.0,
            ..Weather::default()
        };
        assert!((w.air_density() - 1.225).abs() < 0.005);
        let hot = Weather {
            temperature_c: 35.0,
            humidity: 0.8,
            ..w
        };
        assert!(hot.air_density() < 1.15);
    }
}
