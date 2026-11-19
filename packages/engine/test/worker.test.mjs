// The worker protocol, exercised in-process: a fake worker scope and a fake
// Worker connected by a message queue stand in for a real Web Worker.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CommandRejected, SessionFailed, catalogConfig, initEngineSync, recommended } from "../dist/index.js";

initEngineSync(readFileSync(new URL("../wasm/cts_engine_bg.wasm", import.meta.url)));

const scope = new EventTarget();
const page = new EventTarget();
const deliver = (target, data) => queueMicrotask(() => target.dispatchEvent(Object.assign(new Event("message"), { data: structuredClone(data) })));
scope.postMessage = (data) => deliver(page, data);
globalThis.self = scope;
await import("../dist/worker.js");
const fakeWorker = Object.assign(page, { postMessage: (data) => deliver(scope, data), terminate() {} });

const { EngineWorker } = await import("../dist/worker-client.js");

test("catalog crosses the worker boundary", async () => {
  const engine = await EngineWorker.connect(fakeWorker);
  const catalog = await engine.catalog();
  assert.deepEqual(catalog.teams.map((team) => team.short), ["RCB", "MI", "CSK", "PBKS", "GT", "KKR", "DC", "LSG", "RR", "SRH"]);
  assert.ok(catalog.grounds.length === 3);
  assert.ok(catalog.pitches.some((pitch) => pitch.key === "flat"));
});

test("a match runs through the worker client with structured-cloned data", async () => {
  const engine = await EngineWorker.connect(fakeWorker);
  const match = await engine.create(catalogConfig({ seed: 5, teams: ["RCB", "MI"], controllers: ["human", "ai"] }));
  let deliveries = 0;
  for (let i = 0; i < 5000; i++) {
    const step = await match.step();
    deliveries += step.events.filter((e) => e.type === "delivery").length;
    if (step.complete) break;
    for (const d of step.waiting) await match.submit(recommended(d));
  }
  assert.ok(await match.isComplete());
  assert.ok(deliveries > 60);
  const saved = await match.save();
  const again = await engine.load(saved);
  assert.equal(await again.stateHash(), await match.stateHash());
  await match.dispose();
});

test("typed errors survive the worker boundary", async () => {
  const engine = await EngineWorker.connect(fakeWorker);
  const match = await engine.create(catalogConfig({ seed: 5, teams: ["RCB", "MI"], controllers: ["human", "ai"] }));
  await assert.rejects(match.submit({ type: "bat", team: 1, orders: {} }), (e) => e instanceof CommandRejected && e.error.type === "not_human_controlled");
  const bad = catalogConfig({ seed: 1, teams: ["RCB", "RCB"], controllers: ["ai", "ai"] });
  await assert.rejects(engine.create(bad), (e) => e instanceof SessionFailed && e.error.type === "invalid_config");
});
