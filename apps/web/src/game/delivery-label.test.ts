import { expect, it } from "vitest";
import type { Adjudication, DeliveryRecord } from "@cricket-sim/engine";
import { deliveryKind, deliveryLabel } from "./delivery-label";

function record(patch: Partial<Adjudication>): DeliveryRecord {
  return {
    adjudication: {
      legal: true,
      no_ball: null,
      wide: null,
      batter_runs: 0,
      extras: { wides: 0, no_balls: 0, byes: 0, leg_byes: 0, penalty: 0 },
      wicket: null,
      reprieve: null,
      boundary: null,
      free_hit_next: false,
      swap_strike: false,
      counts_as_bouncer: false,
      ...patch,
    },
  } as DeliveryRecord;
}

it("uses adjudication for dots, runs and boundaries", () => {
  expect(deliveryLabel(record({}))).toBe("·");
  expect(deliveryLabel(record({ batter_runs: 1 }))).toBe("1");
  expect(deliveryLabel(record({ batter_runs: 4, boundary: 4 }))).toBe("4");
  expect(deliveryKind(record({ batter_runs: 4, boundary: 4 }))).toBe(
    "boundary",
  );
  // Four run without a rope crossing is not labelled a boundary.
  expect(deliveryKind(record({ batter_runs: 4 }))).toBe("ordinary");
});

it("shows rule-allowed wickets and extras rather than inferring them from contact", () => {
  const wide: Adjudication["wide"] = "OffSide";
  const noBall: Adjudication["no_ball"] = "FrontFoot";
  const wicket: Adjudication["wicket"] = {
    batter: 1,
    kind: "RunOut",
    fielder: 5,
    bowler_credited: false,
  };
  expect(deliveryLabel(record({ wide }))).toBe("wd");
  expect(deliveryLabel(record({ no_ball: noBall }))).toBe("nb");
  expect(deliveryLabel(record({ wicket }))).toBe("W");
  expect(deliveryLabel(record({ wicket, no_ball: noBall }))).toBe("W·nb");
  expect(deliveryKind(record({ wicket }))).toBe("wicket");
  expect(deliveryKind(record({ wide }))).toBe("extra");
  expect(deliveryKind(record({ reprieve: "Caught" }))).toBe("ordinary");
});
