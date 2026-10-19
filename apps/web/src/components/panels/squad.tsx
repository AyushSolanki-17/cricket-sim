import type { TeamView } from "@cricket-sim/engine";
import { bowlingLabel } from "@/game/format";
import { BowlingIcon, RoleIcon } from "./player-icon";

const roles = {
  Batter: "Batter",
  WicketKeeper: "Wicketkeeper",
  AllRounder: "All-rounder",
  Bowler: "Bowler",
};

function Rating({ label, value }: { label: string; value: number }) {
  return (
    <div className="rating">
      <span>{label}</span>
      <meter
        min={0}
        max={100}
        value={value}
        aria-label={`${label}: ${Math.round(value)} out of 100`}
      />
    </div>
  );
}

export function Squad({
  team,
  opponent = false,
}: {
  team: TeamView;
  opponent?: boolean;
}) {
  return (
    <section
      className={`squad-card ${opponent ? "opponent" : ""}`}
      aria-label={`${team.name} squad`}
    >
      <header>
        <div className="team-monogram">{team.short}</div>
        <div>
          <p className="eyebrow">
            {opponent ? "THE OPPOSITION" : "YOUR DRESSING ROOM"}
          </p>
          <h2>{team.name}</h2>
        </div>
        <span className="count">XI</span>
      </header>
      <div className="squad-columns">
        <span>PLAYING XI / BATTING ORDER</span>
        <span>KEY RATINGS</span>
      </div>
      <ol className="player-list">
        {team.players.map((player) => (
          <li key={player.id}>
            <div className="player-info">
              <strong>
                {player.name}
              </strong>
              <span className="player-classification">
                <RoleIcon role={player.role} />
                {roles[player.role]} · {player.bats === "Right" ? "RHB" : "LHB"}{" "}
                · {bowlingLabel(player)}
                {(player.role === "Bowler" || player.role === "AllRounder") && <BowlingIcon player={player} />}
              </span>
            </div>
            <div className="ratings">
              <Rating label="BAT" value={player.batting.bat_control} />
              <Rating
                label={player.bowling ? "BWL" : "FLD"}
                value={
                  player.bowling?.skills.accuracy ?? player.fielding.catching
                }
              />
            </div>
          </li>
        ))}
      </ol>
      <p className="card-note">
        BAT: bat control · BWL: accuracy · FLD: catching
      </p>
    </section>
  );
}
