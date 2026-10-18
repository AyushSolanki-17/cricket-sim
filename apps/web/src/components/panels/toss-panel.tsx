import type { Command, Decision } from "@cricket-sim/engine";

export function TossPanel({
  decision,
  submit,
  disabled,
  auto,
}: {
  decision: Extract<Decision, { type: "toss" }>;
  submit(command: Command): void;
  disabled: boolean;
  auto: React.ReactNode;
}) {
  return (
    <section aria-label="Toss decision" className="decision-panel">
      <p className="eyebrow">THE FIRST CALL</p>
      <h2>You won the toss.</h2>
      <p>Set the tone. Would you like to bat or bowl first?</p>
      <div className="button-row">
        {[true, false].map((batFirst) => (
          <button
            key={String(batFirst)}
            disabled={disabled}
            className={
              batFirst === decision.recommended_bat_first ? "primary" : ""
            }
            onClick={() =>
              submit({ type: "toss", team: decision.team, bat_first: batFirst })
            }
          >
            {batFirst ? "Bat first" : "Bowl first"}
            {batFirst === decision.recommended_bat_first && (
              <small>Recommended</small>
            )}
          </button>
        ))}
      </div>
      <div className="decision-actions">{auto}</div>
    </section>
  );
}
