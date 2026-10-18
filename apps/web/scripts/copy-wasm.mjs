import { copyFile, mkdir } from "node:fs/promises";

const destination = new URL("../public/", import.meta.url);
await mkdir(destination, { recursive: true });
await copyFile(
  new URL("../../../packages/engine/wasm/cts_engine_bg.wasm", import.meta.url),
  new URL("cts_engine_bg.wasm", destination),
);
