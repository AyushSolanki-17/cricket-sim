import type { Player, Role } from "@cricket-sim/engine";

type PlayerIconKind = "batter" | "all-rounder" | "bowler" | "fast" | "spinner" | "keeper";

function Icon({ kind, className = "" }: { kind: PlayerIconKind; className?: string }) {
  return (
    <svg className={`player-icon player-icon--${kind} ${className}`} viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      {kind === "batter" && <><path d="m6 18 9-12 2 2-9 12z" /><path d="m5 19 2-1M16 5l2-2" /><circle cx="18.5" cy="17.5" r="2" /></>}
      {kind === "all-rounder" && <><path d="m4 18 9-12 2 2-9 12z" /><path d="M16 17a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z" /><path d="m14.5 13 1.2 1.2 2-2.4" /></>}
      {kind === "bowler" && <><circle cx="17" cy="7" r="3" /><path d="M4 20c1-4 3-6 6-7l3-1M10 13l3 2 2-3M6 8l2-2 2 2" /></>}
      {kind === "fast" && <><circle cx="16" cy="14" r="4" /><path d="M2 8h8M4 12h5M2 16h6M16 10l1 4 3-2" /></>}
      {kind === "spinner" && <><circle cx="12" cy="12" r="3.5" /><path d="M5 7a8 8 0 0 1 13-1M19 17a8 8 0 0 1-13 1M18 4l.5 3-3-.2M6 20l-.5-3 3 .2" /></>}
      {kind === "keeper" && <><path d="M5 3v11M9 3v9M13 4v8M17 7v6" /><path d="M4 12c-1 3 1 7 4 8h8c3-1 4-4 3-7l-2-3-3 2-2-2-3 2-2-2z" /></>}
    </svg>
  );
}

export function RoleIcon({ role }: { role: Role }) {
  const kind: PlayerIconKind = role === "WicketKeeper" ? "keeper" : role === "AllRounder" ? "all-rounder" : role === "Bowler" ? "bowler" : "batter";
  return <Icon kind={kind} />;
}

export function BowlingIcon({ player }: { player: Player }) {
  const bowling = player.bowling;
  if (!bowling) return null;
  const kind: PlayerIconKind = bowling.style !== "Pace" ? "spinner" : bowling.skills.pace_kmh >= 136 ? "fast" : "bowler";
  return <Icon kind={kind} />;
}
