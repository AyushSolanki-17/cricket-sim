"use client";

import { useState } from "react";
import { useGame } from "@/components/game-provider";
import { Squad } from "./squad";
import { createConfig, randomSeed } from "@/game/config";
import type { Setup } from "@/game/config";
import { errorText } from "@/game/format";
import { PitchWorkshop } from "./pitch-workshop";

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
  }));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [setupStep, setSetupStep] = useState<"match" | "preparation">("match");
  const catalog = runtime.catalog;
  const squad = runtime.squads.find((team) => team.short === setup.team);
  const opposition = runtime.squads.find(
    (team) => team.short === setup.opponent,
  );
  function update<K extends keyof Setup>(key: K, value: Setup[K]) {
    setSetup((current) => ({ ...current, [key]: value }));
    setError(null);
  }
  function togglePlayer(short: string, name: string, checked: boolean) {
    const team = catalog.teams.find((candidate) => candidate.short === short);
    if (!team) return;
    const defaults = team.players.map((player) => player.name);
    setSetup((current) => {
      const selected = [...(current.lineups[short] ?? defaults)];
      const next = checked ? [...selected, name] : selected.filter((player) => player !== name);
      if (next.length > 11) return current;
      return { ...current, lineups: { ...current.lineups, [short]: next } };
    });
    setError(null);
  }

  return (
    <main id="main" className={`page-shell${setupStep === "preparation" ? " pitch-prep-workspace" : ""}`}>
      <div className="page-heading">
        <div>
          <p className="eyebrow">THE PAVILION / EXHIBITION MATCH</p>
            <h1>
            {setupStep === "match" ? <>Your match. <em>Your call.</em></> : <>Prepare the <em>wicket.</em></>}
          </h1>
          <p>
            {setupStep === "match" ? "Choose your sides, ground and pitch." : "Shape the surface and set the playing conditions."}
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
          {setupStep === "match" && <div className="lineup-selectors">
            {[setup.team, setup.opponent].map((short) => {
              const team = catalog.teams.find((candidate) => candidate.short === short);
              if (!team) return null;
              const players = [...team.players, ...team.reserves];
              const selected = setup.lineups[short] ?? team.players.map((player) => player.name);
              const starting = players.filter((player) => selected.includes(player.name));
              const reserves = players.filter((player) => !selected.includes(player.name));
              return <fieldset className="lineup-picker" key={short}>
                <legend><span className="lineup-team-name">{team.name}</span><span className="lineup-count">{selected.length}<small> / 11</small></span></legend>
                <p className="lineup-caption">PLAYING XI</p>
                <div className="lineup-player-grid lineup-starting-grid">{starting.map((player, index) => <label key={player.name}>
                  <input type="checkbox" checked={selected.includes(player.name)} disabled={!selected.includes(player.name) && selected.length >= 11} onChange={(event) => togglePlayer(short, player.name, event.target.checked)} />
                  <span className="lineup-player-number">{String(index + 1).padStart(2, "0")}</span><span className="lineup-player-name">{player.name}</span>{player.overseas && <span className="lineup-overseas">OS</span>}
                </label>)}</div>
                <details className="lineup-reserves">
                  <summary>Squad reserves <span>{reserves.length} available</span></summary>
                  <div className="lineup-player-grid lineup-reserve-grid">{reserves.map((player) => <label key={player.name}>
                    <input type="checkbox" checked={false} disabled={selected.length >= 11} onChange={() => togglePlayer(short, player.name, true)} />
                    <span className="lineup-player-name">{player.name}</span>{player.overseas && <span className="lineup-overseas">OS</span>}
                  </label>)}</div>
                </details>
              </fieldset>;
            })}
          </div>}
          {setupStep === "preparation" && <PitchWorkshop
            profile={setup.pitchProfile}
            weather={setup.weather}
            onProfileChange={(pitchProfile) => update("pitchProfile", pitchProfile)}
            onWeatherChange={(weather) => update("weather", weather)}
          />}
          {setupStep === "match" ? <div className="setup-bottom setup-next-step">
            <p><span className="status-dot" /> Match setup · T20<br /><small>Your chosen pitch preset is the starting surface.</small></p>
            <button className="primary" type="button" onClick={() => setSetupStep("preparation")}>Continue to preparation <span aria-hidden="true">→</span></button>
          </div> : <div className="setup-bottom">
            <p>
              <span className="status-dot" /> Played entirely on your device.
              <br />
              <small>
                Use the same seed and decisions to reproduce a match.
              </small>
            </p>
            <div className="setup-step-actions"><button type="button" onClick={() => setSetupStep("match")}>← Match setup</button><button className="primary" type="submit">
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
      {savedMatch && <section className="resume-card" aria-label="Saved match">
        <div><p className="eyebrow">MATCH SAVED ON THIS DEVICE</p><strong>{savedMatch.saved.config.teams[0].name} vs {savedMatch.saved.config.teams[1].name}</strong><span>Saved {new Date(savedMatch.savedAt).toLocaleString()}</span></div>
        <button className="primary" onClick={async () => { setBusy(true); setError(null); try { await resume(); } catch (cause) { setError(errorText(cause)); } finally { setBusy(false); } }}>Resume match ↗</button>
      </section>}
      <div className="section-heading">
        <h2>Squad previews</h2>
        <span>Choose each playing XI above before continuing.</span>
      </div>
      <div className="squads">
        {squad && <Squad team={squad} />}
        {opposition && <Squad team={opposition} opponent />}
      </div>
    </main>
  );
}
