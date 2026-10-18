"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import type { End, FieldPreview, FieldSetting, MatchView, Player } from "@cricket-sim/engine";
import type { MatchController, MatchState } from "@/engine/controller";
import { bowlerAtBottomFlip, boundaryMarks, stumpsAt } from "@/game/ground-geometry";
import { drawBoundaryMarks, drawDelivery, drawStaticGround, groundCamera, type GroundCamera } from "./draw-ground";
import { FieldOverlay, type FieldPeople } from "./field-overlay";

/** The end the striker is at for what the ground is showing. */
export function shownStrikerEnd(state: MatchState, view: MatchView): End {
  if (state.status === "presenting" && state.delivery) return state.delivery.timeline.striker_end;
  return view.live?.striker_end ?? state.delivery?.timeline.striker_end ?? "B";
}

/** The batters, bowler and keeper for the next ball. */
export function fieldPeople(view: MatchView): FieldPeople {
  const live = view.live;
  if (!live) return {};
  const batting = view.teams[live.batting]?.players ?? [];
  const bowling = view.teams[live.bowling]?.players ?? [];
  const find = (players: Player[], id: number | null) => players.find((player) => player.id === id);
  return {
    striker: find(batting, live.striker),
    nonStriker: find(batting, live.non_striker),
    bowler: find(bowling, live.bowler),
    keeper: bowling.find((player) => player.role === "WicketKeeper"),
  };
}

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
  /** The captain is planning: their field is drawn into the field slot. */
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

  // Before an AI side's ball, fetch the field it is about to set.
  useEffect(() => {
    if (!awaiting || planning) return;
    let live = true;
    // Optional context: if it cannot be resolved, the ground simply shows the last ball.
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
          // The canvas is empty while the stage shows another view.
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
  const people = fieldPeople(view);
  return (
    <section className="ground-panel" aria-label="Live ground view">
      <div className="ground-heading">
        <span className="eyebrow">
          {state.status === "presenting"
            ? state.paused
              ? "PLAYBACK PAUSED"
              : "BALL IN PLAY"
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
          aria-label={`Top-down view of ${view.venue.ground}, bowler's end (end ${strikerEnd === "A" ? "B" : "A"}) at the bottom. ${delivery ? `Delivery ${delivery.record.over}.${delivery.record.ball}.` : "No delivery has been bowled yet."}`}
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
            label={`Field set for the next ball: ${autoField.setting.name}`}
          />
        )}
      </div>
      <div className="ground-footer">
        <details className="field-positions">
          <summary>Player positions · {fielders.length} fielders</summary>
          <ul>
            {fielders.map((track) => (
              <li key={track.player}>
                {players.get(track.player)?.name}: {track.position}
              </li>
            ))}
          </ul>
        </details>
        <div className="ground-legend">
          <span>● Fielder</span>
          <span>■ Keeper</span>
          <span>▲ Bowler</span>
          <span className="batter-key">◎ Striker</span>
          <span>○ Bounce</span>
          <span>× Contact</span>
          <span>┄ Return throw</span>
        </div>
      </div>
    </section>
  );
}
