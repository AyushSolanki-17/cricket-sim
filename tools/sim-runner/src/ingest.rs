//! `ingest`: replay archived matches natively, verify them, and summarise how
//! the humans played. Reads the files written by `pnpm archive:fetch`.

use cts_engine::events::DeliveryRecord;
use cts_engine::model_fingerprint;
use cts_engine::session::{
    Command, Controller, Decision, Event, MatchSession, Perspective, SavedMatch, API_VERSION,
};
use cts_engine::sim::MatchResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// One file written by `pnpm archive:fetch`.
#[derive(Deserialize)]
struct ArchiveFile {
    match_id: String,
    received_at: String,
    app_build: String,
    saved: SavedMatch,
}

/// One line of the `--json` dataset.
#[derive(Serialize)]
struct IngestedMatch<'a> {
    match_id: &'a str,
    received_at: &'a str,
    app_build: &'a str,
    model_fingerprint: &'a str,
    teams: [&'a str; 2],
    human: [bool; 2],
    result: &'a Option<MatchResult>,
    decisions: Vec<HumanDecision>,
    deliveries: Vec<DeliveryRecord>,
}

/// A human's answer to one decision, and whether it was the AI captain's recommendation.
#[derive(Serialize)]
struct HumanDecision {
    kind: &'static str,
    followed: bool,
}

struct Replayed {
    decisions: Vec<HumanDecision>,
    deliveries: Vec<DeliveryRecord>,
    result: Option<MatchResult>,
}

/// What the human decided: an Impact Player substitution is counted on its
/// own, apart from the decision that offered it.
fn kind(decision: &Decision, command: &Command) -> &'static str {
    match command {
        Command::Substitute { .. } => "substitute",
        _ => decision.kind(),
    }
}

/// Whether `command` is exactly what the AI would have done (the web's "Auto").
fn follows(decision: &Decision, command: &Command) -> bool {
    match (decision, command) {
        (
            Decision::Toss {
                recommended_bat_first,
                ..
            },
            Command::Toss { bat_first, .. },
        ) => recommended_bat_first == bat_first,
        (Decision::ChooseBowler { recommended, .. }, Command::ChooseBowler { bowler, .. }) => {
            recommended == bowler
        }
        (Decision::ChooseBatter { incoming, .. }, Command::ChooseBatter { batter, .. }) => {
            incoming == batter
        }
        (Decision::Bowl { recommended, .. }, Command::Bowl { orders, .. }) => recommended == orders,
        (Decision::Bat { recommended, .. }, Command::Bat { orders, .. }) => recommended == orders,
        (Decision::TeamSheet { recommended, .. }, Command::TeamSheet { sheet, .. }) => {
            recommended == sheet
        }
        (_, Command::Substitute { substitution, .. }) => decision
            .impact_player()
            .is_some_and(|ip| ip.recommended.as_ref() == Some(substitution)),
        _ => false,
    }
}

/// Replays the commands from the start, keeping what `MatchSession::load`
/// discards, and checks the final state hash.
fn replay(saved: &SavedMatch) -> Result<Replayed, String> {
    let mut session =
        MatchSession::new(saved.config.clone()).map_err(|e| format!("invalid config: {e:?}"))?;
    let mut commands = saved.commands.iter();
    let (mut decisions, mut deliveries) = (Vec::new(), Vec::new());
    for _ in 0..10_000 {
        let step = session.step();
        for event in step.events {
            if let Event::Delivery { delivery } = event {
                deliveries.push(delivery.record);
            }
        }
        if step.complete {
            break;
        }
        let mut waiting = step.waiting;
        while !waiting.is_empty() {
            let command = commands.next().ok_or("the save ran out of commands")?;
            let decision = waiting
                .iter()
                .find(|d| d.answered_by(command))
                .ok_or(format!(
                    "command {} answers nothing waiting",
                    decisions.len() + 1
                ))?;
            decisions.push(HumanDecision {
                kind: kind(decision, command),
                followed: follows(decision, command),
            });
            session
                .submit(command.clone())
                .map_err(|e| format!("command {} rejected: {e:?}", decisions.len()))?;
            waiting = session.pending();
        }
    }
    if !session.is_complete() {
        return Err("the match did not finish".into());
    }
    if commands.next().is_some() {
        return Err("the save has unused commands".into());
    }
    let hash = session.state_hash();
    if hash != saved.state_hash {
        return Err(format!(
            "replay diverged: {hash}, saved {}",
            saved.state_hash
        ));
    }
    Ok(Replayed {
        decisions,
        deliveries,
        result: session.view(Perspective::Spectator).result,
    })
}

fn archive_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    Ok(files)
}

pub fn ingest(dir: &Path, json: Option<&Path>) -> Result<(), String> {
    let model = model_fingerprint();
    let files = archive_files(dir)?;
    let mut out = match json {
        Some(path) => Some(BufWriter::new(
            std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?,
        )),
        None => None,
    };
    let (mut verified, mut deliveries) = (0, 0);
    let mut other_models: BTreeMap<String, u32> = BTreeMap::new();
    let mut failed: Vec<String> = Vec::new();
    let mut results: BTreeMap<String, u32> = BTreeMap::new();
    let mut decisions: BTreeMap<&'static str, (u32, u32)> = BTreeMap::new();

    for path in &files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: ArchiveFile = match serde_json::from_str(&text) {
            Ok(file) => file,
            Err(e) => {
                failed.push(format!("{name}: not an archive file: {e}"));
                continue;
            }
        };
        let saved = &file.saved;
        if saved.api_version != API_VERSION || saved.model_fingerprint != model {
            *other_models
                .entry(saved.model_fingerprint.clone())
                .or_default() += 1;
            continue;
        }
        let replayed = match replay(saved) {
            Ok(replayed) => replayed,
            Err(e) => {
                failed.push(format!("{name}: {e}"));
                continue;
            }
        };
        verified += 1;
        deliveries += replayed.deliveries.len();
        let teams = [
            saved.config.teams[0].short.as_str(),
            saved.config.teams[1].short.as_str(),
        ];
        let human = saved.config.controllers.map(|c| c == Controller::Human);
        let result = match &replayed.result {
            Some(MatchResult::Won { winner, .. }) => format!("{} won", teams[*winner]),
            Some(MatchResult::Tie) => "tie".into(),
            None => "no result".into(),
        };
        *results
            .entry(format!("{} v {}: {result}", teams[0], teams[1]))
            .or_default() += 1;
        for d in &replayed.decisions {
            let entry = decisions.entry(d.kind).or_default();
            entry.0 += 1;
            entry.1 += u32::from(d.followed);
        }
        if let Some(out) = out.as_mut() {
            let line = IngestedMatch {
                match_id: &file.match_id,
                received_at: &file.received_at,
                app_build: &file.app_build,
                model_fingerprint: &saved.model_fingerprint,
                teams,
                human,
                result: &replayed.result,
                decisions: replayed.decisions,
                deliveries: replayed.deliveries,
            };
            serde_json::to_writer(&mut *out, &line).map_err(|e| e.to_string())?;
            out.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut out) = out {
        out.flush().map_err(|e| e.to_string())?;
    }

    println!(
        "ingest: {} files in {} (engine {model})",
        files.len(),
        dir.display()
    );
    println!(
        "  verified {verified} ({deliveries} deliveries), other models {}, failed {}",
        other_models.values().sum::<u32>(),
        failed.len()
    );
    for (fingerprint, n) in &other_models {
        println!("    other model {fingerprint}: {n} (replay with that model's commit)");
    }
    for failure in &failed {
        println!("    failed {failure}");
    }
    if !results.is_empty() {
        println!("results:");
        for (result, n) in &results {
            println!("  {result:<40} {n}");
        }
    }
    if !decisions.is_empty() {
        println!("human decisions (followed = took the AI captain's recommendation):");
        for (kind, (n, followed)) in &decisions {
            println!(
                "  {kind:<14} {n:>7}   followed {:5.1}%",
                100.0 * f64::from(*followed) / f64::from(*n)
            );
        }
    }
    if let Some(path) = json {
        println!("wrote {verified} matches to {}", path.display());
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} archived matches failed to replay",
            failed.len()
        ))
    }
}
