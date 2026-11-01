"use client";

import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import type { FieldSetting } from "@cricket-sim/engine";
import Link from "next/link";
import { recommended, recommendedSubstitution } from "@cricket-sim/engine";
import { useGame } from "@/components/game-provider";
import type { MatchController } from "@/engine/controller";
import { TossPanel } from "@/components/panels/toss-panel";
import { LiveDecisionPanel } from "@/components/panels/live-decisions";
import { TeamSheetPanel } from "@/components/panels/team-sheet-panel";
import { Scoreboard } from "./scoreboard";
import { CommentaryFeed } from "./commentary-feed";
import { MatchAnalysis } from "./match-analysis";
import { MatchStage } from "./match-stage";
import { SimulationControls } from "./playback-controls";
import { FullscreenButton } from "./fullscreen-button";
import { ThemeToggle } from "@/components/theme-toggle";
import type { GroundCamera } from "@/components/ground/draw-ground";
import { recordField, savedFields } from "@/game/field-book";
import { bowlingEnd } from "@/game/ground-geometry";
import { readFieldBook, writeFieldBook } from "@/storage/matches";
import { findPlayer, formatLabel, resultText } from "@/game/format";
import { MatchExportButton } from "./match-export-button";

export function MatchDesk({ id }: { id: string }) {
  const { active } = useGame();
  if (!active || active.id !== id)
    return (
      <main id="main" className="loading-state">
        <p className="eyebrow">THE PAVILION</p>
        <h1>No active match on this device.</h1>
        <p>
          This match session has ended. Start a new match to take the field.
        </p>
        <Link className="button primary" href="/new">
          Set up a match ↗
        </Link>
      </main>
    );
  return <LiveMatch id={id} controller={active.controller} />;
}

function LiveMatch({ id, controller }: { id: string; controller: MatchController }) {
  const { runtime } = useGame();
  const state = useSyncExternalStore(
    controller.subscribe,
    controller.getSnapshot,
    controller.getSnapshot,
  );
  const [fieldSlot, setFieldSlot] = useState<HTMLDivElement | null>(null);
  const [camera, setCamera] = useState<GroundCamera | null>(null);
  const [fieldBook, setFieldBook] = useState(() => readFieldBook(id));
  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const motion = () => controller.setReducedMotion(media.matches);
    function keyboard(event: KeyboardEvent) {
      const target = event.target;
      if (
        event.code !== "Space" ||
        event.repeat ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        (target instanceof HTMLElement &&
          (target.closest("input, select, textarea, button, a") ||
            target.isContentEditable))
      )
        return;
      event.preventDefault();
      controller.setPaused(!controller.getSnapshot().paused);
    }
    motion();
    media.addEventListener("change", motion);
    window.addEventListener("keydown", keyboard);
    return () => {
      media.removeEventListener("change", motion);
      window.removeEventListener("keydown", keyboard);
    };
  }, [controller]);

  const { view } = state;
  // Only balls already presented: the one being animated is not spoiled.
  const deliveries = useMemo(
    () => state.events.flatMap((event) => (event.type === "delivery" ? [event.delivery] : [])),
    [state.events],
  );
  const [tossCall, setTossCall] = useState<"Heads" | "Tails" | null>(null);
  const [tossRevealed, setTossRevealed] = useState(false);
  const [tossAnimating, setTossAnimating] = useState(false);
  const [tossDismissed, setTossDismissed] = useState(false);
  const bowl = state.status === "awaiting" && state.view?.waiting[0]?.type === "bowl" ? state.view.waiting[0] : undefined;
  const liveEnd = state.view?.live?.striker_end;
  const saved = useMemo(
    () => (bowl && liveEnd ? savedFields(fieldBook, { bowler: bowl.bowler, striker: bowl.striker, end: bowlingEnd(liveEnd) }) : []),
    [fieldBook, bowl, liveEnd],
  );
  if (!view) return null;
  const lastBall = deliveries.at(-1);
  const decision = state.status === "awaiting" ? view.waiting[0] : undefined;
  const fieldKey =
    decision?.type === "bowl" && view.live
      ? { bowler: decision.bowler, striker: decision.striker, end: bowlingEnd(view.live.striker_end) }
      : null;
  const fieldDesk = {
    slot: fieldSlot,
    camera,
    saved: saved,
    save: (field: FieldSetting) => {
      if (!fieldKey) return;
      const book = recordField(fieldBook, fieldKey, field);
      setFieldBook(book);
      writeFieldBook(id, book);
    },
  };
  const busy = state.status === "stepping" || state.status === "presenting";
  const winner = view.teams[view.toss.winner];
  const tossStarted = state.events.some((event) => event.type === "toss_won");
  const userTeam = view.perspective.type === "team"
    ? view.perspective.team
    : null;
  const userWonToss = userTeam !== null && view.toss.winner === userTeam;
  const coinFace = tossCall && (userWonToss ? tossCall : tossCall === "Heads" ? "Tails" : "Heads");
  const planning = decision?.type === "bowl";
  const tossCeremony = tossStarted && userTeam !== null && !tossDismissed;
  // Kept open while a submitted sheet is checked, so a rejected sheet keeps its edits.
  const sheetDecision = state.status === "complete" ? undefined : view.waiting.find((item) => item.type === "team_sheet");
  const sheetTeam = sheetDecision && runtime.catalog.teams.find((team) => team.short === view.teams[sheetDecision.team]?.short);
  const { pitch, weather } = view.venue;
  const auto = decision && (
    <button
      className="auto-button"
      disabled={busy}
      // The AI captain's whole choice: its Impact Player first, when it would make one.
      onClick={() => void controller.advance(recommendedSubstitution(decision) ?? recommended(decision))}
    >
      Auto <span aria-hidden="true">→</span>
    </button>
  );
  return (
    <main id="main" className={`page-shell live-match${planning ? " planning" : ""}`}>
      {sheetDecision && sheetTeam && !tossCeremony && (
        <TeamSheetPanel
          key={sheetDecision.team}
          decision={sheetDecision}
          view={view}
          catalogTeam={sheetTeam}
          disabled={busy}
          error={state.error}
          submit={(command) => void controller.advance(command)}
        />
      )}
      {tossCeremony && (
        <div className="toss-ceremony-backdrop">
          <section className="toss-ceremony" role="dialog" aria-modal="true" aria-labelledby="toss-title">
            <p className="eyebrow">BEFORE THE FIRST BALL</p>
            {!tossCall ? (
              <>
                <h2 id="toss-title">Call the toss.</h2>
                <p>Heads or tails? Your call has a 50% chance of winning.</p>
                <div className="button-row toss-call-buttons">
                  {(["Heads", "Tails"] as const).map((call) => (
                    <button key={call} className="primary" onClick={() => { setTossCall(call); setTossAnimating(true); window.setTimeout(() => { setTossAnimating(false); setTossRevealed(true); }, 1250); }}>{call}</button>
                  ))}
                </div>
              </>
            ) : (
              <>
                <div className={`toss-coin${tossAnimating ? " flipping" : ""}`} aria-hidden="true">
                  <span>{tossRevealed ? coinFace : "?"}</span>
                </div>
                {tossRevealed ? (
                  <>
                    <h2 id="toss-title">{coinFace}! {userWonToss ? "You won the toss." : `${winner?.name ?? "Your opponent"} won the toss.`}</h2>
                    <p>{userWonToss ? "You’ll choose whether to bat or bowl first." : "Your opponent will choose whether to bat or bowl first."}</p>
                    <button className="primary" onClick={() => setTossDismissed(true)}>Continue to the match <span aria-hidden="true">→</span></button>
                  </>
                ) : (
                  <h2 id="toss-title" className="toss-flipping-label">The coin is in the air…</h2>
                )}
              </>
            )}
          </section>
        </div>
      )}
      <header className="match-heading">
        <div className="match-title">
          <h1>
            {view.teams[0]?.short} <span>vs</span> {view.teams[1]?.short}
          </h1>
          <p className="match-conditions">
            <span>{view.venue.ground} · {formatLabel(view.rules).format}</span>
            <span>{pitch.name} · {weather.temperature_c}°C · Wind {weather.wind_speed_ms} m/s</span>
            <span className="toss-note">
              {winner?.name} won the toss
              {view.toss.bat_first === null
                ? "."
                : ` and elected to ${view.toss.bat_first ? "bat" : "bowl"}.`}
            </span>
          </p>
        </div>
        <SimulationControls controller={controller} state={state} />
        <MatchAnalysis view={view} events={state.events} />
        <FullscreenButton />
        <ThemeToggle />
        <Link className="text-link" href="/new">
          ← Pavilion
        </Link>
      </header>
      <Scoreboard state={state} view={view} />
      <div className="live-grid">
        <MatchStage
          controller={controller}
          state={state}
          view={view}
          lastBall={lastBall}
          deliveries={deliveries}
          planning={planning}
          onCamera={setCamera}
          onFieldSlot={setFieldSlot}
        />
        <aside className="match-sidebar" aria-label="Match decisions">
          {state.error && (
            <p className="error" role="alert">
              {state.error}
            </p>
          )}
          {state.summary && (
            <p className="simulation-summary" role="status">
              ↗ {state.summary}
            </p>
          )}
          <section className="panel captain-panel">
            {state.status === "complete" ? (
              <div className="decision-panel" role="status">
                <p className="eyebrow">MATCH COMPLETE</p>
                <h2>{resultText(view)}</h2>
                <MatchExportButton id={id} controller={controller} view={view} events={state.events} />
                <Link href="/new" className="button primary">
                  Play another match ↗
                </Link>
                <details className="verification">
                  <summary>Match verification</summary>
                  <code data-testid="match-hash">{state.hash}</code>
                </details>
              </div>
            ) : decision?.type === "team_sheet" ? (
              <div className="decision-panel" role="status">
                <p className="eyebrow">AFTER THE TOSS</p>
                <h2>Hand in your team sheet.</h2>
                <p>Name your XI and substitutes. The opposition’s sheet is revealed with yours.</p>
              </div>
            ) : decision?.type === "toss" ? (
              <TossPanel
                decision={decision}
                disabled={busy}
                submit={(command) => void controller.advance(command)}
                auto={auto}
              />
            ) : decision ? (
              <LiveDecisionPanel
                decision={decision}
                teamPlayers={view.teams[decision.team]?.players ?? []}
                disabled={busy}
                controller={controller}
                view={view}
                events={deliveries}
                submit={(command) => void controller.advance(command)}
                auto={auto}
                fieldDesk={fieldDesk}
              />
            ) : (
              <div className="decision-panel watching">
                <p className="eyebrow">FROM THE BOUNDARY</p>
                <h2>
                  {state.paused
                    ? "Match paused."
                    : state.status === "presenting"
                      ? "Follow the delivery."
                      : "Watch the match unfold."}
                </h2>
              </div>
            )}
          </section>
          {!planning && (
            <div className="commentary-slot">
              <CommentaryFeed events={state.events} name={(player) => findPlayer(view, player)?.name ?? `Player ${player}`} />
            </div>
          )}
        </aside>
      </div>
    </main>
  );
}
