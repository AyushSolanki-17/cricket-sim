import type { BowlingMenu, DeliveryFamily, DeliveryIntent, LengthBand, LineBand, SideOfWicket } from "@cricket-sim/engine";
import { nearest } from "./tracking";

/** A delivery plan in a captain's terms; every value is a name from the engine's menu. */
export type BowlingPlan = {
  family: DeliveryFamily;
  side: SideOfWicket;
  crease: number;
  effort: number;
  flight: number;
  length: LengthBand;
  line: LineBand;
  /** Fine-tuning away from the named length and line, metres. */
  lengthNudge: number;
  lineNudge: number;
};

export const LENGTH_NUDGE = 0.25;
export const LINE_NUDGE = 0.05;

const round = (value: number) => Math.round(value * 1000) / 1000;

function lengthOf(menu: BowlingMenu, band: LengthBand): number {
  return menu.lengths.find((choice) => choice.band === band)?.length_m ?? 6;
}

function lineOf(menu: BowlingMenu, band: LineBand): number {
  return menu.lines.find((choice) => choice.band === band)?.line_m ?? 0;
}

/** The bowler's stock ball. */
export function stockFamily(menu: BowlingMenu): DeliveryFamily {
  const stock = menu.flights.length ? "StockSpin" : "SeamUp";
  return menu.families.some((choice) => choice.family === stock) ? stock : (menu.families[0]?.family ?? stock);
}

export function defaultPlan(menu: BowlingMenu): BowlingPlan {
  return {
    family: stockFamily(menu),
    side: "Over",
    crease: menu.natural_crease,
    effort: menu.efforts.find((choice) => choice.label === "stock")?.value ?? 0.95,
    flight: menu.flights.find((choice) => choice.label === "stock")?.value ?? 0,
    length: "Good",
    line: "OffStump",
    lengthNudge: 0,
    lineNudge: 0,
  };
}

/** Read an existing intent (previous orders, the AI's suggestion) back into named choices. */
export function planFromIntent(menu: BowlingMenu, intent: DeliveryIntent): BowlingPlan {
  const length = nearest(menu.lengths, (choice) => choice.length_m, intent.length_m);
  const line = nearest(menu.lines, (choice) => choice.line_m, intent.line_m);
  const crease = nearest(menu.creases, (choice) => choice.value, intent.crease);
  const effort = nearest(menu.efforts, (choice) => choice.value, intent.effort);
  const flight = nearest(menu.flights, (choice) => choice.value, intent.flight);
  const known = menu.families.some((choice) => choice.family === intent.family);
  return {
    family: known ? intent.family : defaultPlan(menu).family,
    side: intent.side,
    crease: crease?.value ?? menu.natural_crease,
    effort: effort?.value ?? intent.effort,
    flight: flight?.value ?? 0,
    length: length?.band ?? "Good",
    line: line?.band ?? "OffStump",
    lengthNudge: snap(intent.length_m - (length?.length_m ?? intent.length_m), LENGTH_NUDGE),
    lineNudge: snap(intent.line_m - (line?.line_m ?? intent.line_m), LINE_NUDGE),
  };
}

function snap(value: number, step: number): number {
  return round(Math.round(value / step) * step);
}

export function lengthMetres(menu: BowlingMenu, plan: BowlingPlan): number {
  return round(Math.min(16, Math.max(-1, lengthOf(menu, plan.length) + plan.lengthNudge)));
}

export function lineMetres(menu: BowlingMenu, plan: BowlingPlan): number {
  return round(Math.min(1.5, Math.max(-1.5, lineOf(menu, plan.line) + plan.lineNudge)));
}

/** "off-cutter, good length, fourth stump, around the wicket, wide of the crease". */
export function planLabel(menu: BowlingMenu, plan: BowlingPlan): string {
  const family = menu.families.find((choice) => choice.family === plan.family)?.label ?? plan.family;
  const length = menu.lengths.find((choice) => choice.band === plan.length)?.label ?? plan.length;
  const line = menu.lines.find((choice) => choice.band === plan.line)?.label ?? plan.line;
  const parts = [family, length + nudgeText(plan.lengthNudge, "fuller", "shorter", true), line + nudgeText(plan.lineNudge, "wider", "straighter", false)];
  if (plan.side === "Around") parts.push("around the wicket");
  const crease = menu.creases.find((choice) => choice.value === plan.crease)?.label;
  if (crease && crease !== "natural") parts.push(crease);
  return parts.join(", ").slice(0, 80);
}

function nudgeText(nudge: number, negative: string, positive: string, metres: boolean): string {
  if (Math.abs(nudge) < 1e-6) return "";
  const amount = metres ? `${Math.abs(nudge).toFixed(2)} m` : `${Math.round(Math.abs(nudge) * 100)} cm`;
  return ` (${amount} ${nudge < 0 ? negative : positive})`;
}

export function intentFromPlan(menu: BowlingMenu, plan: BowlingPlan): DeliveryIntent {
  return {
    family: plan.family,
    side: plan.side,
    crease: plan.crease,
    length_m: lengthMetres(menu, plan),
    line_m: lineMetres(menu, plan),
    effort: plan.effort,
    flight: menu.flights.length ? plan.flight : 0,
    label: planLabel(menu, plan),
  };
}

export type QuickPlan = { key: string; label: string; plan: BowlingPlan };

/** One-click plans built only from what this bowler can bowl. */
export function quickPlans(menu: BowlingMenu, base: BowlingPlan): QuickPlan[] {
  const has = (family: DeliveryFamily) => menu.families.some((choice) => choice.family === family);
  const stock = stockFamily(menu);
  const label = (family: DeliveryFamily) => menu.families.find((choice) => choice.family === family)?.label ?? family;
  const flight = (name: string) => menu.flights.find((choice) => choice.label === name)?.value ?? base.flight;
  const make = (key: string, text: string, family: DeliveryFamily, length: LengthBand, line: LineBand, extra: Partial<BowlingPlan> = {}): QuickPlan => ({
    key,
    label: text,
    plan: { ...base, family, length, line, lengthNudge: 0, lineNudge: 0, ...extra },
  });
  if (menu.flights.length) {
    const plans = [
      make("stock", `${label(stock)}, good length, off stump`, stock, "Good", "OffStump", { flight: flight("stock") }),
      make("tossed", "Tossed up, full, outside off", stock, "Full", "FourthStump", { flight: flight("tossed up") }),
      make("dart", "Flat and quick at the stumps", has("Quicker") ? "Quicker" : stock, "Good", "Middle", { flight: flight("flat and quick") }),
      make("yorker", "Yorker at the stumps", stock, "Yorker", "Middle", { flight: flight("flat and quick") }),
    ];
    for (const family of ["WrongUn", "Slider", "TopSpinner", "Flipper"] as const)
      if (has(family)) plans.push(make(family, `${capitalise(label(family))}, good length`, family, "Good", "OffStump"));
    return plans;
  }
  const plans = [
    make("yorker", "Yorker at the stumps", stock, "Yorker", "Middle"),
    make("wide-yorker", "Wide yorker", stock, "Yorker", "WideOutsideOff"),
    make("channel", "Hard length in the channel", stock, "BackOfLength", "FourthStump"),
    make("good", "Good length, off stump", stock, "Good", "OffStump"),
    make("bouncer", "Bouncer", stock, "Bouncer", "OffStump"),
  ];
  const slower = (["KnuckleBall", "BackOfHand", "OffCutter", "LegCutter"] as const).find(has);
  if (slower) plans.push(make("slower", `${capitalise(label(slower))} into the pitch`, slower, "BackOfLength", "OffStump"));
  for (const family of ["Outswinger", "Inswinger"] as const)
    if (has(family)) plans.push(make(family, `Full ${label(family)}`, family, "Full", family === "Outswinger" ? "FourthStump" : "Middle"));
  return plans;
}

function capitalise(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
