# Engineering guidelines

Start with the knowledge base: `docs/kb/index.md`, or search `docs/kb/kb.json`
by source path or topic. It describes every feature, its mechanism, constants,
decisions and follow-on work, so read it before reading code. Read
`docs/ui-handoff.md` and `docs/api.md` for web work. `MASTER_SPEC.md` defines
the product; its sections 17, 23 and 26 cover presentation and process.

## Knowledge base (mandatory)

Every change that adds, removes or alters a feature, rule, constant, API
type, data file, workflow, test expectation or decision must update
`docs/kb` **in the same change**. A change is not complete until the KB
matches the code.

- Find affected pages by searching `docs/kb/kb.json` for the paths you
  touched (`"sources"`). Edit them, and set `updated:` to today's date.
- New feature or module: add a page from `docs/kb/_template.md`, list it in
  `docs/kb/index.md`, and link it from related pages (`related:`).
- New or changed decision: record what was chosen, why, and what was
  rejected in `docs/kb/overview/decisions.md` and on the feature page.
- Status, calibration numbers, pinned hashes or known failures: update
  `docs/kb/overview/status.md` (and `overview/testing.md`).
- Run `pnpm kb:build && pnpm kb:check` and fix every error before finishing.
- If the code and the KB disagree, the code is correct. Fix the KB, and
  mention the discrepancy in your report.

## Ownership and invariants

- `engine/` owns simulation, rules, legal options and outcomes. Presentation
  renders engine data and sends commands; it must not duplicate game logic.
- `bindings/wasm/` is the Rust browser binding. `packages/engine/` owns typed
  clients and the worker protocol. `apps/web/` owns presentation and storage.
- Keep match control and timeline interpolation independent of React. Animation,
  speed, skipping and reduced motion must not affect outcomes or state hashes.
- Use team-scoped views for humans. Never expose the opponent's pending orders.
- Preserve keyed RNG streams and reproducibility. Do not change rules or
  simulation behavior to make a UI test pass.
- Never hand-edit `packages/engine/src/generated/` or change
  `data/knowledge/shots.json` as part of UI work.

## Coding conventions

- TypeScript is strict, with `noUncheckedIndexedAccess`. Use generated contract
  types, explicit component props, type-only imports and discriminated unions.
- Follow existing two-space indentation, double quotes and semicolons. Use
  PascalCase for components and types, camelCase for functions, and kebab-case
  for web files. Keep modules focused and errors visible to the user.
- Run browser engine code in client components and a Web Worker. Release match
  sessions when leaving the page and terminate the worker on app unmount.
- Use accessible native controls, visible keyboard focus, meaningful labels,
  colour-independent cues and reduced-motion support.
- Keep dependencies small, pin exact versions, and use releases at least two
  weeks old, as required by the UI handoff. Do not introduce remote services,
  telemetry, credentials, or unlicensed content for offline gameplay. The one
  exception is the match archive upload (`docs/kb/web/match-archive.md`): it
  sends engine data only and must never block play.
- Keep archive rules in `apps/web/src/server/match-archive/archive-match.ts`
  and database code in store adapters behind `MatchArchiveStore`.

## Validation and documentation

- `pnpm install` installs the workspace. `pnpm engine:build` regenerates Rust
  types, builds WASM and compiles the TypeScript clients.
- `pnpm web:dev` starts the app; `pnpm web:build` checks production bundling.
  `pnpm web:check` runs web lint, type checks and unit tests.
- `pnpm web:test:e2e` exercises the browser against a running local server.
- Run `pnpm engine:test` and `cargo test --release` for changes outside `apps/`.
  For Rust API changes, regenerate types and run `pnpm engine:check-types` too.
- Implement handoff milestones in order and validate their acceptance checks
  before moving on. Describe objective, scope, interfaces, tests, assumptions
  and remaining work in the relevant development documentation.
- Report the actual checks performed, failures and unverified behavior. A
  successful compile alone does not establish completion. Keep unfinished
  milestones explicit; do not silently reduce the product scope.
