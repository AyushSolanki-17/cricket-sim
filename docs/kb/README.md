# Project knowledge base (`docs/kb`)

The knowledge base is the first place to look for **what exists, how it works,
why it was built that way, and what to update when it changes**. It is written
for coding agents and humans who need answers without reading the source first.
Each page names the source files it describes. Use the code when you need exact
behaviour or line-level detail, or when a page seems wrong. If the code and a
page disagree, the code is correct: fix the page in the same change.

Start at [index.md](index.md). The machine-readable catalog is
[kb.json](kb.json). It is generated, so do not edit it by hand.

## Format

Each page is Markdown with a small YAML frontmatter block. It covers one
concept, feature or decision area, so retrieval returns a focused page instead
of a long document.

```yaml
---
id: engine.bowling-execution          # stable, dotted: <area>.<slug>; never reuse or rename casually
title: Bowling execution               # human title
area: engine                           # overview | engine | api | web | tools | data | ml
kind: feature                          # overview | concept | feature | reference | workflow | decisions | status
summary: One sentence an agent can use to decide whether to open the page.
sources: [engine/src/delivery/execution.rs, engine/src/delivery/mod.rs]   # repo-relative paths that must exist
related: [engine.physics, engine.delivery-pipeline]                       # ids of other pages
updated: 2026-10-21                    # date of the last substantive edit (YYYY-MM-DD)
---
```

Frontmatter uses only `key: value` and `key: [a, b]`; the checker does not
accept nested YAML.

Body conventions (use the sections that apply, in this order):

1. `## What it is`: two to five sentences.
2. `## How it works`: the mechanism, step by step, with names of the functions
   and types involved (`file.rs::function`).
3. `## Key values`: constants, thresholds, defaults, enums. Use tables.
4. `## Decisions`: what was chosen, the alternatives, and **why**. Give a date
   when it is known.
5. `## Invariants and gotchas`: rules that must not break and traps for the next change.
6. `## When you change this`: a checklist of follow-on work, such as tests,
   regenerated files, pinned hashes and other KB pages.
7. `## Open gaps`: what is missing or unverified.
8. `## Quick answers`: short Q&A pairs for likely questions.

Write facts, not marketing. Give numbers with their units. Name the code
location instead of copying large code blocks. Separate "not modelled" from
"not verified".

## Maintenance rule (mandatory for every change)

Every change that adds, removes or alters a feature, rule, constant, API,
data file, workflow or decision must update the KB **in the same change**:

1. Edit the pages whose `sources` include the files you touched (search
   `kb.json` for the path). Update `updated:`.
2. New feature or module: add a page from [_template.md](_template.md), link it
   from [index.md](index.md), and add its id to related pages.
3. New decision: add an entry to [overview/decisions.md](overview/decisions.md)
   (and to the feature page's *Decisions*).
4. Changed status, calibration numbers, test counts or known failures: update
   [overview/status.md](overview/status.md).
5. Run `pnpm kb:build` then `pnpm kb:check` (validates frontmatter, ids,
   related ids, source paths, links, index coverage and `kb.json` freshness).

`AGENTS.md` and `CLAUDE.md` at the repository root repeat this rule.
