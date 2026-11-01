import { describe, expect, it, vi } from "vitest";
import type {
  Command,
  DeliveryEvent,
  DeliveryRecord,
  MatchView,
  Step,
} from "@cricket-sim/engine";
import { MatchController, HIGHLIGHT_HOLD_MS } from "./controller";

function fixture() {
  const view = {
    innings: [],
    live: null,
    waiting: [{ type: "toss", team: 0, recommended_bat_first: true }],
  } as unknown as MatchView;
  const step: Step = {
    events: [{ type: "toss_won", team: 0 }],
    waiting: view.waiting,
    complete: false,
  };
  const client = {
    step: vi.fn(async () => step),
    run: vi.fn(async () => step),
    view: vi.fn(async () => view),
    submit: vi.fn<(command: Command) => Promise<void>>(async () => {}),
    stateHash: vi.fn(async () => "test-hash"),
    dispose: vi.fn(async () => {}),
  };
  return {
    client,
    controller: new MatchController(client, { type: "team", team: 0 }),
    view,
    step,
  };
}

describe("match controller", () => {
  it("reads only the controlled side's view and waits for its decisions", async () => {
    const { client, controller } = fixture();
    const listener = vi.fn();
    controller.subscribe(listener);
    await controller.advance();
    expect(client.view).toHaveBeenCalledWith({ type: "team", team: 0 });
    expect(controller.getSnapshot().status).toBe("awaiting");
    expect(controller.getSnapshot().events).toEqual([
      { type: "toss_won", team: 0 },
    ]);
    expect(listener).toHaveBeenCalled();
  });

  it("preserves a rejected decision and shows the engine's reason without stepping", async () => {
    const { client, controller } = fixture();
    await controller.advance();
    const before = controller.getSnapshot();
    client.submit.mockRejectedValueOnce({
      error: { type: "illegal_field", reason: "Too many outside the circle" },
    });
    await controller.advance({ type: "toss", team: 0, bat_first: true });
    expect(client.step).toHaveBeenCalledTimes(1);
    expect(controller.getSnapshot()).toEqual({
      ...before,
      error: "Too many outside the circle",
    });
  });

  it("serializes double clicks and stops stepping after completion", async () => {
    const { client, controller, step } = fixture();
    step.complete = true;
    await Promise.all([controller.advance(), controller.advance()]);
    await controller.advance();
    expect(client.step).toHaveBeenCalledTimes(1);
    expect(controller.getSnapshot().status).toBe("complete");
  });

  it("uses run for simulation and disposes the session", async () => {
    const { client, controller } = fixture();
    await controller.advance(undefined, true);
    expect(client.run).toHaveBeenCalledWith(1000);
    expect(client.step).not.toHaveBeenCalled();
    await controller.dispose();
    await controller.advance();
    expect(client.dispose).toHaveBeenCalledTimes(1);
    expect(client.run).toHaveBeenCalledTimes(1);
  });
});

function ballFixture() {
  const { client, controller, view, step } = fixture();
  const delivery = {
    timeline: {
      duration: 4,
      ball: [],
      fielders: [],
      batters: [],
      bounces: [],
      contact: null,
      throw: null,
      striker_end: "A",
    },
    tracking: { actual: emptyTrack(), intended: emptyTrack() },
    commentary: "Recorded ball",
    record: { innings: 0, seq: 1, adjudication: { wicket: null } } as unknown as DeliveryRecord,
    score: {
      innings: 0,
      runs: 1,
      wickets: 0,
      legal_balls: 1,
      overs: "0.1",
      target: null,
      run_rate: 6,
      required_rate: null,
    },
  } as DeliveryEvent;
  step.events = [
    { type: "over_started", innings: 0, over: 0, bowler: 1, striker_end: "A", resumed: false },
    { type: "delivery", delivery },
    {
      type: "over_completed",
      innings: 0,
      over: 0,
      bowler: 1,
      runs: 1,
      wickets: 0,
    },
  ];
  return { client, controller, view, step, delivery };
}

it("queues delivery results until animation ends, then applies trailing events", async () => {
  const { client, controller } = ballFixture();
  await controller.advance();
  expect(controller.getSnapshot().status).toBe("presenting");
  expect(controller.getSnapshot().events.map((event) => event.type)).toEqual([
    "over_started",
  ]);
  await controller.advance();
  expect(client.step).toHaveBeenCalledTimes(1);
  controller.frame(0);
  controller.frame(2000);
  expect(controller.getSnapshot().status).toBe("presenting");
  controller.frame(4000);
  expect(controller.getSnapshot().status).toBe("awaiting");
  expect(controller.getSnapshot().events.map((event) => event.type)).toEqual([
    "over_started",
    "delivery",
    "over_completed",
  ]);
});

it("pauses, changes speed and skips without stepping or duplicating deliveries", async () => {
  const { client, controller } = ballFixture();
  await controller.advance();
  controller.frame(0);
  expect(controller.frame(1000)).toBe(1);
  controller.setPaused(true);
  expect(controller.frame(5000)).toBe(1);
  controller.setPaused(false);
  controller.setSpeed(2);
  expect(controller.frame(10_000)).toBe(1);
  expect(controller.frame(11_000)).toBe(3);
  controller.skipCurrent();
  controller.skipCurrent();
  expect(
    controller
      .getSnapshot()
      .events.filter((event) => event.type === "delivery"),
  ).toHaveLength(1);
  expect(client.step).toHaveBeenCalledTimes(1);
});

it.each(["skip", "reduced motion"])(
  "applies results immediately for %s",
  async (mode) => {
    const { controller } = ballFixture();
    if (mode === "skip") controller.setSpeed("skip");
    else controller.setReducedMotion(true);
    await controller.advance();
    expect(controller.getSnapshot().status).toBe("awaiting");
    expect(controller.getSnapshot().delivery).not.toBeNull();
    expect(
      controller
        .getSnapshot()
        .events.filter((event) => event.type === "delivery"),
    ).toHaveLength(1);
  },
);

it("simulates to the end with human recommendations and one batch summary", async () => {
  const { client, controller, step } = ballFixture();
  step.complete = true;
  await controller.simulate("end");
  expect(client.submit).toHaveBeenCalledWith({
    type: "toss",
    team: 0,
    bat_first: true,
  });
  expect(client.run).toHaveBeenCalledWith(1000);
  expect(controller.getSnapshot().status).toBe("complete");
  expect(controller.getSnapshot().summary).toContain("Simulated 1 deliveries");
  expect(controller.getSnapshot().hash).toBe("test-hash");
});

it("simulates one innings and stops at its completion event", async () => {
  const { client, controller, step } = ballFixture();
  step.events = [
    ...step.events,
    {
      type: "innings_completed",
      innings: 0,
      score: {
        innings: 0,
        runs: 1,
        wickets: 0,
        legal_balls: 1,
        overs: "0.1",
        target: null,
        run_rate: 6,
        required_rate: null,
      },
    },
  ];
  step.complete = false;
  await controller.simulate("innings");
  expect(client.run).toHaveBeenCalledTimes(1);
  expect(client.run).toHaveBeenCalledWith(1);
  expect(controller.getSnapshot().summary).toContain("Innings complete.");
  expect(controller.getSnapshot().status).not.toBe("complete");
});

function wicketFixture() {
  const fixture = ballFixture();
  fixture.view.waiting = [];
  fixture.delivery.record = {
    innings: 0,
    seq: 1,
    adjudication: { wicket: { kind: "Bowled", batter: 3, fielder: null, bowler_credited: true } },
  } as unknown as DeliveryRecord;
  return fixture;
}

const flush = () => new Promise<void>((resolve) => queueMicrotask(resolve));

describe("highlight presentation", () => {
  it("holds the next ball after an animated wicket, then continues on its own", async () => {
    vi.useFakeTimers();
    try {
      const { client, controller, delivery } = wicketFixture();
      await controller.advance();
      controller.frame(0);
      controller.frame(4000);
      expect(controller.getSnapshot().highlight?.delivery).toBe(delivery);
      await flush();
      expect(client.step).toHaveBeenCalledTimes(1);
      await vi.advanceTimersByTimeAsync(HIGHLIGHT_HOLD_MS);
      await flush();
      expect(controller.getSnapshot().highlight).toBeNull();
      expect(client.step).toHaveBeenCalledTimes(2);
      await controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows skipped wickets too, and dismissing resumes play at once", async () => {
    const { client, controller, delivery } = wicketFixture();
    controller.setSpeed("skip");
    await controller.advance();
    expect(controller.getSnapshot().highlight?.delivery).toBe(delivery);
    controller.dismissHighlight();
    expect(controller.getSnapshot().highlight).toBeNull();
    await flush();
    expect(client.step).toHaveBeenCalledTimes(2);
    await controller.dispose();
  });

  it("never celebrates wickets during batch simulation", async () => {
    const { controller } = wicketFixture();
    await controller.simulate("next");
    expect(controller.getSnapshot().highlight).toBeNull();
    await controller.dispose();
  });
});

function emptyTrack() {
  const release = { t: 0, x: 18.5, off: 0, z: 2 };
  return { release, speed_kmh: 130, pitched: null, pitched_line: null, swing: 0, deviation: 0, swing_deg: 0, deviation_deg: 0, swing_curvature: 0, path: [release], stopped: null, stumps: null };
}
