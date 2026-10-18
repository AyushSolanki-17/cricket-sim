# Game API

How a UI (or a server, or a test) plays a match. The API lives in the engine
crate (`cts_engine::session`). The browser reaches the same API through the
WebAssembly binding (`bindings/wasm`) and the typed TypeScript package
(`packages/engine`, published in the workspace as `@cricket-sim/engine`).

```
engine (Rust)            session::MatchSession   ← the API; native consumers use it directly
bindings/wasm            thin wasm-bindgen layer, plain JS objects in and out
packages/engine          MatchClient / EngineWorker + WorkerMatchClient, types generated from Rust
apps/web (Next.js)       the UI
```

## Model

A match is a sequence of **decisions**. Each one is made either by a human
side, through a **command**, or by the AI. The engine decides which side owes
which decision and validates every answer. Between decisions, it simulates
balls and reports what happened as **events**.

| Decision | Who | When | Answer with |
|---|---|---|---|
| `toss` | toss winner | start | `{ type: "toss", team, bat_first }` |
| `choose_bowler` | fielding side | start of each over | `{ type: "choose_bowler", team, bowler }` |
| `choose_batter` | batting side | after a wicket, before the next ball | `{ type: "choose_batter", team, batter }` |
| `bowl` | fielding side | every ball | `{ type: "bowl", team, orders: { field, delivery } }` |
| `bat` | batting side | every ball | `{ type: "bat", team, orders: { aggression?, running? } }` |

What each decision carries:
- **Legal options**: eligible bowlers (quota, no consecutive overs, rest of the innings still coverable), candidate batters, field presets legal for this ball, the bowler's repertoire, bouncers left.
- **`recommended`**: what the AI would do. Useful for an "auto" button, hints, or fast play. Submitting it reproduces the AI's choice exactly.
- **`previous`**: the side's last orders, for "same again".

`bowl` and `bat` orders are held until both sides have answered, then the
ball is bowled. Neither side ever sees the other's plan.

In the orders, `field` is either `{ type: "auto" }` or `{ type: "set", field }`,
and `delivery` is either `{ type: "auto" }` or `{ type: "plan", intent }`. The
intent fields are:
- `family`: the delivery type.
- `side`: over or around the wicket.
- `crease`: 0 is tight to the stumps, 1 is wide of the crease.
- `length_m`: metres from the striker's stumps.
- `line_m`: off-side positive, at the stumps.
- `effort` and `flight`: each 0–1.

The batter still chooses the actual shot. Aggression changes their appetite
for risk, never the runs directly.

## The loop

```ts
await initEngine();
const match = MatchClient.create(config);

for (;;) {
  const step = match.step();                // automatic decisions + at most one ball
  for (const e of step.events) render(e);   // animate, update scoreboard, commentary
  if (step.complete) break;
  for (const d of step.waiting) {           // decisions owed by human sides
    match.submit(await askPlayer(d));       // throws CommandRejected (typed) if invalid
  }
}
```

- `step()` resolves **at most one ball**, so even AI-vs-AI matches can be animated ball by ball. `run(n)` advances up to `n` balls, stopping early if a human decision is needed or the match ends.
- `pending()` returns the same decisions as `step().waiting`. `view({ type: "team", team })` gives one side's view, with only that side's decisions. `view()` gives a spectator view.

## Events

All events have a `type` field:

| Event | When |
|---|---|
| `toss_won` | Once, at the start of the match |
| `elected` | The toss winner chooses to bat or bowl |
| `innings_started` | Each innings begins |
| `over_started` | A new over begins (includes `striker_end`) |
| `batter_in` | A new batter walks in; `replaced` is set if the batting side changed the order |
| `delivery` | Every ball |
| `over_completed` | An over ends (includes its runs and wickets) |
| `innings_completed` | An innings ends |
| `match_completed` | The match ends (includes `result` and `summary`) |

A `delivery` event carries four things:
- `record`: everything the simulation established about the ball — intent, actual release, flight, perception, shot, contact, fielding, running, rules decision.
- `timeline`: everything needed to animate the ball (see below).
- `commentary`: one line, generated only from recorded facts.
- `score`: the score after this ball.

## Timeline and coordinates

Timelines and venue geometry use the fixed **ground frame**:
- metres, with the origin at the pitch centre;
- `+x` points towards end B;
- `+z` points up;
- time is seconds from the bowler's release.

The ground never flips between overs. `timeline.striker_end` says which end the striker is at.

A timeline contains:

| Field | What it holds |
|---|---|
| `ball` | Keyframes (`t, x, y, z`) every 20–40 ms; interpolate linearly |
| `bounces` | Each pitch bounce (`t, x, y`) |
| `contact` | Where and when bat met ball, and the contact kind |
| `fielders` | All 11, each with a start position and moves (`t0`, `t1`, `to`, `action`: chase, catch, drop, field, dive, misfield, gather) |
| `batters` | Striker and non-striker, each with a start position and run legs |
| `throw` | The throw back to the stumps, if there was one |

Playback speed, or skipping the animation entirely, cannot change the result.

**Field editors.** Field placements are batter-relative (`angle`, `dist`), so a field mirrors automatically for a left-hander:
- `previewField(field)` resolves a field to ground coordinates and returns its legality with a reason.
- `fieldSpot(x, y)` converts a dragged ground point into a batter-relative spot.
- `spotToGround(spot)` converts the other way.

The engine stays the only judge of what's legal.

## Errors

Errors are typed objects, never strings; switch on `error.type`.

- `CommandError` (thrown as `CommandRejected`):
  - `match_complete`
  - `unknown_team`
  - `not_human_controlled`
  - `not_expected` (with the list of expected decisions)
  - `ineligible_bowler`
  - `invalid_batter`
  - `illegal_field` (with the reason)
  - `invalid_delivery`
  - `invalid_value`
  - `invalid_input` (the shape didn't match the type)
- `SessionError` (thrown as `SessionFailed`):
  - `invalid_config`
  - `incompatible_version`
  - `replay_failed`
  - `replay_diverged`

## Saves and determinism

`save()` returns a `SavedMatch` containing:
- the config;
- every accepted command;
- `api_version` and `model_fingerprint`;
- a `state_hash` covering the scoreboard and a rolling digest of every delivery record.

`MatchClient.load(saved)` replays the commands and refuses to continue if the
hash differs. The same config, seed and commands always produce the same
match, on any platform:
- every random draw comes from a keyed stream;
- transcendental maths uses the pure-Rust `libm`;
- floats survive JSON round trips (`serde_json` `float_roundtrip`).

The model fingerprint changes when the physics or the learned shot knowledge
changes. Saves from a different fingerprint are rejected rather than replayed
inaccurately.

The same property is what a future online mode needs: the server runs a
`MatchSession`, clients send commands, and the state hash detects desyncs.

## Using it from Next.js

Run the engine in a Web Worker, so simulation never blocks rendering:

```ts
// apps/web/app/engine.worker.ts
import "@cricket-sim/engine/worker";
```

```tsx
"use client";
import { EngineWorker } from "@cricket-sim/engine/worker-client";
import { recommended, type MatchConfig } from "@cricket-sim/engine";

const worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
const engine = await EngineWorker.connect(worker);
const match = await engine.create(config);
const step = await match.step();
```

- **Client only.** The engine needs WebAssembly, so load it in client components or workers, never during server rendering.
- **Finding the `.wasm`.** By default it's fetched from next to the package's JS (via `new URL(..., import.meta.url)`), which Next's bundler handles. If your setup serves it elsewhere, copy `packages/engine/wasm/cts_engine_bg.wasm` into `public/` and pass the URL: `EngineWorker.connect(worker, "/cts_engine_bg.wasm")`, or `initEngine(url)` on the main thread.
- **Without a worker.** `MatchClient` runs on the main thread. A whole match takes about 100 ms, so this is fine for tools and tests.
- **Bundled content.** `getCatalog()` returns the bundled squads, grounds and pitches; `catalogConfig({ seed, teams, controllers, ground?, pitch? })` builds a `MatchConfig` from them.

## Building

The build needs Rust (rustup), `wasm-pack` and pnpm.

```sh
pnpm install
pnpm engine:build         # TS types from Rust → wasm (wasm-pack) → TS (tsc)
pnpm engine:test          # end-to-end tests against the real wasm build
pnpm engine:check-types   # CI: fails if the generated TS contract is stale
cargo test --release      # engine tests, including session API tests
```

The TypeScript files in `packages/engine/src/generated/` are committed, so any change to the contract shows up in review. Regenerate them with `pnpm --filter @cricket-sim/engine build:types`.
