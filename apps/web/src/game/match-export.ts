import type { BallTrack, DeliveryEvent, Event, MatchView, SavedMatch } from "@cricket-sim/engine";

export const MATCH_EXPORT_SCHEMA_VERSION = 2;
/** Decimal places kept for non-integer numbers: 0.1 mm for positions in metres. */
export const MATCH_EXPORT_DECIMALS = 4;
/**
 * Animation data left out of exports. Replaying `config` and `commands` with
 * the same model fingerprint regenerates it exactly.
 */
export const MATCH_EXPORT_OMITTED = ["delivery.timeline", "delivery.tracking.actual.path", "delivery.tracking.intended.path"] as const;

export type CompactBallTrack = Omit<BallTrack, "path">;
export type CompactDeliveryEvent = Omit<DeliveryEvent, "timeline" | "tracking"> & {
  tracking: { actual: CompactBallTrack; intended: CompactBallTrack };
};
export type CompactEvent = Exclude<Event, { type: "delivery" }> | { type: "delivery"; delivery: CompactDeliveryEvent };

export type MatchExport = {
  export_schema_version: typeof MATCH_EXPORT_SCHEMA_VERSION;
  exported_at: string;
  match_id: string;
  final_state_hash: string;
  engine: Pick<SavedMatch, "api_version" | "engine_version" | "model_fingerprint">;
  /** The web build: `<app version>+<commit>[-dirty]`, and the engine wasm's content hash. */
  build: { app: string; wasm: string };
  number_decimals: number;
  omitted: readonly string[];
  config: SavedMatch["config"];
  commands: SavedMatch["commands"];
  result: MatchView["result"];
  teams: MatchView["teams"];
  venue: MatchView["venue"];
  toss: MatchView["toss"];
  scorecards: MatchView["innings"];
  events: CompactEvent[];
};

function compactTrack(track: BallTrack): CompactBallTrack {
  const compact: Partial<BallTrack> = { ...track };
  delete compact.path;
  return compact as CompactBallTrack;
}

export function compactEvent(event: Event): CompactEvent {
  if (event.type !== "delivery") return event;
  const { record, tracking, commentary, score } = event.delivery;
  return {
    type: "delivery",
    delivery: { record, tracking: { actual: compactTrack(tracking.actual), intended: compactTrack(tracking.intended) }, commentary, score },
  };
}

export function buildMatchExport(
  { id, saved, view, events, now }: { id: string; saved: SavedMatch; view: MatchView; events: readonly Event[]; now: Date },
): MatchExport {
  return {
    export_schema_version: MATCH_EXPORT_SCHEMA_VERSION,
    exported_at: now.toISOString(),
    match_id: id,
    final_state_hash: saved.state_hash,
    engine: {
      api_version: saved.api_version,
      engine_version: saved.engine_version,
      model_fingerprint: saved.model_fingerprint,
    },
    build: {
      app: process.env.NEXT_PUBLIC_APP_BUILD || "unknown",
      wasm: process.env.NEXT_PUBLIC_ENGINE_WASM_HASH || "unknown",
    },
    number_decimals: MATCH_EXPORT_DECIMALS,
    omitted: MATCH_EXPORT_OMITTED,
    config: saved.config,
    commands: saved.commands,
    result: view.result,
    teams: view.teams,
    venue: view.venue,
    toss: view.toss,
    scorecards: view.innings,
    events: events.map(compactEvent),
  };
}

const scale = 10 ** MATCH_EXPORT_DECIMALS;

/** Compact JSON with non-integer numbers rounded to `MATCH_EXPORT_DECIMALS`. */
export function serializeMatchExport(payload: MatchExport): string {
  return JSON.stringify(payload, (_key, value: unknown) =>
    typeof value === "number" && !Number.isInteger(value) ? Math.round(value * scale) / scale : value);
}

/** Gzips the export where the browser supports it; otherwise returns plain JSON. */
export async function encodeMatchExport(json: string): Promise<{ blob: Blob; extension: "json.gz" | "json" }> {
  if (typeof CompressionStream === "undefined") {
    return { blob: new Blob([json], { type: "application/json" }), extension: "json" };
  }
  const stream = new Blob([json]).stream().pipeThrough(new CompressionStream("gzip"));
  return { blob: new Blob([await new Response(stream).arrayBuffer()], { type: "application/gzip" }), extension: "json.gz" };
}
