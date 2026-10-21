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
  const [setupStep, setSetupStep] = useState<"match" | "xi" | "preparation">("match");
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
  function reorderPlayer(short: string, from: string, to: string) {
    setSetup((current) => {
      const order = [...(current.lineups[short] ?? [])];
      const fromIndex = order.indexOf(from);
      const toIndex = order.indexOf(to);
      if (fromIndex < 0 || toIndex < 0 || fromIndex === toIndex) return current;
      order.splice(fromIndex, 1);
      order.splice(toIndex, 0, from);
      return { ...current, lineups: { ...current.lineups, [short]: order } };
    });
  }
  function battingStyle(style: string) {
    return style.split("_").map((word) => word[0]!.toUpperCase() + word.slice(1)).join(" ");
  }

  return (
    <main id="main" className={`page-shell${setupStep === "preparation" ? " pitch-prep-workspace" : ""}`}>
      <div className="page-heading">
        <div>
          <p className="eyebrow">THE PAVILION / EXHIBITION MATCH</p>
            <h1>
            {setupStep === "match" ? <>Your match. <em>Your call.</em></> : setupStep === "xi" ? <>Pick your <em>playing XI.</em></> : <>Prepare the <em>wicket.</em></>}
          </h1>
          <p>
            {setupStep === "match" ? "Choose your sides, ground and pitch." : setupStep === "xi" ? "Set each batting order and compare player skills." : "Shape the surface and set the playing conditions."}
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
          {setupStep === "xi" && <div className="lineup-selectors xi-selectors">
            {[setup.team, setup.opponent].map((short) => {
              const team = catalog.teams.find((candidate) => candidate.short === short);
              if (!team) return null;
              const players = [...team.players, ...team.reserves];
              const selected = setup.lineups[short] ?? team.players.map((player) => player.name);
              const starting = selected.map((name) => players.find((player) => player.name === name)).filter((player) => player !== undefined);
              const reserves = players.filter((player) => !selected.includes(player.name));
              return <fieldset className="lineup-picker" key={short}>
                <legend><span className="lineup-team-name">{team.name}</span><span className="lineup-count">{selected.length}<small> / 11</small></span></legend>
                <p className="lineup-caption">PLAYING XI · DRAG TO SET BATTING ORDER</p>
                <ol className="xi-player-list" aria-label={`${team.name} playing XI and batting order`} onDragOver={(event) => event.preventDefault()}>{starting.map((player, index) => <li key={player.name} draggable onDragStart={(event) => { event.dataTransfer.setData("text/plain", player.name); event.dataTransfer.effectAllowed = "move"; }} onDrop={(event) => { event.preventDefault(); reorderPlayer(short, event.dataTransfer.getData("text/plain"), player.name); }}>
                  <span className="lineup-player-number">{String(index + 1).padStart(2, "0")}</span>
                  <span className="xi-player-main"><strong>{player.name}</strong><small>{player.keeper ? "Wicketkeeper" : battingStyle(player.batting)} · {player.bats === "Right" ? "RHB" : "LHB"}{player.overseas ? " · OS" : ""}</small></span>
                  <span className="xi-ratings">{[["BAT", player.batting_tier], ["BWL", player.bowling?.tier], ["FLD", player.fielding_tier]].map(([label, value]) => <span key={label} className="xi-rating"><span>{label}</span>{value ? <meter min={1} max={5} value={value} aria-label={`${player.name} ${label} tier ${value} of 5`} /> : <span className="xi-na" aria-label={`${label} not applicable`}>—</span>}</span>)}</span>
                  <span className="xi-order-controls"><button type="button" aria-label={`Move ${player.name} up in batting order`} disabled={index === 0} onClick={() => reorderPlayer(short, player.name, starting[index - 1]!.name)}>↑</button><button type="button" aria-label={`Move ${player.name} down in batting order`} disabled={index === starting.length - 1} onClick={() => reorderPlayer(short, player.name, starting[index + 1]!.name)}>↓</button></span>
                  <button type="button" className="xi-remove" aria-label={`Remove ${player.name} from playing XI`} onClick={() => togglePlayer(short, player.name, false)}>×</button>
                </li>)}</ol>
                <details className="lineup-reserves">
                  <summary>Squad reserves <span>{reserves.length} available</span></summary>
                  <div className="lineup-player-grid lineup-reserve-grid">{reserves.map((player) => <button type="button" key={player.name} disabled={selected.length >= 11} onClick={() => togglePlayer(short, player.name, true)}>＋ {player.name}{player.overseas ? " · OS" : ""}</button>)}</div>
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
            <button className="primary" type="button" onClick={() => setSetupStep("xi")}>Select playing XIs <span aria-hidden="true">→</span></button>
          </div> : setupStep === "xi" ? <div className="setup-bottom">
            <p><span className="status-dot" /> {setup.lineups[setup.team]?.length ?? 0} and {setup.lineups[setup.opponent]?.length ?? 0} selected<br /><small>Batting order is the order shown above.</small></p>
            <div className="setup-step-actions"><button type="button" onClick={() => setSetupStep("match")}>← Match setup</button><button className="primary" type="button" disabled={setup.lineups[setup.team]?.length !== 11 || setup.lineups[setup.opponent]?.length !== 11} onClick={() => setSetupStep("preparation")}>Continue to preparation <span aria-hidden="true">→</span></button></div>
          </div> : <div className="setup-bottom">
            <p>
              <span className="status-dot" /> Played entirely on your device.
              <br />
              <small>
                Use the same seed and decisions to reproduce a match.
              </small>
            </p>
            <div className="setup-step-actions"><button type="button" onClick={() => setSetupStep("xi")}>← Playing XIs</button><button className="primary" type="submit">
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
