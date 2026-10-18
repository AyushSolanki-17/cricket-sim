import type { MatchController, MatchState } from "@/engine/controller";
import type { PlaybackSpeed } from "@/game/playback";

/** Ball-level controls, under the stage. */
export function PlaybackControls({
  controller,
  state,
}: {
  controller: MatchController;
  state: MatchState;
}) {
  const busy = state.status === "stepping";
  const complete = state.status === "complete";
  return (
    <section className="playback-controls" aria-label="Match playback">
      <button
        disabled={complete || busy}
        onClick={() => controller.setPaused(!state.paused)}
        aria-pressed={state.paused}
        aria-keyshortcuts="Space"
      >
        {state.paused ? "▶ Play" : "Ⅱ Pause"}
      </button>
      <fieldset disabled={complete}>
        <legend>Speed</legend>
        <div className="speed-options">
          {([0.5, 1, 2, 4, "skip"] as const).map((speed: PlaybackSpeed) => (
            <button
              key={speed}
              aria-pressed={state.speed === speed}
              onClick={() => controller.setSpeed(speed)}
            >
              {speed === "skip" ? "Skip" : `${speed}×`}
            </button>
          ))}
        </div>
      </fieldset>
      <button
        disabled={state.status !== "presenting"}
        onClick={controller.skipCurrent}
      >
        Skip this ball
      </button>
      <span className="playback-hint">
        {state.reducedMotion
          ? "Reduced motion · static trajectories"
          : "Space: play / pause"}
      </span>
    </section>
  );
}

/** Match-level controls, in the match bar. */
export function SimulationControls({
  controller,
  state,
}: {
  controller: MatchController;
  state: MatchState;
}) {
  const busy = state.status === "stepping";
  const complete = state.status === "complete";
  return (
    <div className="simulation-controls" role="group" aria-label="Simulate">
      <span>Simulate</span>
      <button
        aria-label="To my next decision"
        disabled={busy || complete || state.status === "awaiting"}
        onClick={() => void controller.simulate("next")}
      >
        Next decision
      </button>
      <button
        aria-label="Simulate innings"
        disabled={busy || complete}
        onClick={() => void controller.simulate("innings")}
      >
        Innings
      </button>
      <button
        aria-label="Simulate to end"
        disabled={busy || complete}
        onClick={() => void controller.simulate("end")}
      >
        To end
      </button>
    </div>
  );
}
