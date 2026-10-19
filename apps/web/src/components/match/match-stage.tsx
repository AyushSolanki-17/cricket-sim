"use client";

import { useRef, useState } from "react";
import type { DeliveryEvent, MatchView } from "@cricket-sim/engine";
import type { MatchController, MatchState } from "@/engine/controller";
import { GroundView } from "@/components/ground/ground-view";
import type { GroundCamera } from "@/components/ground/draw-ground";
import { BallTracking } from "@/components/tracking/ball-tracking";
import { deliveryKind, deliveryLabel } from "@/game/delivery-label";
import { PlaybackControls } from "./playback-controls";
import { PitchConditionCard } from "./pitch-condition-card";

const BOUNDARY_KEY = "cricket-sim.show-boundary";

function readBoundaryPreference(): boolean {
  try {
    return typeof window !== "undefined" && localStorage.getItem(BOUNDARY_KEY) === "1";
  } catch {
    return false;
  }
}

/** Last-ball tracking in a dialog, so the desk never rearranges between balls. */
function LastBallTracking({ lastBall, view }: { lastBall: DeliveryEvent | undefined; view: MatchView }) {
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
      <dialog ref={dialog} className="analysis-dialog tracking-dialog" aria-label="Ball tracking" onClose={() => setOpen(false)}>
        <div className="analysis-head">
          <h2>Ball tracking</h2>
          <button onClick={() => dialog.current?.close()}>
            Close <span aria-hidden="true">×</span>
          </button>
        </div>
        {open && lastBall && (
          <section className="tracking-card" aria-label="Ball tracking of the last delivery">
            <BallTracking key={`${lastBall.record.innings}-${lastBall.record.seq}`} delivery={lastBall} view={view} />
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
  planning,
  onCamera,
  onFieldSlot,
}: {
  controller: MatchController;
  state: MatchState;
  view: MatchView;
  lastBall: DeliveryEvent | undefined;
  planning: boolean;
  onCamera(camera: GroundCamera): void;
  onFieldSlot(element: HTMLDivElement | null): void;
}) {
  const [showBoundary, setShowBoundary] = useState(readBoundaryPreference);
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
        <LastBallTracking lastBall={lastBall} view={view} />
        <label className="switch">
          <input
            type="checkbox"
            role="switch"
            checked={showBoundary}
            onChange={(event) => toggleBoundary(event.target.checked)}
          />
          Boundary sizes
        </label>
      </div>
      <div className="stage-body">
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
      <PitchConditionCard view={view} deliveries={deliveries} />
      <PlaybackControls controller={controller} state={state} />
    </section>
  );
}
