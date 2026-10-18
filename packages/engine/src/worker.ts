/**
 * Engine worker entry point. Load it as a module worker, e.g. in Next.js:
 *
 * ```ts
 * // app/engine.worker.ts
 * import "@cricket-sim/engine/worker";
 *
 * // in a client component
 * const worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
 * const engine = await EngineWorker.connect(worker);
 * ```
 */

import { CommandRejected, MatchClient, SessionFailed, getCatalog, initEngine } from "./index.js";
import type { Request, Response, WireError } from "./protocol.js";

declare const self: DedicatedWorkerGlobalScope;

const sessions = new Map<number, MatchClient>();
let nextSession = 1;

function wire(e: unknown): WireError {
  if (e instanceof CommandRejected) return { kind: "command", error: e.error };
  if (e instanceof SessionFailed) return { kind: "session", error: e.error };
  return { kind: "internal", message: e instanceof Error ? e.message : String(e) };
}

function session(id: number): MatchClient {
  const s = sessions.get(id);
  if (!s) throw new Error(`no match ${id} in this worker`);
  return s;
}

async function handle(req: Request): Promise<unknown> {
  switch (req.op) {
    case "init":
      await initEngine(req.wasm);
      return null;
    case "create": {
      await initEngine();
      const id = nextSession++;
      sessions.set(id, MatchClient.create(req.config as never));
      return id;
    }
    case "catalog":
      await initEngine();
      return getCatalog();
    case "load": {
      await initEngine();
      const id = nextSession++;
      sessions.set(id, MatchClient.load(req.saved as never));
      return id;
    }
    case "call": {
      const s = session(req.session);
      return (s[req.method] as (...args: unknown[]) => unknown).apply(s, req.args);
    }
    case "dispose":
      sessions.get(req.session)?.dispose();
      sessions.delete(req.session);
      return null;
  }
}

self.addEventListener("message", (event: MessageEvent<Request>) => {
  const req = event.data;
  handle(req).then(
    (value) => self.postMessage({ id: req.id, ok: true, value } satisfies Response),
    (e) => self.postMessage({ id: req.id, ok: false, error: wire(e) } satisfies Response),
  );
});
