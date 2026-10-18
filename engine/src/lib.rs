//! Cricket Tactics Simulator — authoritative match engine.
//!
//! See `MASTER_SPEC.md` for the product specification and `docs/engine.md`
//! for how the causal chain of a delivery is modelled.

pub mod ball;
pub mod ballistics;
pub mod batting;
pub mod commentary;
pub mod content;
pub mod delivery;
pub mod environment;
pub mod events;
pub mod fielding;
pub mod geometry;
pub mod ground;
pub mod math;
pub mod pitch;
pub mod players;
pub mod rng;
pub mod rules;
pub mod running;
pub mod scorecard;
pub mod sim;
pub mod tactics;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Bumped whenever simulation behaviour changes; recorded in every replay.
pub const MODEL_VERSION: &str = "physics-0.1";
