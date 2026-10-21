#!/usr/bin/env node
// Knowledge base tooling for docs/kb (see docs/kb/README.md).
//
//   node tools/kb/kb.mjs build   regenerate docs/kb/kb.json from page frontmatter
//   node tools/kb/kb.mjs check   validate pages and fail if kb.json is stale
//
// Checks: required frontmatter fields, unique ids, `related` ids exist,
// `sources` paths exist in the repository, relative Markdown links resolve,
// every page is linked from docs/kb/index.md, and kb.json is current.
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const kbDir = join(root, "docs/kb");
const manifestPath = join(kbDir, "kb.json");
const REQUIRED = ["id", "title", "area", "kind", "summary", "sources", "related", "updated"];
const KINDS = ["overview", "concept", "feature", "reference", "workflow", "decisions", "status"];
const NOT_PAGES = new Set(["README.md", "index.md", "_template.md"]);

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : name.endsWith(".md") ? [path] : [];
  });
}

// Frontmatter is a deliberately small YAML subset: `key: value` and `key: [a, b]`.
function parseFrontmatter(text, file) {
  const match = /^---\n([\s\S]*?)\n---\n/.exec(text);
  if (!match) throw new Error(`${file}: missing frontmatter`);
  const data = {};
  for (const line of match[1].split("\n")) {
    if (!line.trim()) continue;
    const kv = /^([a-z_]+):\s*(.*)$/.exec(line);
    if (!kv) throw new Error(`${file}: cannot parse frontmatter line ${JSON.stringify(line)}`);
    const [, key, raw] = kv;
    const value = raw.trim();
    data[key] = value.startsWith("[")
      ? value.replace(/^\[|\]$/g, "").split(",").map((item) => item.trim()).filter(Boolean)
      : value;
  }
  return { data, body: text.slice(match[0].length) };
}

function load() {
  const errors = [];
  const pages = [];
  for (const path of walk(kbDir).sort()) {
    const rel = relative(kbDir, path);
    if (NOT_PAGES.has(rel)) continue;
    try {
      const { data, body } = parseFrontmatter(readFileSync(path, "utf8"), rel);
      pages.push({ path: rel, data, body });
    } catch (error) {
      errors.push(error.message);
    }
  }
  return { pages, errors };
}

function manifest(pages) {
  return {
    generated_by: "tools/kb/kb.mjs build",
    pages: pages.map(({ path, data }) => ({
      id: data.id,
      path: `docs/kb/${path}`,
      title: data.title,
      area: data.area,
      kind: data.kind,
      summary: data.summary,
      sources: data.sources,
      related: data.related,
      updated: data.updated,
    })),
  };
}

function check(pages, errors) {
  const ids = new Map();
  for (const { path, data } of pages) {
    for (const key of REQUIRED)
      if (data[key] === undefined || data[key] === "") errors.push(`${path}: missing \`${key}\``);
    if (data.kind && !KINDS.includes(data.kind)) errors.push(`${path}: kind must be one of ${KINDS.join(", ")}`);
    if (data.updated && !/^\d{4}-\d{2}-\d{2}$/.test(data.updated)) errors.push(`${path}: updated must be YYYY-MM-DD`);
    if (ids.has(data.id)) errors.push(`${path}: duplicate id ${data.id} (also ${ids.get(data.id)})`);
    ids.set(data.id, path);
  }
  const index = readFileSync(join(kbDir, "index.md"), "utf8");
  for (const { path, data, body } of pages) {
    for (const id of data.related ?? []) if (!ids.has(id)) errors.push(`${path}: related id ${id} does not exist`);
    for (const source of data.sources ?? [])
      if (!existsSync(join(root, source))) errors.push(`${path}: source ${source} does not exist`);
    for (const [, target] of body.matchAll(/\]\(([^)\s#]+)(?:#[^)]*)?\)/g)) {
      if (/^[a-z]+:/.test(target)) continue;
      if (!existsSync(resolve(dirname(join(kbDir, path)), target))) errors.push(`${path}: broken link ${target}`);
    }
    if (!index.includes(`(${path})`)) errors.push(`index.md: page ${path} is not listed`);
  }
  const expected = JSON.stringify(manifest(pages), null, 2) + "\n";
  const actual = existsSync(manifestPath) ? readFileSync(manifestPath, "utf8") : "";
  if (actual !== expected) errors.push("kb.json is stale: run `pnpm kb:build`");
  return errors;
}

const command = process.argv[2] ?? "check";
const { pages, errors } = load();
if (command === "build") {
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exit(1);
  }
  writeFileSync(manifestPath, JSON.stringify(manifest(pages), null, 2) + "\n");
  console.log(`kb.json: ${pages.length} pages`);
} else if (command === "check") {
  const problems = check(pages, errors);
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log(`docs/kb: ${pages.length} pages OK`);
} else {
  console.error(`unknown command ${command} (expected build or check)`);
  process.exit(1);
}
