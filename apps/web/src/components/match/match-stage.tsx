"use client";

import { useRef, useState } from "react";
import type { DeliveryEvent, MatchView } from "@cricket-sim/engine";
import type { MatchController, MatchState } from "@/engine/controller";
import { GroundView } from "@/components/ground/ground-view";
import type { GroundCamera } from "@/components/ground/draw-ground";
import { OverReplay } from "@/components/tracking/over-tracking";
import { TrackDrawing, type TrackLayer } from "@/components/tracking/ball-tracking";
import { deliveryKind, deliveryLabel } from "@/game/delivery-label";
import { PlaybackControls } from "./playback-controls";
import { PitchConditionCard } from "./pitch-condition-card";
import { HighlightBanner } from "./highlight-banner";
import { CommentaryFeed } from "./commentary-feed";

const BOUNDARY_KEY = "cricket-sim.show-boundary";

function readBoundaryPreference(): boolean {
  try {
    return typeof window !== "undefined" && localStorage.getItem(BOUNDARY_KEY) === "1";
  } catch {
    return false;
  }
}

/** Ball tracking of the over in a full-window dialog, so the desk never rearranges between balls. */
function LastBallTracking({ lastBall, deliveries, view }: { lastBall: DeliveryEvent | undefined; deliveries: readonly DeliveryEvent[]; view: MatchView }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="tracking-button"
        aria-haspopup="dialog"
        disabled={!lastBall}
        onClick={() => {
          setOpen(true);
          dialog.current?.showModal();
        }}
      >
        Ball tracking
      </button>
      <dialog ref={dialog} className="analysis-dialog tracking-dialog tracking-full" aria-label="Ball tracking" onClose={() => setOpen(false)}>
        <div className="analysis-head">
          <h2>Ball tracking</h2>
          <button onClick={() => dialog.current?.close()}>
            Close <span aria-hidden="true">×</span>
          </button>
        </div>
        {open && lastBall && (
          <section className="tracking-card" aria-label="Ball tracking of the over">
            <OverReplay key={`${lastBall.record.innings}-${lastBall.record.seq}`} deliveries={deliveries} lastBall={lastBall} view={view} />
          </section>
        )}
      </dialog>
    </>
  );
}

/** The ground, which always holds the centre of the desk, with ball-level controls. */
export function MatchStage({
  controller,
  state,
  view,
  lastBall,
  deliveries,
  planning,
  onCamera,
  onFieldSlot,
}: {
  controller: MatchController;
  state: MatchState;
  view: MatchView;
  lastBall: DeliveryEvent | undefined;
  deliveries: readonly DeliveryEvent[];
  planning: boolean;
  onCamera(camera: GroundCamera): void;
  onFieldSlot(element: HTMLDivElement | null): void;
}) {
  const [showBoundary, setShowBoundary] = useState(readBoundaryPreference);
  const [stageView, setStageView] = useState<"ground" | "pitch" | "commentary">("ground");
  // Planning happens on the ground: switch back to it when planning starts.
  // Commentary is a stage view so the plan panel can hold every control.
  const [wasPlanning, setWasPlanning] = useState(planning);
  if (planning !== wasPlanning) {
    setWasPlanning(planning);
    if (planning) setStageView("ground");
  }
  const pitchLayers: TrackLayer[] = lastBall
    ? [
        { track: lastBall.tracking.intended, kind: "intended" },
        { track: lastBall.tracking.actual, kind: "actual" },
      ]
    : [];
  const striker = lastBall && view.teams.flatMap((team) => team.players).find((player) => player.id === lastBall.record.striker);
  const highlight = state.highlight && (
    <HighlightBanner
      key={`${state.highlight.delivery.record.innings}-${state.highlight.delivery.record.seq}`}
      highlight={state.highlight}
      view={view}
      reducedMotion={state.reducedMotion}
      onDismiss={controller.dismissHighlight}
    />
  );
  function toggleBoundary(value: boolean) {
    setShowBoundary(value);
    try {
      localStorage.setItem(BOUNDARY_KEY, value ? "1" : "0");
    } catch {
      // A preference only; the switch still works for this visit.
    }
  }
  return (
    <section className="match-stage" aria-label="Match stage">
      <div className="stage-bar">
        <nav className="stage-tabs" aria-label="Match view">
          <button type="button" aria-current={stageView === "ground" ? "page" : undefined} onClick={() => setStageView("ground")}>Ground view</button>
          <button type="button" aria-current={stageView === "pitch" ? "page" : undefined} onClick={() => setStageView("pitch")}>Pitch view</button>
          <button type="button" aria-current={stageView === "commentary" ? "page" : undefined} onClick={() => setStageView("commentary")}>Commentary</button>
        </nav>
        <p className="last-ball" aria-live="polite" title={lastBall?.commentary}>
          {lastBall ? (
            <>
              <span className={`ball-chip ${deliveryKind(lastBall.record)}`}>
                {deliveryLabel(lastBall.record)}
              </span>
              <span className="last-ball-over">
                {lastBall.record.over}.{lastBall.record.ball}
              </span>
              <span className="last-ball-text">{lastBall.commentary}</span>
            </>
          ) : (
            <span className="last-ball-text">Awaiting the opening delivery</span>
          )}
        </p>
        <LastBallTracking lastBall={lastBall} deliveries={deliveries} view={view} />
      </div>
      <div className="stage-body" hidden={stageView !== "ground"}>
        {stageView === "ground" && highlight}
        {/* On the ground itself, so the stage bar stays one line on a small laptop. */}
        <label className="switch boundary-switch">
          <input
            type="checkbox"
            role="switch"
            aria-label="Boundary sizes"
            checked={showBoundary}
            onChange={(event) => toggleBoundary(event.target.checked)}
          />
          <span aria-hidden="true" title="Rope distances from the striker's stumps">Boundaries</span>
        </label>
        <GroundView
          controller={controller}
          state={state}
          view={view}
          planning={planning}
          showBoundary={showBoundary}
          onCamera={onCamera}
          onFieldSlot={onFieldSlot}
        />
      </div>
      {stageView === "pitch" && <div className="pitch-stage-view">
        {highlight}
        <PitchConditionCard view={view} deliveries={deliveries} />
        {lastBall ? <section className="pitch-stage-tracking" aria-label="Latest delivery pitch view">
          <div><p className="eyebrow">LATEST DELIVERY · {lastBall.record.over + 1}.{lastBall.record.ball}</p><h2>{lastBall.record.intent.label}</h2></div>
          <TrackDrawing hand={striker?.bats ?? "Right"} layers={pitchLayers} view="pitch" animate={false} label="Latest delivery, pitch map view" />
          <p className="pitch-stage-caption">Dashed line: intended · Solid line: bowled</p>
        </section> : <p className="pitch-stage-empty">The pitch map will appear after the first delivery.</p>}
      </div>}
      {stageView === "commentary" && <div className="stage-commentary">
        {highlight}
        <CommentaryFeed events={state.events} />
      </div>}
      <PlaybackControls controller={controller} state={state} />
    </section>
  );
}
