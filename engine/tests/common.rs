#![allow(dead_code)]

use cts_engine::content::{build_player, BowlArchetype, BowlSpec, PlayerSpec, TeamSpec};
use cts_engine::environment::Weather;
use cts_engine::geometry::Handedness;
use cts_engine::ground::{Ground, GroundSpec};
use cts_engine::pitch::PitchProfile;
use cts_engine::players::{BowlingArm, Player};
use cts_engine::rules::Ruleset;
use cts_engine::sim::MatchSetup;
use std::path::PathBuf;

pub fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")
}

fn load<T: serde::de::DeserializeOwned>(rel: &str) -> T {
    serde_json::from_str(&std::fs::read_to_string(data().join(rel)).unwrap()).unwrap()
}

pub fn setup(seed: u64, pitch: &str) -> MatchSetup {
    let t1: TeamSpec = load("teams/mariners.json");
    let t2: TeamSpec = load("teams/thunder.json");
    let g: GroundSpec = load("grounds/harbour_oval.json");
    MatchSetup {
        seed,
        rules: Ruleset::ipl(),
        teams: [t1.build(0).unwrap(), t2.build(1).unwrap()],
        ground: Ground::from_spec(&g),
        pitch: PitchProfile::by_key(pitch).unwrap(),
        weather: Weather::default(),
        batting_policy: Default::default(),
    }
}

pub fn bowler(arm: BowlingArm, archetype: BowlArchetype, tier: f64) -> Player {
    build_player(
        &PlayerSpec {
            name: format!("Test {archetype:?} {arm:?} {tier}"),
            bats: Handedness::Right,
            overseas: false,
            keeper: false,
            batting: cts_engine::content::BatArchetype::Tailender,
            batting_tier: 30.0,
            bowling: Some(BowlSpec {
                arm,
                archetype,
                tier,
                natural_swing: None,
                craft: None,
            }),
            fielding_tier: 60.0,
            technique: None,
            height_m: None,
        },
        1,
    )
}
