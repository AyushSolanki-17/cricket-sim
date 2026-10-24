import { expect, it } from "vitest";
import type { BallTrack, Event, MatchView, SavedMatch } from "@cricket-sim/engine";
import { buildMatchExport, compactEvent, encodeMatchExport, serializeMatchExport } from "./match-export";

function track(): BallTrack {
  return {
    release: { t: 0, x: 18.500294778223846, off: 0.5584454355277998, z: 2.187683915905043 },
    speed_kmh: 138.27391,
    path: [{ t: 0, x: 18.5, off: 0.55, z: 2.18 }],
    swing_deg: 0.81234567,
  } as unknown as BallTrack;
}

const delivery = {
  type: "delivery",
  delivery: {
    record: { seq: 1, striker: 101, bowler: 8 },
    timeline: { duration: 2.5, ball: [] },
    tracking: { actual: track(), intended: track() },
    commentary: "0.1 Bowler to Batter: 138",
    score: { runs: 0, wickets: 0, legal_balls: 1 },
  },
} as unknown as Event;

const saved = {
  api_version: 1,
  engine_version: "0.1.0",
  model_fingerprint: "physics-0.2+66a50d60",
  config: { seed: 7 },
  commands: [{ type: "toss" }],
  state_hash: "ce8ed53602f825ef",
} as unknown as SavedMatch;

const view = { result: null, teams: [], venue: null, toss: null, innings: [] } as unknown as MatchView;

it("drops the animation timeline and tracking paths but keeps the delivery record", () => {
  const compact = compactEvent(delivery);
  expect(compact.type).toBe("delivery");
  if (compact.type !== "delivery") return;
  expect(compact.delivery).not.toHaveProperty("timeline");
  expect(compact.delivery.tracking.actual).not.toHaveProperty("path");
  expect(compact.delivery.tracking.intended).not.toHaveProperty("path");
  expect(compact.delivery.tracking.actual.speed_kmh).toBe(138.27391);
  expect(compact.delivery.record).toEqual({ seq: 1, striker: 101, bowler: 8 });
});

it("passes non-delivery events through unchanged", () => {
  const toss = { type: "toss_won", team: 1 } as const;
  expect(compactEvent(toss)).toBe(toss);
});

it("serializes compactly with four decimals and integers intact", () => {
  const json = serializeMatchExport(buildMatchExport({ id: "m1", saved, view, events: [delivery], now: new Date(0) }));
  expect(json).not.toContain("\n");
  const parsed = JSON.parse(json);
  expect(parsed.export_schema_version).toBe(2);
  expect(parsed.final_state_hash).toBe("ce8ed53602f825ef");
  expect(parsed.omitted).toContain("delivery.timeline");
  expect(parsed.build).toEqual({ app: "unknown", wasm: "unknown" });
  const actual = parsed.events[0].delivery.tracking.actual;
  expect(actual.release).toEqual({ t: 0, x: 18.5003, off: 0.5584, z: 2.1877 });
  expect(actual.speed_kmh).toBe(138.2739);
  expect(parsed.events[0].delivery.record.striker).toBe(101);
});

it("gzips the export and decompresses back to the same JSON", async () => {
  const json = serializeMatchExport(buildMatchExport({ id: "m1", saved, view, events: [delivery], now: new Date(0) }));
  const { blob, extension } = await encodeMatchExport(json);
  expect(extension).toBe("json.gz");
  const restored = await new Response(blob.stream().pipeThrough(new DecompressionStream("gzip"))).text();
  expect(restored).toBe(json);
});
