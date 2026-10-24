"use client";

import { useSyncExternalStore } from "react";
import type { ReactNode } from "react";
import { DEFAULT_THEME, isThemeChoice, writeTheme } from "@/storage/theme";
import type { ThemeChoice } from "@/storage/theme";

const listeners = new Set<() => void>();

function subscribe(onChange: () => void) {
  listeners.add(onChange);
  return () => listeners.delete(onChange);
}

function currentTheme(): ThemeChoice {
  const value = document.documentElement.getAttribute("data-theme");
  return isThemeChoice(value) ? value : DEFAULT_THEME;
}

function chooseTheme(theme: ThemeChoice) {
  document.documentElement.setAttribute("data-theme", theme);
  writeTheme(theme);
  listeners.forEach((listener) => listener());
}

const CHOICES: readonly { theme: ThemeChoice; label: string; icon: ReactNode }[] = [
  {
    theme: "light",
    label: "Light theme",
    icon: <><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></>,
  },
  {
    theme: "dark",
    label: "Dark theme",
    icon: <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />,
  },
  {
    theme: "system",
    label: "Match system theme",
    icon: <><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></>,
  },
];

/** Light, dark or system colour theme; the choice is remembered on this device. */
export function ThemeToggle() {
  const theme = useSyncExternalStore(subscribe, currentTheme, () => DEFAULT_THEME);
  return (
    <div className="theme-toggle" role="group" aria-label="Colour theme">
      {CHOICES.map((choice) => (
        <button
          key={choice.theme}
          type="button"
          aria-label={choice.label}
          aria-pressed={theme === choice.theme}
          title={choice.label}
          onClick={() => chooseTheme(choice.theme)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">{choice.icon}</svg>
        </button>
      ))}
    </div>
  );
}
