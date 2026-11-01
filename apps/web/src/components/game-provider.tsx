"use client";

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { usePathname } from "next/navigation";
import type { ReactNode } from "react";
import type { Catalog, MatchConfig, TeamView } from "@cricket-sim/engine";
import type { SavedMatch } from "@cricket-sim/engine";
import type { EngineWorker } from "@cricket-sim/engine/worker-client";
import { connectEngine } from "@/engine/connect";
import { MatchController } from "@/engine/controller";
import { createConfig } from "@/game/config";
import { errorText } from "@/game/format";
import { buildMatchUpload } from "@/game/match-upload";
import { enqueueMatchUpload, flushMatchOutbox } from "@/storage/match-outbox";
import { readStoredMatch, writeStoredMatch, type StoredMatch } from "@/storage/matches";

type Runtime = { engine: EngineWorker; catalog: Catalog; squads: TeamView[] };
type ActiveMatch = { id: string; controller: MatchController; stopAutosave?: () => void };
type GameContext = {
  runtime: Runtime;
  active: ActiveMatch | null;
  savedMatch: StoredMatch | null;
  start(config: MatchConfig): Promise<string>;
  resume(): Promise<string>;
  leave(): Promise<void>;
};

const Context = createContext<GameContext | null>(null);

export function GameProvider({ children }: { children: ReactNode }) {
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [active, setActive] = useState<ActiveMatch | null>(null);
  const [savedMatch, setSavedMatch] = useState<StoredMatch | null>(null);
  const pathname = usePathname();
  const initialPath = useRef(pathname);
  const previousPath = useRef(pathname);

  useEffect(() => {
    let cancelled = false;
    let connection: EngineWorker | undefined;
    void (async () => {
      try {
        connection = await connectEngine();
        if (cancelled) return connection.terminate();
        const catalog = await connection.catalog();
        const first = catalog.teams[0];
        const second = catalog.teams[1];
        const ground = catalog.grounds[0];
        const pitch = catalog.pitches[0];
        if (!first || !second || !ground || !pitch)
          throw new Error("The bundled catalog is incomplete.");
        const preview = await connection.create(
          createConfig(catalog, {
            rules: "ipl",
            team: first.short,
            opponent: second.short,
            controller: "ai",
            ground: ground.name,
            pitch: pitch.key,
            pitchProfile: pitch.profile,
            weather: { temperature_c: 29, pressure_hpa: 1008, humidity: 0.62, cloud_cover: 0.15, wind_speed_ms: 3, wind_toward_deg: 40, dew: 0.35 },
            seed: "0",
            lineups: {},
            keepers: {},
            captains: {},
          }),
        );
        let squads: TeamView[];
        try {
          squads = (await preview.view()).teams;
        } finally {
          await preview.dispose();
        }
        if (!cancelled) {
          setRuntime({ engine: connection, catalog, squads });
          const stored = readStoredMatch();
          setSavedMatch(stored);
          const routeId = /^\/match\/([^/]+)$/.exec(initialPath.current)?.[1];
          if (stored && routeId === stored.id) {
            const match = await connection.load(stored.saved);
            const human = stored.saved.config.controllers.indexOf("human");
            const controller = new MatchController(match, human < 0 ? { type: "spectator" } : { type: "team", team: human });
            controller.setReducedMotion(window.matchMedia("(prefers-reduced-motion: reduce)").matches);
            await controller.restore();
            if (!cancelled) setActive({ id: stored.id, controller, stopAutosave: watchAutosave(controller, stored.id, setSavedMatch) });
            else await controller.dispose();
          }
        }
      } catch (cause) {
        connection?.terminate();
        if (!cancelled) setError(errorText(cause));
      }
    })();
    return () => {
      cancelled = true;
      connection?.terminate();
    };
  }, [attempt]);

  // Completed matches wait in the outbox until the archive accepts them.
  useEffect(() => {
    const flush = () => void flushMatchOutbox();
    flush();
    window.addEventListener("online", flush);
    return () => window.removeEventListener("online", flush);
  }, []);

  const leave = useCallback(async () => {
    if (active) {
      active.stopAutosave?.();
      await active.controller.dispose();
    }
    setActive(null);
  }, [active]);

  useEffect(() => {
    const leftMatch =
      previousPath.current.startsWith("/match/") &&
      !pathname.startsWith("/match/");
    previousPath.current = pathname;
    if (leftMatch) void leave();
  }, [pathname, leave]);

  async function start(config: MatchConfig): Promise<string> {
    if (!runtime) throw new Error("The engine is still loading.");
    const match = await runtime.engine.create(config);
    const human = config.controllers.indexOf("human");
    const controller = new MatchController(
      match,
      human < 0 ? { type: "spectator" } : { type: "team", team: human },
    );
    controller.setReducedMotion(
      window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    );
    try {
      await controller.advance();
      const failure = controller.getSnapshot().error;
      if (failure) throw new Error(failure);
      await leave();
      const id = crypto.randomUUID();
      setActive({ id, controller, stopAutosave: watchAutosave(controller, id, setSavedMatch) });
      return id;
    } catch (cause) {
      await controller.dispose();
      throw cause;
    }
  }

  async function resume(): Promise<string> {
    if (!runtime) throw new Error("The engine is still loading.");
    const stored = readStoredMatch();
    if (!stored) throw new Error("There is no saved match to resume.");
    const match = await runtime.engine.load(stored.saved);
    const human = stored.saved.config.controllers.indexOf("human");
    const controller = new MatchController(match, human < 0 ? { type: "spectator" } : { type: "team", team: human });
    controller.setReducedMotion(window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    try {
      await controller.restore();
      await leave();
      setActive({ id: stored.id, controller, stopAutosave: watchAutosave(controller, stored.id, setSavedMatch) });
      window.history.pushState(null, "", `/match/${stored.id}`);
      return stored.id;
    } catch (cause) {
      await controller.dispose();
      throw cause;
    }
  }

  if (error)
    return (
      <main id="main" className="loading-state">
        <p className="eyebrow">ENGINE UNAVAILABLE</p>
        <h1>Couldn’t load the match engine.</h1>
        <p role="alert">{error}</p>
        <button
          onClick={() => {
            setError(null);
            setAttempt((value) => value + 1);
          }}
        >
          Try again
        </button>
      </main>
    );
  if (!runtime)
    return (
      <main id="main" className="loading-state" role="status">
        <span className="loader" />
        <p className="eyebrow">CRICKET TACTICS</p>
        <h1>Preparing the pavilion.</h1>
        <p>Loading the local match engine and squads…</p>
      </main>
    );
  return (
    <Context value={{ runtime, active, savedMatch, start, resume, leave }}>{children}</Context>
  );
}

function watchAutosave(controller: MatchController, id: string, update: (value: StoredMatch | null) => void): () => void {
  let savedEvents = controller.getSnapshot().events.length;
  let uploaded = false;
  let queue = Promise.resolve();
  const persist = () => {
    queue = queue.then(async () => {
      try {
        const value: StoredMatch = { id, saved: await controller.save() as SavedMatch, savedAt: new Date().toISOString() };
        writeStoredMatch(value);
        update(value);
        if (!uploaded && controller.getSnapshot().status === "complete") {
          uploaded = true;
          enqueueMatchUpload(buildMatchUpload(id, value.saved));
          void flushMatchOutbox();
        }
      } catch {
        // A failed browser storage write must not interrupt the match.
      }
    });
  };
  const unsubscribe = controller.subscribe(() => {
    const count = controller.getSnapshot().events.length;
    if (count !== savedEvents) {
      savedEvents = count;
      persist();
    }
  });
  persist();
  return unsubscribe;
}

export function useGame(): GameContext {
  const context = useContext(Context);
  if (!context) throw new Error("Game components must be inside GameProvider.");
  return context;
}
