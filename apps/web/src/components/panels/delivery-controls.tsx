"use client";

import { useState } from "react";
import type { DeliveryPreview, Handedness, SettingChoice, SideOfWicket } from "@cricket-sim/engine";
import { useElementSize } from "@/components/use-element-size";
import { gaugeAngle, gaugeValue, laneValue, polar, snap } from "@/game/dials";
import { POPPING_CREASE, RETURN_CREASE, STUMP_HALF_WIDTH, offSign } from "@/game/tracking";

const nameOf = (choices: readonly SettingChoice[], value: number) =>
  choices.find((choice) => Math.abs(choice.value - value) < 0.006)?.label;

/** Arrow keys for a 0–1 control: right and up raise it, left and down lower it. */
function stepKeys(value: number, step: number, set: (value: number) => void, min = 0, max = 1) {
  return (event: React.KeyboardEvent) => {
    const delta = { ArrowRight: step, ArrowUp: step, ArrowLeft: -step, ArrowDown: -step }[event.key];
    const jump = event.key === "Home" ? min : event.key === "End" ? max : undefined;
    if (delta === undefined && jump === undefined) return;
    event.preventDefault();
    set(Math.min(max, Math.max(min, jump ?? value + delta!)));
  };
}

/** Lane from close to the stumps to the return crease, metres from middle stump. */
const LANE: [number, number] = [0.3, RETURN_CREASE];

/**
 * The bowling crease from above, from behind the bowler. Drag along a lane to
 * set how wide of the stumps the bowler delivers from; the lane on the other
 * side of the stumps switches between over and around the wicket. The ring
 * is where the engine's preview actually releases the ball.
 */
export function ReleasePicker({ hand, preview, side, crease, creases, natural, onSide, onCrease, disabled }: {
  hand: Handedness;
  preview: DeliveryPreview | null;
  side: SideOfWicket;
  crease: number;
  creases: readonly SettingChoice[];
  natural: number;
  onSide(side: SideOfWicket): void;
  onCrease(value: number): void;
  disabled: boolean;
}) {
  const [surface, size] = useElementSize<HTMLDivElement>();
  // Which screen side "over" is depends on the bowler's arm and the batter's
  // hand; it is read once from the engine's first preview, not re-derived here.
  const [overSign, setOverSign] = useState<number | null>(null);
  const release = preview?.track.release;
  const screenSign = offSign(hand);
  if (overSign === null && release && Math.abs(release.off) > 0.01) {
    const current = Math.sign(screenSign * release.off);
    setOverSign(side === "Over" ? current : -current);
  }
  const over = overSign ?? -1;
  const active = side === "Over" ? over : -over;

  const width = Math.max(140, size?.width ?? 260);
  const height = Math.max(70, Math.min(size?.height ?? 150, 190));
  const cx = width / 2;
  const scale = (width / 2 - 16) / (RETURN_CREASE + 0.3);
  const creaseY = height - 30;
  const laneY = Math.max(26, creaseY - (POPPING_CREASE / 2) * scale);
  const popY = Math.max(10, creaseY - POPPING_CREASE * scale);
  const at = (sign: number, value: number) => cx + sign * (LANE[0] + value * (LANE[1] - LANE[0])) * scale;
  const marks = creases.map((choice) => choice.value);
  const [dragging, setDragging] = useState(false);

  function pick(event: React.PointerEvent<SVGSVGElement>) {
    if (disabled) return;
    const box = event.currentTarget.getBoundingClientRect();
    const x = ((event.clientX - box.left) * width) / box.width;
    const sign = x < cx ? -1 : 1;
    if (sign !== active) onSide(side === "Over" ? "Around" : "Over");
    onCrease(snap(laneValue(Math.abs(x - cx) / scale, LANE[0], LANE[1]), marks, 0.04));
  }

  const label = nameOf(creases, crease) ?? `${Math.round(crease * 100)}% wide`;
  return (
    <div className="dial-surface" ref={surface}>
      <svg
        className="release-picker"
        viewBox={`0 0 ${width} ${height}`}
        style={{ width, height }}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label="Crease position: how wide of the stumps the bowler delivers from"
        aria-valuemin={0}
        aria-valuemax={1}
        aria-valuenow={Number(crease.toFixed(2))}
        aria-valuetext={`${label}, ${side.toLowerCase()} the wicket`}
        aria-disabled={disabled}
        onKeyDown={disabled ? undefined : stepKeys(crease, 0.05, (value) => onCrease(snap(value, marks, 0.02)))}
        onPointerDown={(event) => {
          if (disabled) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setDragging(true);
          pick(event);
        }}
        onPointerMove={(event) => dragging && pick(event)}
        onPointerUp={() => setDragging(false)}
        onPointerCancel={() => setDragging(false)}
      >
        <rect className="dial-pitch" x={cx - (RETURN_CREASE + 0.2) * scale} y={0} width={2 * (RETURN_CREASE + 0.2) * scale} height={height} />
        <line className="dial-marking" x1={cx - (RETURN_CREASE + 0.2) * scale} y1={popY} x2={cx + (RETURN_CREASE + 0.2) * scale} y2={popY} />
        <line className="dial-marking" x1={cx - RETURN_CREASE * scale} y1={creaseY} x2={cx + RETURN_CREASE * scale} y2={creaseY} />
        {[-1, 1].map((sign) => (
          <line key={sign} className="dial-marking" x1={cx + sign * RETURN_CREASE * scale} y1={popY - 6} x2={cx + sign * RETURN_CREASE * scale} y2={height} />
        ))}
        {[-1, 0, 1].map((offset) => (
          <circle key={offset} className="dial-stump" cx={cx + offset * STUMP_HALF_WIDTH * scale} cy={creaseY} r={2.6} />
        ))}
        {[-1, 1].map((sign) => {
          const isActive = sign === active;
          const [from, to] = [at(sign, 0), at(sign, 1)];
          return (
            <g key={sign} className={`release-lane${isActive ? " active" : ""}`}>
              <rect x={Math.min(from, to)} y={laneY - 7} width={Math.abs(to - from)} height={14} rx={7} />
              <text className="dial-side" x={(from + to) / 2} y={height - 10}>
                {overSign === null ? "" : (sign === over ? "OVER" : "AROUND")}
              </text>
            </g>
          );
        })}
        {creases.map((choice) => {
          const x = at(active, choice.value);
          const isNatural = Math.abs(choice.value - natural) < 0.006;
          return (
            <g key={choice.label} className={`release-tick${isNatural ? " natural" : ""}`}>
              <title>{choice.label}</title>
              <line x1={x} y1={laneY - 11} x2={x} y2={laneY + 11} />
              {isNatural && <text x={x} y={laneY - 15}>natural</text>}
            </g>
          );
        })}
        <text className="lane-end" x={at(active, 0)} y={laneY + 22}>tight</text>
        <text className="lane-end" x={at(active, 1)} y={laneY + 22}>wide</text>
        <circle className="release-marker" cx={at(active, crease)} cy={laneY} r={8} />
        {release && (
          <circle className="release-point" cx={cx + screenSign * release.off * scale} cy={creaseY} r={4}>
            <title>Where this plan releases the ball</title>
          </circle>
        )}
      </svg>
    </div>
  );
}

const EFFORT_MIN = 0.5;
const toGauge = (effort: number) => (effort - EFFORT_MIN) / (1 - EFFORT_MIN);
const fromGauge = (value: number) => EFFORT_MIN + value * (1 - EFFORT_MIN);

/**
 * Effort as a gauge, with the engine's predicted speed at its centre. Named
 * efforts are ticks and quick buttons; drag the needle or use the arrow keys
 * for anything between.
 */
export function EffortGauge({ effort, efforts, preview, onEffort, disabled }: {
  effort: number;
  efforts: readonly SettingChoice[];
  preview: DeliveryPreview | null;
  onEffort(value: number): void;
  disabled: boolean;
}) {
  const [surface, size] = useElementSize<HTMLDivElement>();
  const [dragging, setDragging] = useState(false);
  const width = Math.max(120, size?.width ?? 220);
  const height = Math.max(60, Math.min(size?.height ?? 130, width * 0.62));
  const radius = Math.max(30, Math.min(width / 2 - 14, height - 22));
  const [cx, cy] = [width / 2, radius + 12];
  const marks = efforts.map((choice) => choice.value);
  const value = toGauge(effort);
  const arc = (from: number, to: number) => {
    const [x1, y1] = polar(cx, cy, radius, gaugeAngle(from));
    const [x2, y2] = polar(cx, cy, radius, gaugeAngle(to));
    return `M ${x1} ${y1} A ${radius} ${radius} 0 0 1 ${x2} ${y2}`;
  };
  const [nx, ny] = polar(cx, cy, radius, gaugeAngle(value));

  function pick(event: React.PointerEvent<SVGSVGElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    const x = ((event.clientX - box.left) * width) / box.width;
    const y = ((event.clientY - box.top) * height) / box.height;
    onEffort(snap(fromGauge(gaugeValue(x - cx, y - cy)), marks, 0.02));
  }

  const label = nameOf(efforts, effort) ?? "custom";
  return (
    <div className="dial-surface" ref={surface}>
      <svg
        className="effort-gauge"
        viewBox={`0 0 ${width} ${height}`}
        style={{ width, height }}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label="Effort"
        aria-valuemin={EFFORT_MIN}
        aria-valuemax={1}
        aria-valuenow={Number(effort.toFixed(2))}
        aria-valuetext={`${label}, ${Math.round(effort * 100)}%${preview ? `, ${Math.round(preview.track.speed_kmh)} km/h` : ""}`}
        aria-disabled={disabled}
        onKeyDown={disabled ? undefined : stepKeys(effort, 0.025, (next) => onEffort(snap(next, marks, 0.01)), EFFORT_MIN, 1)}
        onPointerDown={(event) => {
          if (disabled) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setDragging(true);
          pick(event);
        }}
        onPointerMove={(event) => dragging && pick(event)}
        onPointerUp={() => setDragging(false)}
        onPointerCancel={() => setDragging(false)}
      >
        <defs>
          <linearGradient id="effort-fill" x1="0" x2="1" y1="0" y2="0">
            <stop offset="0" stopColor="#7fa86f" />
            <stop offset="0.75" stopColor="#d9a441" />
            <stop offset="1" stopColor="#b73a2c" />
          </linearGradient>
        </defs>
        <path className="gauge-track" d={arc(0, 1)} />
        {value > 0.001 && <path className="gauge-fill" d={arc(0, value)} />}
        {marks.map((mark) => {
          const [x1, y1] = polar(cx, cy, radius - 11, gaugeAngle(toGauge(mark)));
          const [x2, y2] = polar(cx, cy, radius + 11, gaugeAngle(toGauge(mark)));
          return <line key={mark} className="gauge-tick" x1={x1} y1={y1} x2={x2} y2={y2} />;
        })}
        <line className="gauge-needle" x1={cx} y1={cy} x2={nx} y2={ny} />
        <circle className="gauge-knob" cx={nx} cy={ny} r={7} />
        <circle className="gauge-hub" cx={cx} cy={cy} r={4} />
        <text className="gauge-speed" x={cx} y={cy - radius * 0.42}>{preview ? `${Math.round(preview.track.speed_kmh)}` : "—"}</text>
        {radius >= 48 && <text className="gauge-unit" x={cx} y={cy - radius * 0.42 + 13}>km/h · {label}</text>}
      </svg>
    </div>
  );
}

/** Flight for spinners: three side-on loops, from flat and quick to tossed up. */
export function FlightPicker({ flight, flights, onFlight, disabled }: {
  flight: number;
  flights: readonly SettingChoice[];
  onFlight(value: number): void;
  disabled: boolean;
}) {
  const [surface, size] = useElementSize<HTMLDivElement>();
  const width = Math.max(120, size?.width ?? 240);
  const height = Math.max(56, Math.min(size?.height ?? 100, 130));
  const ground = height - 16;
  const [from, to] = [14, width * 0.8];
  const ordered = [...flights].sort((a, b) => a.value - b.value);
  const select = (index: number) => {
    const choice = ordered[index];
    if (choice && !disabled) onFlight(choice.value);
  };
  const current = ordered.findIndex((choice) => Math.abs(choice.value - flight) < 0.006);
  return (
    <div className="dial-surface" ref={surface}>
      <svg className="flight-picker" viewBox={`0 0 ${width} ${height}`} style={{ width, height }} role="radiogroup" aria-label="Flight" aria-disabled={disabled}>
        <line className="dial-marking ground" x1={0} y1={ground} x2={width} y2={ground} />
        <rect className="dial-stump" x={width - 16} y={ground - 22} width={3} height={22} />
        {ordered.map((choice, index) => {
          const apex = ground - 22 - choice.value * (height - 44);
          const selected = index === current;
          const d = `M ${from} ${ground - 22} Q ${(from + to) / 2} ${apex} ${to} ${ground}`;
          return (
            <g
              key={choice.label}
              className={`flight-arc${selected ? " selected" : ""}`}
              role="radio"
              aria-checked={selected}
              aria-label={choice.label}
              tabIndex={selected || (current < 0 && index === 0) ? 0 : -1}
              onClick={() => select(index)}
              onKeyDown={(event) => {
                const next = event.key === "ArrowRight" || event.key === "ArrowUp" ? index + 1 : event.key === "ArrowLeft" || event.key === "ArrowDown" ? index - 1 : -1;
                if (next < 0 || next >= ordered.length || next === index) return;
                event.preventDefault();
                select(next);
              }}
            >
              <path className="flight-hit" d={d} />
              <path className="flight-line" d={d} />
              <text x={(from + to) / 2} y={(ground - 22 + apex) / 2 + 2}>{choice.label}</text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}
