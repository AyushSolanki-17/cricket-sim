//! Deterministic, keyed pseudo-randomness (MASTER_SPEC §16.2).
//!
//! Every logically distinct random decision draws from its own generator,
//! derived by hashing `(match seed, subsystem stream, event key)`. Adding a
//! random draw in one subsystem therefore never shifts the numbers another
//! subsystem sees, and any single delivery can be re-simulated in isolation
//! from its key alone.
//!
//! Generator: xoshiro256++ seeded through SplitMix64. Normal deviates use
//! Box–Muller through the deterministic `libm` functions.

use crate::math::{cos, ln, sqrt, TAU};
use serde::{Deserialize, Serialize};

/// Independent random streams, one per subsystem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u64)]
pub enum Stream {
    Toss = 1,
    Execution = 2,
    Perception = 3,
    Decision = 4,
    Contact = 5,
    Pitch = 6,
    Fielding = 7,
    Running = 8,
    Tactics = 9,
    Umpiring = 10,
    /// Premeditation and committing the feet.
    Footwork = 11,
}

#[inline]
pub fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Hash an arbitrary key path into 64 bits.
pub fn hash_key(seed: u64, parts: &[u64]) -> u64 {
    let mut h = splitmix64(seed);
    for &p in parts {
        h = splitmix64(h ^ p.wrapping_mul(0x9FB2_1C65_1E98_DF25));
    }
    h
}

/// The root seed of a match. Hands out per-event generators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSeed(pub u64);

impl MatchSeed {
    pub fn rng(&self, stream: Stream, key: &[u64]) -> Rng {
        let base = splitmix64(self.0 ^ (stream as u64).wrapping_mul(0xA24B_AED4_963E_E407));
        Rng::from_seed(hash_key(base, key))
    }
}

#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn from_seed(seed: u64) -> Rng {
        let mut x = seed;
        let mut s = [0u64; 4];
        for slot in &mut s {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            *slot = splitmix64(x);
        }
        if s == [0; 4] {
            s[0] = 1;
        }
        Rng { s }
    }

    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Uniform in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    pub fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.f64() < p
    }

    /// Standard normal deviate.
    pub fn normal(&mut self) -> f64 {
        let u1 = 1.0 - self.f64(); // (0, 1]
        let u2 = self.f64();
        sqrt(-2.0 * ln(u1)) * cos(TAU * u2)
    }

    pub fn gauss(&mut self, mean: f64, sd: f64) -> f64 {
        mean + sd * self.normal()
    }

    /// Pair of standard normals with correlation `rho`.
    pub fn correlated_pair(&mut self, rho: f64) -> (f64, f64) {
        let a = self.normal();
        let b = self.normal();
        (a, rho * a + sqrt(1.0 - rho * rho) * b)
    }

    /// Uniform integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        debug_assert!(n > 0);
        (self.f64() * n as f64) as usize % n
    }

    /// Index drawn proportionally to non-negative weights. Falls back to 0
    /// when every weight is zero.
    pub fn weighted(&mut self, weights: &[f64]) -> usize {
        let total: f64 = weights.iter().map(|w| w.max(0.0)).sum();
        if total <= 0.0 {
            return 0;
        }
        let mut r = self.f64() * total;
        for (i, w) in weights.iter().enumerate() {
            let w = w.max(0.0);
            if r < w {
                return i;
            }
            r -= w;
        }
        weights.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_are_reproducible_and_independent() {
        let seed = MatchSeed(42);
        let a1: Vec<u64> = (0..4)
            .map(|_| 0)
            .scan(seed.rng(Stream::Execution, &[1, 2]), |r, _| {
                Some(r.next_u64())
            })
            .collect();
        let a2: Vec<u64> = (0..4)
            .map(|_| 0)
            .scan(seed.rng(Stream::Execution, &[1, 2]), |r, _| {
                Some(r.next_u64())
            })
            .collect();
        let b: Vec<u64> = (0..4)
            .map(|_| 0)
            .scan(seed.rng(Stream::Contact, &[1, 2]), |r, _| {
                Some(r.next_u64())
            })
            .collect();
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
    }

    #[test]
    fn normal_moments_are_sane() {
        let mut r = Rng::from_seed(7);
        let n = 200_000;
        let xs: Vec<f64> = (0..n).map(|_| r.normal()).collect();
        let mean = xs.iter().sum::<f64>() / n as f64;
        let var = xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n as f64;
        assert!(mean.abs() < 0.01, "mean {mean}");
        assert!((var - 1.0).abs() < 0.02, "var {var}");
    }
}
