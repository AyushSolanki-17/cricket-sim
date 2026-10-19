//! What professional batters "know" about their shots (MASTER_SPEC §8.1, §13.3).
//!
//! A table of expected runs and dismissal probability for each shot against
//! each kind of ball — pace or spin, length band, line band — in each kind of
//! conditions as the batter reads them (benign, moderate, lively), learned from
//! simulated experience (`sim-runner learn`), not hand-tuned. Because the
//! numbers come from the engine itself, a batter's expectations stay
//! consistent with the physics: if a slog against a good-length ball on the
//! stumps gets people out, batters learn that and stop playing it.
//!
//! Estimates are shrunk towards the shot's overall average in those conditions
//! when a cell has few observations.

use super::{Shot, SHOTS};
use crate::conditions::Liveliness;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Upper edges of the pace-equivalent length bands (m from the stumps).
const LEN_EDGES: [f64; 5] = [2.5, 4.5, 7.0, 9.5, 11.5];
/// Lower edges of the line bands (off positive) at the stumps.
const LINE_EDGES: [f64; 4] = [0.45, 0.17, -0.17, -0.40];
const N_LEN: usize = LEN_EDGES.len() + 1;
const N_LINE: usize = LINE_EDGES.len() + 1;
const N_COND: usize = Liveliness::ALL.len();
const PRIOR_WEIGHT: f64 = 25.0;

pub const LEN_NAMES: [&str; N_LEN] = [
    "yorker/full toss",
    "full",
    "good",
    "back of length",
    "short",
    "bouncer",
];
pub const LINE_NAMES: [&str; N_LINE] = ["wide off", "outside off", "stumps", "pads", "down leg"];

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Cell {
    pub n: f64,
    pub runs: f64,
    pub outs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotKnowledge {
    pub model_version: String,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub runs: f64,
    pub out: f64,
    pub n: f64,
}

fn len_band(len_eff: f64) -> usize {
    LEN_EDGES
        .iter()
        .position(|&e| len_eff < e)
        .unwrap_or(N_LEN - 1)
}

fn line_band(off: f64) -> usize {
    LINE_EDGES
        .iter()
        .position(|&e| off > e)
        .unwrap_or(N_LINE - 1)
}

fn shot_index(shot: Shot) -> usize {
    SHOTS
        .iter()
        .position(|s| s.shot == shot)
        .expect("shot in catalogue")
}

impl ShotKnowledge {
    pub fn empty() -> ShotKnowledge {
        ShotKnowledge {
            model_version: crate::MODEL_VERSION.into(),
            cells: vec![Cell::default(); 2 * N_COND * N_LEN * N_LINE * SHOTS.len()],
        }
    }

    /// The table shipped with the engine (`data/knowledge/shots.json`).
    pub fn builtin() -> &'static ShotKnowledge {
        static K: OnceLock<ShotKnowledge> = OnceLock::new();
        K.get_or_init(|| {
            let parsed: Option<ShotKnowledge> =
                serde_json::from_str(include_str!("../../../data/knowledge/shots.json")).ok();
            parsed
                .filter(|k| k.cells.len() == ShotKnowledge::empty().cells.len())
                .unwrap_or_else(ShotKnowledge::empty)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|c| c.n == 0.0)
    }

    fn idx(spin: bool, cond: Liveliness, len: usize, line: usize, shot: usize) -> usize {
        ((((spin as usize) * N_COND + cond.index()) * N_LEN + len) * N_LINE + line) * SHOTS.len()
            + shot
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        spin: bool,
        cond: Liveliness,
        len_eff: f64,
        line_off: f64,
        shot: Shot,
        runs: f64,
        out: bool,
    ) {
        let c = &mut self.cells[Self::idx(
            spin,
            cond,
            len_band(len_eff),
            line_band(line_off),
            shot_index(shot),
        )];
        c.n += 1.0;
        c.runs += runs;
        c.outs += out as u32 as f64;
    }

    pub fn merge(&mut self, other: &ShotKnowledge) {
        for (a, b) in self.cells.iter_mut().zip(&other.cells) {
            a.n += b.n;
            a.runs += b.runs;
            a.outs += b.outs;
        }
    }

    pub fn cell(&self, spin: bool, cond: Liveliness, len: usize, line: usize, shot: Shot) -> Cell {
        self.cells[Self::idx(spin, cond, len, line, shot_index(shot))]
    }

    /// Expected runs and dismissal probability per ball, shrunk towards the
    /// shot's average over all balls of this kind in these conditions.
    pub fn estimate(
        &self,
        spin: bool,
        cond: Liveliness,
        len_eff: f64,
        line_off: f64,
        shot: Shot,
    ) -> Estimate {
        let s = shot_index(shot);
        let mut prior = Cell::default();
        for l in 0..N_LEN {
            for ln in 0..N_LINE {
                let c = self.cells[Self::idx(spin, cond, l, ln, s)];
                prior.n += c.n;
                prior.runs += c.runs;
                prior.outs += c.outs;
            }
        }
        let (pr, po) = if prior.n > 0.0 {
            (prior.runs / prior.n, prior.outs / prior.n)
        } else {
            (0.5, 0.1)
        };
        let c = self.cells[Self::idx(spin, cond, len_band(len_eff), line_band(line_off), s)];
        Estimate {
            runs: (c.runs + PRIOR_WEIGHT * pr) / (c.n + PRIOR_WEIGHT),
            out: (c.outs + PRIOR_WEIGHT * po) / (c.n + PRIOR_WEIGHT),
            n: c.n,
        }
    }
}
