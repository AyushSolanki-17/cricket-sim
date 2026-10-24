import type { Metadata } from "next";
import type { ReactNode } from "react";
import Link from "next/link";
import { ClientGame } from "@/components/client-game";
import { ThemeToggle } from "@/components/theme-toggle";
import { DEFAULT_THEME, themeBootScript } from "@/storage/theme";
import "./globals.css";

export const metadata: Metadata = {
  title: "Cricket Tactics · The captain’s game",
  description:
    "A strategy-first T20 cricket simulator. Pick your XI, set your intent and captain every ball.",
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" data-theme={DEFAULT_THEME} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeBootScript }} />
      </head>
      <body>
        <a className="skip-link" href="#main">
          Skip to content
        </a>
        <header className="site-header">
          <Link className="brand" href="/">
            <span className="brand-icon" aria-hidden="true">
              Ⅲ
            </span>{" "}
            CRICKET <span>TACTICS</span>
          </Link>
          <nav aria-label="Main navigation">
            <Link href="/new">New match</Link>
            <Link href="/debug">Engine lab</Link>
          </nav>
          <span className="local-badge">
            <i /> LOCAL PLAY
          </span>
          <ThemeToggle />
        </header>
        <ClientGame>{children}</ClientGame>
        <footer className="site-footer">
          <span>THE CAPTAIN’S GAME</span>
          <span>20 overs. Every decision matters.</span>
        </footer>
      </body>
    </html>
  );
}
