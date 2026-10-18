import { EngineWorker } from "@cricket-sim/engine/worker-client";

export async function connectEngine(): Promise<EngineWorker> {
  const worker = new Worker(new URL("./engine.worker.ts", import.meta.url), {
    type: "module",
  });
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      EngineWorker.connect(worker, "/cts_engine_bg.wasm"),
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
