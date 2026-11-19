// End-to-end tests of the published package against the real WebAssembly build.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CommandRejected, MatchClient, SessionFailed, catalogConfig, engineVersions, getCatalog, initEngineSync, recommended, recommendedSubstitution } from "../dist/index.js";

initEngineSync(readFileSync(new URL("../wasm/cts_engine_bg.wasm", import.meta.url)));

const config = (controllers, seed = 11) => catalogConfig({ seed, teams: ["RCB", "MI"], controllers, pitch: "flat" });

/** Play to the end, answering every decision (and substituting) as the AI would. */
function playOut(match, onEvent = () => {}) {
  for (let i = 0; i < 5000; i++) {
    const step = match.step();
    step.events.forEach(onEvent);
    if (step.complete) return;
    let waiting = step.waiting;
    while (waiting.length) {
      const sub = recommendedSubstitution(waiting[0]);
      if (sub) {
        match.submit(sub);
        waiting = match.pending();
        continue;
      }
      match.submit(recommended(waiting.shift()));
    }
  }
  throw new Error("match did not finish");
}

test("catalog and versions", () => {
  const c = getCatalog();
  assert.equal(c.teams.length, 10);
  assert.deepEqual(c.teams.map((team) => team.short), ["RCB", "MI", "CSK", "PBKS", "GT", "KKR", "DC", "LSG", "RR", "SRH"]);
  assert.ok(c.grounds.length === 3 && c.pitches.some((p) => p.key === "turner"));
  const v = engineVersions();
  assert.equal(v.api, 2);
  assert.match(v.model, /^physics-/);
  assert.deepEqual(c.rules.map((r) => [r.key, r.playable]), [["ipl", true], ["t20i", false]]);
  assert.equal(c.rules[0].squad.team_sheet, "after_toss");
});

test("IPL sides name their sheets after the toss and use the Impact Player", () => {
  const match = MatchClient.create(config(["human", "ai"]));
  const kinds = new Set();
  let sheet = null;
  for (let i = 0; i < 5000 && !match.isComplete(); i++) {
    const step = match.step();
    step.events.forEach((e) => kinds.add(e.type));
    let waiting = step.waiting;
    while (waiting.length) {
      const d = waiting[0];
      if (d.type === "team_sheet") sheet ??= d;
      const sub = recommendedSubstitution(d);
      if (sub) {
        match.submit(sub);
        waiting = match.pending();
        continue;
      }
      match.submit(recommended(waiting.shift()));
    }
  }
  assert.ok(sheet && sheet.recommended.players.length === 11 && sheet.recommended.substitutes.length === 5);
  for (const k of ["team_sheets", "substitution"]) assert.ok(kinds.has(k), `missing ${k} event`);
  const view = match.view();
  assert.equal(view.rules.key, "ipl");
  assert.equal(view.substitutions.length, 2);
  for (const sub of view.substitutions) {
    const team = view.teams[sub.team];
    assert.ok(team.players.some((p) => p.id === sub.player_in) && team.bench.some((p) => p.id === sub.out));
  }
  match.dispose();
});

test("formats that are not playable are refused", () => {
  assert.throws(() => MatchClient.create(catalogConfig({ seed: 1, teams: ["RCB", "MI"], controllers: ["ai", "ai"], rules: "t20i" })), (e) => e instanceof SessionFailed && e.error.type === "invalid_config");
});

test("full IPL squads can be reduced to a selected playing XI", () => {
  const c = getCatalog();
  const rcb = c.teams.find((team) => team.short === "RCB");
  const mi = c.teams.find((team) => team.short === "MI");
  const csk = c.teams.find((team) => team.short === "CSK");
  assert.equal(rcb.players.length + rcb.reserves.length, 25);
  assert.equal(csk.players.find((player) => player.name === "Ruturaj Gaikwad").bats, "Right");
  const selected = rcb.players.map((player) => player.name);
  selected[10] = "Vicky Ostwal";
  const matchConfig = catalogConfig({
    seed: 9,
    teams: ["RCB", "MI"],
    controllers: ["ai", "ai"],
    lineups: [selected, mi.players.map((player) => player.name)],
  });
  assert.equal(matchConfig.teams[0].players.length, 11);
  assert.equal(matchConfig.teams[0].players[10].name, "Vicky Ostwal");
  assert.equal(matchConfig.teams[1].players.length, 11);
});

test("a full human-vs-AI match plays through with typed events", () => {
  const match = MatchClient.create(config(["human", "ai"]));
  const kinds = new Set();
  let deliveries = 0;
  playOut(match, (e) => {
    kinds.add(e.type);
    if (e.type === "delivery") {
      deliveries++;
      const { timeline, record, commentary, score } = e.delivery;
      assert.ok(timeline.ball.length > 3 && timeline.fielders.length === 11 && timeline.batters.length === 2);
      assert.equal(typeof commentary, "string");
      assert.equal(score.runs, record.score_after[0]);
    }
  });
  for (const k of ["toss_won", "elected", "innings_started", "over_started", "delivery", "over_completed", "innings_completed", "match_completed"]) {
    assert.ok(kinds.has(k), `missing ${k} event`);
  }
  const view = match.view();
  assert.ok(view.result && view.innings.length === 2);
  assert.ok(deliveries >= 60);
  assert.ok(match.isComplete());
  match.dispose();
});

test("each side only sees its own decisions", () => {
  const match = MatchClient.create(config(["human", "human"]));
  for (let i = 0; i < 20; i++) {
    const step = match.step();
    for (const team of [0, 1]) {
      const mine = match.view({ type: "team", team }).waiting;
      assert.ok(mine.every((d) => d.team === team));
    }
    for (const d of step.waiting) match.submit(recommended(d));
  }
});

test("invalid commands are rejected with typed errors", () => {
  const match = MatchClient.create(config(["human", "ai"]));
  assert.throws(() => match.submit({ type: "bat", team: 1, orders: {} }), (e) => e instanceof CommandRejected && e.error.type === "not_human_controlled");
  assert.throws(() => match.submit({ type: "nonsense" }), (e) => e instanceof CommandRejected && e.error.type === "invalid_input");
  // Get to a bowling or batting decision for the human side.
  let decision;
  for (let i = 0; i < 50 && !decision; i++) {
    const step = match.step();
    decision = step.waiting.find((d) => d.type === "bowl" || d.type === "bat");
    for (const d of step.waiting.filter((d) => d !== decision)) match.submit(recommended(d));
  }
  assert.ok(decision);
  if (decision.type === "bowl") {
    const orders = structuredClone(decision.recommended);
    orders.field.field.fielders.forEach((f) => (f.dist = 0)); // everyone on the rope
    const r = match.trySubmit({ type: "bowl", team: decision.team, orders });
    assert.equal(r.ok, false);
    assert.equal(r.error.type, "illegal_field");
    const preview = match.previewField(orders.field.field);
    assert.equal(preview.legal, false);
    assert.ok(preview.outside_circle > 5);
  } else {
    const r = match.trySubmit({ type: "bat", team: decision.team, orders: { aggression: 2 } });
    assert.equal(r.error.type, "invalid_value");
  }
  match.submit(recommended(decision));
});

test("custom delivery plans are honoured", () => {
  const match = MatchClient.create(config(["ai", "human"], 4));
  let checked = 0;
  for (let i = 0; i < 400 && checked < 6; i++) {
    const step = match.step();
    for (const e of step.events) {
      if (e.type === "delivery" && e.delivery.record.intent.label === "my yorker") {
        assert.equal(e.delivery.record.intent.length_m, 1.2);
        checked++;
      }
    }
    for (const d of step.waiting) {
      if (d.type === "bowl" && !d.options.repertoire.some((f) => ["StockSpin", "Quicker", "TopSpinner", "Slider", "WrongUn", "Flipper"].includes(f))) {
        const intent = { family: "SeamUp", side: "Around", crease: 0.8, length_m: 1.2, line_m: 0.0, effort: 1, flight: 0, label: "my yorker" };
        match.submit({ type: "bowl", team: d.team, orders: { field: { type: "auto" }, delivery: { type: "plan", intent } } });
      } else {
        match.submit(recommended(d));
      }
    }
  }
  assert.ok(checked > 0, "a pace bowler bowled the custom plan");
});

test("save, JSON round trip and load reproduce the match exactly", () => {
  const a = MatchClient.create(config(["human", "ai"], 33));
  for (let i = 0; i < 150; i++) {
    const step = a.step();
    for (const d of step.waiting) a.submit(recommended(d));
  }
  const saved = JSON.parse(JSON.stringify(a.save()));
  const b = MatchClient.load(saved);
  assert.equal(b.stateHash(), a.stateHash());
  assert.deepEqual(b.pending(), a.pending());
  playOut(a);
  playOut(b);
  assert.deepEqual(b.view().innings, a.view().innings);
  assert.throws(() => MatchClient.load({ ...saved, state_hash: "0".repeat(16) }), (e) => e instanceof SessionFailed && e.error.type === "replay_diverged");
});

test("bowling menus, delivery previews and ball tracking", () => {
  const match = MatchClient.create(config(["human", "ai"], 4));
  let decision;
  for (let i = 0; i < 400 && !decision; i++) {
    const step = match.step();
    decision = step.waiting.find((d) => d.type === "bowl");
    if (!decision) for (const d of step.waiting) match.submit(recommended(d));
  }
  assert.ok(decision, "the human side gets to bowl");
  const { menu } = decision.options;
  assert.equal(menu.lengths.length, 6);
  assert.ok(menu.families.every((f) => typeof f.label === "string" && f.label.length > 0));
  const good = menu.lengths.find((l) => l.band === "Good");
  const off = menu.lines.find((l) => l.band === "OffStump");
  const intent = {
    family: menu.families[0].family,
    side: "Over",
    crease: menu.natural_crease,
    length_m: good.length_m,
    line_m: off.line_m,
    effort: 0.95,
    flight: 0.5,
    label: "good length on off stump",
  };
  const hash = match.stateHash();
  const preview = match.previewDelivery(decision.team, intent);
  assert.equal(match.stateHash(), hash);
  assert.equal(preview.length, "Good");
  assert.ok(Math.abs(preview.track.pitched.x - good.length_m) < 0.1);
  assert.ok(preview.track.path.length > 40 && preview.track.stumps.verdict !== undefined);
  assert.throws(() => match.previewDelivery(1 - decision.team, intent), (e) => e instanceof CommandRejected && e.error.type === "not_human_controlled");

  match.submit({ type: "bowl", team: decision.team, orders: { field: { type: "auto" }, delivery: { type: "plan", intent } } });
  const delivery = match.step().events.find((e) => e.type === "delivery").delivery;
  const { actual, intended } = delivery.tracking;
  assert.ok(Math.abs(intended.pitched.x - good.length_m) < 0.1);
  assert.equal(actual.speed_kmh > 60, true);
  assert.ok(actual.path[0].x > 16 && actual.path.at(-1).x < 0.01);
  match.dispose();
});

test("the AI's field is previewed before its ball", () => {
  const match = MatchClient.create(config(["ai", "ai"]));
  let previewed = 0;
  for (let i = 0; i < 40; i++) {
    const setting = match.autoField();
    if (setting) {
      const field = match.previewField(setting);
      assert.equal(field.positions.length, 9);
      assert.ok(field.legal);
      previewed++;
    }
    if (match.step().complete) break;
  }
  assert.ok(previewed > 20);
  match.dispose();
});

test("WebAssembly replays the natively written model guard to the same hash", () => {
  // engine/tests/fixtures/model-guard.json is written by native Rust. Native
  // and WebAssembly must agree bit for bit, or browser saves cannot be
  // verified by native tools (and vice versa).
  const saved = JSON.parse(readFileSync(new URL("../../../engine/tests/fixtures/model-guard.json", import.meta.url), "utf8"));
  const match = MatchClient.load(saved);
  try {
    assert.ok(match.isComplete());
    assert.equal(match.stateHash(), saved.state_hash);
  } finally {
    match.dispose();
  }
});
