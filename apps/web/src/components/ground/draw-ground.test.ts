import { expect, it } from "vitest";
import type { VenueView } from "@cricket-sim/engine";
import { groundCamera } from "./draw-ground";

it("maps fixed +x toward end B at the top and +y to the left without changing coordinates", () => {
  const venue = {
    boundary: [
      { x: -70, y: -65 },
      { x: 70, y: 65 },
    ],
  } as VenueView;
  const camera = groundCamera(venue, 600, 600);
  const centre = camera.point({ x: 0, y: 0 });
  expect(centre).toEqual({ x: 300, y: 300 });
  expect(camera.point({ x: 10.06, y: 0 }).y).toBeLessThan(centre.y);
  expect(camera.point({ x: -10.06, y: 0 }).y).toBeGreaterThan(centre.y);
  expect(camera.point({ x: 0, y: 5 }).x).toBeLessThan(centre.x);
  expect(camera.point({ x: 0, y: -5 }).x).toBeGreaterThan(centre.x);
  for (const spot of venue.boundary) {
    const point = camera.point(spot);
    expect(point.x).toBeGreaterThan(0);
    expect(point.x).toBeLessThan(600);
    expect(point.y).toBeGreaterThan(0);
    expect(point.y).toBeLessThan(600);
  }
});

it("turns 180° to put end A at the top, and inverts exactly", () => {
  const venue = { boundary: [{ x: -70, y: -65 }, { x: 70, y: 65 }] } as VenueView;
  const camera = groundCamera(venue, 640, 480, true);
  const centre = camera.point({ x: 0, y: 0 });
  expect(camera.point({ x: -10.06, y: 0 }).y).toBeLessThan(centre.y);
  expect(camera.point({ x: 0, y: 5 }).x).toBeGreaterThan(centre.x);
  for (const spot of [{ x: 12.5, y: -30 }, { x: -60, y: 4 }]) {
    const back = camera.ground(camera.point(spot));
    expect(back.x).toBeCloseTo(spot.x);
    expect(back.y).toBeCloseTo(spot.y);
  }
});
