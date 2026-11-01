"use client";

import { useState } from "react";
import type {
  BattingOrders,
  Command,
  Decision,
  DeliveryEvent,
  Elevation,
  FootPlan,
  MatchView,
  ScoringArea,
} from "@cricket-sim/engine";
import type { MatchController } from "@/engine/controller";
import { BowlingPanel, Segmented, type FieldDesk } from "./bowling-panel";
import { BowlingIcon, RoleIcon } from "./player-icon";
import { ImpactPlayerControl } from "./impact-player";
import { findPlayer } from "@/game/format";

function IntentSlider({
  label,
  low,
  high,
  value,
  onChange,
}: {
  label: string;
  low: string;
  high: string;
  value: number;
  onChange(value: number): void;
}) {
  return (
    <label className="intent-slider">
      <span>{label}</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        aria-label={label}
      />
      <small><span>{low}</span><span>{high}</span></small>
    </label>
  );
}

export function LiveDecisionPanel({
  decision,
  teamPlayers,
  disabled,
  submit,
  controller,
  view,
  events,
  auto,
  fieldDesk,
}: {
  decision: Exclude<Decision, { type: "toss" | "team_sheet" }>;
  teamPlayers: Array<{ id: number; name: string }>;
  disabled: boolean;
  submit(command: Command): void;
  controller: MatchController;
  view: MatchView;
  events: readonly DeliveryEvent[];
  auto: React.ReactNode;
  fieldDesk: FieldDesk;
}) {
  const impact = decision.impact_player && (
    <ImpactPlayerControl
      key={`${decision.impact_player.window}-${view.live?.innings}-${view.live?.score.legal_balls}-${view.innings.at(-1)?.wickets}`}
      team={decision.team}
      options={decision.impact_player}
      view={view}
      disabled={disabled}
      submit={submit}
      compact={decision.type === "bowl"}
    />
  );
  // The bowling plan must fit one screen: there it sits in the plan's heading.
  if (decision.type === "bowl")
    return <BowlingPanel key={`${decision.bowler}-${decision.striker}`} decision={decision} disabled={disabled} submit={submit} controller={controller} view={view} events={events} fieldDesk={fieldDesk} impact={impact} />;
  return <>{impact}<Decide decision={decision} teamPlayers={teamPlayers} disabled={disabled} submit={submit} controller={controller} view={view} events={events} auto={auto} fieldDesk={fieldDesk} /></>;
}

function Decide({
  decision,
  teamPlayers,
  disabled,
  submit,
  controller,
  view,
  events,
  auto,
  fieldDesk,
}: Parameters<typeof LiveDecisionPanel>[0]) {
  if (decision.type === "choose_bowler")
    return (
      <section className="decision-panel" aria-label={decision.resuming ? "Choose who finishes the over" : "Choose a bowler"}>
        <p className="eyebrow">YOUR NEXT DECISION</p>
        <h2>{decision.resuming ? "Who finishes the over?" : "Choose your next bowler"}</h2>
        {decision.resuming && <p className="control-hint">The bowler left mid-over. Someone who did not bowl the last over finishes it, and they cannot bowl the next one.</p>}
        <div className="choice-list">
          {decision.eligible.map((bowler) => {
            const player = findPlayer(view, bowler.player);
            return <button
              key={bowler.player}
              disabled={disabled}
              className={bowler.player === decision.recommended ? "primary" : ""}
              onClick={() => submit({ type: "choose_bowler", team: decision.team, bowler: bowler.player })}
            >
              <strong className="choice-player">{player && <BowlingIcon player={player} />}{bowler.name}</strong>
              <span>{bowler.style} · {bowler.overs_left} ov · {bowler.wickets} wkt{bowler.wickets === 1 ? "" : "s"}</span>
              {bowler.player === decision.recommended && <small>Recommended</small>}
            </button>;
          })}
        </div>
        <div className="decision-actions">{auto}</div>
      </section>
    );

  if (decision.type === "choose_batter")
    return (
      <section className="decision-panel" aria-label="Choose a batter">
        <p className="eyebrow">YOUR NEXT DECISION</p>
        <h2>Send in the next batter</h2>
        <div className="choice-list">
          {[decision.incoming, ...decision.candidates.filter((id) => id !== decision.incoming)].map((id) => {
            const player = teamPlayers.find((candidate) => candidate.id === id);
            const playerRecord = findPlayer(view, id);
            return <button key={id} disabled={disabled} className={id === decision.incoming ? "primary" : ""} onClick={() => submit({ type: "choose_batter", team: decision.team, batter: id })}>
              <strong className="choice-player">{playerRecord && <RoleIcon role={playerRecord.role} />}{player?.name ?? `Player ${id}`}</strong>
              {id === decision.incoming && <small>Next in order</small>}
            </button>;
          })}
        </div>
        <div className="decision-actions">{auto}</div>
      </section>
    );

  if (decision.type === "bat") return <BattingPanel key={decision.striker} decision={decision} disabled={disabled} submit={submit} auto={auto} />;
  // Keyed by batter too, so the field follows the strike as it rotates.
  return <BowlingPanel key={`${decision.bowler}-${decision.striker}`} decision={decision} disabled={disabled} submit={submit} controller={controller} view={view} events={events} fieldDesk={fieldDesk} />;
}

function BattingPanel({
  decision,
  disabled,
  submit,
  auto,
}: {
  decision: Extract<Decision, { type: "bat" }>;
  disabled: boolean;
  submit(command: Command): void;
  auto: React.ReactNode;
}) {
  const { options, previous, recommended } = decision;
  const [aggression, setAggression] = useState(previous?.aggression ?? recommended.aggression ?? 0.5);
  const [running, setRunning] = useState(previous?.running ?? recommended.running ?? 0.5);
  const [area, setArea] = useState<ScoringArea | "natural">(previous?.area ?? recommended.area ?? "natural");
  const [elevation, setElevation] = useState<Elevation | "natural">(previous?.elevation ?? recommended.elevation ?? "natural");
  // A footwork plan for the other kind of bowler (a ramp, now facing spin) starts from natural.
  const startFeet = previous?.feet ?? recommended.feet;
  const [feet, setFeet] = useState<FootPlan | "natural">(options.feet.some((choice) => choice.plan === startFeet) && startFeet ? startFeet : "natural");
  const orNull = <T,>(value: T | "natural") => (value === "natural" ? null : value);
  function send(orders: BattingOrders) { submit({ type: "bat", team: decision.team, orders }); }
  const presets: Array<[string, number, number]> = [["Defend", 0.15, 0.15], ["Rotate", 0.35, 0.65], ["Attack", 0.75, 0.55], ["Go big", 1, 0.85]];
  return <section className="decision-panel batting-panel" aria-label="Batting intent">
    <div className="plan-heading">
      <h2>Set batting intent</h2>
      <p title="The engine picks the shot; you set the risk, the running and what the batter looks for. Plans are leanings, not orders: the ball still decides.">The engine picks the shot; plans are leanings, not orders.</p>
    </div>
    {/* Risk at the left, what the batter looks for at the right: the whole decision on one screen. */}
    <div className="batting-board">
      <div className="batting-risk">
        <IntentSlider label="Aggression" low="Defend" high="Attack" value={aggression} onChange={setAggression} />
        <IntentSlider label="Running" low="Safe" high="Aggressive" value={running} onChange={setRunning} />
        <div className="button-row batting-presets" aria-label="Quick batting intents">
          {presets.map(([name, attack, run]) => (
            <button key={name} disabled={disabled} aria-pressed={Math.abs(aggression - attack) < 0.01 && Math.abs(running - run) < 0.01} onClick={() => { setAggression(attack); setRunning(run); }}>{name}</button>
          ))}
        </div>
      </div>
      <div className="batting-plans">
        <Segmented<ScoringArea | "natural"> label="Scoring area" disabled={disabled} value={area} onChange={setArea}
          options={[{ value: "natural", label: "anywhere" }, ...options.areas.map((choice) => ({ value: choice.area, label: choice.label }))]} />
        <Segmented<Elevation | "natural"> label="Shots in the air" short="Elevation" disabled={disabled} value={elevation} onChange={setElevation}
          options={[{ value: "natural", label: "natural" }, ...options.elevations.map((choice) => ({ value: choice.elevation, label: choice.label }))]} />
        <Segmented<FootPlan | "natural"> label={`Footwork against ${options.vs_spin ? "spin" : "pace"}`} short={`Footwork vs ${options.vs_spin ? "spin" : "pace"}`} disabled={disabled} value={feet} onChange={setFeet}
          options={[{ value: "natural", label: "instinct" }, ...options.feet.map((choice) => ({ value: choice.plan, label: choice.label }))]} />
      </div>
    </div>
    <div className="decision-actions">
      {auto}
      {decision.previous && <button disabled={disabled} onClick={() => send(decision.previous!)}>Same again</button>}
      <button className="primary decision-submit" disabled={disabled} onClick={() => send({ aggression, running, area: orNull(area), elevation: orNull(elevation), feet: orNull(feet) })}>Play with this intent</button>
    </div>
  </section>;
}
