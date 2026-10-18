# Cricket Tactics web app

Next.js App Router, strict TypeScript, native CSS, and the real Rust/WASM engine
inside a module Web Worker. See `../../docs/ui-development.md` for milestone
scope and the remaining UI work.

From the repository root, with Node 26, pnpm 10.18.3, Rust and wasm-pack installed:

```sh
pnpm install
pnpm web:dev
```

Open <http://localhost:3000/new>. Both `web:dev` and `web:build` build the engine
and copy its WASM into `public/cts_engine_bg.wasm`; generated files stay ignored.
Webpack is selected explicitly for consistent worker bundling in both modes.

- `/new`: teams, human/AI control, ground, pitch, reproducible seed, squads and
  rating bars. Duplicate teams are submitted to the engine and rejected inline.
- `/match/[id]`: live scoreboard, animated ground, per-over commentary, and toss
  choices. Auto accepts the engine's recommendation for other human decisions.
  Playback supports pause, 0.5×/1×/2×/4×, Skip, and reduced motion. Simulate to
  your next decision, or explicitly simulate to the end using recommendations.
- `/debug`: run 1,000 deliveries of AI vs AI and inspect result, state hash and
  the last ten commentary lines.

Sessions are currently in memory. Leaving a match disposes it; refreshing ends
it. Persistent saves belong to M5. No API, remote fonts or external assets are
required for play.

```sh
pnpm web:check
pnpm --filter @cricket-sim/web exec playwright install chromium
pnpm web:test:e2e # with web:dev running on localhost:3000

pnpm web:build
pnpm --filter @cricket-sim/web start --port 3001
PLAYWRIGHT_BASE_URL=http://localhost:3001 pnpm web:test:e2e
```

Browser tests cover real WASM loading, deterministic AI results, rating bars,
invalid configs, a full offline human-vs-AI match using Auto, playback and
reduced-motion controls, recovery, and tablet layout. Unit tests include
timeline/track/throw interpolation and complete real-WASM matches under every
speed, skip and batch simulation, checking the same final state hash.
