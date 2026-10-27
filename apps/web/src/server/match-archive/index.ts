import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { ArchiveDeps } from "./archive-match";
import { LibsqlMatchArchiveStore } from "./libsql-store";
import { MemoryMatchArchiveStore } from "./memory-store";
import { wasmReplayer } from "./replay";
import type { MatchArchiveStore } from "./store";

export { archiveMatch } from "./archive-match";
export { readArchive } from "./read-archive";
export { hasReadToken } from "./read-token";

/**
 * Picks the store adapter from the `MATCH_ARCHIVE_URL` scheme. Switching
 * databases means adding an adapter here; nothing else changes.
 */
export function storeFromEnv(env: Record<string, string | undefined>): MatchArchiveStore | null {
  const url = env.MATCH_ARCHIVE_URL;
  if (!url) return env.NODE_ENV === "production" ? null : new MemoryMatchArchiveStore();
  if (/^(libsql|https?|wss?|file):/.test(url)) return LibsqlMatchArchiveStore.connect(url, env.MATCH_ARCHIVE_AUTH_TOKEN || undefined);
  throw new Error(`MATCH_ARCHIVE_URL: no match archive adapter for "${url.split(":")[0]}:" URLs.`);
}

let deps: ArchiveDeps | null = null;

/** The archive's dependencies for this server process, created on first use. */
export function matchArchive(): ArchiveDeps {
  deps ??= {
    store: storeFromEnv(process.env),
    // copy:wasm puts the browser's engine in public/; next.config traces it into the function.
    replayer: wasmReplayer(() => readFileSync(join(process.cwd(), "public", "cts_engine_bg.wasm"))),
    now: () => new Date(),
  };
  return deps;
}
