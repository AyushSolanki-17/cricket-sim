"use client";

import { useCallback, useEffect, useState } from "react";
import type { Event, MatchView, SavedMatch } from "@cricket-sim/engine";
import { connectEngine } from "@/engine/connect";
import type { MatchController } from "@/engine/controller";
import { clearMatchExportDirectory, loadMatchExportDirectory, selectMatchExportDirectory, writeMatchExport, type MatchExportDirectory } from "@/storage/exports";

function timestamp(date: Date): string {
  const pad = (value: number, digits = 2) => String(value).padStart(digits, "0");
  return `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}-${pad(date.getHours())}${pad(date.getMinutes())}${pad(date.getSeconds())}-${pad(date.getMilliseconds(), 3)}`;
}

function message(error: unknown): string {
  return error instanceof Error ? error.message : "Could not export this match.";
}

async function replayEvents(saved: SavedMatch): Promise<Event[]> {
  const engine = await connectEngine();
  try {
    const match = await engine.create(saved.config);
    try {
      const events: Event[] = [];
      let commandIndex = 0;
      for (let stepIndex = 0; stepIndex < 400; stepIndex += 1) {
        const step = await match.step();
        events.push(...step.events);
        if (step.complete) {
          const hash = await match.stateHash();
          if (hash !== saved.state_hash) throw new Error("The saved match replay did not reproduce its final hash.");
          return events;
        }
        for (const decision of step.waiting) {
          const command = saved.commands[commandIndex];
          if (!command) throw new Error(`The saved replay is missing command ${commandIndex + 1}.`);
          await match.submit(command);
          commandIndex += 1;
        }
      }
      throw new Error("The saved match replay did not finish.");
    } finally {
      await match.dispose();
    }
  } finally {
    engine.terminate();
  }
}

export function MatchExportButton({
  id,
  controller,
  view,
  events,
}: {
  id: string;
  controller: MatchController;
  view: MatchView;
  events: readonly Event[];
}) {
  const [directory, setDirectory] = useState<MatchExportDirectory | null>(null);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");

  useEffect(() => {
    let alive = true;
    void loadMatchExportDirectory()
      .then((saved) => { if (alive) setDirectory(saved); })
      .catch(() => { if (alive) setDirectory(null); })
      .finally(() => { if (alive) setSettingsLoaded(true); });
    return () => { alive = false; };
  }, []);

  const exportMatch = useCallback(async () => {
    setSaving(true);
    setStatus("");
    try {
      const directoryPromise = selectMatchExportDirectory(directory);
      const [savedResult, selectedDirectory] = await Promise.all([controller.save(), directoryPromise]);
      const saved = savedResult as SavedMatch;
      const exportEvents = events.some((event) => event.type === "delivery")
        ? events
        : await replayEvents(saved);
      const now = new Date();
      const filename = `match-${id}-${timestamp(now)}.json`;
      const payload = {
        export_schema_version: 1,
        exported_at: now.toISOString(),
        match_id: id,
        final_state_hash: saved.state_hash,
        engine: {
          api_version: saved.api_version,
          engine_version: saved.engine_version,
          model_fingerprint: saved.model_fingerprint,
        },
        config: saved.config,
        commands: saved.commands,
        result: view.result,
        teams: view.teams,
        venue: view.venue,
        toss: view.toss,
        scorecards: view.innings,
        events: exportEvents,
      };
      const destination = await writeMatchExport(filename, JSON.stringify(payload, null, 2), selectedDirectory);
      setDirectory(selectedDirectory);
      setStatus(destination === "exports"
        ? `Saved exports/${filename}`
        : `Downloaded ${filename}; this browser cannot write directly to the project folder.`);
    } catch (error) {
      setStatus(message(error));
      if (directory && (message(error).includes("Write access") || (error instanceof DOMException && ["NotAllowedError", "NotFoundError", "SecurityError"].includes(error.name)))) {
        setDirectory(null);
        void clearMatchExportDirectory().catch(() => {});
      }
    } finally {
      setSaving(false);
    }
  }, [controller, directory, events, id, view]);

  return (
    <div className="match-export">
      <button className="button" type="button" onClick={() => void exportMatch()} disabled={saving || !settingsLoaded}>
        {saving ? "Saving match export…" : "Export match data"}
      </button>
      <p aria-live="polite" role={status ? "status" : undefined}>
        {status || (directory ? "Exports will be saved in the selected exports folder." : "Choose this project’s exports folder the first time you export.")}
      </p>
    </div>
  );
}
