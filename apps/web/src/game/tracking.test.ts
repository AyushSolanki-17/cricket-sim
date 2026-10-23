import { describe, expect, it } from "vitest";
import type { BallTrack, DeliveryEvent } from "@cricket-sim/engine";
import { ballsOfOver, behindBowlerProjector, keeperProjector, comparePlan, describeDelivery, nearest, offSign, pitchProjector, sideProjector, spellBalls, splitAtStop, stumpsProjector, trackForHand, zones } from "./tracking";

function track(overrides: Partial<BallTrack> = {}): BallTrack {
  const release = { t: 0, x: 18.5, off: -0.3, z: 2.1 };
  return {
    release,
    speed_kmh: 137.4,
    pitched: { t: 0.4, x: 6, off: 0.2, z: 0.036 },
    pitched_line: "outside_off",
    swing: 0.04,
    deviation: -0.02,
    swing_deg: 0.18,
    deviation_deg: -0.19,
    swing_curvature: 0.000512,
    path: [release, { t: 0.4, x: 6, off: 0.2, z: 0.036 }, { t: 0.5, x: 1.7, off: 0.2, z: 0.4 }, { t: 0.55, x: 0, off: 0.19, z: 0.5 }],
    stopped: null,
    stumps: { off: 0.19, z: 0.5, verdict: "missing", projected: false },
    ...overrides,
  };
}

describe("delivery-frame projections", () => {
  it("puts a right-hander's off side on the left from behind the bowler, and mirrors for a left-hander", () => {
    expect(offSign("Right")).toBe(-1);
    const right = pitchProjector("Right", 170, 340);
    const left = pitchProjector("Left", 170, 340);
    expect(right(5, 0.5)[0]).toBeLessThan(85);
    expect(left(5, 0.5)[0]).toBeGreaterThan(85);
    expect(right(5, 0)[0]).toBeCloseTo(85);
    // Striker's stumps at the top, bowler at the bottom.
    expect(right(0, 0)[1]).toBeLessThan(right(20, 0)[1]);
  });

  it("draws side-on with the bowler on the left and height upwards", () => {
    const side = sideProjector(340, 150);
    expect(side(20, 0)[0]).toBeLessThan(side(0, 0)[0]);
    expect(side(0, 1)[1]).toBeLessThan(side(0, 0)[1]);
  });

  it("projects the stumps view symmetrically about middle for the off-side mirror", () => {
    const right = stumpsProjector("Right", 230, 200);
    const left = stumpsProjector("Left", 230, 200);
    expect(right(0.3, 0)[0]).toBeLessThan(right(0, 0)[0]);
    expect(left(0.3, 0)[0]).toBeGreaterThan(left(0, 0)[0]);
    expect(right(0, 1)[1]).toBeLessThan(right(0, 0)[1]);
  });

  it("looks down the pitch from behind the bowler: the far stumps are higher and smaller", () => {
    const camera = behindBowlerProjector("Right", 340, 250);
    const near = camera(20, 0, 0)!;
    const far = camera(0, 0, 0)!;
    expect(far[1]).toBeLessThan(near[1]);
    const nearWidth = Math.abs(camera(20, 1, 0)![0] - near[0]);
    const farWidth = Math.abs(camera(0, 1, 0)![0] - far[0]);
    expect(farWidth).toBeLessThan(nearWidth);
    expect(camera(50, 0, 0)).toBeNull();
    expect(camera(0, 0.5, 0)![0]).toBeLessThan(far[0]);
  });
});

describe("zones", () => {
  it("bounds each named value halfway to its neighbours", () => {
    const bands = zones([{ v: 6 }, { v: 1.25 }, { v: 3.5 }], (b) => b.v, 0, 8);
    expect(bands.map((b) => [b.from, b.to])).toEqual([[0, 2.375], [2.375, 4.75], [4.75, 8]]);
    expect(nearest([1, 4, 9], (x) => x, 5)).toBe(4);
  });
});

describe("splitAtStop", () => {
  it("separates what happened from the projection after a pad impact", () => {
    const stopped = { by: "pad" as const, at: { t: 0.5, x: 1.7, off: 0.2, z: 0.4 }, line: "outside_off" as const };
    const { real, projected } = splitAtStop(track({ stopped }));
    expect(real.at(-1)).toEqual(stopped.at);
    expect(projected[0]).toEqual(stopped.at);
    expect(projected.at(-1)?.x).toBe(0);
    expect(splitAtStop(track()).projected).toEqual([]);
  });
});

describe("describeDelivery", () => {
  it("states movement relative to the batter and the miss against the plan", () => {
    const intended = track({ pitched: { t: 0.4, x: 6.4, off: 0.2, z: 0.036 }, stumps: { off: 0.13, z: 0.5, verdict: "clipping", projected: false } });
    const lines = describeDelivery(track(), intended, false);
    expect(lines[0]).toBe("137 km/h. Swung 0.18° away (4 cm), seamed 0.19° in (2 cm).");
    expect(lines[1]).toBe("Against the plan: 0.4 m fuller, 6 cm further to the off side.");
    expect(lines[2]).toBe("Passing outside off.");
  });

  it("uses spin words and recognises a ball that went where it was aimed", () => {
    const lines = describeDelivery(track({ swing: 0, swing_deg: 0, deviation: 0.12, deviation_deg: 1.14 }), track({ swing: 0, swing_deg: 0, deviation: 0.12, deviation_deg: 1.14 }), true);
    expect(lines[0]).toBe("137 km/h. Went straight in the air, turned 1.1° away (12 cm).");
    expect(lines[1]).toBe("Landed where it was aimed.");
  });
});

describe("stretched stumps view", () => {
  it("fills the width across the line range and keeps its own height scale", () => {
    const stretched = stumpsProjector("Right", 600, 200, -0.45, 1, 1.2, true);
    const [wideOff] = stretched(1, 0);
    const [wideLeg] = stretched(-0.45, 0);
    expect(Math.abs(wideOff - wideLeg)).toBeCloseTo(600);
    const [, ground] = stretched(0, 0);
    const [, top] = stretched(0, 1.2);
    expect(ground - top).toBeCloseTo(184);
    // The default view keeps true proportions.
    const [trueOff] = stumpsProjector("Right", 600, 200, -0.45, 1, 1.2)(1, 0);
    const [trueLeg] = stumpsProjector("Right", 600, 200, -0.45, 1, 1.2)(-0.45, 0);
    expect(Math.abs(trueOff - trueLeg)).toBeLessThan(600);
  });
});

describe("over and spell selection", () => {
  const ball = (innings: number, over: number, bowler: number, seq: number) => ({ record: { innings, over, bowler, seq } }) as unknown as DeliveryEvent;
  const deliveries = [ball(0, 0, 7, 1), ball(0, 0, 7, 2), ball(0, 1, 8, 3), ball(0, 2, 7, 4), ball(0, 2, 7, 5), ball(0, 2, 7, 6), ball(0, 3, 8, 7), ball(0, 6, 7, 8), ball(1, 6, 7, 9)];

  it("numbers the balls of one over from one", () => {
    expect(ballsOfOver(deliveries, 0, 2).map((b) => [b.delivery.record.seq, b.number])).toEqual([[4, 1], [5, 2], [6, 3]]);
  });

  it("takes a bowler's latest unbroken spell in the innings", () => {
    expect(spellBalls(deliveries, 0, 7).map((b) => b.delivery.record.seq)).toEqual([8]);
    expect(spellBalls(deliveries.slice(0, 7), 0, 7).map((b) => b.delivery.record.seq)).toEqual([1, 2, 4, 5, 6]);
    expect(spellBalls(deliveries, 0, 9)).toEqual([]);
  });
});

describe("comparePlan", () => {
  it("states how the plan differs from a ball already bowled", () => {
    const bowled = track({ pitched: { t: 0.4, x: 5.4, off: 0.2, z: 0.036 }, stumps: { off: 0.1, z: 0.5, verdict: "hitting", projected: false } });
    const plan = track({ pitched: { t: 0.4, x: 6, off: 0.2, z: 0.036 }, stumps: { off: 0.16, z: 0.5, verdict: "missing", projected: false } });
    expect(comparePlan(plan, bowled, "ball 3")).toBe("This plan against ball 3: pitches 0.6 m shorter, passes the stumps 6 cm wider of off.");
    expect(comparePlan(bowled, bowled, "ball 3")).toBe("This plan follows ball 3's line and length.");
  });
});

describe("trackForHand", () => {
  it("puts a ball to a left-hander on the same physical pitch as one to a right-hander", () => {
    const toLeft = track({ stopped: { by: "pad", at: { t: 0.5, x: 1.7, off: 0.2, z: 0.4 }, line: "outside_off" } });
    const seen = trackForHand(toLeft, "Left", "Right");
    expect(seen.pitched?.off).toBe(-0.2);
    expect(seen.path.every((p, i) => p.off === -toLeft.path[i]!.off)).toBe(true);
    expect(seen.pitched_line).toBe("outside_leg");
    expect(seen.stopped?.line).toBe("outside_leg");
    expect(seen.swing).toBe(-0.04);
    expect(seen.swing_deg).toBe(-0.18);
    expect(seen.deviation_deg).toBe(0.19);
    expect(trackForHand(toLeft, "Left", "Left")).toBe(toLeft);
    // Projected through the right-hander's frame, the mirrored ball lands where the original did through the left-hander's.
    expect(pitchProjector("Right", 170, 340)(6, seen.pitched!.off)).toEqual(pitchProjector("Left", 170, 340)(6, toLeft.pitched!.off));
  });
});

describe("keeperProjector", () => {
  const keeper = keeperProjector("Right", 340, 260);

  it("shows a higher release point higher on screen, and far things smaller", () => {
    const tall = keeper(18.9, 0.2, 2.35)!;
    const short = keeper(18.9, 0.2, 1.95)!;
    expect(tall[1]).toBeLessThan(short[1]);
    const nearWidth = Math.abs(keeper(1, 1, 0)![0] - keeper(1, -1, 0)![0]);
    const farWidth = Math.abs(keeper(20, 1, 0)![0] - keeper(20, -1, 0)![0]);
    expect(farWidth).toBeLessThan(nearWidth);
    expect(keeper(-3, 0, 0)).toBeNull();
  });

  it("puts the off side on the opposite screen side to the bowler's-end views", () => {
    const behind = behindBowlerProjector("Right", 340, 260);
    const [kOff] = keeper(10, 0.5, 0)!;
    const [kLeg] = keeper(10, -0.5, 0)!;
    const [bOff] = behind(10, 0.5, 0)!;
    const [bLeg] = behind(10, -0.5, 0)!;
    expect(Math.sign(kOff - kLeg)).toBe(-Math.sign(bOff - bLeg));
    const left = keeperProjector("Left", 340, 260);
    expect(Math.sign(left(10, 0.5, 0)![0] - left(10, -0.5, 0)![0])).toBe(-Math.sign(kOff - kLeg));
  });
});
