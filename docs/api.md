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
| `team_sheet` | both sides | after the toss, under rules that pick the XI then (IPL) | `{ type: "team_sheet", team, sheet: { players, substitutes, captain, keeper } }` |
| `choose_bowler` | fielding side | start of each over, or to finish an interrupted over (`resuming`) | `{ type: "choose_bowler", team, bowler }` |
| `choose_batter` | batting side | after a wicket, before the next ball | `{ type: "choose_batter", team, batter }` |
| `bowl` | fielding side | every ball | `{ type: "bowl", team, orders: { field, delivery } }` |
| `bat` | batting side | every ball | `{ type: "bat", team, orders: { aggression?, running?, area?, elevation?, feet? } }` |

What each decision carries:
- **Legal options**: eligible bowlers (quota, no consecutive overs, rest of the innings still coverable), candidate batters, field presets legal for this ball, the bowler's repertoire, bouncers left.
- **`recommended`**: what the AI would do. Useful for an "auto" button, hints, or fast play. Submitting it reproduces the AI's choice exactly.
- **`previous`**: the side's last orders, for "same again".

`bowl` and `bat` orders are held until both sides have answered, then the
ball is bowled. Neither side ever sees the other's plan. Team sheets are held
the same way: both are revealed together (`team_sheets` event).

### Formats and the Impact Player

`MatchConfig.rules` is a playing-conditions preset (`getCatalog().rules`, or
`catalogConfig({ rules: "ipl" })`). Only presets with `playable: true` can be
played; today that is IPL-style T20. Under IPL rules each team's `players`
is only a suggested XI: the squad is `players` + `reserves`, and each side
names its XI and up to five substitutes on the `team_sheet` decision.

When a side may bring on its Impact Player, its `choose_bowler`,
`choose_batter`, `bowl` or `bat` decision carries
`impact_player: { window, out, player_in, recommended }`. Answer it first
with `{ type: "substitute", team, substitution: { out, player_in, captain?, bat_at? } }`,
then answer the decision. The swap applies at once and is public. The player
who leaves takes no further part; the substitute can bat and bowl a full
quota. If the bowler leaves mid-over (after a wicket), someone else finishes
the over: a `choose_bowler` decision with `resuming: true`.
`recommendedSubstitution(decision)` returns the AI's swap as a command, or
`null`.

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

Batting orders can also carry a plan, named in the `bat` decision's
`options` (`areas`, `elevations` and the `feet` plans that fit the current
bowler, with `vs_spin`). Each is a leaning, not a forced shot, and `null`
leaves it to the batter:
- `area`: `ThirdMan`, `OffSide`, `Straight`, `LegSide` or `FineLeg`, a
  batter-frame arc (`from_deg`/`to_deg`). Shots into it become likelier
  between otherwise comparable options, and the aim within a shot's arc is
  pulled into it.
- `elevation`: `Ground` (fewer lofted shots) or `Air` (more, at more risk).
- `feet`: `OnMerit` (nothing premeditated), `Forward` or `Back` (shifts the
  length at which the batter goes back by 0.7 m), `Advance` or `Sweep`
  against spin, `Ramp` against pace. Ordered moves are attempted often but
  not every ball, and bowlers can still spot them. A plan that does not fit
  the bowler is ignored.

The AI captain keeps the over's field unless something happens: a new
batter gets a catcher, a boundary through an unguarded region gets a man on
the rope there, a tailender on strike faces a field brought up (except off
the last ball of the over), and the end of a chase brings everyone in or
puts boundary riders on the batter's hitting arcs. Each change is appended to
the field's name (and so to `record.field`), e.g.
`"middle overs pace: slip for the new batter"`. `autoField()` shows it before
the ball.

Every player has batting skills. Every non-wicketkeeper also has a bowling
profile and can be selected to bowl; players without an authored specialist
profile receive a lower-rated part-time medium-pace profile. The wicketkeeper
is the sole exception and cannot bowl.

### Planning a delivery

Each `bowl` decision's `options.menu` names everything a captain would say,
with the engine value behind it, for **this** bowler:

| Field | Contents |
|---|---|
| `families` | The repertoire, with this bowler's names for each delivery (`"googly"`, `"carrom ball"`, `"off-cutter"`) and whether it's a disguised variation |
| `lengths` | `LengthBand` → `length_m`: yorker, full, good length, back of a length, short, bouncer. A spinner's bands are fuller than a quick's |
| `lines` | `LineBand` → `line_m`: wide outside off, outside off, fourth stump, off stump, middle, leg stump, at the pads |
| `creases` | Close to the stumps, natural, wide of the crease; `natural_crease` is where this bowler is most accurate |
| `efforts` / `flights` | Named settings; `flights` is empty for pace |

`previewDelivery(team, intent)` returns the ball as the bowling side imagines
it: no execution error, on the pitch they expect. It contains:
- `track`: release to stumps;
- `length`: the band where it pitches;
- `line`: a description of the line at the stumps;
- `back_foot_margin`: how far the back foot lands inside the return crease;
- `warnings`: `wide`, `above_head`, `beamer`, `uses_bouncer`, `bouncer_limit`, `back_foot_no_ball`, `back_foot_risk`, `full_toss`.

It's pure: no random draws, and no effect on state or the hash. It takes about 0.1 ms in WebAssembly. Only a human bowling side can call it, while the ball is theirs to plan (otherwise `not_human_controlled` or `not_expected`), and it validates the intent like `submit`.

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
| `team_sheets` | Both team sheets, once both are in (IPL) |
| `substitution` | An Impact Player comes on (includes the side's `captain` afterwards) |
| `innings_started` | Each innings begins |
| `over_started` | A new over begins (includes `striker_end`; `resumed` when finishing an interrupted over) |
| `batter_in` | A new batter walks in; `replaced` is set if the batting side changed the order |
| `delivery` | Every ball |
| `over_completed` | An over ends (includes its runs and wickets) |
| `innings_completed` | An innings ends |
| `match_completed` | The match ends (includes `result` and `summary`) |

A `delivery` event carries five things:
- `record`: everything the simulation established about the ball — intent, actual release, flight, perception, shot, contact, fielding, running, rules decision. `record.decision` says what the batter's feet did (`footwork`, `premeditated` charge/sweep/ramp, `caught_on_crease`, `wrong_foot`), and `record.contact.flaw` names a technique flaw (`FallingOver`, `Gate`, `ShortBall`, `Backlift`, `HardHands`) when one shaped the ball. Players carry their `technique` (stride, trigger, head fall, gate, hands, decisiveness, short-ball method, backlift, shot repertoire); bowling profiles carry `technique.natural_swing` and `craft`. `record.perception.conditions` is what both sides believed the conditions were doing before the ball (expected swing, seam and turn); `record.bowler_reacted` is set when the bowler saw the batter move early and changed the ball, and `record.intent` is then the ball actually attempted. Authored squads may set `height_m` per player.
- `timeline`: everything needed to animate the ball (see below).
- `tracking`: the ball from release to the stumps, `actual` and `intended` (see "Ball tracking").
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

## Ball tracking

`BallTrack` uses the **delivery frame**, which is the same for every ball and both ends:
- `x`: metres from the striker's stumps towards the bowler;
- `off`: metres from middle stump, with the striker's off side positive;
- `z`: height;
- `t`: seconds since release.

A track contains:

| Field | What it holds |
|---|---|
| `release`, `speed_kmh` | Release point and speed |
| `pitched`, `pitched_line` | Where it pitched; `outside_off`, `in_line` or `outside_leg` |
| `swing`, `deviation` | Lateral movement in the air, and off the pitch (off positive) |
| `path` | Points every 10 ms plus each bounce, up to the stumps |
| `stopped` | Where the bat (`bat`), `pad` or `body` interrupted it, and that point's line. Path points after it are the projection |
| `stumps` | Line and height at the stumps; `verdict` is `hitting`, `clipping` (umpire's call) or `missing`; `projected` if it was stopped first |

`tracking.intended` is the same bowler's aim from the same release point, with
no execution error, on the pitch they expected. The difference between the
two tracks is the story of the ball: a missed length, swing that did or didn't
come, or seam off the pitch. LBW decisions use exactly the projection shown.

**Field editors.** Field placements are batter-relative (`angle`, `dist`), so a field mirrors automatically for a left-hander:
- `previewField(field)` resolves a field to ground coordinates and returns its legality with a reason.
- `fieldSpot(x, y)` converts a dragged ground point into a batter-relative spot.
- `autoField()` returns the `FieldSetting` an AI-controlled bowling side will set for the next ball, so a UI can show the field before it is bowled. It returns `null` unless a delivery is next and the bowling side is AI-controlled; a human side's field is their own order. It is pure: it changes nothing and draws no random numbers. Resolve it with `previewField`. Ring fielders then walk in 1.5 m as the ball is bowled, so a timeline starts slightly inside the set field.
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
  - `invalid_team_sheet` (with the reason)
  - `invalid_substitution` (with the reason)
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
- `api_version` (2) and `model_fingerprint`;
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
- **Bundled content.** `getCatalog()` returns the bundled squads, grounds and pitches. A team spec's `players` and `reserves` together form its roster; only the selected 11 are passed in the match config. `catalogConfig({ seed, teams, controllers, ground?, pitch?, lineups? })` builds a `MatchConfig` and accepts each lineup as 11 player names.
  In a worker-based UI, use `await engine.catalog()` instead to read the same
  bundled catalog without initializing WebAssembly on the main thread.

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
