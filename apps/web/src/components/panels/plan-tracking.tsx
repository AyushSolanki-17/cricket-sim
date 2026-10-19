"use client";

import { useEffect, useRef, useState } from "react";
import type { DeliveryEvent, DeliveryPreview, Handedness, MatchView } from "@cricket-sim/engine";
import { ballsOfOver, comparePlan, spellBalls, trackForHand } from "@/game/tracking";
import { playerName } from "@/components/tracking/ball-tracking";
import { BallDetails, BallStrip, OverTrackingViews, ballName, useVisibility } from "@/components/tracking/over-tracking";

type Scope = "over" | "spell";

type PlanTrackingProps = {
  preview: DeliveryPreview | null;
  view: MatchView;
  hand: Handedness;
  batterHeight?: number;
  deliveries: readonly DeliveryEvent[];
  bowler: number;
  /** The plan's own readout and warnings. */
  readout: React.ReactNode;
  /** Controls that change the plan, so it can be corrected without leaving the window. */
  controls: React.ReactNode;
};

/** The predicted path against this bowler's balls so far, all three views at once. */
function PlanTrackingBody({ preview, view, hand, batterHeight, deliveries, bowler, readout, controls }: PlanTrackingProps) {
  const live = view.live;
  const over = live ? ballsOfOver(deliveries, live.innings, live.over).filter((ball) => ball.delivery.record.bowler === bowler) : [];
  const spell = live ? spellBalls(deliveries, live.innings, bowler) : [];
  const [scope, setScope] = useState<Scope>(over.length > 0 ? "over" : "spell");
  const [focus, setFocus] = useState<number | null>(null);
  const shown = useVisibility();
  const balls = scope === "over" ? over : spell;
  const withOver = scope === "spell";
  const focused = balls.find((ball) => ball.delivery.record.seq === focus);
  const focusedHand = focused ? (playerName(view, focused.delivery.record.striker)?.bats ?? hand) : hand;
  return (
    <div className="tracking-card plan-tracking">
      <div className="plan-tracking-bar">
        <div className="segmented small" role="radiogroup" aria-label="Balls to compare">
          <button type="button" role="radio" aria-checked={scope === "over"} onClick={() => { setScope("over"); setFocus(null); }}>
            This over ({over.length})
          </button>
          <button type="button" role="radio" aria-checked={scope === "spell"} onClick={() => { setScope("spell"); setFocus(null); }}>
            This spell ({spell.length})
          </button>
        </div>
        {balls.length > 0 ? (
          <BallStrip view={view} hand={hand} balls={balls} focus={focus} onFocus={setFocus} withOver={withOver} visibility={shown.visibility} onToggle={shown.toggleBall} onShowBalls={shown.showBalls} onTogglePlan={shown.togglePlan} />
        ) : (
          <p className="plan-caption">{scope === "over" ? "First ball of the over: nothing to compare with yet. Try the spell." : "This bowler hasn't bowled yet."}</p>
        )}
      </div>
      {preview ? (
        <OverTrackingViews
          view={view}
          hand={hand}
          batterHeight={batterHeight}
          balls={balls}
          focus={focus}
          plan={preview.track}
          animate={false}
          withOver={withOver}
          visibility={shown.visibility}
          label="Planned path against this bowler's earlier balls"
          aside={
            <div className="plan-tracking-controls" aria-live="polite">
              {focused && (
                <p className="compare-readout">{comparePlan(preview.track, trackForHand(focused.delivery.tracking.actual, focusedHand, hand), `ball ${ballName(focused, withOver)} as bowled`)}</p>
              )}
              {readout}
              <div className="plan-tracking-actions">{controls}</div>
              {focused && <BallDetails delivery={focused.delivery} view={view} name={ballName(focused, withOver)} />}
            </div>
          }
        />
      ) : (
        <p className="plan-caption">Working out the path…</p>
      )}
    </div>
  );
}

/**
 * The predicted path in a full window: the plan drawn against every ball of
 * the over (or spell) so far, with the controls to correct it alongside.
 */
export function PlanTrackingDialog({ open, onClose, ...props }: PlanTrackingProps & { open: boolean; onClose(): void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    if (open && !element.open) element.showModal();
    if (!open && element.open) element.close();
  }, [open]);
  return (
    <dialog ref={dialog} className="analysis-dialog tracking-dialog tracking-full" aria-label="Predicted path" onClose={onClose}>
      <div className="analysis-head">
        <h2>Predicted path</h2>
        <button onClick={() => dialog.current?.close()}>
          Close <span aria-hidden="true">×</span>
        </button>
      </div>
      {open && <PlanTrackingBody {...props} />}
    </dialog>
  );
}
