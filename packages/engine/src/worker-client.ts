/**
 * Promise-based client for an engine running in a Web Worker (see `./worker`).
 * Same API as `MatchClient`, with every method returning a promise, and the
 * same typed errors (`CommandRejected`, `SessionFailed`).
 */

import type { Catalog, DeliveryIntent, FieldSetting, FieldSpot, MatchConfig, Perspective, SavedMatch, Command } from "./generated/index.js";
import { CommandRejected, SessionFailed, type MatchApi } from "./index.js";
import type { MatchMethod, Request, Response, WireError } from "./protocol.js";

export type AsyncMatchApi = { [K in keyof MatchApi]: (...args: Parameters<MatchApi[K]>) => Promise<ReturnType<MatchApi[K]>> };

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;

function toError(e: WireError): Error {
  switch (e.kind) {
    case "command":
      return new CommandRejected(e.error as never);
    case "session":
      return new SessionFailed(e.error as never);
    case "internal":
      return new Error(e.message);
  }
}

/** A connection to an engine worker. One worker can host many matches. */
export class EngineWorker {
  private nextId = 1;
  private inflight = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();

  private constructor(private readonly worker: Worker) {
    worker.addEventListener("message", (event: MessageEvent<Response>) => {
      const res = event.data;
      const p = this.inflight.get(res.id);
      if (!p) return;
      this.inflight.delete(res.id);
      if (res.ok) p.resolve(res.value);
      else p.reject(toError(res.error));
    });
    worker.addEventListener("error", (event) => {
      const err = new Error(`engine worker failed: ${event.message}`);
      for (const p of this.inflight.values()) p.reject(err);
      this.inflight.clear();
    });
  }

  /** Connect and load the engine inside the worker. `wasmUrl` overrides where the `.wasm` is fetched from. */
  static async connect(worker: Worker, wasmUrl?: string): Promise<EngineWorker> {
    const engine = new EngineWorker(worker);
    await engine.request({ op: "init", wasm: wasmUrl });
    return engine;
  }

  request(msg: DistributiveOmit<Request, "id">): Promise<unknown> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.inflight.set(id, { resolve, reject });
      this.worker.postMessage({ ...msg, id } as Request);
    });
  }

  async create(config: MatchConfig): Promise<WorkerMatchClient> {
    return new WorkerMatchClient(this, (await this.request({ op: "create", config })) as number);
  }

  /** Read bundled content without loading WebAssembly on the main thread. */
  async catalog(): Promise<Catalog> {
    return (await this.request({ op: "catalog" })) as Catalog;
  }

  async load(saved: SavedMatch): Promise<WorkerMatchClient> {
    return new WorkerMatchClient(this, (await this.request({ op: "load", saved })) as number);
  }

  terminate(): void {
    this.worker.terminate();
  }
}

export class WorkerMatchClient implements AsyncMatchApi {
  constructor(
    private readonly engine: EngineWorker,
    readonly id: number,
  ) {}

  private call<K extends MatchMethod>(method: K, ...args: Parameters<MatchApi[K]>): Promise<ReturnType<MatchApi[K]>> {
    return this.engine.request({ op: "call", session: this.id, method, args }) as Promise<ReturnType<MatchApi[K]>>;
  }

  pending() {
    return this.call("pending");
  }
  submit(command: Command) {
    return this.call("submit", command);
  }
  step() {
    return this.call("step");
  }
  run(maxDeliveries?: number) {
    return this.call("run", maxDeliveries);
  }
  view(perspective?: Perspective) {
    return this.call("view", perspective);
  }
  previewDelivery(team: number, intent: DeliveryIntent) {
    return this.call("previewDelivery", team, intent);
  }
  previewField(field: FieldSetting) {
    return this.call("previewField", field);
  }
  autoField() {
    return this.call("autoField");
  }
  fieldSpot(x: number, y: number) {
    return this.call("fieldSpot", x, y);
  }
  spotToGround(spot: FieldSpot) {
    return this.call("spotToGround", spot);
  }
  save() {
    return this.call("save");
  }
  stateHash() {
    return this.call("stateHash");
  }
  isComplete() {
    return this.call("isComplete");
  }
  dispose(): Promise<unknown> {
    return this.engine.request({ op: "dispose", session: this.id });
  }
}
