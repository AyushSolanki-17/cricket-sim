"use client";

import { useCallback, useEffect, useState } from "react";
import type { MatchConfig } from "@cricket-sim/engine";
import { useGame } from "@/components/game-provider";
import { Squad } from "./squad";
import { createConfig, picksAfterToss, randomSeed } from "@/game/config";
import type { Setup } from "@/game/config";
import { errorText, formatLabel } from "@/game/format";
import { groundEnds } from "@/game/ground-geometry";
import { PitchWorkshop } from "./pitch-workshop";
import { PlayingXi, inheritRole } from "./playing-xi";
import { SetupToast } from "./setup-toast";

type SetupStep = "match" | "xi" | "preparation";
type ProgressStep = { id: SetupStep | "toss" | "sheet"; label: string };

// The toss (and, under IPL rules, the team sheet) happens on the match page, so it is shown as upcoming.
const FIXED_XI_STEPS: readonly ProgressStep[] = [
  { id: "match", label: "Match" },
  { id: "xi", label: "Playing XI" },
  { id: "preparation", label: "Pitch" },
  { id: "toss", label: "Toss" },
];
const SHEET_AFTER_TOSS_STEPS: readonly ProgressStep[] = [
  { id: "match", label: "Match" },
  { id: "preparation", label: "Pitch" },
  { id: "toss", label: "Toss" },
  { id: "sheet", label: "Team sheet" },
];

function SetupProgress({ current, steps }: { current: SetupStep; steps: readonly ProgressStep[] }) {
  const active = steps.findIndex((step) => step.id === current);
  return (
    <ol className="setup-steps" aria-label="Match setup progress">
      {steps.map((step, index) => (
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
    rules: runtime.catalog.rules.find((rules) => rules.playable)?.key ?? "ipl",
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
  const [xiIssue, setXiIssue] = useState<{ message: string; shown: boolean } | null>(null);
  const catalog = runtime.catalog;
  const engine = runtime.engine;
  const rules = catalog.rules.find((item) => item.key === setup.rules) ?? catalog.rules[0]!;
  const afterToss = picksAfterToss(rules);
  const steps = afterToss ? SHEET_AFTER_TOSS_STEPS : FIXED_XI_STEPS;
  const label = formatLabel(rules);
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

  /** Asks the engine whether a config is playable; returns its reason when not. */
  const validate = useCallback(async (build: () => MatchConfig): Promise<string | null> => {
    try {
      const preview = await engine.create(build());
      await preview.dispose();
      return null;
    } catch (cause) {
      return errorText(cause);
    }
  }, [engine]);
  // Each step is checked on its own: the match step with the catalog XIs, the XI step with a
  // fixed seed and the preset pitch, so every problem is reported on the step that can fix it.
  const checkMatch = useCallback((current: Setup) => validate(() => {
    const config = createConfig(catalog, { ...current, lineups: {} });
    delete config.weather;
    return { ...config, pitch: catalog.pitches[0]!.profile };
  }), [catalog, validate]);
  const checkXi = useCallback((current: Setup) => validate(() => {
    const config = createConfig(catalog, { ...current, seed: "0" });
    delete config.weather;
    return { ...config, pitch: catalog.pitches[0]!.profile };
  }), [catalog, validate]);

  // Team-sheet problems show as soon as both XIs are complete; incomplete XIs wait for Continue.
  useEffect(() => {
    if (setupStep !== "xi") return;
    let alive = true;
    const complete = [setup.team, setup.opponent].every((short) => setup.lineups[short]?.length === 11);
    void checkXi(setup).then((message) => {
      if (alive) setXiIssue(message ? { message, shown: complete } : null);
    });
    return () => { alive = false; };
  }, [setupStep, setup, checkXi]);

  async function continueFrom(step: "match" | "xi") {
    setBusy(true);
    try {
      const message = step === "match" ? await checkMatch(setup) : await checkXi(setup);
      if (!message) goTo(step === "match" && !afterToss ? "xi" : "preparation");
      else if (step === "match") setError(message);
      else setXiIssue({ message, shown: true });
    } finally {
      setBusy(false);
    }
  }

  return (
    <main id="main" className={`page-shell setup-${setupStep}${setupStep === "preparation" ? " pitch-prep-workspace" : ""}`}>
      <SetupProgress current={setupStep} steps={steps} />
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
          {label.format}<span>{label.detail}</span>
        </span>
      </div>
      <form
        className="setup-panel"
        onSubmit={async (event) => {
          event.preventDefault();
          setBusy(true);
          setError(null);
          try {
            const xiProblem = afterToss ? null : await checkXi(setup);
            if (xiProblem) {
              goTo("xi");
              setXiIssue({ message: xiProblem, shown: true });
              return;
            }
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
          {setupStep === "match" && <fieldset className="format-choice">
            <legend>Format</legend>
            <div className="format-options">
              {catalog.rules.map((preset) => {
                const presetLabel = formatLabel(preset);
                return <label key={preset.key} className={`format-option${preset.playable ? "" : " unavailable"}`}>
                  <input
                    type="radio"
                    name="rules"
                    value={preset.key}
                    checked={setup.rules === preset.key}
                    disabled={!preset.playable}
                    aria-describedby={`format-${preset.key}-note`}
                    onChange={() => update("rules", preset.key)}
                  />
                  <span className="format-option-name">{preset.name}</span>
                  <small id={`format-${preset.key}-note`}>
                    {preset.playable
                      ? `${presetLabel.format} · ${preset.overs} overs${preset.squad.impact_player ? " · Impact Player" : ""}`
                      : "Coming soon"}
                  </small>
                </label>;
              })}
            </div>
          </fieldset>}
          {setupStep === "match" && <div className="setup-grid">
            <label>
              Your team
              <select
                aria-label="Your team"
                value={setup.team}
                onChange={(event) => {
                  const team = event.target.value;
                  // A side cannot play itself: picking the current opponent swaps the sides.
                  setSetup((current) => ({ ...current, team, opponent: current.opponent === team ? current.team : current.opponent }));
                  setError(null);
                }}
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
                {catalog.teams.filter((team) => team.short !== setup.team).map((team) => (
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
            <p><span className="status-dot" /> Match setup · {rules.name}<br /><small>{afterToss ? "Each side names its XI and substitutes after the toss." : "Your chosen pitch preset is the starting surface."}</small></p>
            <button className="primary" type="button" onClick={() => void continueFrom("match")}>{afterToss ? "Prepare the wicket" : "Select playing XIs"} <span aria-hidden="true">→</span></button>
          </div> : setupStep === "xi" ? <div key="xi" className="setup-bottom">
            <p><span className="status-dot" /> {setup.lineups[setup.team]?.length ?? 0} and {setup.lineups[setup.opponent]?.length ?? 0} selected<br /><small>Batting order follows the order of each XI.</small></p>
            <div className="setup-step-actions"><button type="button" onClick={() => goTo("match")}>← Match setup</button><button className="primary" type="button" onClick={() => void continueFrom("xi")}>Continue to preparation <span aria-hidden="true">→</span></button></div>
          </div> : <div key="preparation" className="setup-bottom">
            <p>
              <span className="status-dot" /> Played entirely on your device.
              <br />
              <small>
                Use the same seed and decisions to reproduce a match.
              </small>
            </p>
            <div className="setup-step-actions"><button type="button" onClick={() => goTo(afterToss ? "match" : "xi")}>{afterToss ? "← Match setup" : "← Playing XIs"}</button><button className="primary" type="submit">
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
      {setupStep === "xi" && xiIssue?.shown && <SetupToast message={xiIssue.message} onDismiss={() => setXiIssue({ ...xiIssue, shown: false })} />}
      {setupStep === "match" && savedMatch && <section className="resume-card" aria-label="Saved match">
        <div><p className="eyebrow">MATCH SAVED ON THIS DEVICE</p><strong>{savedMatch.saved.config.teams[0].name} vs {savedMatch.saved.config.teams[1].name}</strong><span>Saved {new Date(savedMatch.savedAt).toLocaleString()}</span></div>
        <button className="primary" onClick={async () => { setBusy(true); setError(null); try { await resume(); } catch (cause) { setError(errorText(cause)); } finally { setBusy(false); } }}>Resume match ↗</button>
      </section>}
      {setupStep === "match" && <>
        <div className="section-heading">
          <h2>Squad previews</h2>
          <span>{afterToss ? "You name your XI and up to five substitutes after the toss." : "You will pick each playing XI on the next screen."}</span>
        </div>
        <div className="squads">
          {squad && <Squad team={squad} />}
          {opposition && <Squad team={opposition} opponent />}
        </div>
      </>}
    </main>
  );
}
