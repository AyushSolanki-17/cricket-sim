import type { PitchProfile } from "@cricket-sim/engine";

export type PitchMaterial = { base: string; light: string; dark: string; grass: string };

/** Small palette cues for familiar wicket materials, kept in the renderer. */
export function pitchMaterial(pitch: PitchProfile): PitchMaterial {
  const name = pitch.name.toLowerCase();
  if (name.includes("black")) return { base: "#776956", light: "#a08a6e", dark: "#51483e", grass: "#7d8862" };
  if (name.includes("red")) return { base: "#a76f50", light: "#c28d66", dark: "#754a38", grass: "#79815e" };
  if (name.includes("south african")) return { base: "#a37a55", light: "#bea078", dark: "#76583f", grass: "#798661" };
  if (name.includes("australian")) return { base: "#b39b68", light: "#c8b27d", dark: "#87724e", grass: "#7e8d68" };
  if (name.includes("english") || pitch.grass > 0.5) return { base: "#898064", light: "#a89d78", dark: "#615944", grass: "#75845d" };
  if (pitch.abrasiveness > 0.58) return { base: "#a27e55", light: "#bc9a69", dark: "#75573a", grass: "#7b825d" };
  return { base: "#ad9064", light: "#c5aa79", dark: "#7f6646", grass: "#7d8e67" };
}
