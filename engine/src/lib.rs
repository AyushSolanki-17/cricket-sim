//! Cricket Tactics Simulator — authoritative match engine.
//!
//! See `MASTER_SPEC.md` for the product specification and `docs/engine.md`
//! for how the causal chain of a delivery is modelled.

// Platform float functions break native/WebAssembly parity (see clippy.toml).
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

pub mod ball;
pub mod ballistics;
pub mod batting;
pub mod commentary;
pub mod conditions;
pub mod content;
pub mod delivery;
pub mod environment;
pub mod events;
pub mod fielding;
pub mod format;
pub mod geometry;
pub mod ground;
pub mod math;
pub mod pitch;
pub mod players;
pub mod rng;
pub mod rules;
pub mod running;
pub mod scorecard;
pub mod session;
pub mod sim;
pub mod tactics;
pub mod timeline;
pub mod tracking;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Bumped whenever simulation behaviour changes; recorded in every replay.
pub const MODEL_VERSION: &str = "physics-0.8";

/// Identifies everything that affects simulated outcomes: the model version and
/// the embedded shot knowledge. Replays are only exact under the same fingerprint.
pub fn model_fingerprint() -> String {
    let knowledge = include_str!("../../data/knowledge/shots.json");
    let h = knowledge.bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01B3)
    });
    format!("{MODEL_VERSION}+{:08x}", h >> 32)
}
