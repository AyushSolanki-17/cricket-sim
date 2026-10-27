import type { NextConfig } from "next";
import { execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

function git(command: string): string | null {
  try {
    return execSync(`git ${command}`, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return null;
  }
}

// Identifies the build in match exports, so user data can be traced to the exact code.
const version = (JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string }).version;
const commit = process.env.VERCEL_GIT_COMMIT_SHA?.slice(0, 12) ?? git("rev-parse --short=12 HEAD");
const dirty = !process.env.VERCEL_GIT_COMMIT_SHA && Boolean(git("status --porcelain"));
const appBuild = `${version}+${commit ?? "unknown"}${dirty ? "-dirty" : ""}`;

// The wasm is served from public/ at a fixed path, so its URL carries a content
// hash: a deploy must never pair new worker code with a cached old engine.
let wasmHash = "";
try {
  wasmHash = createHash("sha256").update(readFileSync(new URL("./public/cts_engine_bg.wasm", import.meta.url))).digest("hex").slice(0, 12);
} catch { /* copy:wasm has not run; the URL stays unversioned. */ }

const nextConfig: NextConfig = {
  transpilePackages: ["@cricket-sim/engine"],
  serverExternalPackages: ["@libsql/client"],
  // The archive route replays uploads with the same wasm the browser runs.
  outputFileTracingIncludes: { "/api/matches": ["./public/cts_engine_bg.wasm"] },
  // The corner badge covers the match playback controls; errors still surface.
  devIndicators: false,
  env: {
    NEXT_PUBLIC_APP_BUILD: appBuild,
    NEXT_PUBLIC_ENGINE_WASM_HASH: wasmHash,
  },
};

export default nextConfig;
