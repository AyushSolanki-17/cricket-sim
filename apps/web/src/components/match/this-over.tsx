import type { Event } from "@cricket-sim/engine";
import { deliveryKind, deliveryLabel } from "@/game/delivery-label";

export function ThisOver({ events }: { events: readonly Event[] }) {
  const over = events.findLast((event) => event.type === "over_started");
  const deliveries = over
    ? events.filter(
        (event) =>
          event.type === "delivery" &&
          event.delivery.record.innings === over.innings &&
          event.delivery.record.over === over.over,
      )
    : [];
  return (
    <section className="this-over" aria-label="This over">
      <span className="this-over-label">
        {over ? `Over ${over.over + 1}` : "This over"}
      </span>
      <ol>
        {deliveries.map(
          (event) =>
            event.type === "delivery" && (
              <li
                key={event.delivery.record.seq}
                className={`ball-chip ${deliveryKind(event.delivery.record)}`}
                title={event.delivery.commentary}
                aria-label={event.delivery.commentary}
              >
                {deliveryLabel(event.delivery.record)}
              </li>
            ),
        )}
        {deliveries.length === 0 && (
          <li className="muted">No balls yet</li>
        )}
      </ol>
    </section>
  );
}
