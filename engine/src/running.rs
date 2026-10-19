//! Running between the wickets (MASTER_SPEC §8.6).
//!
//! A run is a race: both batters' arrival times (start delay, acceleration,
//! turning) against the ball's return (pickup time, throw, gather and break).
//! Batters decide each run at the moment it can start, using an *estimate* of
//! the return that is noisy until the ball has actually been picked up; their
//! required safety margin shrinks with aggression. The fielder throws to the
//! end where the batter in the run in progress is furthest from home, and may
//! go for a direct hit. Run-outs fall out of those timings.

use crate::fielding::time_to_cover;
use crate::geometry::RUN_LENGTH;
use crate::math::clamp;
use crate::players::{n, Player, PlayerId};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Distance saved by reaching the bat over the crease.
pub const BAT_REACH: f64 = 0.9;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunEnd {
    /// The striker's end (wicketkeeper).
    Keeper = 0,
    /// The bowler's end.
    Bowler = 1,
}

impl RunEnd {
    fn other(self) -> RunEnd {
        match self {
            RunEnd::Keeper => RunEnd::Bowler,
            RunEnd::Bowler => RunEnd::Keeper,
        }
    }
}

/// How the ball gets back once a fielder has it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BallReturn {
    pub t_hold: f64,
    /// Throw (or run) time to each end's stumps after `t_hold`: `[keeper, bowler]`.
    pub throw: [f64; 2],
    /// Time for the receiver to gather and break the wicket: `[keeper, bowler]`.
    pub gather: [f64; 2],
    /// Direct-hit probability if attempted, `[keeper, bowler]`.
    pub direct_hit: [f64; 2],
    /// Fielder is close enough to consider a shy at the stumps.
    pub can_shy: bool,
}

pub struct RunContext<'a> {
    pub striker: &'a Player,
    pub non_striker: &'a Player,
    pub t_contact: f64,
    /// x of the striker when the shot is finished.
    pub striker_x: f64,
    /// Time after contact before the striker can set off.
    pub striker_delay: f64,
    /// 0..1
    pub aggression: f64,
    /// When the ball crossed the rope, if it did.
    pub boundary_t: Option<f64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunOut {
    pub batter: PlayerId,
    pub end: RunEnd,
    /// The run during which the wicket was broken (1-based).
    pub run: u32,
    pub direct_hit: bool,
    /// How far short the batter was, seconds.
    pub short_by: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct RunResult {
    pub runs: u32,
    pub run_out: Option<RunOut>,
    pub overthrows: u32,
    pub throw_end: Option<RunEnd>,
    pub direct_hit_attempt: bool,
    /// When each batter set off, and when they grounded their bat at the end
    /// of each run they attempted (seconds from release).
    pub striker_start: f64,
    pub non_striker_start: f64,
    pub striker_times: Vec<f64>,
    pub non_striker_times: Vec<f64>,
    /// When the throw reached the stumps at `throw_end`.
    pub throw_arrival: Option<f64>,
}

/// Completion times of runs 1..=6 for one batter (index 0 unused).
fn completion_times(p: &Player, first_leg: f64, start: f64, rolling_start: bool) -> [f64; 7] {
    let run = n(p.batting.running);
    let vmax = p.physical.sprint_ms * (0.88 + 0.08 * run);
    let acc = p.physical.accel_ms2 * 0.9;
    let turn = 0.5 + 0.35 * (1.0 - run);
    let mut t = [0.0; 7];
    t[1] = start + time_to_cover(first_leg - BAT_REACH, acc, vmax)
        - if rolling_start { 0.25 } else { 0.0 };
    for k in 2..7 {
        t[k] = t[k - 1] + turn + time_to_cover(RUN_LENGTH - BAT_REACH, acc, vmax);
    }
    t
}

/// The end a batter is heading to on run `k`.
fn heading(striker: bool, k: u32) -> RunEnd {
    match (striker, k % 2 == 1) {
        (true, true) | (false, false) => RunEnd::Bowler,
        _ => RunEnd::Keeper,
    }
}

pub fn resolve(ctx: &RunContext, ret: Option<&BallReturn>, rng: &mut Rng) -> RunResult {
    let mut res = resolve_inner(ctx, ret, rng);
    res.striker_start = ctx.t_contact + ctx.striker_delay;
    res.non_striker_start = ctx.t_contact + 0.1;
    res
}

fn resolve_inner(ctx: &RunContext, ret: Option<&BallReturn>, rng: &mut Rng) -> RunResult {
    let mut res = RunResult::default();
    let s_first =
        (RUN_LENGTH + crate::geometry::POPPING_CREASE - ctx.striker_x).max(RUN_LENGTH - 1.0);
    let mut ts = completion_times(
        ctx.striker,
        s_first,
        ctx.t_contact + ctx.striker_delay,
        false,
    );
    let mut tn = completion_times(ctx.non_striker, RUN_LENGTH - 0.9, ctx.t_contact + 0.1, true);
    let running = 0.5 * (n(ctx.striker.batting.running) + n(ctx.non_striker.batting.running));
    let margin_req = 0.75 - 0.55 * ctx.aggression + 0.2 * (1.0 - running);
    let judgement = 0.25 + 0.35 * (1.0 - running);
    let hold_guess = ret.map(|r| r.t_hold + rng.gauss(0.0, judgement));

    // 1. Decide how many runs to attempt.
    let mut committed = 0u32;
    let mut t_dec = ctx.t_contact + 0.15;
    for k in 1..=6u32 {
        if ctx.boundary_t.is_some() {
            break;
        }
        let Some(r) = ret else { break };
        let known = t_dec >= r.t_hold;
        let hold = if known {
            r.t_hold
        } else {
            hold_guess.unwrap().max(t_dec)
        };
        let ball_at = |e: RunEnd| hold + r.throw[e as usize] + r.gather[e as usize];
        if known && ball_at(RunEnd::Keeper).min(ball_at(RunEnd::Bowler)) <= t_dec {
            break;
        }
        let (es, en) = (heading(true, k), heading(false, k));
        let diff = (ball_at(es) - ts[k as usize]).min(ball_at(en) - tn[k as usize]);
        if diff <= margin_req {
            break;
        }
        // A marginal call can produce hesitation.
        if k == 1 && diff < margin_req + 0.4 && rng.chance(0.04 + 0.08 * (1.0 - running)) {
            let who = if rng.chance(0.5) { &mut ts } else { &mut tn };
            for t in who.iter_mut().skip(1) {
                *t += 0.5;
            }
        }
        committed = k;
        t_dec = ts[k as usize].max(tn[k as usize]);
    }

    let attempted = |k: u32, res: &mut RunResult| {
        res.striker_times = ts[1..=k as usize].to_vec();
        res.non_striker_times = tn[1..=k as usize].to_vec();
    };
    if ctx.boundary_t.is_some() {
        return res;
    }
    let Some(r) = ret else {
        res.runs = committed;
        attempted(committed, &mut res);
        return res;
    };

    // 2. The throw goes in at t_hold, aimed at the run in progress.
    let in_progress = (1..=committed).find(|&k| ts[k as usize].max(tn[k as usize]) > r.t_hold);
    let Some(k) = in_progress else {
        res.runs = committed;
        res.throw_end = Some(RunEnd::Keeper);
        res.throw_arrival = Some(r.t_hold + r.throw[0]);
        attempted(committed, &mut res);
        return res;
    };
    attempted(k, &mut res);
    let late = |e: RunEnd| {
        let (who_s, t) = if heading(true, k) == e {
            (true, ts[k as usize])
        } else {
            (false, tn[k as usize])
        };
        (
            who_s,
            t - (r.t_hold + r.throw[e as usize] + r.gather[e as usize]),
        )
    };
    let pick = if late(RunEnd::Keeper).1 >= late(RunEnd::Bowler).1 {
        RunEnd::Keeper
    } else {
        RunEnd::Bowler
    };
    // Fielders occasionally misjudge which end to go for.
    let end = if rng.chance(0.12) { pick.other() } else { pick };
    res.throw_end = Some(end);

    let mut gather = r.gather[end as usize];
    let mut back_delay = 0.0;
    let close_call = late(end).1.abs() < 0.6;
    let mut direct = false;
    if r.can_shy && close_call {
        res.direct_hit_attempt = true;
        if rng.chance(r.direct_hit[end as usize]) {
            gather = 0.0;
            direct = true;
        } else if rng.chance(0.3) {
            // Missed with nobody backing up: overthrows.
            res.overthrows = if rng.chance(0.25) { 2 } else { 1 };
            back_delay = 3.0;
        } else {
            gather += 0.6;
        }
    }
    let t_break = r.t_hold + r.throw[end as usize] + gather + back_delay;
    res.throw_arrival = Some(r.t_hold + r.throw[end as usize]);
    let (striker_in_danger, arrive) = if heading(true, k) == end {
        (true, ts[k as usize])
    } else {
        (false, tn[k as usize])
    };
    if back_delay == 0.0 && arrive > t_break {
        let batter = if striker_in_danger {
            ctx.striker.id
        } else {
            ctx.non_striker.id
        };
        res.run_out = Some(RunOut {
            batter,
            end,
            run: k,
            direct_hit: direct,
            short_by: arrive - t_break,
        });
        res.runs = k - 1;
        return res;
    }
    res.runs = if back_delay > 0.0 {
        committed + res.overthrows
    } else {
        k
    };
    res.runs = clamp(res.runs as f64, 0.0, 7.0) as u32;
    res
}
