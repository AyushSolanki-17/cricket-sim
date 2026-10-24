import { EngineWorker } from "@cricket-sim/engine/worker-client";

const wasmHash = process.env.NEXT_PUBLIC_ENGINE_WASM_HASH;
/** Versioned by content so a deploy never runs new worker code against a cached old engine. */
export const ENGINE_WASM_URL = wasmHash ? `/cts_engine_bg.wasm?v=${wasmHash}` : "/cts_engine_bg.wasm";

export async function connectEngine(): Promise<EngineWorker> {
  const worker = new Worker(new URL("./engine.worker.ts", import.meta.url), {
    type: "module",
  });
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      EngineWorker.connect(worker, ENGINE_WASM_URL),
      new Promise<never>((_, reject) => {
        timeout = setTimeout(
          () =>
            reject(
              new Error(
                "The match engine took too long to load. Please try again.",
              ),
            ),
          20_000,
        );
      }),
    ]);
  } catch (error) {
    worker.terminate();
    throw error;
  } finally {
    clearTimeout(timeout);
  }
}
