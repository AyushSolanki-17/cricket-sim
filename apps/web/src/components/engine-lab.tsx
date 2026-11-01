"use client";

import { useState } from "react";
import { useGame } from "./game-provider";
import { createConfig } from "@/game/config";
import { errorText, resultText } from "@/game/format";

type Report = {
  result: string;
  hash: string;
  commentary: string[];
  innings: { team: string; runs: number; wickets: number }[];
};

export function EngineLab() {
  const { runtime } = useGame();
  const [seed, setSeed] = useState("7");
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function run() {
    if (!runtime) return;
    setBusy(true);
    setError(null);
    setReport(null);
    let match;
    try {
      const catalog = runtime.catalog;
      const config = createConfig(catalog, {
        rules: "ipl",
        team: catalog.teams[0]!.short,
        opponent: catalog.teams[1]!.short,
        controller: "ai",
        ground: catalog.grounds[0]!.name,
        pitch: "flat",
        pitchProfile: catalog.pitches.find((item) => item.key === "flat")!.profile,
        weather: { temperature_c: 29, pressure_hpa: 1008, humidity: 0.62, cloud_cover: 0.15, wind_speed_ms: 3, wind_toward_deg: 40, dew: 0.35 },
        seed,
        lineups: {},
        keepers: {},
        captains: {},
      });
      match = await runtime.engine.create(config);
      const step = await match.run(1000);
      if (!step.complete)
        throw new Error("The AI match did not finish within 1,000 deliveries.");
      const view = await match.view();
      setReport({
        result: resultText(view),
        hash: await match.stateHash(),
        innings: view.innings.map((innings) => ({
          team: view.teams[innings.batting]!.name,
          runs: innings.runs,
          wickets: innings.wickets,
        })),
        commentary: step.events
          .filter((event) => event.type === "delivery")
          .slice(-10)
          .map((event) => event.delivery.commentary),
      });
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      await match?.dispose();
      setBusy(false);
    }
  }

  return (
    <main id="main" className="page-shell">
      <div className="page-heading">
        <div>
          <p className="eyebrow">ENGINE LAB / WORKER DIAGNOSTICS</p>
          <h1>
            Behind the <em>score.</em>
          </h1>
          <p>A full AI vs AI match, resolved by the real WebAssembly engine.</p>
        </div>
      </div>
      <section className="panel">
        <form
          className="button-row"
          onSubmit={(event) => {
            event.preventDefault();
            void run();
          }}
        >
          <label>
            Seed
            <input
              aria-label="Seed"
              value={seed}
              onChange={(event) => setSeed(event.target.value)}
              inputMode="numeric"
            />
          </label>
          <button className="primary" disabled={busy}>
            {busy ? "Simulating…" : "Run AI match"}
          </button>
        </form>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {report && (
          <div data-testid="debug-result">
            <p className="eyebrow">MATCH COMPLETE</p>
            <h2>{report.result}</h2>
            {report.innings.map((innings) => (
              <p key={innings.team}>
                {innings.team}:{" "}
                <strong>
                  {innings.runs}/{innings.wickets}
                </strong>
              </p>
            ))}
            <p>
              State hash: <code data-testid="state-hash">{report.hash}</code>
            </p>
            <h3>Last 10 deliveries</h3>
            <ol className="debug-commentary">
              {report.commentary.map((line, index) => (
                <li key={index}>{line}</li>
              ))}
            </ol>
          </div>
        )}
      </section>
    </main>
  );
}
