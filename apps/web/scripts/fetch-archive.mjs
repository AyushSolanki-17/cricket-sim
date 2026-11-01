// Downloads archived matches through GET /api/matches into one JSON file per
// match, for `sim-runner ingest`. Files that already exist are kept, so runs
// are incremental.
//
//   MATCH_ARCHIVE_READ_TOKEN=… pnpm archive:fetch --url https://… [--model physics-0.4+…] [--out DIR]
import { existsSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const args = new Map();
for (let i = 2; i < process.argv.length; i += 2) args.set(process.argv[i], process.argv[i + 1]);
const base = args.get("--url");
const token = process.env.MATCH_ARCHIVE_READ_TOKEN;
const out = resolve(args.get("--out") ?? fileURLToPath(new URL("../../../exports/archive/", import.meta.url)));
if (!base || !token) {
  console.error("usage: MATCH_ARCHIVE_READ_TOKEN=… pnpm archive:fetch --url https://… [--model FINGERPRINT] [--out DIR]");
  process.exit(1);
}

await mkdir(out, { recursive: true });
let after = null;
let written = 0;
let kept = 0;
do {
  const url = new URL("/api/matches", base);
  url.searchParams.set("limit", "100");
  if (args.has("--model")) url.searchParams.set("model", args.get("--model"));
  if (after) url.searchParams.set("after", after);
  const response = await fetch(url, { headers: { authorization: `Bearer ${token}` } });
  if (!response.ok) {
    console.error(`GET ${url}: ${response.status} ${await response.text()}`);
    process.exit(1);
  }
  const page = await response.json();
  for (const entry of page.matches) {
    const file = resolve(out, `${entry.match_id}-${entry.state_hash}.json`);
    if (existsSync(file)) {
      kept += 1;
      continue;
    }
    const { save_gzip_base64: gzipped, ...meta } = entry;
    const saved = JSON.parse(gunzipSync(Buffer.from(gzipped, "base64")).toString("utf8"));
    await writeFile(file, JSON.stringify({ ...meta, saved }));
    written += 1;
  }
  after = page.next;
} while (after);
console.log(`${written} new, ${kept} already present, in ${out}`);
