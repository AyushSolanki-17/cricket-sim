"use client";

import { useRef, useState, type KeyboardEvent } from "react";
import type { DeliveryEvent, MatchView, Event } from "@cricket-sim/engine";
import { BallTracking } from "@/components/tracking/ball-tracking";
import { dismissalLine } from "@/game/wicket";
import { findPlayer, overs, rate, substitutionRole } from "@/game/format";

type InningsView = MatchView["innings"][number];
type BatterCardView = InningsView["batters"][number];

function displayName(view: MatchView, id: number): string {
  return findPlayer(view, id)?.name ?? `Player ${id}`;
}

/** "Impact Player" or "replaced", so a scorecard shows who came on and who left. */
function SubstitutionBadge({ view, id }: { view: MatchView; id: number }) {
  const role = substitutionRole(view.substitutions, id);
  if (!role) return null;
  return <span className={`sub-badge ${role}`} title={role === "impact" ? "Impact Player: came on as a substitute" : "Replaced by the Impact Player"}>
    <span aria-hidden="true">{role === "impact" ? "↑ IP" : "↓"}</span><span className="sr-only">{role === "impact" ? "(Impact Player)" : "(replaced)"}</span>
  </span>;
}

/** Where a batter stands: dismissed, still in, or unbeaten at the end. */
type BatterStatus = { kind: "out"; line: string } | { kind: "batting" } | { kind: "not-out" };

function batterStatus(view: MatchView, innings: InningsView, card: BatterCardView): BatterStatus {
  if (card.out) return { kind: "out", line: dismissalLine(card.out, card.bowler, (id) => displayName(view, id)) };
  const atCrease = card.id === innings.striker || card.id === innings.non_striker;
  return !innings.complete && atCrease ? { kind: "batting" } : { kind: "not-out" };
}

function strikeRate(card: BatterCardView): string {
  return card.balls ? ((card.runs / card.balls) * 100).toFixed(1) : "—";
}

function BattingCard({ view, innings }: { view: MatchView; innings: InningsView }) {
  const bpo = view.rules.balls_per_over;
  // Only players with a card have come to the crease; the rest did not bat.
  const batted = innings.order.flatMap((id) => {
    const card = innings.batters.find((item) => item.id === id);
    return card ? [card] : [];
  });
  const didNotBat = innings.order.filter((id) => !innings.batters.some((item) => item.id === id));
  const { wides, no_balls: noBalls, byes, leg_byes: legByes, penalty } = innings.extras;
  const extras = wides + noBalls + byes + legByes + penalty;
  const extrasDetail = [`wd ${wides}`, `nb ${noBalls}`, `b ${byes}`, `lb ${legByes}`, ...(penalty ? [`pen ${penalty}`] : [])].join(", ");
  return <section className="card-block" aria-label="Batting">
    <h3>Batting</h3>
    <div className="table-scroll">
      <table className="score-table batting-table">
        <thead><tr><th scope="col">Batter</th><th scope="col"><abbr title="Runs">R</abbr></th><th scope="col"><abbr title="Balls">B</abbr></th><th scope="col">4s</th><th scope="col">6s</th><th scope="col"><abbr title="Strike rate">SR</abbr></th></tr></thead>
        <tbody>{batted.map((card) => {
          const status = batterStatus(view, innings, card);
          return <tr key={card.id} className={status.kind === "out" ? undefined : "unbeaten"}>
            <th scope="row">
              <span className="batter-name">{displayName(view, card.id)}{status.kind !== "out" && <span aria-hidden="true">*</span>}<SubstitutionBadge view={view} id={card.id} /></span>
              <span className={`dismissal-line ${status.kind}`}>{status.kind === "out" ? status.line : status.kind === "batting" ? "batting" : "not out"}</span>
            </th>
            <td className="runs">{card.runs}</td><td>{card.balls}</td><td>{card.fours}</td><td>{card.sixes}</td><td>{strikeRate(card)}</td>
          </tr>;
        })}</tbody>
        <tfoot>
          <tr className="extras-row"><th scope="row">Extras <span className="muted-detail">({extrasDetail})</span></th><td className="runs">{extras}</td><td colSpan={4} /></tr>
          <tr className="total-row"><th scope="row">Total <span className="muted-detail">({overs(innings.legal_balls, bpo)} ov, RR {rate(innings.runs, innings.legal_balls, bpo)})</span></th><td className="runs" colSpan={5}>{innings.runs}/{innings.wickets}</td></tr>
        </tfoot>
      </table>
    </div>
    {didNotBat.length > 0 && <p className="did-not-bat"><span>{innings.complete ? "Did not bat" : "Yet to bat"}</span> {didNotBat.map((id, index) => <span key={id} className="dnb-name">{displayName(view, id)}<SubstitutionBadge view={view} id={id} />{index < didNotBat.length - 1 ? ", " : ""}</span>)}</p>}
    {innings.fall.length > 0 && <div className="fall-of-wickets">
      <h4>Fall of wickets</h4>
      <ol>{innings.fall.map((fall, index) => <li key={`${fall.wickets}-${index}`}><strong>{fall.runs}-{fall.wickets}</strong> {displayName(view, fall.batter)}<span className="muted-detail">, {overs(fall.legal_balls, bpo)} ov</span></li>)}</ol>
    </div>}
  </section>;
}

function BowlingCard({ view, innings }: { view: MatchView; innings: InningsView }) {
  const bpo = view.rules.balls_per_over;
  return <section className="card-block" aria-label="Bowling">
    <h3>Bowling</h3>
    {innings.bowlers.length === 0 ? <p className="muted-detail">No overs bowled yet.</p> : <div className="table-scroll">
      <table className="score-table">
        <thead><tr><th scope="col">Bowler</th><th scope="col"><abbr title="Overs">O</abbr></th><th scope="col"><abbr title="Maidens">M</abbr></th><th scope="col"><abbr title="Runs">R</abbr></th><th scope="col"><abbr title="Wickets">W</abbr></th><th scope="col"><abbr title="Economy">Econ</abbr></th><th scope="col"><abbr title="Dot balls">0s</abbr></th><th scope="col"><abbr title="Wides">Wd</abbr></th><th scope="col"><abbr title="No-balls">NB</abbr></th></tr></thead>
        <tbody>{innings.bowlers.map((card) => <tr key={card.id}>
          <th scope="row"><span className="batter-name">{displayName(view, card.id)}{!innings.complete && card.id === innings.bowler && <span className="bowling-now">bowling</span>}<SubstitutionBadge view={view} id={card.id} /></span></th>
          <td>{overs(card.legal_balls, bpo)}</td><td>{card.maidens}</td><td>{card.runs}</td><td className="runs">{card.wickets}</td><td>{rate(card.runs, card.legal_balls, bpo)}</td><td>{card.dots}</td><td>{card.wides}</td><td>{card.no_balls}</td>
        </tr>)}</tbody>
      </table>
    </div>}
  </section>;
}

function InningsSummary({ view, innings }: { view: MatchView; innings: InningsView }) {
  const bpo = view.rules.balls_per_over;
  return <p className="innings-summary">
    <span className="innings-score">{innings.runs}/{innings.wickets}</span>
    <span className="muted-detail">{overs(innings.legal_balls, bpo)} of {view.rules.overs} ov{innings.legal_balls > 0 ? ` · RR ${rate(innings.runs, innings.legal_balls, bpo)}` : ""}{innings.target !== null ? ` · target ${innings.target}` : ""}</span>
  </p>;
}

function WagonWheel({ deliveries }: { deliveries: DeliveryEvent[] }) {
  const hits = deliveries.filter((event) => event.record.hit);
  return <svg className="analysis-chart" viewBox="0 0 220 160" role="img" aria-label="Wagon wheel of recorded hits">
    <ellipse cx="110" cy="82" rx="94" ry="68" fill="#2c5a3d" stroke="#5f9472" />
    <ellipse cx="110" cy="82" rx="58" ry="42" fill="none" stroke="#5f9472" />
    <circle cx="110" cy="82" r="5" fill="#dccb9f" />
    {hits.map((event) => {
      const hit = event.record.hit!;
      const angle = (hit.region_angle * Math.PI) / 180;
      const distance = Math.min(1, hit.distance / 85);
      return <circle key={event.record.seq} cx={110 + Math.sin(angle) * 86 * distance} cy={82 - Math.cos(angle) * 62 * distance} r="3" fill={event.record.adjudication.boundary === 6 ? "#f6c453" : "#5cb2ff"} />;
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
      return <circle key={event.record.seq} cx={55 - (flight.pitched_line ?? 0) * 38} cy={Math.max(10, Math.min(170, ((flight.pitched_at ?? 0) / 16) * 160 + 5))} r="3.5" fill={event.record.adjudication.wicket ? "#e5484d" : "#2563eb"} />;
    })}
  </svg>;
}

export function MatchAnalysis({ view, events }: { view: MatchView; events: readonly Event[] }) {
  const [open, setOpen] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);
  // null follows the latest innings; a click pins the chosen one.
  const [chosenInnings, setChosenInnings] = useState<number | null>(null);
  function show() {
    setOpen(true);
    dialog.current?.showModal();
  }
  const deliveries = events.filter((event) => event.type === "delivery").map((event) => event.delivery);
  const [selected, setSelected] = useState<number | null>(null);
  const active = selected === null ? null : deliveries.find((event) => event.record.seq === selected) ?? null;
  const latest = view.innings.length - 1;
  const shown = Math.min(chosenInnings ?? latest, latest);
  const innings = view.innings[shown];
  function onTabKey(event: KeyboardEvent<HTMLButtonElement>) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step || latest < 0) return;
    event.preventDefault();
    const next = (shown + step + latest + 1) % (latest + 1);
    setChosenInnings(next);
    tabs.current[next]?.focus();
  }
  return <>
    <button className="analysis-toggle" aria-haspopup="dialog" onClick={show}>Scorecards</button>
    <dialog ref={dialog} className="analysis-dialog" aria-label="Scorecards and analysis" onClose={() => setOpen(false)}>
    <section className="analysis-section">
    <div className="analysis-head"><h2>Scorecards & ball analysis</h2><button onClick={() => dialog.current?.close()}>Close <span aria-hidden="true">×</span></button></div>
    {open && <>
    {innings ? <div className="scorecard">
      <div className="innings-tabs" role="tablist" aria-label="Innings">
        {view.innings.map((item, index) => <button key={`${item.batting}-${index}`} ref={(node) => { tabs.current[index] = node; }} role="tab" id={`innings-tab-${index}`} aria-controls={`innings-panel-${index}`} aria-selected={index === shown} tabIndex={index === shown ? 0 : -1} onClick={() => setChosenInnings(index)} onKeyDown={onTabKey}>
          <span className="tab-team">{view.teams[item.batting]?.short ?? "Team"}</span>
          <span className="tab-score">{item.runs}/{item.wickets}</span>
          <span className="tab-overs">({overs(item.legal_balls, view.rules.balls_per_over)})</span>
        </button>)}
      </div>
      <div role="tabpanel" id={`innings-panel-${shown}`} aria-labelledby={`innings-tab-${shown}`} className="innings-panel">
        <header className="innings-header">
          <h3>{view.teams[innings.batting]?.name ?? "Team"} <span className="muted-detail">{shown === 0 ? "1st" : shown === 1 ? "2nd" : `${shown + 1}th`} innings</span></h3>
          <InningsSummary view={view} innings={innings} />
        </header>
        <div className="scorecard-columns">
          <BattingCard view={view} innings={innings} />
          <BowlingCard view={view} innings={innings} />
        </div>
      </div>
    </div> : <p>No innings has started yet.</p>}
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
