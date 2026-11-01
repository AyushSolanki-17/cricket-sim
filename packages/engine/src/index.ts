/**
 * Cricket Tactics Simulator — match engine for the browser.
 *
 * The engine is the Rust crate `cts-engine` compiled to WebAssembly. Every
 * type below is generated from the Rust definitions, so this API and the
 * engine cannot drift apart.
 *
 * ```ts
 * await initEngine();
 * const match = MatchClient.create(config);
 * for (;;) {
 *   const step = match.step();           // AI decisions + at most one ball
 *   render(step.events);                 // deliveries carry a `timeline` to animate
 *   if (step.complete) break;
 *   for (const d of step.waiting) match.submit(await askPlayer(d));
 * }
 * ```
 *
 * For a UI, prefer running the engine in a Web Worker (`./worker` +
 * `./worker-client`) so simulation never blocks rendering.
 */

import init, { initSync, Session, apiVersion, catalog, engineVersion, modelFingerprint } from "../wasm/cts_engine.js";
import type {
  Catalog,
  Command,
  CommandError,
  Controller,
  Decision,
  DeliveryIntent,
  DeliveryPreview,
  FieldPreview,
  FieldSetting,
  FieldSpot,
  MatchConfig,
  MatchView,
  Perspective,
  SavedMatch,
  SessionError,
  Step,
  Vec2,
} from "./generated/index.js";

export type * from "./generated/index.js";

/** Thrown when input does not have the shape of the expected engine type. */
export type InvalidInput = { type: "invalid_input"; what: string; reason: string };

/** A command was rejected; `error` says why (switch on `error.type`). */
export class CommandRejected extends Error {
  constructor(readonly error: CommandError | InvalidInput) {
    super(`command rejected: ${describe(error)}`);
    this.name = "CommandRejected";
  }
}

/** A match could not be created or loaded. */
export class SessionFailed extends Error {
  constructor(readonly error: SessionError | InvalidInput) {
    super(`session failed: ${describe(error)}`);
    this.name = "SessionFailed";
  }
}

function describe(e: { type: string } & Record<string, unknown>): string {
  const detail = "reason" in e ? `: ${String(e.reason)}` : "";
  return `${e.type}${detail}`;
}

function isTyped(e: unknown): e is { type: string } & Record<string, unknown> {
  return typeof e === "object" && e !== null && typeof (e as { type?: unknown }).type === "string";
}

let ready: Promise<unknown> | null = null;
let loaded = false;

/** What `initEngine` accepts: a URL to the `.wasm`, a fetch `Response`, raw bytes, or a compiled module. */
export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

/**
 * Load the WebAssembly module. In a browser it is fetched from next to this
 * file by default; pass `source` to load it from elsewhere. Idempotent.
 */
export function initEngine(source?: WasmSource): Promise<void> {
  ready ??= init(source === undefined ? undefined : { module_or_path: source }).then(() => {
    loaded = true;
  });
  return ready.then(() => undefined);
}

/** Synchronously load the engine from bytes or a compiled module (Node, tests, workers). */
export function initEngineSync(module: BufferSource | WebAssembly.Module): void {
  if (!loaded) {
    initSync({ module });
    loaded = true;
    ready = Promise.resolve();
  }
}

function assertLoaded(): void {
  if (!loaded) throw new Error("engine not loaded: await initEngine() first");
}

/** Versions that matter for compatibility: saves replay only under the same `model`. */
export function engineVersions(): { api: number; engine: string; model: string } {
  assertLoaded();
  return { api: apiVersion(), engine: engineVersion(), model: modelFingerprint() };
}

/** Squads, grounds and pitch presets bundled with the engine. */
export function getCatalog(): Catalog {
  assertLoaded();
  return catalog() as Catalog;
}

/** Build a config from the bundled catalog. */
export function catalogConfig(options: {
  seed: number;
  teams: [string, string];
  controllers: [Controller, Controller];
  ground?: string;
  pitch?: string;
  /** Playing-conditions preset key (default "ipl"). */
  rules?: string;
  lineups?: [string[], string[]];
}): MatchConfig {
  const c = getCatalog();
  const team = (name: string) => {
    const t = c.teams.find((t) => t.name === name || t.short === name);
    if (!t) throw new Error(`no team "${name}" in the catalog`);
    return t;
  };
  const ground = options.ground ? c.grounds.find((g) => g.name === options.ground) : c.grounds[0];
  const pitch = options.pitch ? c.pitches.find((p) => p.key === options.pitch) : c.pitches[0];
  if (!ground) throw new Error(`no ground "${options.ground}" in the catalog`);
  if (!pitch) throw new Error(`no pitch "${options.pitch}" in the catalog`);
  const rules = c.rules.find((r) => r.key === (options.rules ?? "ipl"));
  if (!rules) throw new Error(`no rules "${options.rules}" in the catalog`);
  const choose = (short: string, selected?: string[]) => {
    const squad = team(short);
    if (!selected) return squad;
    const roster = [...squad.players, ...squad.reserves];
    if (selected.length !== 11 || new Set(selected).size !== 11) throw new Error(`${squad.name}: select exactly 11 different players.`);
    const players = selected.map((name) => roster.find((player) => player.name === name));
    if (players.some((player) => player === undefined)) throw new Error(`${squad.name}: selected player is not in the squad.`);
    return { ...squad, players: players as typeof squad.players };
  };
  return { seed: options.seed, teams: [choose(options.teams[0], options.lineups?.[0]), choose(options.teams[1], options.lineups?.[1])], controllers: options.controllers, ground, pitch: pitch.profile, rules };
}

/** The command that accepts the AI's recommendation for a decision. */
export function recommended(decision: Decision): Command {
  switch (decision.type) {
    case "toss":
      return { type: "toss", team: decision.team, bat_first: decision.recommended_bat_first };
    case "team_sheet":
      return { type: "team_sheet", team: decision.team, sheet: decision.recommended };
    case "choose_bowler":
      return { type: "choose_bowler", team: decision.team, bowler: decision.recommended };
    case "choose_batter":
      return { type: "choose_batter", team: decision.team, batter: decision.incoming };
    case "bowl":
      return { type: "bowl", team: decision.team, orders: decision.recommended };
    case "bat":
      return { type: "bat", team: decision.team, orders: decision.recommended };
  }
}

/**
 * The Impact Player substitution the AI captain would make now, as a command,
 * or `null` when the decision offers none or the AI would wait.
 */
export function recommendedSubstitution(decision: Decision): Command | null {
  if (!("impact_player" in decision) || !decision.impact_player?.recommended) return null;
  return { type: "substitute", team: decision.team, substitution: decision.impact_player.recommended };
}

/** The synchronous API shared by `MatchClient` and (as promises) `WorkerMatchClient`. */
export interface MatchApi {
  pending(): Decision[];
  submit(command: Command): void;
  step(): Step;
  run(maxDeliveries?: number): Step;
  view(perspective?: Perspective): MatchView;
  previewDelivery(team: number, intent: DeliveryIntent): DeliveryPreview;
  previewField(field: FieldSetting): FieldPreview | null;
  autoField(): FieldSetting | null;
  fieldSpot(x: number, y: number): FieldSpot | null;
  spotToGround(spot: FieldSpot): Vec2 | null;
  save(): SavedMatch;
  stateHash(): string;
  isComplete(): boolean;
}

/** A match running on the calling thread. Call `dispose()` when done to free WebAssembly memory. */
export class MatchClient implements MatchApi {
  private constructor(private session: Session | null) {}

  /** Start a match. Throws `SessionFailed`. */
  static create(config: MatchConfig): MatchClient {
    assertLoaded();
    try {
      return new MatchClient(new Session(config));
    } catch (e) {
      throw isTyped(e) ? new SessionFailed(e as SessionError) : e;
    }
  }

  /** Resume a saved match by replaying it. Throws `SessionFailed`. */
  static load(saved: SavedMatch): MatchClient {
    assertLoaded();
    try {
      return new MatchClient(Session.load(saved));
    } catch (e) {
      throw isTyped(e) ? new SessionFailed(e as SessionError) : e;
    }
  }

  private get s(): Session {
    if (!this.session) throw new Error("this match has been disposed");
    return this.session;
  }

  pending(): Decision[] {
    return this.s.pending() as Decision[];
  }

  /** Answer a pending decision. Throws `CommandRejected`. */
  submit(command: Command): void {
    try {
      this.s.submit(command);
    } catch (e) {
      throw isTyped(e) ? new CommandRejected(e as CommandError) : e;
    }
  }

  /** Like `submit`, but returns the rejection instead of throwing. */
  trySubmit(command: Command): { ok: true } | { ok: false; error: CommandError | InvalidInput } {
    try {
      this.submit(command);
      return { ok: true };
    } catch (e) {
      if (e instanceof CommandRejected) return { ok: false, error: e.error };
      throw e;
    }
  }

  /** Make the automatic decisions and bowl at most one ball. */
  step(): Step {
    return this.s.step() as Step;
  }

  /** Step until human input is needed, the match ends, or `maxDeliveries` balls have been bowled. */
  run(maxDeliveries = 1000): Step {
    return this.s.run(maxDeliveries) as Step;
  }

  view(perspective: Perspective = { type: "spectator" }): MatchView {
    return this.s.view(perspective) as MatchView;
  }

  /**
   * The bowling side's plan as they imagine it: release to stumps with no
   * execution error, on the pitch they expect, plus legality warnings. Pure;
   * safe to call on every control change. Throws `CommandRejected`.
   */
  previewDelivery(team: number, intent: DeliveryIntent): DeliveryPreview {
    try {
      return this.s.previewDelivery(team, intent) as DeliveryPreview;
    } catch (e) {
      throw isTyped(e) ? new CommandRejected(e as CommandError) : e;
    }
  }

  previewField(field: FieldSetting): FieldPreview | null {
    return this.s.previewField(field) as FieldPreview | null;
  }

  /** The field an AI bowling side will set for the next ball, or `null`. Pure. */
  autoField(): FieldSetting | null {
    return this.s.autoField() as FieldSetting | null;
  }

  fieldSpot(x: number, y: number): FieldSpot | null {
    return this.s.fieldSpot(x, y) as FieldSpot | null;
  }

  spotToGround(spot: FieldSpot): Vec2 | null {
    return this.s.spotToGround(spot) as Vec2 | null;
  }

  save(): SavedMatch {
    return this.s.save() as SavedMatch;
  }

  stateHash(): string {
    return this.s.stateHash();
  }

  isComplete(): boolean {
    return this.s.isComplete();
  }

  dispose(): void {
    this.session?.free();
    this.session = null;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}
