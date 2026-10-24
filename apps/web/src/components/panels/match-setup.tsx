"use client";

import { useState } from "react";
import { useGame } from "@/components/game-provider";
import { Squad } from "./squad";
import { createConfig, randomSeed } from "@/game/config";
import type { Setup } from "@/game/config";
import { errorText } from "@/game/format";
import { groundEnds } from "@/game/ground-geometry";
import { PitchWorkshop } from "./pitch-workshop";
import { PlayingXi, inheritRole } from "./playing-xi";

type SetupStep = "match" | "xi" | "preparation";

// The toss is the last step but happens on the match page, so it is shown as upcoming.
const SETUP_STEPS: readonly { id: SetupStep | "toss"; label: string }[] = [
  { id: "match", label: "Match" },
  { id: "xi", label: "Playing XI" },
  { id: "preparation", label: "Pitch" },
  { id: "toss", label: "Toss" },
];

function SetupProgress({ current }: { current: SetupStep }) {
  const active = SETUP_STEPS.findIndex((step) => step.id === current);
  return (
    <ol className="setup-steps" aria-label="Match setup progress">
      {SETUP_STEPS.map((step, index) => (
        <li key={step.id} className={index < active ? "done" : undefined} aria-current={index === active ? "step" : undefined}>
          <span aria-hidden="true">{index < active ? "✓" : index + 1}</span>
          <span className="step-label">{step.label}</span>
          {index < active && <span className="sr-only"> (done)</span>}
        </li>
      ))}
    </ol>
  );
}

export function MatchSetup() {
  const { runtime, start, savedMatch, resume } = useGame();
  const [setup, setSetup] = useState<Setup>(() => ({
    team: runtime.catalog.teams[0]!.short,
    opponent: runtime.catalog.teams[1]!.short,
    controller: "human",
    ground: runtime.catalog.grounds[0]!.name,
    pitch: runtime.catalog.pitches[0]!.key,
    pitchProfile: runtime.catalog.pitches[0]!.profile,
    weather: { temperature_c: 29, pressure_hpa: 1008, humidity: 0.62, cloud_cover: 0.15, wind_speed_ms: 3, wind_toward_deg: 40, dew: 0.35 },
    seed: randomSeed(),
    lineups: Object.fromEntries(runtime.catalog.teams.map((team) => [team.short, team.players.map((player) => player.name)])),
    keepers: Object.fromEntries(runtime.catalog.teams.map((team) => [team.short, team.players.find((player) => player.keeper)?.name ?? team.players[0]!.name])),
    captains: Object.fromEntries(runtime.catalog.teams.map((team) => [team.short, team.players[0]!.name])),
  }));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [setupStep, setSetupStep] = useState<SetupStep>("match");
  const catalog = runtime.catalog;
  const squad = runtime.squads.find((team) => team.short === setup.team);
  const opposition = runtime.squads.find(
    (team) => team.short === setup.opponent,
  );
  function update<K extends keyof Setup>(key: K, value: Setup[K]) {
    setSetup((current) => ({ ...current, [key]: value }));
    setError(null);
  }
  function goTo(step: typeof setupStep) {
    setSetupStep(step);
    setError(null);
    window.scrollTo({ top: 0 });
  }

  return (
    <main id="main" className={`page-shell${setupStep === "preparation" ? " pitch-prep-workspace" : ""}`}>
      <SetupProgress current={setupStep} />
      <div className="page-heading">
        <div>
          <p className="eyebrow">THE PAVILION / EXHIBITION MATCH</p>
            <h1>
            {setupStep === "match" ? <>Your match. <em>Your call.</em></> : setupStep === "xi" ? <>Pick your <em>playing XI.</em></> : <>Prepare the <em>wicket.</em></>}
          </h1>
          <p>
            {setupStep === "match" ? "Choose your sides, ground and pitch." : setupStep === "xi" ? "Set each side’s XI and batting order. Right-click a player to make them captain or wicketkeeper." : "Shape the surface and set the playing conditions."}
          </p>
        </div>
        <span className="format-badge">
          T20<span>20 OVERS · 11 A SIDE</span>
        </span>
      </div>
      <form
        className="setup-panel"
        onSubmit={async (event) => {
          event.preventDefault();
          setBusy(true);
          setError(null);
          try {
            const id = await start(createConfig(catalog, setup));
            window.history.pushState(null, "", `/match/${id}`);
          } catch (cause) {
            setError(errorText(cause));
          } finally {
            setBusy(false);
          }
        }}
      >
        <fieldset disabled={busy}>
          <legend className="sr-only">Match settings</legend>
          {setupStep === "match" && <div className="setup-grid">
            <label>
              Your team
              <select
                aria-label="Your team"
                value={setup.team}
                onChange={(event) => update("team", event.target.value)}
              >
                {catalog.teams.map((team) => (
                  <option key={team.short} value={team.short}>
                    {team.name}
                  </option>
                ))}
              </select>
            </label>
            <span className="versus" aria-hidden="true">
              VS
            </span>
            <label>
              Opponent
              <select
                aria-label="Opponent"
                value={setup.opponent}
                onChange={(event) => update("opponent", event.target.value)}
              >
                {catalog.teams.map((team) => (
                  <option key={team.short} value={team.short}>
                    {team.name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Your control
              <select
                aria-label="Your control"
                value={setup.controller}
                onChange={(event) =>
                  update(
                    "controller",
                    event.target.value as Setup["controller"],
                  )
                }
              >
                <option value="human">Captain · Human</option>
                <option value="ai">Watch · AI vs AI</option>
              </select>
            </label>
            <label>
              Ground
              <select
                aria-label="Ground"
                value={setup.ground}
                onChange={(event) => update("ground", event.target.value)}
              >
                {catalog.grounds.map((ground) => (
                  <option key={ground.name}>{ground.name}</option>
                ))}
              </select>
            </label>
            <label>
              Pitch
              <select
                aria-label="Pitch"
                value={setup.pitch}
                onChange={(event) => {
                  const pitch = catalog.pitches.find((item) => item.key === event.target.value);
                  if (pitch) setSetup((current) => ({ ...current, pitch: pitch.key, pitchProfile: pitch.profile }));
                  setError(null);
                }}
              >
                {catalog.pitches.map((pitch) => (
                  <option key={pitch.key} value={pitch.key}>
                    {pitch.profile.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="seed-label">
              Match seed
              <span>
                <input
                  aria-label="Match seed"
                  inputMode="numeric"
                  value={setup.seed}
                  onChange={(event) => update("seed", event.target.value)}
                  required
                />
                <button
                  type="button"
                  className="icon-button"
                  aria-label="Randomize seed"
                  onClick={() => update("seed", randomSeed())}
                >
                  ↻
                </button>
              </span>
            </label>
          </div>}
          {setupStep === "xi" && <PlayingXi
            teams={[setup.team, setup.opponent].map((short) => catalog.teams.find((team) => team.short === short)).filter((team) => team !== undefined)}
            lineups={setup.lineups}
            keepers={setup.keepers}
            captains={setup.captains}
            onLineupChange={(short, lineup) => setSetup((current) => {
              const team = catalog.teams.find((item) => item.short === short);
              const roster = team ? [...team.players, ...team.reserves] : [];
              const keeper = current.keepers[short] ?? "";
              const captain = current.captains[short] ?? "";
              const previous = current.lineups[short] ?? [];
              return {
                ...current,
                lineups: { ...current.lineups, [short]: lineup },
                keepers: { ...current.keepers, [short]: inheritRole(previous, lineup, keeper, (next) => next.find((name) => roster.find((player) => player.name === name)?.keeper) ?? next[0] ?? "") },
                captains: { ...current.captains, [short]: inheritRole(previous, lineup, captain, (next) => next[0] ?? "") },
              };
            })}
            onKeeperChange={(short, name) => setSetup((current) => ({ ...current, keepers: { ...current.keepers, [short]: name } }))}
            onCaptainChange={(short, name) => setSetup((current) => ({ ...current, captains: { ...current.captains, [short]: name } }))}
          />}
          {setupStep === "preparation" && <PitchWorkshop
            profile={setup.pitchProfile}
            ends={groundEnds(catalog.grounds.find((ground) => ground.name === setup.ground))}
            weather={setup.weather}
            onProfileChange={(pitchProfile) => update("pitchProfile", pitchProfile)}
            onWeatherChange={(weather) => update("weather", weather)}
          />}
          {/* Keyed so a step's button is never reused as the next step's submit button mid-click. */}
          {setupStep === "match" ? <div key="match" className="setup-bottom setup-next-step">
            <p><span className="status-dot" /> Match setup · T20<br /><small>Your chosen pitch preset is the starting surface.</small></p>
            <button className="primary" type="button" onClick={() => goTo("xi")}>Select playing XIs <span aria-hidden="true">→</span></button>
          </div> : setupStep === "xi" ? <div key="xi" className="setup-bottom">
            <p><span className="status-dot" /> {setup.lineups[setup.team]?.length ?? 0} and {setup.lineups[setup.opponent]?.length ?? 0} selected<br /><small>Batting order follows the order of each XI.</small></p>
            <div className="setup-step-actions"><button type="button" onClick={() => goTo("match")}>← Match setup</button><button className="primary" type="button" disabled={setup.lineups[setup.team]?.length !== 11 || setup.lineups[setup.opponent]?.length !== 11} onClick={() => goTo("preparation")}>Continue to preparation <span aria-hidden="true">→</span></button></div>
          </div> : <div key="preparation" className="setup-bottom">
            <p>
              <span className="status-dot" /> Played entirely on your device.
              <br />
              <small>
                Use the same seed and decisions to reproduce a match.
              </small>
            </p>
            <div className="setup-step-actions"><button type="button" onClick={() => goTo("xi")}>← Playing XIs</button><button className="primary" type="submit">
              {busy ? "Preparing match…" : "Walk out for the toss"}
              <span aria-hidden="true">↗</span>
            </button></div>
          </div>}
        </fieldset>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
      </form>
      {setupStep === "match" && savedMatch && <section className="resume-card" aria-label="Saved match">
        <div><p className="eyebrow">MATCH SAVED ON THIS DEVICE</p><strong>{savedMatch.saved.config.teams[0].name} vs {savedMatch.saved.config.teams[1].name}</strong><span>Saved {new Date(savedMatch.savedAt).toLocaleString()}</span></div>
        <button className="primary" onClick={async () => { setBusy(true); setError(null); try { await resume(); } catch (cause) { setError(errorText(cause)); } finally { setBusy(false); } }}>Resume match ↗</button>
      </section>}
      {setupStep === "match" && <>
        <div className="section-heading">
          <h2>Squad previews</h2>
          <span>You will pick each playing XI on the next screen.</span>
        </div>
        <div className="squads">
          {squad && <Squad team={squad} />}
          {opposition && <Squad team={opposition} opponent />}
        </div>
      </>}
    </main>
  );
}
