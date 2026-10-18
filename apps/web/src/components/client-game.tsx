"use client";

import dynamic from "next/dynamic";
import { usePathname } from "next/navigation";
import type { ReactNode } from "react";
import { MatchDesk } from "./match/match-desk";

const GameProvider = dynamic(
  () => import("./game-provider").then((module) => module.GameProvider),
  {
    ssr: false,
    loading: () => (
      <main id="main" className="loading-state" role="status">
        Loading Cricket Tactics…
      </main>
    ),
  },
);

export function ClientGame({ children }: { children: ReactNode }) {
  return (
    <GameProvider>
      <GameScreen>{children}</GameScreen>
    </GameProvider>
  );
}

/** A new in-memory match must open even after the network has disconnected. */
function GameScreen({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const matchId = /^\/match\/([^/]+)$/.exec(pathname)?.[1];
  return matchId ? <MatchDesk id={matchId} /> : children;
}
