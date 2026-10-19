import type { MatchView } from "@cricket-sim/engine";
import type { MatchState } from "@/engine/controller";
import { bowlingLabel, overs, rate } from "@/game/format";
import { ThisOver } from "./this-over";

export function Scoreboard({
  state,
  view,
}: {
  state: MatchState;
  view: MatchView;
}) {
  const last = state.events.findLast((event) => event.type === "delivery");
  const score = view.live?.score ?? last?.delivery.score;
  const innings = view.innings[view.live?.innings ?? score?.innings ?? 0];
  const batting = innings ? view.teams[innings.batting] : undefined;
  const bowling = innings ? view.teams[innings.bowling] : undefined;
  const live = view.live;
  const striker = live?.striker ?? innings?.striker;
  const nonStriker = live?.non_striker ?? innings?.non_striker;
  const bowler = live?.bowler ?? innings?.bowler;
  const batters = [striker, nonStriker]
    .filter((id) => id !== undefined)
    .map((id) => ({
      player: batting?.players.find((player) => player.id === id),
      card: innings?.batters.find((card) => card.id === id),
    }));
  const bowlerCard = innings?.bowlers.find((card) => card.id === bowler);
  const bowlerPlayer = bowling?.players.find((player) => player.id === bowler);

  return (
    <section
      className="live-scoreboard scoreboard"
      aria-label="Scoreboard"
      aria-live="polite"
      aria-atomic="true"
    >
      <div className="score-top">
        <div>
          <p className="eyebrow">
            {state.status === "complete"
              ? "MATCH COMPLETE"
              : batting
                ? `${batting.short} BATTING · INNINGS ${(score?.innings ?? 0) + 1}`
                : "THE TOSS"}
          </p>
          <div className="score-total">
            <strong>
              {score ? `${score.runs}/${score.wickets}` : "Ready to play"}
            </strong>
            {score && (
              <span>
                {score.overs}
                <small>OVERS</small>
              </span>
            )}
          </div>
        </div>
        <dl className="score-metrics">
          <div>
            <dt>Run rate</dt>
            <dd>{score?.run_rate.toFixed(2) ?? "—"}</dd>
          </div>
          {score?.target != null && (
            <>
              <div>
                <dt>Target</dt>
                <dd>{score.target}</dd>
              </div>
              <div>
                <dt>Required rate</dt>
                <dd>{score.required_rate?.toFixed(2) ?? "—"}</dd>
              </div>
            </>
          )}
          <div>
            <dt>Partnership</dt>
            <dd>
              {live
                ? `${live.partnership_runs} (${live.partnership_balls})`
                : innings
                  ? `${innings.partnership_runs} (${innings.partnership_balls})`
                  : "—"}
            </dd>
          </div>
        </dl>
        <div className="phase-badges">
          {live && <span>{live.phase}</span>}
          {live?.free_hit && <span className="free-hit">FREE HIT</span>}
          {state.status === "presenting" && (
            <span>● {state.paused ? "Paused" : "In play"}</span>
          )}
        </div>
      </div>
      {innings && (
        <div className="player-figures">
          <div className="batting-figures">
            {batters.map(({ player, card }, index) => (
              <div key={index}>
                <span>
                  {index === 0 ? "▶" : "○"} {player?.name ?? "Awaiting batter"}
                  {player && (
                    <small className="player-style-label">
                      {player.bats === "Left" ? "LHB" : "RHB"}
                    </small>
                  )}
                </span>
                <strong>{card ? `${card.runs} (${card.balls})` : "—"}</strong>
                <small>
                  {card &&
                    `4s ${card.fours} · 6s ${card.sixes} · SR ${rate(card.runs, card.balls, 100)}`}
                </small>
              </div>
            ))}
          </div>
          <div className="bowling-figures">
            <span>
              ▲ {bowlerPlayer?.name ?? "Next bowler to be selected"}
              {bowlerPlayer && (
                <small className="player-style-label">
                  {bowlingLabel(bowlerPlayer)}
                </small>
              )}
            </span>
            <strong>
              {bowlerCard ? `${bowlerCard.wickets}/${bowlerCard.runs}` : "—"}
            </strong>
            <small>
              {bowlerCard &&
                `${overs(bowlerCard.legal_balls)} ov · Econ ${rate(bowlerCard.runs, bowlerCard.legal_balls, 6)}`}
            </small>
            <ThisOver events={state.events} />
          </div>
        </div>
      )}
    </section>
  );
}
