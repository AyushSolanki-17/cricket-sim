/** The web build: `<app version>+<commit>[-dirty]`, and the engine wasm's content hash. */
export type BuildInfo = { app: string; wasm: string };

export function buildInfo(): BuildInfo {
  return {
    app: process.env.NEXT_PUBLIC_APP_BUILD || "unknown",
    wasm: process.env.NEXT_PUBLIC_ENGINE_WASM_HASH || "unknown",
  };
}
