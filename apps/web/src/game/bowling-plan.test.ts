import { describe, expect, it } from "vitest";
import type { BowlingMenu } from "@cricket-sim/engine";
import { defaultPlan, intentFromPlan, planFromIntent, quickPlans } from "./bowling-plan";

const setting = (label: string, value: number) => ({ label, value });

function menu(spin: boolean): BowlingMenu {
  const lengths = spin ? [1.5, 3, 4.3, 5.4, 6.8, 8.5] : [1.25, 3.5, 6, 8, 10, 12];
  return {
    arm: "Right",
    style: spin ? "FingerSpin" : "Pace",
    families: spin
      ? [{ family: "StockSpin", label: "off-break", variation: false }, { family: "WrongUn", label: "carrom ball", variation: true }]
      : [{ family: "SeamUp", label: "seam-up", variation: false }, { family: "OffCutter", label: "off-cutter", variation: true }],
    lengths: (["Yorker", "Full", "Good", "BackOfLength", "Short", "Bouncer"] as const).map((band, i) => ({ band, label: band.toLowerCase(), length_m: lengths[i]! })),
    lines: ([["WideOutsideOff", 0.72], ["OutsideOff", 0.4], ["FourthStump", 0.24], ["OffStump", 0.11], ["Middle", 0], ["LegStump", -0.11], ["Pads", -0.22]] as const).map(([band, line_m]) => ({ band, label: band.toLowerCase(), line_m })),
    creases: [setting("close to the stumps", 0), setting("natural", 0.2), setting("wide of the crease", 0.85)],
    natural_crease: 0.2,
    efforts: [setting("within themselves", 0.7), setting("stock", 0.95), setting("everything", 1)],
    flights: spin ? [setting("flat and quick", 0.15), setting("stock", 0.5), setting("tossed up", 0.9)] : [],
  };
}

describe("bowling plans", () => {
  it("turns named choices into the engine's numbers", () => {
    const m = menu(false);
    const intent = intentFromPlan(m, { ...defaultPlan(m), length: "Yorker", line: "WideOutsideOff", side: "Around", crease: 0.85 });
    expect(intent).toMatchObject({ family: "SeamUp", side: "Around", crease: 0.85, length_m: 1.25, line_m: 0.72, effort: 0.95, flight: 0 });
    expect(intent.label).toBe("seam-up, yorker, wideoutsideoff, around the wicket, wide of the crease");
  });

  it("uses a spinner's own lengths and flight", () => {
    const m = menu(true);
    const intent = intentFromPlan(m, defaultPlan(m));
    expect(intent.length_m).toBe(4.3);
    expect(intent.flight).toBe(0.5);
  });

  it("reads an intent back into named choices plus a fine-tune", () => {
    const m = menu(false);
    const plan = planFromIntent(m, { family: "OffCutter", side: "Over", crease: 0.3, length_m: 6.48, line_m: 0.29, effort: 0.98, flight: 0, label: "" });
    expect(plan).toMatchObject({ family: "OffCutter", crease: 0.2, effort: 1, length: "Good", line: "FourthStump", lengthNudge: 0.5, lineNudge: 0.05 });
    expect(intentFromPlan(m, plan).length_m).toBe(6.5);
    expect(intentFromPlan(m, plan).label).toContain("(0.50 m shorter)");
  });

  it("offers quick plans only with deliveries this bowler has", () => {
    const pace = quickPlans(menu(false), defaultPlan(menu(false)));
    expect(pace.map((q) => q.key)).toContain("wide-yorker");
    expect(pace.find((q) => q.key === "slower")?.plan.family).toBe("OffCutter");
    expect(pace.some((q) => q.plan.family === "Outswinger")).toBe(false);
    const spin = quickPlans(menu(true), defaultPlan(menu(true)));
    expect(spin.find((q) => q.key === "WrongUn")?.label).toBe("Carrom ball, good length");
    expect(spin.find((q) => q.key === "tossed")?.plan.flight).toBe(0.9);
  });
});
