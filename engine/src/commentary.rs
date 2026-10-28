//! Template commentary generated strictly from the event record
//! (MASTER_SPEC §17.4): every claim here is a recorded fact.

use crate::batting::contact::ContactKind;
use crate::batting::footwork::Premeditation;
use crate::batting::technique::TechniqueFlaw;
use crate::batting::{spec, BatPlane, Footwork, Shot};
use crate::content::Team;
use crate::delivery::{line, LengthBand};
use crate::events::{DeliveryRecord, FieldingEventKind};
use crate::rules::{DismissalKind, NoBallReason};

fn region(angle: f64) -> &'static str {
    let a = angle;
    match a {
        a if a.abs() <= 10.0 => "straight",
        a if (10.0..30.0).contains(&a) => "wide of mid-off",
        a if (30.0..55.0).contains(&a) => "through extra cover",
        a if (55.0..80.0).contains(&a) => "through cover",
        a if (80.0..110.0).contains(&a) => "square on the off side",
        a if (110.0..150.0).contains(&a) => "behind point",
        a if a >= 150.0 => "fine on the off side",
        a if (-30.0..-10.0).contains(&a) => "wide of mid-on",
        a if (-60.0..-30.0).contains(&a) => "towards midwicket",
        a if (-80.0..-60.0).contains(&a) => "through midwicket",
        a if (-110.0..-80.0).contains(&a) => "square on the leg side",
        a if (-150.0..-110.0).contains(&a) => "behind square leg",
        _ => "fine on the leg side",
    }
}

/// How a wicket fell, as a short category (for statistics) — every part of it
/// read from the record: the feet, the contact, the flaw, where the catch went.
pub fn dismissal_mode(r: &DeliveryRecord) -> Option<&'static str> {
    let w = r.adjudication.wicket?;
    let d = &r.decision;
    let c = &r.contact;
    let sweeping = matches!(d.shot, Shot::Sweep | Shot::SlogSweep | Shot::ReverseSweep);
    Some(match w.kind {
        DismissalKind::Caught => {
            let pos = r
                .fielding
                .iter()
                .find(|f| f.kind == FieldingEventKind::Caught)
                .map(|f| f.position.as_str())
                .unwrap_or("");
            match c.kind {
                _ if w.fielder == Some(r.bowler) => "caught and bowled",
                ContactKind::OutsideEdge | ContactKind::InsideEdge if pos == "wicketkeeper" => {
                    "edged, caught behind"
                }
                ContactKind::OutsideEdge if pos.contains("slip") || pos.contains("gully") => {
                    "edged to the cordon"
                }
                ContactKind::OutsideEdge | ContactKind::InsideEdge => "edged, caught",
                ContactKind::LeadingEdge => "leading edge, caught",
                ContactKind::TopEdge => "top edge, caught",
                ContactKind::BottomEdge => "bottom edge, caught",
                ContactKind::Glove => "gloved or fended, caught",
                _ if ["deep", "long", "third man", "fine leg"]
                    .iter()
                    .any(|d| pos.contains(d))
                    || r.hit.as_ref().is_some_and(|h| h.distance > 45.0) =>
                {
                    "caught in the deep"
                }
                _ if c.quality < 0.5 => "mistimed, caught in the ring",
                _ => "caught in the ring",
            }
        }
        DismissalKind::Bowled => match c.kind {
            ContactKind::InsideEdge | ContactKind::BottomEdge => "played on",
            k if k.touched_bat() => "played on",
            _ if c.flaw == Some(TechniqueFlaw::Gate) => "bowled through the gate",
            _ if d.shot == Shot::Leave => "bowled, shouldering arms",
            _ if r.flight.height_at_stumps.is_some_and(|h| h < 0.2)
                && r.flight.pitched_at.is_some_and(|p| p < 2.0) =>
            {
                "bowled, yorked"
            }
            _ if sweeping || spec(d.shot).plane == BatPlane::Horizontal => {
                "bowled, missing across the line"
            }
            _ => "bowled, beaten",
        },
        DismissalKind::Lbw => match d.footwork {
            _ if d.shot == Shot::Leave => "lbw, padding up",
            _ if sweeping => "lbw, sweeping",
            _ if d.caught_on_crease => "lbw, caught on the crease",
            _ if c.flaw == Some(TechniqueFlaw::FallingOver) => "lbw, falling over",
            Footwork::Back => "lbw, on the back foot",
            _ if spec(d.shot).plane == BatPlane::Horizontal => "lbw, across the line",
            _ => "lbw, on the front foot",
        },
        DismissalKind::Stumped => "stumped",
        DismissalKind::RunOut => "run out",
        DismissalKind::HitWicket => "hit wicket",
    })
}

/// What the feet did, when it is worth saying.
fn footwork_phrase(r: &DeliveryRecord) -> Option<&'static str> {
    let d = &r.decision;
    match d.premeditated {
        Some(Premeditation::Advance) => return Some("Charges down the pitch"),
        Some(Premeditation::Sweep) => return Some("Down on one knee early"),
        Some(Premeditation::Ramp) => return Some("Stays deep for the ramp"),
        None => {}
    }
    if d.caught_on_crease {
        Some("Caught on the crease")
    } else if d.wrong_foot && d.footwork == Footwork::Back {
        Some("Goes back to one that was full")
    } else if d.wrong_foot {
        Some("Lunges forward to a short one")
    } else {
        None
    }
}

/// An angle the way ball tracking quotes it: two decimals under a degree, one above.
fn angle(deg: f64) -> String {
    let d = deg.abs();
    if d < 1.0 {
        format!("{d:.2}°")
    } else {
        format!("{d:.1}°")
    }
}

pub fn line_for(r: &DeliveryRecord, batting: &Team, bowling: &Team) -> String {
    let bowler = bowling.player(r.bowler);
    let batter = batting.player(r.striker);
    let prof = bowler.bowling.as_ref().unwrap();
    let spin = prof.style.is_spin();
    let a = &r.adjudication;
    let mut s = format!("{}.{} {} to {}: ", r.over, r.ball, bowler.name, batter.name);

    // The delivery.
    let fam = r.intent.family.label(prof.style, prof.arm);
    let len = r
        .flight
        .pitched_at
        .map(|l| LengthBand::classify(l, spin).name())
        .unwrap_or("full toss");
    let ln = r.flight.line_at_stumps.map(line::describe).unwrap_or("");
    s += &format!("{:.0} km/h {fam}, {len} {ln}", r.release.speed_kmh);
    let mv = r.flight.air_movement;
    if !spin && mv.abs() > 0.08 {
        let pitched = r.flight.pitched_at.filter(|&p| p > -0.5);
        s += &format!(
            ", {} {} ({:.0} cm) in the air",
            if mv > 0.0 {
                "swinging away"
            } else {
                "swinging in"
            },
            angle(crate::tracking::swing_degrees(r.release.pos.x, pitched, mv)),
            mv.abs() * 100.0
        );
    }
    let pm = r.flight.pitch_movement;
    if pm.abs() > 0.06 {
        let verb = if spin
            || r.intent.family == crate::delivery::DeliveryFamily::OffCutter
            || r.intent.family == crate::delivery::DeliveryFamily::LegCutter
        {
            "turning"
        } else {
            "seaming"
        };
        s += &format!(
            ", {verb} {} {} ({:.0} cm)",
            if pm > 0.0 { "away" } else { "in" },
            angle(r.deviation_deg()),
            pm.abs() * 100.0
        );
    }
    if r.release.reverse_grip && mv.abs() > 0.05 {
        s += " (reverse swing)";
    }
    if r.intent.family.is_variation() && !r.perception.read_variation {
        s += " - not picked";
    }
    s += ". ";

    // The batter.
    let shot = spec(r.decision.shot).name;
    if let Some(f) = footwork_phrase(r) {
        s += &format!("{f}. ");
    }
    s += &match (r.decision.shot, r.contact.kind) {
        (Shot::Leave, _) => "Left alone".to_string(),
        (_, ContactKind::Middle)
            if r.contact.quality < 0.45 && r.contact.launch.is_some_and(|l| l > 35.0) =>
        {
            format!("{} - mistimed, it goes up high", capital(shot))
        }
        (_, ContactKind::Middle) => format!(
            "{} {}, {}",
            capital(shot),
            if r.contact.quality > 0.75 {
                "beautifully timed"
            } else {
                "connects"
            },
            r.contact.direction.map(region).unwrap_or("")
        ),
        (_, ContactKind::Miss) => format!("Goes for the {shot} and is beaten"),
        (_, k) => format!("{} - {}", capital(shot), k.name()),
    };
    if let Some(f) = r.contact.flaw {
        s += &format!(" ({})", f.describe());
    }
    s += ". ";

    for f in &r.fielding {
        let who = bowling.player(f.fielder).name.as_str();
        match f.kind {
            FieldingEventKind::Dropped => s += &format!("Dropped by {who} at {}! ", f.position),
            FieldingEventKind::Misfield => s += &format!("Misfield by {who}. "),
            FieldingEventKind::DiveStop if f.difficulty > 0.2 => {
                s += &format!("Superb diving stop by {who}. ")
            }
            FieldingEventKind::DiveStop => {
                s += &format!("Diving stop by {who} at {}. ", f.position)
            }
            FieldingEventKind::KeeperMiss => s += "Keeper can't gather it. ",
            _ => {}
        }
    }

    if let Some(nb) = a.no_ball {
        s += match nb {
            NoBallReason::FrontFoot => "NO BALL, overstepped! ",
            NoBallReason::BackFoot => "NO BALL, back foot cut the return crease! ",
            NoBallReason::Beamer => "NO BALL, above waist height! ",
            NoBallReason::AboveHead => "NO BALL, over the head! ",
            NoBallReason::BouncerLimit => "NO BALL, third bouncer of the over! ",
        };
    }
    if a.wide.is_some() {
        s += "WIDE. ";
    }
    if let Some(w) = a.wicket {
        let out = batting.player(w.batter).name.as_str();
        let by = w
            .fielder
            .map(|f| bowling.player(f).name.clone())
            .unwrap_or_default();
        let how = dismissal_mode(r).unwrap_or("");
        s += &match w.kind {
            DismissalKind::Bowled => format!("BOWLED! {}.", capital(how)),
            DismissalKind::Lbw => format!("LBW! {}.", capital(how.trim_start_matches("lbw, "))),
            DismissalKind::Caught if w.fielder == Some(r.bowler) => {
                "CAUGHT AND BOWLED!".to_string()
            }
            DismissalKind::Caught => {
                let pos = r
                    .fielding
                    .iter()
                    .find(|f| matches!(f.kind, FieldingEventKind::Caught))
                    .map(|f| f.position.clone())
                    .unwrap_or_default();
                format!("CAUGHT by {by} at {pos}! {}.", capital(how))
            }
            DismissalKind::Stumped => format!("STUMPED by {by}!"),
            DismissalKind::RunOut => format!(
                "RUN OUT! {out} is short{}",
                if r.running.run_out.is_some_and(|ro| ro.direct_hit) {
                    ", direct hit"
                } else {
                    ""
                }
            ),
            DismissalKind::HitWicket => "HIT WICKET!".to_string(),
        };
        s += &format!(" {out} departs.");
    } else if let Some(rp) = a.reprieve {
        s += &format!("Would have been {rp:?} but it's a no-ball! ");
    }
    match a.boundary {
        Some(6) => s += " SIX!",
        Some(4) if a.batter_runs > 0 => s += " FOUR!",
        Some(4) => s += " Four byes.",
        _ if a.wicket.is_none() => {
            let total = a.total_runs();
            s += &if total == 0 {
                "No run.".to_string()
            } else {
                format!("{total} run{}.", if total == 1 { "" } else { "s" })
            };
        }
        _ => {}
    }
    s += &format!("  [{}/{}]", r.score_after.0, r.score_after.1);
    s
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
