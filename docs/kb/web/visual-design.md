---
id: web.visual-design
title: Visual design — night and day themes, tokens and type
area: web
kind: feature
summary: The navy "night match" theme and its light "day" counterpart with a light/dark/system switch: light-dark() colour tokens on :root, the system font stacks, primary-button and card treatments, the setup step tracker, and which colours are deliberately left natural (turf, pitch, tracking).
sources: [apps/web/src/app/globals.css, apps/web/src/components/theme-toggle.tsx, apps/web/src/storage/theme.ts, apps/web/src/app/layout.tsx, apps/web/src/components/panels/match-setup.tsx, apps/web/src/components/ground/draw-ground.ts, apps/web/src/components/match/match-analysis.tsx]
related: [web.architecture, web.match-setup, web.live-match, web.ball-tracking, overview.decisions]
updated: 2026-10-23
---

# Visual design

## What it is

The whole app uses one dark navy theme: the "night match" look of a
floodlit ground with broadcast graphics. It replaced the light
green-and-cream tactical board on 2026-10-22. Everything is native CSS in
`app/globals.css`, with no UI kit and no web fonts.

## How it works

- **Themes.** `<html data-theme>` is `dark` (the default), `light` or
  `system`. Each colour token is `light-dark(day, night)`, and
  `color-scheme` picks the side: `dark` by default, `light` for
  `[data-theme="light"]`, and `light dark` for `"system"`, which follows the
  OS. So there is one token list, not two copies. One-off colours in rules
  use `light-dark()` inline (error box, ball chips, free-hit badge,
  commentary wickets, scoreboard number, shadows).
- **Switch.** `ThemeToggle` (`components/theme-toggle.tsx`) is a
  `role="group"` of three icon buttons (sun, moon, monitor) with
  `aria-label`, `title` and `aria-pressed`. It sits in the site header and
  in the match heading, because the header is hidden on the match page. It
  reads `data-theme` through `useSyncExternalStore` (server snapshot:
  `dark`), sets the attribute, and saves the choice to `localStorage`
  (`cricket-sim.theme.v1`, in `storage/theme.ts`).
- **No flash.** `layout.tsx` renders `<html data-theme="dark"
  suppressHydrationWarning>` and inlines `themeBootScript` in `<head>`. The
  script applies the saved choice before first paint, following Next's
  "preventing flash before hydration" guide.
- **Tokens.** `:root` defines every chrome colour. Rules use `var(--…)`
  instead of hex wherever the colour is part of the interface.
  `color-scheme: dark` makes native controls (selects, scrollbars) dark.
- **Body.** Two soft blue radial glows sit over `--background`, fixed to
  the viewport.
- **Buttons.** Plain buttons are `--raised` with a 160 ms colour and border
  transition, and they press down 1 px. `.primary` is a blue gradient
  (`#3b82f6 → --accent-solid`) with white text and a glow on hover.
- **Cards** (`.setup-panel`, `.squad-card`, `.lineup-picker`, `.panel`) use a
  12 px radius, a faint top gradient and `--shadow`.
- **Header.** The header is sticky and translucent (`backdrop-filter: blur`),
  with a gradient brand tile. The pulsing `.status-dot` and `.local-badge i`
  use `live-pulse`.
- **Headings.** `h1` is the condensed display stack, weight 800, uppercase.
  Its `em` is a blue gradient clipped to the text.
- **Team colour.** Squad cards and XI pickers set `--team-color`: `--accent`
  for your side and `--opponent` for theirs. Rating meters, monograms and
  header tints read it. The XI pickers did not set it before 2026-10-22, so
  their meters rendered empty.
- **Live desk.** `.live-scoreboard::before` draws a 3 px blue-to-gold bar.
  The score uses the display stack with tabular numerals. Decision cards
  (`.choice-list button`) lift and glow on hover.
- **Setup step tracker.** `SetupProgress` in `match-setup.tsx` renders an
  `<ol aria-label="Match setup progress">`: Match → Playing XI → Pitch →
  Toss. The current step has `aria-current="step"`. Completed steps show ✓
  with a visually hidden "(done)". The toss happens on the match page, so it
  is always shown as upcoming.
- **Dropdowns.** `select` uses `appearance: none` with a blue chevron. Where
  `appearance: base-select` is supported (Chromium), the open list
  (`::picker(select)`) is themed as well, with hover, checked and ✓ styles.
  Other browsers open their native list. The list always opens below the
  field (`position-try-fallbacks: none`) and scrolls past
  `min(320px, 45dvh)`: Chromium flipped it above the field even when there
  was room below.
- **Checkboxes** use a themed 18 px box with a clip-path tick. The boundary
  `.switch` keeps its own toggle look (`:not(.switch input)`).
- **Sliders** stay native with `accent-color`. A fully custom slider would
  lose the filled track in Chromium unless JS set a CSS variable.
- **Button groups.** `.setup-step-actions` is a flex row with a 10 px gap
  and shared height (it had no `display`, so the back and continue buttons
  touched). `.button-row` buttons are 44 px tall, matching inputs. Effort
  presets have a 6 px gap. Batting presets form an auto-fit grid. Decision
  footer buttons do not wrap their labels.
- **Narrow layouts.** At ≤560 px, setup fields stack in one column, XI rows
  move ratings under the name, and step-tracker labels show only on the
  current step. At ≤700 px, the T20 badge becomes a pill. Below 1024 px,
  the live grid aligns to the top and the stage bar wraps, so the
  boundary-sizes toggle is not clipped. The bowling panel is a size
  container: under 440 px, the plan summary takes its own footer row.
- **Pitch prep workspace.** The step tracker and heading share the first row
  of the no-scroll grid, and the controls column scrolls. Groundstaff cards
  share a row height. Weather sliders align to the bottom of each row.
- **Canvas text** in `draw-ground.ts` uses `"SF Mono", Menlo, Consolas`
  and `system-ui` stacks, because bare `monospace` rendered as Courier.
- **Night-match finish.** A commented block at the end of `globals.css`
  holds the step tracker, scoreboard, toss card and decision-card
  treatments, layered over the base rules.

## Key values

| Token | Day (light) | Night (dark) | Use |
|---|---|---|---|
| `--background` | `#f3f6fc` | `#070e1f` | Page |
| `--surface` / `--raised` | `#ffffff` / `#eef3fb` | `#0f1a30` / `#16243f` | Cards / buttons, insets |
| `--border` | `#cfd9ec` | `#253a61` | Borders, meter tracks |
| `--text` / `--muted` | `#0b1730` / `#4f5e7b` | `#e8eefc` / `#94a6c7` | Day 17.8:1 / 6.5:1, night 14.9:1 / 7.0:1 on `--surface` |
| `--text-strong` | `#06102a` | `#ffffff` | Scoreboard number |
| `--accent` | `#1d5fd8` | `#5cb2ff` | Accent text, focus ring, strokes (5.7:1 / 7.6:1) |
| `--accent-solid` + `--on-accent` | `#2563eb` + `#fff` | same | Filled controls (5.2:1) |
| `--gold` | `#946200` | `#f6c453` | Captain badge, scoreboard bar, short-length labels |
| `--opponent` | `#c2410c` | `#ff8f6b` | Opposition team colour |
| `--danger` / `--warning` | `#c62828` / `#9a5800` | `#ff6b6b` / `#ffb547` | Wicket chips / warnings |
| `--track-actual` / `--track-intended` / `--track-plan` | `#d92d33` / `#1d6fd8` / `#7c3aed` | `#e5484d` / `#3b9eff` / `#a86bff` | Tracking lines |
| `--header-bg`, `--page-glow`, `--page-glow-2`, `--score-top` | lighter | darker | Header glass, body glows, scoreboard gradient |

Every day text pair is at least 4.5:1 on `--surface`, `--raised` and
`--background`. The dropdown chevron is `#3b82f6` in both themes (3.7:1 and
5.2:1, above the 3:1 needed for non-text).
| `--font-body` | `system-ui, -apple-system, "Segoe UI", Roboto, …` | Body |
| `--font-display` | `"Avenir Next Condensed", "Bahnschrift", "DIN Alternate", "Roboto Condensed", "Arial Narrow", …` | Headings, scores |
| `--font-mono` | `ui-monospace, "SF Mono", "Cascadia Mono", Menlo, Consolas, monospace` | Labels, figures |

Chrome text is at least 10 px. SVG labels keep their sizes, because they
are in viewBox units.

## Decisions

- Dark navy theme for the whole app, at the owner's request ("blueish,
  modern, interesting"), on 2026-10-22.
- A light "day" theme and a light/dark/system switch, on 2026-10-23, at the
  owner's request. Dark stays the default, because it is the look the owner
  asked for. Each token uses `light-dark()`. Rejected: two duplicated
  `[data-theme]` token blocks (they drift), a cookie (it would make the
  root layout dynamic), and a `useEffect` theme (it flashes). The ground
  panel stays the dark floodlit stadium in both themes, because its labels
  and legend are drawn for it. `light-dark()` needs Chrome 123, Safari 17.5
  or Firefox 120.
- Fonts are still system stacks: condensed system faces for display and
  `system-ui` for body. Google Fonts was rejected: the game must make no
  network requests and has no third-party services. A self-hosted font
  package was rejected too, to keep dependencies small.
- **Playing surfaces stay natural.** `--outfield`, `--pitch`,
  `--pitch-line`, `--sky`, turf and soil hexes, field markers and the
  dark-on-grass track colours are unchanged, because they show the real
  ground. Only the area outside the boundary (`#0a1426`) and the grass tone
  (`#28503a`) in `draw-ground.ts` moved towards the night look.

## Invariants and gotchas

- Do not put a token's own name inside its fallback list. Bulk-replacing
  `Arial, sans-serif` or `monospace` across the file once turned
  `--font-body` and `--font-mono` into self-references, and every font fell
  back to Times.
- White text belongs on `--accent-solid`, never on `--accent`, which is too
  light for it.
- SVG text drawn over chrome (pitch-prep length labels) uses
  `fill: var(--text)` with a `var(--surface)` halo. Dark text with a cream
  halo smears on navy.
- Reduced motion turns off `live-pulse`, button transitions and the hover
  lifts.

## When you change this

- A design audit (`zz-audit.spec.ts`, kept outside the repo) walks every
  screen at 1440, 820 and 390 px. It reports touching or overlapping
  controls, height mismatches in a row, small targets, clipped text and page
  overflow. Known false positives: buttons inside a closed `<details>`
  (quick plans), page controls under an open dialog, and the sticky decision
  footer in full-page screenshots.

- Add new colours as tokens and use them through `var()`. Check contrast
  for text pairs (at least 4.5:1).
- Re-check the pitch-prep map, the tracking dialog and the scorecards
  dialog. Each mixes natural surface colours with chrome.

## Open gaps

- The track palette still needs a colour-blind review.
- Sliders have no custom thumb or track yet (see above).

## Quick answers

- *Where is the brand blue?* `--accent` for text and lines, `--accent-solid`
  for fills.
- *Why is the grass still green?* Playing surfaces are drawn naturally on
  purpose. See Decisions.
