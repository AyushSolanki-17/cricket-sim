"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import type { End, FieldPreview, FieldSetting, MatchView } from "@cricket-sim/engine";
import type { MatchController, MatchState } from "@/engine/controller";
import { bowlerAtBottomFlip, boundaryMarks, stumpsAt } from "@/game/ground-geometry";
import { drawBoundaryMarks, drawDelivery, drawStaticGround, groundCamera, type GroundCamera } from "./draw-ground";
import { FieldOverlay, fieldPeople } from "./field-overlay";

/** The end the striker is at for what the ground is showing. */
export function shownStrikerEnd(state: MatchState, view: MatchView): End {
  if (state.status === "presenting" && state.delivery) return state.delivery.timeline.striker_end;
  // Every innings starts with the striker at end A.
  return view.live?.striker_end ?? state.delivery?.timeline.striker_end ?? "A";
}

/** The batters, bowler and keeper for the next ball. */
export function GroundView({
  controller,
  state,
  view,
  planning,
  showBoundary,
  onCamera,
  onFieldSlot,
}: {
  controller: MatchController;
  state: MatchState;
  view: MatchView;
  /** The captain is planning: their field is drawn, and edited, in the field slot. */
  planning: boolean;
  showBoundary: boolean;
  onCamera(camera: GroundCamera): void;
  onFieldSlot(element: HTMLDivElement | null): void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const hideDelivery = useRef(false);
  const [camera, setCamera] = useState<GroundCamera | null>(null);
  const [auto, setAuto] = useState<{ view: MatchView; setting: FieldSetting; preview: FieldPreview } | null>(null);
  const players = useMemo(
    () =>
      new Map(
        view.teams.flatMap((team) =>
          team.players.map((player) => [player.id, player] as const),
        ),
      ),
    [view.teams],
  );
  const strikerEnd = shownStrikerEnd(state, view);
  const flipped = bowlerAtBottomFlip(strikerEnd);
  const awaiting = state.status === "awaiting";

  // Before a ball the ground shows the field: the captain's plan (drawn into
  // the field slot by the plan panel), or the field the engine expects.
  useEffect(() => {
    if (!awaiting || planning) return;
    let live = true;
    // Optional context: if it cannot be resolved, the ground shows the last ball.
    void controller
      .autoField()
      .then(async (setting) => {
        const preview = setting && (await controller.previewField(setting));
        if (live && setting && preview) setAuto({ view, setting, preview });
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [awaiting, planning, controller, view]);
  const autoField = awaiting && !planning && auto?.view === view ? auto : null;
  const fieldShown = (awaiting && planning) || autoField !== null;
  useEffect(() => {
    hideDelivery.current = fieldShown;
  }, [fieldShown]);

  useEffect(() => {
    const surface = canvas.current;
    if (!surface) return;
    const context = surface.getContext("2d");
    if (!context) return;
    const background = document.createElement("canvas");
    const base = background.getContext("2d");
    if (!base) return;
    let camera = groundCamera(view.venue, 600, 600, flipped);
    let animation = 0;
    let visible = !document.hidden;
    let dirty = true;
    let lastState: MatchState | null = null;
    let lastTime = -1;
    let lastHide = false;
    function resize() {
      const width = surface!.clientWidth;
      const height = surface!.clientHeight;
      const ratio = Math.min(window.devicePixelRatio || 1, 2);
      surface!.width = background.width = Math.round(width * ratio);
      surface!.height = background.height = Math.round(height * ratio);
      context!.setTransform(ratio, 0, 0, ratio, 0, 0);
      base!.setTransform(ratio, 0, 0, ratio, 0, 0);
      camera = groundCamera(view.venue, width, height, flipped);
      if (width > 0 && height > 0) {
        drawStaticGround(base!, view.venue, camera);
        if (showBoundary)
          drawBoundaryMarks(base!, boundaryMarks(view.venue.boundary, strikerEnd, view.venue.pitch_length), stumpsAt(strikerEnd, view.venue.pitch_length), camera);
      }
      dirty = true;
    }
    function draw(timestamp: number) {
      if (visible) {
        const time = controller.frame(timestamp);
        const current = controller.getSnapshot();
        const hide = hideDelivery.current && current.status !== "presenting";
        if (dirty || current !== lastState || time !== lastTime || hide !== lastHide) {
          if (background.width > 0 && background.height > 0) {
            context!.clearRect(0, 0, camera.width, camera.height);
            context!.drawImage(
              background,
              0,
              0,
              background.width,
              background.height,
              0,
              0,
              camera.width,
              camera.height,
            );
            // Between balls the set field is drawn over the ground instead.
            if (current.delivery && !hide)
              drawDelivery(context!, current.delivery, time, camera, players);
            dirty = false;
          }
          surface!.dataset.time = time.toFixed(3);
          surface!.dataset.playback = current.status;
          surface!.dataset.paused = String(current.paused);
          surface!.dataset.seq = String(current.delivery?.record.seq ?? 0);
          lastState = current;
          lastTime = time;
          lastHide = hide;
        }
      }
      animation = requestAnimationFrame(draw);
    }
    function visibility() {
      visible = !document.hidden;
      controller.suspend();
    }
    const observer = new ResizeObserver(() => {
      resize();
      setCamera(camera);
      onCamera(camera);
    });
    observer.observe(surface);
    document.addEventListener("visibilitychange", visibility);
    resize();
    animation = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(animation);
      observer.disconnect();
      document.removeEventListener("visibilitychange", visibility);
      controller.suspend();
    };
  }, [controller, players, view.venue, flipped, strikerEnd, showBoundary, onCamera]);

  const delivery = state.delivery;
  const fielders = delivery?.timeline.fielders ?? [];
  // While a bowler is chosen, the suggested field is for the recommended one.
  const choosing = view.waiting[0]?.type === "choose_bowler" ? view.waiting[0] : undefined;
  const people = choosing ? { ...fieldPeople(view), bowler: players.get(choosing.recommended) } : fieldPeople(view);
  return (
    <section className="ground-panel" aria-label="Live ground view">
      <div className="ground-heading">
        <span className="eyebrow">
          {state.status === "presenting"
            ? state.paused
              ? "PLAYBACK PAUSED"
              : "BALL IN PLAY"
            : autoField && choosing
              ? "SUGGESTED FIELD FOR THE NEXT OVER"
              : fieldShown
                ? "FIELD SET FOR THE NEXT BALL"
                : "TACTICAL VIEW"}
        </span>
      </div>
      <div className="ground-stage">
        <canvas
          ref={canvas}
          className="ground-canvas"
          role="img"
          aria-label={`Top-down view of ${view.venue.ground}, bowler's end (${view.venue.ends[strikerEnd === "A" ? 1 : 0]}) at the bottom. ${delivery ? `Delivery ${delivery.record.over}.${delivery.record.ball}.` : "No delivery has been bowled yet."}`}
          data-testid="ground"
          data-fielders={fielders.length}
          data-striker-end={strikerEnd}
        />
        <div className="field-slot" ref={onFieldSlot} hidden={!(awaiting && planning)} />
        {autoField && camera && (
          <FieldOverlay
            camera={camera}
            venue={view.venue}
            positions={autoField.preview.positions}
            players={players}
            people={people}
            strikerEnd={strikerEnd}
            keeperUp={autoField.setting.keeper_up}
            editable={false}
            label={`${choosing ? "Suggested field for the next over" : "Field set for the next ball"}: ${autoField.setting.name}`}
          />
        )}
      </div>
      <div className="ground-footer">
        {/* The canvas is one image, so fielder positions also need a text list. */}
        {fielders.length > 0 && (
          <details className="field-positions">
            <summary>{fielders.length} fielders</summary>
            <ul>
              {fielders.map((track) => (
                <li key={track.player}>
                  {players.get(track.player)?.name}: {track.position}
                </li>
              ))}
            </ul>
          </details>
        )}
        <details className="ground-key">
          <summary>Key</summary>
          <div className="ground-legend">
            <span>● Fielder</span>
            <span>■ Keeper</span>
            <span>▲ Bowler</span>
            <span className="umpire-key"><b>U</b> Umpire</span>
            <span className="batter-key">◎ Striker</span>
            <span>○ Bounce</span>
            <span>× Contact</span>
            <span>┄ Return throw</span>
          </div>
        </details>
      </div>
    </section>
  );
}
