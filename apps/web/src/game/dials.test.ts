import { describe, expect, it } from "vitest";
import { gaugeAngle, gaugeValue, laneValue, polar, snap } from "./dials";

describe("gauge", () => {
  it("runs from the left over the top to the right", () => {
    const [lx, ly] = polar(0, 0, 10, gaugeAngle(0));
    const [tx, ty] = polar(0, 0, 10, gaugeAngle(0.5));
    const [rx] = polar(0, 0, 10, gaugeAngle(1));
    expect(lx).toBeCloseTo(-10);
    expect(ly).toBeCloseTo(0);
    expect(tx).toBeCloseTo(0);
    expect(ty).toBeCloseTo(-10);
    expect(rx).toBeCloseTo(10);
  });

  it("reads a pointer back to a value, pinning below the centre", () => {
    for (const value of [0.05, 0.3, 0.7, 0.95]) {
      const [x, y] = polar(0, 0, 40, gaugeAngle(value));
      expect(gaugeValue(x, y)).toBeCloseTo(value);
    }
    expect(gaugeValue(-5, 3)).toBe(0);
    expect(gaugeValue(5, 3)).toBe(1);
  });
});

describe("lane and snapping", () => {
  it("measures along a lane in either direction", () => {
    expect(laneValue(30, 20, 60)).toBeCloseTo(0.25);
    expect(laneValue(30, 60, 20)).toBeCloseTo(0.75);
    expect(laneValue(80, 20, 60)).toBe(1);
  });

  it("snaps to a nearby named value only", () => {
    expect(snap(0.93, [0.7, 0.95, 1])).toBe(0.95);
    expect(snap(0.85, [0.7, 0.95, 1])).toBe(0.85);
  });
});
