"use client";

import { useSyncExternalStore } from "react";

function subscribe(onChange: () => void) {
  document.addEventListener("fullscreenchange", onChange);
  return () => document.removeEventListener("fullscreenchange", onChange);
}

/** Toggles browser full screen for the match, where the browser allows it. */
export function FullscreenButton() {
  const supported = useSyncExternalStore(subscribe, () => document.fullscreenEnabled, () => false);
  const active = useSyncExternalStore(subscribe, () => document.fullscreenElement !== null, () => false);
  if (!supported) return null;
  return (
    <button
      type="button"
      className="fullscreen-button"
      aria-pressed={active}
      onClick={() =>
        void (active
          ? document.exitFullscreen()
          : document.documentElement.requestFullscreen()
        ).catch(() => undefined)
      }
    >
      <span aria-hidden="true">{active ? "⤡" : "⤢"}</span>
      {active ? "Exit full screen" : "Full screen"}
    </button>
  );
}
