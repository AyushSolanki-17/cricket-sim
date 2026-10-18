"use client";

import { useRef, useState } from "react";
import type { DeliveryEvent, MatchView, Event } from "@cricket-sim/engine";
import { BallTracking } from "@/components/tracking/ball-tracking";

function displayName(view: MatchView, id: number): string {
  for (const team of view.teams) {
    const player = team.players.find((candidate) => candidate.id === id);
    if (player) return player.name;
  }
  return `Player ${id}`;
}

function howOut(view: MatchView, card: MatchView["innings"][number]["batters"][number] | undefined): string {
  if (!card?.out) return "not out";
  const wicket = card.out;
  const bowler = wicket.bowler_credited && card.bowler !== null ? ` b ${displayName(view, card.bowler)}` : "";
  if (wicket.kind === "Caught") return `c ${wicket.fielder === null ? "fielder" : displayName(view, wicket.fielder)}${bowler}`;
  if (wicket.kind === "RunOut") return `run out${wicket.fielder === null ? "" : ` (${displayName(view, wicket.fielder)})`}`;
  return `${wicket.kind}${bowler}`;
}

function WagonWheel({ deliveries }: { deliveries: DeliveryEvent[] }) {
  const hits = deliveries.filter((event) => event.record.hit);
  return <svg className="analysis-chart" viewBox="0 0 220 160" role="img" aria-label="Wagon wheel of recorded hits">
    <ellipse cx="110" cy="82" rx="94" ry="68" fill="#e8efe3" stroke="#7f9977" />
    <ellipse cx="110" cy="82" rx="58" ry="42" fill="none" stroke="#afbea8" />
    <circle cx="110" cy="82" r="5" fill="#293c2e" />
    {hits.map((event) => {
      const hit = event.record.hit!;
      const angle = (hit.region_angle * Math.PI) / 180;
      const distance = Math.min(1, hit.distance / 85);
      return <circle key={event.record.seq} cx={110 + Math.sin(angle) * 86 * distance} cy={82 - Math.cos(angle) * 62 * distance} r="3" fill={event.record.adjudication.boundary === 6 ? "#ad5739" : "#476d3e"} />;
    })}
  </svg>;
}

function PitchMap({ deliveries }: { deliveries: DeliveryEvent[] }) {
  const balls = deliveries.filter((event) => event.record.flight.pitched_at !== null);
  return <svg className="analysis-chart pitch-analysis" viewBox="0 0 110 180" role="img" aria-label="Bowling pitch map">
    <rect x="12" y="5" width="86" height="170" rx="4" fill="#e8ddc6" stroke="#8e8065" />
    <line x1="55" y1="5" x2="55" y2="175" stroke="#b3a58a" strokeDasharray="3 3" />
    {balls.map((event) => {
      const flight = event.record.flight;
      return <circle key={event.record.seq} cx={55 - (flight.pitched_line ?? 0) * 38} cy={Math.max(10, Math.min(170, ((flight.pitched_at ?? 0) / 16) * 160 + 5))} r="3.5" fill={event.record.adjudication.wicket ? "#ad3e32" : "#476d3e"} />;
    })}
  </svg>;
}

export function MatchAnalysis({ view, events }: { view: MatchView; events: readonly Event[] }) {
  const [open, setOpen] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  function show() {
    setOpen(true);
    dialog.current?.showModal();
  }
  const deliveries = events.filter((event) => event.type === "delivery").map((event) => event.delivery);
  const [selected, setSelected] = useState<number | null>(null);
  const active = selected === null ? null : deliveries.find((event) => event.record.seq === selected) ?? null;
  return <>
    <button className="analysis-toggle" aria-haspopup="dialog" onClick={show}>Scorecards</button>
    <dialog ref={dialog} className="analysis-dialog" aria-label="Scorecards and analysis" onClose={() => setOpen(false)}>
    <section className="analysis-section">
    <div className="analysis-head"><h2>Scorecards & ball analysis</h2><button onClick={() => dialog.current?.close()}>Close <span aria-hidden="true">×</span></button></div>
    {open && <>
    {view.innings.map((innings, index) => <details className="scorecard" key={`${innings.batting}-${index}`}>
      <summary>{view.teams[innings.batting]?.name ?? "Team"} · {innings.runs}/{innings.wickets} ({Math.floor(innings.legal_balls / 6)}.{innings.legal_balls % 6} overs)</summary>
      <div className="scorecard-columns">
        <div><h3>Batting</h3><table><thead><tr><th>Batter / dismissal</th><th>R</th><th>B</th><th>4s</th><th>6s</th><th>SR</th></tr></thead><tbody>{innings.order.map((id) => {
          const card = innings.batters.find((item) => item.id === id);
          return <tr key={id}><th>{displayName(view, id)}<small className="dismissal-line">{howOut(view, card)}</small></th><td>{card?.runs ?? 0}</td><td>{card?.balls ?? 0}</td><td>{card?.fours ?? 0}</td><td>{card?.sixes ?? 0}</td><td>{card?.balls ? ((card.runs / card.balls) * 100).toFixed(1) : "—"}</td></tr>;
        })}</tbody><tfoot><tr><th>Wides</th><td colSpan={5}>{innings.extras.wides}</td></tr><tr><th>No-balls</th><td colSpan={5}>{innings.extras.no_balls}</td></tr><tr><th>Byes / leg-byes</th><td colSpan={5}>{innings.extras.byes} / {innings.extras.leg_byes}</td></tr><tr><th>Total extras</th><td colSpan={5}>{innings.extras.wides + innings.extras.no_balls + innings.extras.byes + innings.extras.leg_byes + innings.extras.penalty}</td></tr><tr><th>Total</th><td colSpan={5}>{innings.runs}/{innings.wickets}</td></tr></tfoot></table></div>
        <div><h3>Bowling</h3><table><thead><tr><th>Bowler</th><th>O</th><th>M</th><th>R</th><th>W</th><th>Econ</th><th>Wd</th><th>NB</th><th>Dots</th></tr></thead><tbody>{innings.bowlers.map((card) => <tr key={card.id}><th>{displayName(view, card.id)}</th><td>{Math.floor(card.legal_balls / 6)}.{card.legal_balls % 6}</td><td>{card.maidens}</td><td>{card.runs}</td><td>{card.wickets}</td><td>{card.legal_balls ? (card.runs / (card.legal_balls / 6)).toFixed(2) : "—"}</td><td>{card.wides}</td><td>{card.no_balls}</td><td>{card.dots}</td></tr>)}</tbody></table><h3>Fall of wickets</h3><ol>{innings.fall.map((fall, fallIndex) => <li key={`${fall.wickets}-${fallIndex}`}>{fall.runs}/{fall.wickets} · {displayName(view, fall.batter)} · {Math.floor(fall.legal_balls / 6)}.{fall.legal_balls % 6}</li>)}</ol></div>
      </div>
    </details>)}
    <div className="analysis-charts"><div><h3>Wagon wheel</h3><WagonWheel deliveries={deliveries} /></div><div><h3>Pitch map</h3><PitchMap deliveries={deliveries} /></div></div>
    <div className="ball-inspector">
      <div><h3>Recorded deliveries</h3><div className="ball-selector">{deliveries.map((event) => <button key={event.record.seq} aria-pressed={selected === event.record.seq} onClick={() => setSelected(event.record.seq)}>I{event.record.innings} {event.record.over + 1}.{event.record.ball} · {event.record.adjudication.wicket ? "W" : event.record.adjudication.boundary ?? event.record.adjudication.batter_runs}</button>)}</div></div>
      {active ? <details open><summary>Ball I{active.record.innings} {active.record.over + 1}.{active.record.ball} · {displayName(view, active.record.bowler)} to {displayName(view, active.record.striker)}</summary><p>{active.commentary}</p><BallTracking key={`${active.record.innings}-${active.record.seq}`} delivery={active} view={view} heading={false} /><h4>Engine record</h4><pre>{JSON.stringify(active.record, null, 2)}</pre></details> : <p>Select a delivery to inspect its complete engine record.</p>}
    </div>
    </>}
    </section>
    </dialog>
  </>;
}
