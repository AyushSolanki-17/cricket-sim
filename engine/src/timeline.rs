//! Animation data for one delivery (MASTER_SPEC §17.5, §23.2).
//!
//! A [`Timeline`] describes what *already happened* in the authoritative
//! simulation, in a form a renderer can play back: the ball's path, where it
//! bounced and met the bat, how fielders moved, the throw, and the batters'
//! runs. Animations only visualise it; changing playback speed or skipping
//! the animation cannot change the result.
//!
//! Coordinates are in the fixed **ground frame**: metres, origin at the centre
//! of the pitch, `+x` towards end B, `+y` to the left when looking from end A
//! to end B, `+z` up. The ground never flips; `striker_end` says which end the
//! striker is at for this over. Times are seconds from the bowler's release.

use crate::batting::contact::ContactKind;
use crate::geometry::{world_to_ground, End};
use crate::math::{Vec2, Vec3};
use crate::players::PlayerId;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BallKey {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub t: f64,
    pub x: f64,
    pub y: f64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactMark {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub kind: ContactKind,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveAction {
    Chase,
    Catch,
    Drop,
    Field,
    Dive,
    Misfield,
    Gather,
}

/// A fielder moving to `to`, leaving at `t0` and arriving at `t1`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FielderMove {
    pub t0: f64,
    pub t1: f64,
    pub to: Vec2,
    pub action: MoveAction,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FielderTrack {
    pub player: PlayerId,
    /// Position name ("cover", "wicketkeeper", "bowler", …).
    pub position: String,
    pub start: Vec2,
    pub moves: Vec<FielderMove>,
}

/// A batter's run: leaves at `t0`, grounds the bat at `to` at `t1`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunLeg {
    pub t0: f64,
    pub t1: f64,
    pub to: Vec2,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatterTrack {
    pub player: PlayerId,
    pub start: Vec2,
    pub legs: Vec<RunLeg>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThrowMark {
    pub player: PlayerId,
    pub t0: f64,
    pub t1: f64,
    pub from: Vec2,
    pub to: Vec2,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub striker_end: End,
    /// Total length of the play, seconds from release.
    pub duration: f64,
    /// Ball keyframes, sampled every ~20–40 ms plus every bounce and contact;
    /// interpolate linearly between them.
    pub ball: Vec<BallKey>,
    pub bounces: Vec<Mark>,
    pub contact: Option<ContactMark>,
    pub fielders: Vec<FielderTrack>,
    /// The striker and non-striker, in that order.
    pub batters: Vec<BatterTrack>,
    pub throw: Option<ThrowMark>,
}

/// Collects timeline data in the world frame during resolution; converted to
/// the ground frame by [`Trace::finish`].
pub(crate) struct Trace {
    end: End,
    ball: Vec<BallKey>,
    bounces: Vec<Mark>,
    contact: Option<ContactMark>,
    fielders: Vec<FielderTrack>,
    batters: Vec<BatterTrack>,
    throw: Option<ThrowMark>,
}

impl Trace {
    pub fn new(end: End) -> Trace {
        Trace {
            end,
            ball: Vec::new(),
            bounces: Vec::new(),
            contact: None,
            fielders: Vec::new(),
            batters: Vec::new(),
            throw: None,
        }
    }

    fn g(&self, p: Vec2) -> Vec2 {
        world_to_ground(p, self.end)
    }

    /// Add ball positions, keeping at most one key per `spacing` seconds.
    pub fn ball_path(
        &mut self,
        points: impl Iterator<Item = (f64, Vec3)>,
        until: f64,
        spacing: f64,
    ) {
        let mut last: Option<(f64, Vec3)> = None;
        for (t, p) in points {
            if t > until + 1e-9 {
                break;
            }
            if self.ball.last().is_none_or(|k| t - k.t >= spacing) {
                self.key(t, p);
            }
            last = Some((t, p));
        }
        if let Some((t, p)) = last {
            if self.ball.last().is_none_or(|k| k.t < t) {
                self.key(t, p);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ball.is_empty()
    }

    pub fn key(&mut self, t: f64, p: Vec3) {
        let g = self.g(p.xy());
        self.ball.push(BallKey {
            t,
            x: g.x,
            y: g.y,
            z: p.z,
        });
    }

    pub fn bounce(&mut self, t: f64, p: Vec2) {
        let g = self.g(p);
        self.bounces.push(Mark { t, x: g.x, y: g.y });
    }

    pub fn contact(&mut self, t: f64, p: Vec3, kind: ContactKind) {
        let g = self.g(p.xy());
        self.contact = Some(ContactMark {
            t,
            x: g.x,
            y: g.y,
            z: p.z,
            kind,
        });
    }

    pub fn fielder(&mut self, player: PlayerId, position: &str, start: Vec2) {
        let start = self.g(start);
        self.fielders.push(FielderTrack {
            player,
            position: position.to_string(),
            start,
            moves: Vec::new(),
        });
    }

    pub fn fielder_move(&mut self, index: usize, t0: f64, t1: f64, to: Vec2, action: MoveAction) {
        let to = self.g(to);
        if let Some(f) = self.fielders.get_mut(index) {
            f.moves.push(FielderMove {
                t0,
                t1: t1.max(t0),
                to,
                action,
            });
        }
    }

    pub fn batter(&mut self, player: PlayerId, start: Vec2, legs: &[(f64, f64, Vec2)]) {
        let start = self.g(start);
        let legs = legs
            .iter()
            .map(|&(t0, t1, to)| RunLeg {
                t0,
                t1,
                to: world_to_ground(to, self.end),
            })
            .collect();
        self.batters.push(BatterTrack {
            player,
            start,
            legs,
        });
    }

    /// The ball thrown from `from` to `to`, arcing through the air.
    pub fn throw(&mut self, player: PlayerId, t0: f64, t1: f64, from: Vec2, to: Vec2) {
        let n = (((t1 - t0) / 0.04).ceil() as usize).max(2);
        let apex = 0.6 + 1.2 * (t1 - t0);
        for i in 0..=n {
            let f = i as f64 / n as f64;
            let p = from + (to - from) * f;
            let z = 1.6 + (0.5 - 1.6) * f + 4.0 * apex * f * (1.0 - f) * 0.5;
            self.key(t0 + (t1 - t0) * f, p.extend(z));
        }
        self.throw = Some(ThrowMark {
            player,
            t0,
            t1,
            from: self.g(from),
            to: self.g(to),
        });
    }

    pub fn finish(self) -> Timeline {
        let mut duration: f64 = self.ball.last().map(|k| k.t).unwrap_or(0.0);
        for f in &self.fielders {
            for m in &f.moves {
                duration = duration.max(m.t1);
            }
        }
        for b in &self.batters {
            for l in &b.legs {
                duration = duration.max(l.t1);
            }
        }
        Timeline {
            striker_end: self.end,
            duration: duration + 0.5,
            ball: self.ball,
            bounces: self.bounces,
            contact: self.contact,
            fielders: self.fielders,
            batters: self.batters,
            throw: self.throw,
        }
    }
}
