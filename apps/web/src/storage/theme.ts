export type ThemeChoice = "dark" | "light" | "system";

const THEME_KEY = "cricket-sim.theme.v1";

/** The night-match look is the default until the player picks another. */
export const DEFAULT_THEME: ThemeChoice = "dark";

export function isThemeChoice(value: unknown): value is ThemeChoice {
  return value === "dark" || value === "light" || value === "system";
}

export function writeTheme(theme: ThemeChoice): void {
  try {
    localStorage.setItem(THEME_KEY, theme);
  } catch {
    // Storage can be disabled; the theme still applies for this visit.
  }
}

/**
 * Inline in <head>: applies the saved theme before the first paint so the
 * page never flashes the default one.
 */
export const themeBootScript = `(function(){try{var t=localStorage.getItem(${JSON.stringify(THEME_KEY)});if(t==="dark"||t==="light"||t==="system")document.documentElement.setAttribute("data-theme",t)}catch(e){}})()`;
