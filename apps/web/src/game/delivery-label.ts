import type { DeliveryRecord } from "@cricket-sim/engine";

/** Display the rules decision; never infer legality or a dismissal from physics. */
export function deliveryLabel(record: DeliveryRecord): string {
  const decision = record.adjudication;
  const extras = decision.no_ball
    ? "nb"
    : decision.wide
      ? "wd"
      : decision.extras.byes
        ? `${decision.extras.byes}b`
        : decision.extras.leg_byes
          ? `${decision.extras.leg_byes}lb`
          : "";
  if (decision.wicket) return extras ? `W·${extras}` : "W";
  return (
    extras || (decision.batter_runs === 0 ? "·" : String(decision.batter_runs))
  );
}

export function deliveryKind(
  record: DeliveryRecord,
): "wicket" | "boundary" | "extra" | "ordinary" {
  const decision = record.adjudication;
  return decision.wicket
    ? "wicket"
    : decision.boundary
      ? "boundary"
      : decision.no_ball ||
          decision.wide ||
          decision.extras.byes ||
          decision.extras.leg_byes
        ? "extra"
        : "ordinary";
}
