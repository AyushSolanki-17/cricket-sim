/** Messages between `WorkerMatchClient` and the engine worker. */

import type { MatchApi } from "./index.js";

export type MatchMethod = keyof MatchApi;

export type Request =
  | { id: number; op: "init"; wasm?: string }
  | { id: number; op: "catalog" }
  | { id: number; op: "create"; config: unknown }
  | { id: number; op: "load"; saved: unknown }
  | { id: number; op: "call"; session: number; method: MatchMethod; args: unknown[] }
  | { id: number; op: "dispose"; session: number };

/** Errors cross the worker boundary as data, preserving the engine's typed error. */
export type WireError = { kind: "command" | "session"; error: { type: string } & Record<string, unknown> } | { kind: "internal"; message: string };

export type Response = { id: number; ok: true; value: unknown } | { id: number; ok: false; error: WireError };
