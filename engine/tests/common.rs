#![allow(dead_code)]

use cts_engine::content::{build_player, BowlArchetype, BowlSpec, PlayerSpec, TeamSpec};
use cts_engine::environment::Weather;
use cts_engine::geometry::Handedness;
use cts_engine::ground::{Ground, GroundSpec};
use cts_engine::pitch::PitchProfile;
use cts_engine::players::{BowlingArm, Player};
use cts_engine::rules::{Ruleset, SheetTiming};
use cts_engine::sim::MatchSetup;
use std::path::PathBuf;

pub fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")
}

fn load<T: serde::de::DeserializeOwned>(rel: &str) -> T {
    serde_json::from_str(&std::fs::read_to_string(data().join(rel)).unwrap()).unwrap()
}

pub fn setup(seed: u64, pitch: &str) -> MatchSetup {
    setup_with(seed, pitch, Ruleset::ipl())
}

/// IPL conditions with the catalog XIs playing throughout: no team sheets
/// and no Impact Player, so tests can change the built players.
pub fn setup_fixed_xi(seed: u64, pitch: &str) -> MatchSetup {
    let mut rules = Ruleset::ipl();
    rules.squad.team_sheet = SheetTiming::BeforeToss;
    rules.squad.substitutes = 0;
    rules.squad.impact_player = None;
    setup_with(seed, pitch, rules)
}

fn setup_with(seed: u64, pitch: &str, rules: Ruleset) -> MatchSetup {
    let t1: TeamSpec = load("teams/rcb.json");
    let t2: TeamSpec = load("teams/mi.json");
    let g: GroundSpec = load("grounds/chinnaswamy.json");
    MatchSetup::new(
        seed,
        rules,
        [t1, t2],
        Ground::from_spec(&g),
        PitchProfile::by_key(pitch).unwrap(),
        Weather::default(),
    )
    .unwrap()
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
