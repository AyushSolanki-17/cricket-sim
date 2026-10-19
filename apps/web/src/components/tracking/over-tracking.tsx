"use client";

import { useState } from "react";
import type { BallTrack, DeliveryEvent, Handedness, MatchView } from "@cricket-sim/engine";
import { deliveryKind, deliveryLabel } from "@/game/delivery-label";
import { ballsOfOver, describeDelivery, trackForHand, type NumberedBall } from "@/game/tracking";
import { LbwPanel, TrackDrawing, TrackLegend, ViewSwitch, isSpinFamily, playerName as findPlayer, reviewDecision, usePrefersReducedMotion, type TrackKind, type TrackLayer, type TrackView } from "./ball-tracking";

const NAMES: Record<TrackView, string> = { behind: "Behind the bowler", keeper: "Keeper's view", pitch: "Pitch map", side: "Side-on" };
/** How each view is announced: "…, wicketkeeper's view". */
const SPOKEN: Record<TrackView, string> = { behind: "behind the bowler view", keeper: "wicketkeeper's view", pitch: "pitch map view", side: "side-on view" };

/** "3" within one over; "5.3" when the balls span overs. */
export function ballName(ball: NumberedBall, withOver: boolean): string {
  return withOver ? `${ball.delivery.record.over + 1}.${ball.number}` : String(ball.number);
}

/** Which balls are switched off, and whether the planned ball is drawn. */
export type Visibility = { hidden: ReadonlySet<number>; plan: boolean };

export function useVisibility() {
  const [visibility, setVisibility] = useState<Visibility>({ hidden: new Set(), plan: true });
  return {
    visibility,
    toggleBall(seq: number) {
      setVisibility((v) => {
        const hidden = new Set(v.hidden);
        if (!hidden.delete(seq)) hidden.add(seq);
        return { ...v, hidden };
      });
    },
    togglePlan() {
      setVisibility((v) => ({ ...v, plan: !v.plan }));
    },
    showBalls(seqs: number[] | null) {
      setVisibility((v) => ({ ...v, hidden: new Set(seqs ?? []) }));
    },
  };
}

/**
 * Several balls in every view at once, so release, line, length and bounce
 * can be compared at a glance. The main view is behind the bowler or the
 * keeper's view. The focused ball (if any) is drawn bowled against aimed; the
 * rest are faint, numbered and coloured by outcome, and any can be switched
 * off. Every track is shown in `hand`'s frame, so balls to left- and
 * right-handers share one pitch.
 */
export function OverTrackingViews({ view, hand, batterHeight, balls, focus, plan, animate, label, withOver = false, aside, visibility }: { view: MatchView; hand: Handedness; batterHeight?: number; balls: NumberedBall[]; focus: number | null; plan?: BallTrack; animate: boolean; label: string; withOver?: boolean; aside?: React.ReactNode; visibility?: Visibility }) {
  const [main, setMain] = useState<TrackView>("behind");
  const hidden = visibility?.hidden ?? new Set<number>();
  const showPlan = plan !== undefined && (visibility?.plan ?? true);
  const layers: TrackLayer[] = [];
  const shown = balls.filter((ball) => ball.delivery.record.seq === focus || !hidden.has(ball.delivery.record.seq));
  for (const ball of shown) {
    const { record, tracking } = ball.delivery;
    const from = findPlayer(view, record.striker)?.bats ?? hand;
    const tag = ballName(ball, withOver);
    if (record.seq === focus) {
      layers.push({ track: trackForHand(tracking.intended, from, hand), kind: "intended" }, { track: trackForHand(tracking.actual, from, hand), kind: "actual", tag });
    } else {
      layers.push({ track: trackForHand(tracking.actual, from, hand), kind: "ball", tag, tone: deliveryKind(record) });
    }
  }
  if (plan && showPlan) layers.push({ track: plan, kind: "plan" });
  const kinds: TrackKind[] = [];
  if (showPlan) kinds.push("plan");
  if (shown.some((b) => b.delivery.record.seq === focus)) kinds.push("actual", "intended");
  if (shown.some((b) => b.delivery.record.seq !== focus)) kinds.push("ball");
  const drawing = (key: TrackView) => (
    <TrackDrawing key={`${key}-${focus ?? "all"}`} hand={hand} batterHeight={batterHeight} view={key} animate={animate} layers={layers} label={`${label}, ${SPOKEN[key]}`} />
  );
  return (
    <div className="over-tracking-views">
      <figure className="over-view over-view-main">
        <figcaption>
          <ViewSwitch value={main} onChange={setMain} views={["behind", "keeper"]} />
        </figcaption>
        {drawing(main)}
      </figure>
      {(["pitch", "side"] as const).map((key) => (
        <figure key={key} className={`over-view over-view-${key}`}>
          <figcaption>{NAMES[key]}</figcaption>
          {drawing(key)}
        </figure>
      ))}
      <div className="over-aside">
        <TrackLegend kinds={kinds} />
        {kinds.includes("ball") && (
          <ul className="tone-legend" aria-label="Outcome colours">
            <li className="tone-ordinary">Runs or dot</li>
            <li className="tone-boundary">Boundary</li>
            <li className="tone-wicket">Wicket</li>
            <li className="tone-extra">Extra</li>
          </ul>
        )}
        {aside}
      </div>
    </div>
  );
}

/**
 * The balls to compare: a checkbox to switch each one (and the planned ball)
 * on or off, and the ball itself to bring into focus.
 */
export function BallStrip({ view, hand, balls, focus, onFocus, withOver = false, visibility, onToggle, onShowBalls, onTogglePlan }: { view: MatchView; hand: Handedness; balls: NumberedBall[]; focus: number | null; onFocus(seq: number | null): void; withOver?: boolean; visibility: Visibility; onToggle(seq: number): void; onShowBalls(hidden: number[] | null): void; onTogglePlan?: () => void }) {
  const seqs = balls.map((ball) => ball.delivery.record.seq);
  return (
    <div className="ball-strip" role="group" aria-label="Balls to compare">
      {onTogglePlan && (
        <label className="ball-strip-plan">
          <input type="checkbox" checked={visibility.plan} onChange={onTogglePlan} />
          New plan
        </label>
      )}
      <button type="button" className="ball-strip-all" aria-pressed={focus === null} onClick={() => onFocus(null)}>
        Overview
      </button>
      <button type="button" className="ball-strip-bulk" onClick={() => onShowBalls(null)} disabled={visibility.hidden.size === 0}>
        Show all
      </button>
      <button type="button" className="ball-strip-bulk" onClick={() => onShowBalls(seqs)} disabled={seqs.every((seq) => visibility.hidden.has(seq))}>
        Hide all
      </button>
      {balls.map((ball) => {
        const { record, commentary } = ball.delivery;
        const other = findPlayer(view, record.striker);
        const name = ballName(ball, withOver);
        const shown = !visibility.hidden.has(record.seq);
        return (
          <div key={record.seq} className={`ball-strip-item${shown ? "" : " is-hidden"}`}>
            <input type="checkbox" aria-label={`Show ball ${name}`} checked={shown} onChange={() => onToggle(record.seq)} />
            <button
              type="button"
              aria-pressed={focus === record.seq}
              title={commentary}
              onClick={() => {
                if (!shown) onToggle(record.seq);
                onFocus(focus === record.seq ? null : record.seq);
              }}
            >
              <span className="ball-strip-number">{name}</span>
              <span className={`ball-chip ${deliveryKind(record)}`}>{deliveryLabel(record)}</span>
              <span className="ball-strip-label">
                {record.intent.label}
                {other && other.bats !== hand ? ` · ${other.bats === "Left" ? "LHB" : "RHB"}` : ""}
              </span>
            </button>
          </div>
        );
      })}
    </div>
  );
}

/** What one ball did against its aim, in words, with review panels for pad impacts. */
export function BallDetails({ delivery, view, name }: { delivery: DeliveryEvent; view: MatchView; name: string }) {
  const { record, tracking } = delivery;
  const bowler = findPlayer(view, record.bowler);
  const striker = findPlayer(view, record.striker);
  return (
    <div className="ball-details">
      <p className="eyebrow">
        Ball {name} · {record.over + 1}.{record.ball} · {bowler?.name ?? "Bowler"} to {striker?.name ?? "batter"} ({striker?.bats === "Left" ? "LHB" : "RHB"})
      </p>
      <p className="tracking-aim">Aimed: {record.intent.label}{record.bowler_reacted ? " (changed in the delivery stride)" : ""}</p>
      <ul className="tracking-summary">
        {describeDelivery(tracking.actual, tracking.intended, isSpinFamily(record.intent.family)).map((line) => <li key={line}>{line}</li>)}
      </ul>
      <p className="ball-details-commentary">{delivery.commentary}</p>
      <LbwPanel track={tracking.actual} decision={reviewDecision(delivery)} />
    </div>
  );
}

/**
 * Every ball of an over tracked together, with the over's balls to focus one
 * at a time and the innings' earlier overs a click away.
 */
export function OverReplay({ deliveries, lastBall, view }: { deliveries: readonly DeliveryEvent[]; lastBall: DeliveryEvent; view: MatchView }) {
  const innings = lastBall.record.innings;
  const overs = [...new Set(deliveries.filter((d) => d.record.innings === innings).map((d) => d.record.over))].sort((a, b) => a - b);
  const [over, setOver] = useState(lastBall.record.over);
  const [focus, setFocus] = useState<number | null>(lastBall.record.seq);
  const reduced = usePrefersReducedMotion();
  const shown = useVisibility();
  const balls = ballsOfOver(deliveries, innings, over);
  const focused = balls.find((b) => b.delivery.record.seq === focus);
  const reference = focused ?? balls.at(-1);
  const striker = reference ? findPlayer(view, reference.delivery.record.striker) : null;
  const hand = striker?.bats ?? "Right";
  const bowler = balls[0] ? findPlayer(view, balls[0].delivery.record.bowler) : null;
  const index = overs.indexOf(over);
  const goTo = (next: number | undefined) => {
    if (next === undefined) return;
    setOver(next);
    setFocus(null);
  };
  return (
    <div className="over-replay">
      <div className="over-replay-head">
        <button type="button" disabled={index <= 0} onClick={() => goTo(overs[index - 1])} aria-label="Previous over">‹</button>
        <h3>Over {over + 1}{bowler ? ` · ${bowler.name}` : ""}</h3>
        <button type="button" disabled={index < 0 || index >= overs.length - 1} onClick={() => goTo(overs[index + 1])} aria-label="Next over">›</button>
      </div>
      <BallStrip view={view} hand={hand} balls={balls} focus={focus} onFocus={setFocus} visibility={shown.visibility} onToggle={shown.toggleBall} onShowBalls={shown.showBalls} />
      <OverTrackingViews
        view={view}
        hand={hand}
        batterHeight={striker?.physical.height_m}
        balls={balls}
        focus={focus}
        animate={!reduced}
        visibility={shown.visibility}
        label={`Ball tracking of over ${over + 1}`}
        aside={
          focused ? (
            <BallDetails delivery={focused.delivery} view={view} name={String(focused.number)} />
          ) : (
            <p className="plan-caption">All {balls.length} balls of the over, drawn as {striker?.name ?? "the striker"} ({hand === "Left" ? "LHB" : "RHB"}) sees them. Choose a ball to see it bowled against where it was aimed.</p>
          )
        }
      />
    </div>
  );
}
