"use client";

import { useEffect, useMemo, useState } from "react";
import type { BowlingMenu, BowlingOrders, Command, Decision, DeliveryEvent, DeliveryPreview, FieldPreview, FieldSetting, Handedness, LengthBand, LineBand, MatchView, PlanWarning, TrackPoint, Vec2 } from "@cricket-sim/engine";
import type { MatchController } from "@/engine/controller";
import { LENGTH_NUDGE, LINE_NUDGE, defaultPlan, intentFromPlan, lengthMetres, lineMetres, planFromIntent, quickPlans, type BowlingPlan } from "@/game/bowling-plan";
import { deliveryKind } from "@/game/delivery-label";
import { errorText } from "@/game/format";
import { PITCH_HALF_WIDTH, STUMP_HALF_WIDTH, STUMP_HEIGHT, describeDelivery, movementText, offSign, pitchProjector, stumpsProjector, verdictText, zones, type Point } from "@/game/tracking";
import { PitchSurface, TrackDrawing, TrackLegend, TrackOverlay, ViewSwitch, type TrackView } from "@/components/tracking/ball-tracking";
import { createPortal } from "react-dom";
import type { GroundCamera } from "@/components/ground/draw-ground";
import { FieldOverlay, fieldPeople } from "@/components/ground/field-overlay";
import { useElementSize } from "@/components/use-element-size";
import { EffortGauge, FlightPicker, ReleasePicker } from "./delivery-controls";
import { PlanTrackingDialog } from "./plan-tracking";

type BowlDecision = Extract<Decision, { type: "bowl" }>;

const WARNINGS: Record<PlanWarning, string> = {
  wide: "Wide: outside the guideline",
  above_head: "Wide: over the batter's head",
  beamer: "No-ball: full toss above the waist",
  uses_bouncer: "Uses one of this over's bouncers",
  bouncer_limit: "No-ball: no bouncers left this over",
  back_foot_no_ball: "No-ball: back foot outside the return crease",
  back_foot_risk: "Back foot close to the return crease",
  full_toss: "Arrives as a full toss",
};

export function Segmented<T extends string | number>({ label, short, options, value, onChange, disabled }: { label: string; short?: string; options: Array<{ value: T; label: string; hint?: string }>; value: T; onChange(value: T): void; disabled?: boolean }) {
  return (
    <fieldset className="plan-field" disabled={disabled}>
      <legend>{short ?? label}</legend>
      <div className="segmented" role="radiogroup" aria-label={label}>
        {options.map((option) => (
          <button key={String(option.value)} type="button" role="radio" aria-checked={option.value === value} onClick={() => onChange(option.value)} title={option.hint}>
            {option.label}
            {option.hint && <small>{option.hint}</small>}
          </button>
        ))}
      </div>
    </fieldset>
  );
}

/** Arrow keys move through a radiogroup drawn in SVG. */
function radioKeys<T>(items: T[], current: T, select: (item: T) => void, forward: string, backward: string) {
  return (event: React.KeyboardEvent) => {
    const index = items.indexOf(current);
    const next = event.key === forward ? items[index + 1] : event.key === backward ? items[index - 1] : undefined;
    if (event.key !== forward && event.key !== backward) return;
    event.preventDefault();
    if (next !== undefined) select(next);
  };
}

type History = { point: TrackPoint; kind: ReturnType<typeof deliveryKind>; current: boolean; label: string };

function HistoryMark({ at, mark }: { at: Point; mark: History }) {
  const [x, y] = at;
  const className = `history-mark history-${mark.kind}${mark.current ? " history-current" : ""}`;
  return (
    <g className={className}>
      <title>{mark.label}</title>
      {mark.kind === "wicket" ? (
        <path d={`M ${x - 3} ${y - 3} L ${x + 3} ${y + 3} M ${x + 3} ${y - 3} L ${x - 3} ${y + 3}`} />
      ) : mark.kind === "boundary" ? (
        <rect x={x - 2.6} y={y - 2.6} width={5.2} height={5.2} />
      ) : (
        <circle cx={x} cy={y} r={2.6} />
      )}
    </g>
  );
}

function LengthPicker({ menu, hand, plan, preview, history, onPick, disabled }: { menu: BowlingMenu; hand: Handedness; plan: BowlingPlan; preview: DeliveryPreview | null; history: History[]; onPick(band: LengthBand): void; disabled: boolean }) {
  // Drawn at the card's size and zoomed to where balls pitch, not the whole pitch.
  const [surface, size] = useElementSize<HTMLDivElement>();
  const height = Math.max(80, size?.height ?? 340);
  const width = Math.max(70, Math.min(size?.width ?? 170, 240, height * 0.7));
  const values = menu.lengths.map((choice) => choice.length_m);
  const last = values.at(-1) ?? 12;
  const reach = last + (last - (values.at(-2) ?? last - 2));
  const project = pitchProjector(hand, width, height, -0.6, reach + 1.2);
  const bands = zones(menu.lengths, (choice) => choice.length_m, 0, reach);
  const order = bands.map((zone) => zone.item.band);
  const [left] = project(0, PITCH_HALF_WIDTH);
  const [right] = project(0, -PITCH_HALF_WIDTH);
  return (
    <div className="picker">
      <span className="picker-title">Length</span>
      <div className="picker-surface" ref={surface}>
      <svg className="length-picker" viewBox={`0 0 ${width} ${height}`} style={{ width, height }} role="radiogroup" aria-label="Length: where the ball pitches" aria-disabled={disabled}>
        <PitchSurface project={project} width={width} height={height} />
        {bands.map((zone) => {
          const selected = zone.item.band === plan.length;
          const [, top] = project(zone.from, 0);
          const [, bottom] = project(zone.to, 0);
          const select = () => !disabled && onPick(zone.item.band);
          return (
            <g
              key={zone.item.band}
              role="radio"
              aria-checked={selected}
              aria-label={`${zone.item.label}, ${zone.item.length_m} metres from the stumps`}
              tabIndex={selected ? 0 : -1}
              className={`zone${selected ? " zone-selected" : ""}`}
              onClick={select}
              onKeyDown={radioKeys(order, plan.length, (band) => !disabled && onPick(band), "ArrowDown", "ArrowUp")}
            >
              <rect x={Math.min(left, right)} y={top} width={Math.abs(right - left)} height={bottom - top} />
              <text x={Math.min(left, right) + 4} y={(top + bottom) / 2 + 3}>{zone.item.label}</text>
            </g>
          );
        })}
        {history.map((mark, index) => <HistoryMark key={index} at={project(mark.point.x, mark.point.off)} mark={mark} />)}
        {preview && <TrackOverlay layer={{ track: preview.track, kind: "plan" }} project={(p) => project(p.x, p.off)} animate={false} />}
      </svg>
      </div>
      <span className="picker-caption">{lengthMetres(menu, plan).toFixed(2)} m from the stumps</span>
    </div>
  );
}

const SHORT_LINES: Record<LineBand, string> = {
  WideOutsideOff: "wide",
  OutsideOff: "outside off",
  FourthStump: "4th",
  OffStump: "off",
  Middle: "middle",
  LegStump: "leg",
  Pads: "pads",
};

function LinePicker({ menu, hand, plan, preview, history, batterHeight, onPick, disabled }: { menu: BowlingMenu; hand: Handedness; plan: BowlingPlan; preview: DeliveryPreview | null; history: History[]; batterHeight?: number; onPick(band: LineBand): void; disabled: boolean }) {
  // Drawn at the card's size and stretched across, so each line corridor is wider.
  const [surface, size] = useElementSize<HTMLDivElement>();
  const width = Math.max(120, size?.width ?? 230);
  const height = Math.max(60, Math.min(size?.height ?? 200, width * 0.75));
  const [offMin, offMax] = [-0.45, 1];
  const zMax = Math.max(1.2, batterHeight ? batterHeight * 1.08 : 1.2);
  const project = stumpsProjector(hand, width, height, offMin, offMax, zMax, true);
  const bands = zones(menu.lines, (choice) => choice.line_m, offMin, offMax);
  const order = [...bands].reverse().map((zone) => zone.item.band);
  const keys = offSign(hand) < 0 ? ["ArrowLeft", "ArrowRight"] : ["ArrowRight", "ArrowLeft"];
  const [, ground] = project(0, 0);
  const [, top] = project(0, zMax);
  const crossing = preview?.track.stumps;
  return (
    <div className="picker">
      <span className="picker-title">Line at the stumps</span>
      <div className="picker-surface" ref={surface}>
      <svg className="line-picker" viewBox={`0 0 ${width} ${height}`} style={{ width, height }} role="radiogroup" aria-label="Line: where the ball passes the stumps" aria-disabled={disabled}>
        <rect className="sky" x={0} y={0} width={width} height={height} />
        <rect className="pitch-surface" x={0} y={ground} width={width} height={height - ground} />
        {bands.map((zone) => {
          const selected = zone.item.band === plan.line;
          const [a] = project(zone.from, 0);
          const [b] = project(zone.to, 0);
          const select = () => !disabled && onPick(zone.item.band);
          return (
            <g
              key={zone.item.band}
              role="radio"
              aria-checked={selected}
              aria-label={`${zone.item.label}, ${Math.round(Math.abs(zone.item.line_m) * 100)} centimetres ${zone.item.line_m >= 0 ? "off" : "leg"} side of middle stump`}
              tabIndex={selected ? 0 : -1}
              className={`zone${selected ? " zone-selected" : ""}`}
              onClick={select}
              onKeyDown={radioKeys(order, plan.line, (band) => !disabled && onPick(band), keys[0]!, keys[1]!)}
            >
              <rect x={Math.min(a, b)} y={top} width={Math.abs(b - a)} height={ground - top} />
              <text x={(a + b) / 2 + 3} y={top + 6} textAnchor="end" transform={`rotate(-90 ${(a + b) / 2 + 3} ${top + 6})`}>{SHORT_LINES[zone.item.band]}</text>
            </g>
          );
        })}
        {[-STUMP_HALF_WIDTH, 0, STUMP_HALF_WIDTH].map((off) => {
          const [x, y] = project(off, STUMP_HEIGHT);
          return <rect key={off} className="stump" x={x - 2} y={y} width={4} height={ground - y} />;
        })}
        {batterHeight && ([
          [0.52 * batterHeight, "waist"],
          [0.8 * batterHeight, "shoulder"],
          [batterHeight, "head"],
        ] as Array<[number, string]>).map(([z, label]) => {
          const [, y] = project(0, z);
          return <g key={label} className={`batter-height batter-height-${label}`}><line className="height-guide" x1={0} y1={y} x2={width} y2={y} /><text className="axis-label" x={width - 3} y={y - 2} textAnchor="end">{label}</text></g>;
        })}
        <text className="axis-label" x={project(0.75, 0)[0]} y={height - 2} textAnchor="middle">off side</text>
        <text className="axis-label" x={project(-0.32, 0)[0]} y={height - 2} textAnchor="middle">leg</text>
        {history.filter((mark) => mark.point.z <= zMax).map((mark, index) => <HistoryMark key={index} at={project(mark.point.off, mark.point.z)} mark={mark} />)}
        {crossing && (
          <circle className="plan-crossing" cx={project(crossing.off, Math.min(zMax, crossing.z))[0]} cy={project(crossing.off, Math.min(zMax, crossing.z))[1]} r={5}>
            <title>Planned: {verdictText[crossing.verdict]}</title>
          </circle>
        )}
      </svg>
      </div>
      <span className="picker-caption">{(() => { const m = lineMetres(menu, plan); return `${Math.round(Math.abs(m) * 100)} cm ${m >= 0 ? "off" : "leg"} side of middle`; })()}</span>
    </div>
  );
}

/** Quick plans in a menu that opens over the board, so it never pushes the controls down. Number keys pick them too. */
function QuickPlanMenu({ quick, disabled, onPick }: { quick: ReturnType<typeof quickPlans>; disabled: boolean; onPick(plan: BowlingPlan): void }) {
  const [open, setOpen] = useState(false);
  return (
    <details className="quick-plan-menu" open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>Quick plans <kbd>1–{quick.length}</kbd></summary>
      <div className="quick-plans" aria-label="Quick plans">
        {quick.map((item, index) => (
          <button
            key={item.key}
            type="button"
            title={item.label}
            disabled={disabled}
            onClick={() => {
              onPick(item.plan);
              setOpen(false);
            }}
          >
            <kbd>{index + 1}</kbd> <span>{item.label}</span>
          </button>
        ))}
      </div>
    </details>
  );
}

/** Before the first ball of the over the captain may still hand it to someone else. */
function ChangeBowlerMenu({ bowler, options, disabled, onPick }: { bowler: string; options: BowlDecision["change_bowler"]; disabled: boolean; onPick(player: number): void }) {
  const [open, setOpen] = useState(false);
  return (
    <details className="change-bowler-menu" open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary title="Change the bowler: allowed until the first ball of the over">{bowler}</summary>
      <div className="change-bowler-list" aria-label="Change bowler">
        <span className="change-bowler-note">Hand the over to someone else before the first ball</span>
        {options.map((option) => (
          <button
            key={option.player}
            type="button"
            disabled={disabled}
            onClick={() => {
              onPick(option.player);
              setOpen(false);
            }}
          >
            <strong>{option.name}</strong>
            <span>{option.style} · {option.overs_left} ov left · {Math.floor(option.legal_balls / 6)}.{option.legal_balls % 6}-{option.runs}-{option.wickets}</span>
          </button>
        ))}
      </div>
    </details>
  );
}

function initialPlan(menu: BowlingMenu, decision: BowlDecision): BowlingPlan {
  const previous = decision.previous?.delivery;
  if (previous?.type === "plan") return planFromIntent(menu, previous.intent);
  const suggested = decision.recommended.delivery;
  if (suggested.type === "plan") return planFromIntent(menu, suggested.intent);
  return defaultPlan(menu);
}

function playerOf(view: MatchView, id: number) {
  for (const team of view.teams) {
    const player = team.players.find((candidate) => candidate.id === id);
    if (player) return player;
  }
  return null;
}

/** Where the captain's field is drawn and edited, and the fields they have saved. */
export type FieldDesk = {
  /** The main ground's field layer: the only place the field is set. */
  slot: HTMLElement | null;
  camera: GroundCamera | null;
  /** Saved fields for this bowler, batter and end, best first. */
  saved: FieldSetting[];
  save(field: FieldSetting): void;
};

type FieldSource = "saved" | "ai" | "preset" | "custom";
type FieldChoice = { field: FieldSetting; source: FieldSource };

function customName(name: string): string {
  return `${name.split(" · custom")[0]} · custom`;
}

export function BowlingPanel({ decision, disabled, submit, controller, view, events, fieldDesk }: { decision: BowlDecision; disabled: boolean; submit(command: Command): void; controller: MatchController; view: MatchView; events: readonly DeliveryEvent[]; fieldDesk: FieldDesk }) {
  const { options } = decision;
  const menu = options.menu;
  const spin = menu.flights.length > 0;
  const hand = decision.striker_hand;
  const [plan, setPlan] = useState<BowlingPlan>(() => initialPlan(menu, decision));
  const [previewView, setPreviewView] = useState<TrackView>("behind");
  const [fullPath, setFullPath] = useState(false);
  const intent = useMemo(() => intentFromPlan(menu, plan), [menu, plan]);
  const [preview, setPreview] = useState<DeliveryPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const quick = useMemo(() => quickPlans(menu, plan), [menu, plan]);
  const players = useMemo(() => new Map(view.teams.flatMap((team) => team.players.map((player) => [player.id, player] as const))), [view.teams]);

  // The field: the captain's saved field for this bowler, batter and end if it
  // is legal now, else the AI's suggestion, else the first legal preset.
  const aiField = decision.recommended.field.type === "set" ? decision.recommended.field.field : undefined;
  const { saved } = fieldDesk;
  const candidates = useMemo<FieldChoice[]>(
    () => [
      ...saved.map((field) => ({ field, source: "saved" as const })),
      ...(aiField ? [{ field: aiField, source: "ai" as const }] : []),
      ...options.presets.map((field) => ({ field, source: "preset" as const })),
    ],
    [saved, aiField, options.presets],
  );
  const [choice, setChoice] = useState<FieldChoice | undefined>(candidates[0]);
  const [fieldPreview, setFieldPreview] = useState<{ field: FieldSetting; preview: FieldPreview | null } | null>(null);
  useEffect(() => {
    let live = true;
    void (async () => {
      for (const candidate of candidates) {
        const resolved = await controller.previewField(candidate.field);
        if (!live) return;
        if (resolved?.legal) {
          // Only replace the opening choice; never a field the captain picked.
          setChoice((current) => (current?.field === candidates[0]?.field ? candidate : current));
          return;
        }
      }
    })();
    return () => {
      live = false;
    };
  }, [controller, candidates]);
  const field = choice?.field;
  useEffect(() => {
    if (!field) return;
    let live = true;
    void controller.previewField(field).then((resolved) => live && setFieldPreview({ field, preview: resolved }));
    return () => {
      live = false;
    };
  }, [controller, field]);
  const fieldResolved = fieldPreview && fieldPreview.field === field ? fieldPreview.preview : null;
  const fieldLegal = fieldResolved ? fieldResolved.legal : null;
  let spellDeliveries = 0;
  const currentInnings = view.innings.length - 1;
  for (const event of [...events].reverse()) {
    if (event.record.innings !== currentInnings || event.record.bowler !== decision.bowler) break;
    spellDeliveries++;
  }
  const ballCondition = view.live?.ball;
  const creaseName = menu.creases.find((option) => Math.abs(option.value - plan.crease) < 0.006)?.label ?? "Custom";
  const ballMetrics = ballCondition ? [
    { label: "Shine", value: ballCondition.shine, effect: "Swing" },
    { label: "Roughness", value: ballCondition.rough, effect: "Swing" },
    { label: "Moisture", value: ballCondition.wetness, effect: "Grip" },
  ] : [];

  useEffect(() => {
    let live = true;
    controller.previewDelivery(decision.team, intent).then(
      (value) => {
        if (!live) return;
        setPreview(value);
        setPreviewError(null);
      },
      (error: unknown) => live && setPreviewError(errorText(error)),
    );
    return () => {
      live = false;
    };
  }, [controller, decision.team, intent]);

  const history = useMemo(() => {
    const pitched: History[] = [];
    const stumps: History[] = [];
    for (const event of events) {
      const { record, tracking } = event;
      if (record.bowler !== decision.bowler) continue;
      const current = record.striker === decision.striker;
      const base = { kind: deliveryKind(record), current, label: `${record.over + 1}.${record.ball}: ${record.intent.label}` };
      if (tracking.actual.pitched) pitched.push({ ...base, point: tracking.actual.pitched });
      if (tracking.actual.stumps) stumps.push({ ...base, point: { t: 0, x: 0, off: tracking.actual.stumps.off, z: tracking.actual.stumps.z } });
    }
    return { pitched, stumps, count: pitched.filter((mark) => mark.current).length };
  }, [events, decision.bowler, decision.striker]);

  // This bowler's last ball (to this batter if there was one), to compare with the plan.
  const lastBall = useMemo(() => {
    const mine = events.filter((event) => event.record.innings === view.innings.length - 1 && event.record.bowler === decision.bowler);
    return mine.findLast((event) => event.record.striker === decision.striker) ?? mine.at(-1);
  }, [events, view.innings.length, decision.bowler, decision.striker]);
  const [compare, setCompare] = useState(true);
  const comparing = compare && lastBall !== undefined;
  const lastVerdict = lastBall ? describeDelivery(lastBall.tracking.actual, lastBall.tracking.intended, spin).find((line) => line.startsWith("Against the plan") || line.startsWith("Landed where")) : undefined;

  const update = (patch: Partial<BowlingPlan>) => setPlan((current) => ({ ...current, ...patch }));
  const bowler = playerOf(view, decision.bowler);
  const striker = playerOf(view, decision.striker);
  // Every order uses the field on the ground: it is the only place it is set.
  function bowl(delivery: BowlingOrders["delivery"]) {
    if (choice && choice.source !== "ai") fieldDesk.save(choice.field);
    submit({ type: "bowl", team: decision.team, orders: { field: field ? { type: "set", field } : { type: "auto" }, delivery } });
  }
  const send = () => bowl({ type: "plan", intent });
  function quickKeys(event: React.KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (target.closest("input, select, textarea, [role=button]") || event.altKey || event.ctrlKey || event.metaKey) return;
    const item = quick[Number(event.key) - 1];
    if (!item) return;
    event.preventDefault();
    setPlan(item.plan);
  }
  async function moveFielder(index: number, ground: Vec2) {
    const spot = await controller.fieldSpot(ground.x, ground.y);
    if (!spot) return;
    setChoice((current) => current && {
      source: "custom",
      field: { ...current.field, name: customName(current.field.name), fielders: current.field.fielders.map((placement, i) => (i === index ? { ...placement, angle: spot.angle, dist: spot.dist } : placement)) },
    });
  }
  const stumps = preview?.track.stumps;
  const fine = (label: string, patch: Partial<BowlingPlan>) => (
    <button type="button" disabled={disabled} onClick={() => update(patch)}>{label}</button>
  );

  const savedInUse = choice?.source === "saved";
  const readout = preview && (
    <>
      <p className="plan-readout">
        {Math.round(preview.track.speed_kmh)} km/h · release {preview.track.release.z.toFixed(2)} m ·{" "}
        {preview.track.pitched ? `pitches ${preview.track.pitched.x.toFixed(1)} m (${preview.length ? menu.lengths.find((choice) => choice.band === preview.length)?.label : "full toss"})` : "full toss"} · {preview.line}
        {stumps ? ` · ${verdictText[stumps.verdict].toLowerCase()}` : ""}
        {Math.abs(preview.track.swing) >= 0.01 ? ` · ${movementText(spin ? "drifts" : "swings", preview.track.swing, preview.track.swing_deg)}` : ""}
        {Math.abs(preview.track.deviation) >= 0.01 ? ` · ${movementText(spin ? "turns" : "seams", preview.track.deviation, preview.track.deviation_deg)}` : ""}
      </p>
      {preview.warnings.length > 0 && (
        <ul className="plan-warnings">
          {preview.warnings.map((warning) => <li key={warning}>{WARNINGS[warning]}</li>)}
        </ul>
      )}
    </>
  );
  const nudges = (
    <>
      {fine("Fuller", { lengthNudge: plan.lengthNudge - LENGTH_NUDGE })}
      {fine("Shorter", { lengthNudge: plan.lengthNudge + LENGTH_NUDGE })}
      {fine("Wider", { lineNudge: plan.lineNudge + LINE_NUDGE })}
      {fine("Towards leg", { lineNudge: plan.lineNudge - LINE_NUDGE })}
    </>
  );
  const fieldText = fieldResolved
    ? fieldResolved.legal
      ? `legal, ${fieldResolved.outside_circle} of ${options.max_outside_circle} outside the circle`
      : fieldResolved.problem ?? "illegal field"
    : "checking the field…";
  return (
    <section className="decision-panel bowling-panel" aria-label="Bowling plan" onKeyDown={quickKeys}>
      <div className="plan-heading">
        <h2>Plan the ball</h2>
        {decision.change_bowler.length > 0 && (
          <ChangeBowlerMenu
            bowler={bowler?.name ?? "Bowler"}
            options={decision.change_bowler}
            disabled={disabled}
            onPick={(player) => submit({ type: "choose_bowler", team: decision.team, bowler: player })}
          />
        )}
        <p>
          {decision.change_bowler.length > 0 ? "" : `${bowler?.name ?? "Bowler"} `}to {striker?.name ?? "the striker"} ({hand === "Right" ? "RHB" : "LHB"})
        </p>
        <span className="badge">{options.bouncers_left} bouncer{options.bouncers_left === 1 ? "" : "s"} left</span>
        {options.free_hit && <span className="badge badge-alert">Free hit</span>}
      {ballCondition && (
        <div className="ball-strip" aria-label="Ball condition" title={`Shine and roughness affect swing; moisture affects grip. ${ballCondition.legal_deliveries} balls old.`}>
          <strong>Ball</strong>
          {ballMetrics.map((metric) => (
            <label key={metric.label}>
              {metric.label}
              <meter min={0} max={1} value={metric.value} />
              <span>{Math.round(metric.value * 100)}%</span>
            </label>
          ))}
          <span className="ball-strip-age">{ballCondition.legal_deliveries} balls old</span>
        </div>
      )}
        <QuickPlanMenu quick={quick} disabled={disabled} onPick={setPlan} />
      </div>

      <fieldset className="delivery-family-control">
        <legend>Delivery type</legend>
        <div className="family-options">
          {menu.families.map((choice) => (
            <button key={choice.family} type="button" disabled={disabled} aria-pressed={plan.family === choice.family} onClick={() => update({ family: choice.family })}>
              {choice.label}{choice.variation && <small>variation</small>}
            </button>
          ))}
        </div>
      </fieldset>

      {/* Every control for one ball on one board: aim at the left, how it is delivered at the right. */}
      <div className={`plan-board${spin ? " with-flight" : ""}`}>
        <div className="plan-card plan-length">
          <LengthPicker menu={menu} hand={hand} plan={plan} preview={preview} history={history.pitched} disabled={disabled} onPick={(length) => update({ length, lengthNudge: 0 })} />
          <div className="nudges" aria-label="Fine-tune length">
            {fine("Fuller", { lengthNudge: plan.lengthNudge - LENGTH_NUDGE })}
            {fine("Shorter", { lengthNudge: plan.lengthNudge + LENGTH_NUDGE })}
          </div>
        </div>
        <div className="plan-card plan-line">
          <LinePicker menu={menu} hand={hand} plan={plan} preview={preview} history={history.stumps} batterHeight={striker?.physical.height_m} disabled={disabled} onPick={(line) => update({ line, lineNudge: 0 })} />
          <div className="nudges" aria-label="Fine-tune line">
            {fine("Wider", { lineNudge: plan.lineNudge + LINE_NUDGE })}
            {fine("Towards leg", { lineNudge: plan.lineNudge - LINE_NUDGE })}
          </div>
        </div>
        <div className="plan-card plan-preview" aria-live="polite">
          <div className="plan-preview-head">
            <strong>Predicted path</strong>
            <ViewSwitch value={previewView} onChange={setPreviewView} views={["behind", "keeper", "side"]} compact />
            <button type="button" className="expand-button" aria-haspopup="dialog" aria-label="Full window: the predicted path against every ball of the over" title="Full window: the predicted path against every ball of the over" onClick={() => setFullPath(true)}>
              <span aria-hidden="true">⤢</span>
            </button>
          </div>
          {lastBall && (
            <label className="switch compare-switch">
              <input type="checkbox" role="switch" checked={compare} onChange={(event) => setCompare(event.target.checked)} />
              Compare last ball ({lastBall.record.over}.{lastBall.record.ball}{lastBall.record.striker !== decision.striker ? ", to the other batter" : ""})
            </label>
          )}
          {preview ? (
            <>
              <TrackDrawing
                key={previewView}
                hand={hand}
                batterHeight={striker?.physical.height_m}
                view={previewView}
                animate={false}
                layers={comparing ? [{ track: lastBall.tracking.intended, kind: "intended" }, { track: lastBall.tracking.actual, kind: "actual" }, { track: preview.track, kind: "plan" }] : [{ track: preview.track, kind: "plan" }]}
                label={`Planned path, ${previewView} view${comparing ? ", with the last ball aimed and bowled" : ""}`}
              />
              {comparing && (
                <>
                  <TrackLegend kinds={["plan", "intended", "actual"]} />
                  <p className="compare-readout">Last ball: {lastVerdict ?? "no comparison"}</p>
                </>
              )}
            </>
          ) : (
            <p className="plan-caption">{previewError ?? "Working out the path…"}</p>
          )}
          <p className="history-note">
            {history.count ? `Marks: this bowler's ${history.count} earlier ball${history.count === 1 ? "" : "s"} to this batter (bold), to others (faint). ✕ wicket, ■ boundary.` : "Planned, not promised: the actual ball depends on the bowler's control, the pitch and the ball."}
          </p>
        </div>
        <section className="dial-card release-card" aria-label="Release">
          <div className="dial-head">
            <strong>Release</strong>
            <Segmented label="Side of the wicket" short="Side" disabled={disabled} value={plan.side} onChange={(side) => update({ side })} options={[{ value: "Over", label: "Over" }, { value: "Around", label: "Around" }]} />
          </div>
          <ReleasePicker hand={hand} preview={preview} side={plan.side} crease={plan.crease} creases={menu.creases} natural={menu.natural_crease} onSide={(side) => update({ side })} onCrease={(crease) => update({ crease })} disabled={disabled} />
          <p className="control-hint" title="Delivering away from the natural spot costs accuracy; wide of the crease risks a back-foot no-ball.">{creaseName} · off natural costs accuracy</p>
        </section>
        <section className="dial-card effort-card" aria-label="Effort">
          <div className="dial-head">
            <strong>Effort</strong>
            <div className="dial-presets">
              {menu.efforts.map((choice) => (
                <button key={choice.label} type="button" disabled={disabled} aria-pressed={Math.abs(plan.effort - choice.value) < 0.006} onClick={() => update({ effort: choice.value })}>{choice.label}</button>
              ))}
            </div>
          </div>
          <EffortGauge effort={plan.effort} efforts={menu.efforts} preview={preview} onEffort={(effort) => update({ effort })} disabled={disabled} />
          <p className="fatigue-hint" title="Fatigue affects execution automatically.">Spell {Math.floor(spellDeliveries / 6)}.{spellDeliveries % 6} ov · fatigue applies</p>
        </section>
        {spin && (
          <section className="dial-card flight-card" aria-label="Flight">
            <div className="dial-head"><strong>Flight</strong></div>
            <FlightPicker flight={plan.flight} flights={menu.flights} onFlight={(flight) => update({ flight })} disabled={disabled} />
          </section>
        )}
      </div>

      <div className="plan-outcome">
        {readout ?? <p className="plan-readout">{previewError ?? "Working out the path…"}</p>}
      </div>

      <div className="decision-actions plan-actions">
        <p className="plan-summary" title={intent.label}>
          <strong>{intent.label}</strong>
          <span className={fieldLegal === false ? "illegal" : undefined} role="status" title="Set the field on the ground: drag a fielder, or focus one and use the arrow keys. Fields you change are saved for this bowler, batter and end.">
            {field ? field.name : "AI field"}{savedInUse ? " (saved)" : ""} · {fieldText} · drag fielders on the ground
          </span>
        </p>
        {choice && (
          <label className="keeper-toggle">
            <input type="checkbox" disabled={disabled} checked={choice.field.keeper_up} onChange={(event) => setChoice({ source: "custom", field: { ...choice.field, keeper_up: event.target.checked, name: customName(choice.field.name) } })} /> Keeper up
          </label>
        )}
        <button className="auto-button" disabled={disabled || fieldLegal === false} onClick={() => bowl(decision.recommended.delivery)}>
          Auto <span aria-hidden="true">→</span>
        </button>
        {decision.previous && <button disabled={disabled || fieldLegal === false} onClick={() => bowl(decision.previous!.delivery)}>Same again</button>}
        <button className="primary decision-submit" disabled={disabled || fieldLegal === false} onClick={send}>Bowl this plan</button>
      </div>
      <PlanTrackingDialog
        open={fullPath}
        onClose={() => setFullPath(false)}
        preview={preview}
        view={view}
        hand={hand}
        batterHeight={striker?.physical.height_m}
        deliveries={events}
        bowler={decision.bowler}
        readout={readout}
        controls={
          <>
            <div className="nudges" aria-label="Correct the plan">{nudges}</div>
            <button
              className="primary"
              disabled={disabled || fieldLegal === false}
              onClick={() => {
                setFullPath(false);
                send();
              }}
            >
              Bowl this plan
            </button>
          </>
        }
      />
      {fieldDesk.slot && fieldDesk.camera && fieldResolved && createPortal(
        <FieldOverlay
          camera={fieldDesk.camera}
          venue={view.venue}
          positions={fieldResolved.positions}
          players={players}
          people={fieldPeople(view)}
          strikerEnd={view.live?.striker_end ?? "A"}
          keeperUp={choice?.field.keeper_up ?? false}
          editable={!disabled}
          onMove={(index, ground) => void moveFielder(index, ground)}
          label="Your field for this ball: drag a fielder, or focus one and use the arrow keys, to move it"
        />,
        fieldDesk.slot,
      )}
    </section>
  );
}
