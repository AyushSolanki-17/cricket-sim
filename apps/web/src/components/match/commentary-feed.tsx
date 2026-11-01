import { useMemo } from "react";
import type { Event } from "@cricket-sim/engine";
import { deliveryKind, deliveryLabel } from "@/game/delivery-label";

type FeedEvent = Extract<Event, { type: "delivery" | "over_completed" | "substitution" }>;
type Group = { innings: number; over: number; events: FeedEvent[] };

/** Where an event sits in the feed: its innings and over. */
function place(event: FeedEvent): { innings: number; over: number } {
  if (event.type === "delivery") return event.delivery.record;
  if (event.type === "substitution") return { innings: event.substitution.innings, over: Math.floor(event.substitution.legal_balls / 6) };
  return event;
}

export function CommentaryFeed({ events, name = (id) => `Player ${id}` }: { events: readonly Event[]; name?: (id: number) => string }) {
  const groups = useMemo(() => {
    const grouped = new Map<string, Group>();
    for (const event of events) {
      if (event.type !== "delivery" && event.type !== "over_completed" && event.type !== "substitution")
        continue;
      const record = place(event);
      const key = `${record.innings}:${record.over}`;
      const group = grouped.get(key) ?? {
        innings: record.innings,
        over: record.over,
        events: [],
      };
      group.events.push(event);
      grouped.set(key, group);
    }
    return Array.from(grouped.values()).reverse();
  }, [events]);
  return (
    <section className="commentary-panel" aria-label="Commentary">
      <div className="section-heading">
        <h2>From the ground</h2>
        <span>Newest first · Recorded facts</span>
      </div>
      {!groups.length ? (
        <p className="muted">The opening delivery is still to come.</p>
      ) : (
        <div className="commentary-scroll">
          {groups.map((group) => (
            <section
              key={`${group.innings}:${group.over}`}
              className="commentary-over"
            >
              <h3>
                Innings {group.innings + 1} <span>Over {group.over + 1}</span>
              </h3>
              <ol className="commentary">
                {group.events.toReversed().map((event) =>
                  event.type === "substitution" ? (
                    <li key={`sub-${event.substitution.team}`} className="substitution">
                      <span className="ball-chip substitution">IP</span>
                      <div>
                        <small>IMPACT PLAYER{event.substitution.over_interrupted ? " · OVER INTERRUPTED" : ""}</small>
                        <p>{name(event.substitution.player_in)} comes on for {name(event.substitution.out)}, who takes no further part.</p>
                      </div>
                    </li>
                  ) : event.type === "over_completed" ? (
                    <li key="summary" className="over-summary">
                      <span>OVER</span>
                      <p>
                        {event.runs} runs · {event.wickets} wickets
                      </p>
                    </li>
                  ) : (
                    <li
                      key={event.delivery.record.seq}
                      className={deliveryKind(event.delivery.record)}
                    >
                      <span
                        className={`ball-chip ${deliveryKind(event.delivery.record)}`}
                      >
                        {deliveryLabel(event.delivery.record)}
                      </span>
                      <div>
                        <small>
                          {event.delivery.record.over}.
                          {event.delivery.record.ball}
                          {event.delivery.record.adjudication.wicket &&
                            " · WICKET"}
                          {event.delivery.record.adjudication.boundary &&
                            " · BOUNDARY"}
                        </small>
                        <p>{event.delivery.commentary}</p>
                      </div>
                    </li>
                  ),
                )}
              </ol>
            </section>
          ))}
        </div>
      )}
    </section>
  );
}
