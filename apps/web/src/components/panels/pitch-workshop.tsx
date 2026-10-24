"use client";

import { useRef, useState, type PointerEvent } from "react";
import type { PitchPatch, PitchProfile, Weather } from "@cricket-sim/engine";
import { pitchMaterial } from "@/game/pitch-material";

type Props = {
  profile: PitchProfile;
  /** Display names of end A and end B of the chosen ground. */
  ends: readonly [string, string];
  weather: Weather;
  onProfileChange(profile: PitchProfile): void;
  onWeatherChange(weather: Weather): void;
};

const TOOLS = {
  rough: { label: "Rough / grip", detail: "Dry, abrasive surface", color: "#9c7048", values: { hardness: 0.38, grass: 0.02, moisture: 0.02, abrasiveness: 0.95, unevenness: 0.72 } },
  firm: { label: "Firm / true", detail: "Hard, even bounce", color: "#c9ae6c", values: { hardness: 0.96, grass: 0.12, moisture: 0.04, abrasiveness: 0.2, unevenness: 0.04 } },
  damp: { label: "Damp patch", detail: "Moist, softer surface", color: "#64899a", values: { hardness: 0.32, grass: 0.22, moisture: 0.88, abrasiveness: 0.16, unevenness: 0.2 } },
  cracked: { label: "Cracked / uneven", detail: "Rough, variable bounce", color: "#906348", values: { hardness: 0.56, grass: 0.01, moisture: 0.01, abrasiveness: 0.74, unevenness: 0.98 } },
} as const;

type Tool = keyof typeof TOOLS;

function treatmentValues(profile: PitchProfile, tool: Tool, impact: number) {
  const target = TOOLS[tool].values;
  const blend = (key: keyof typeof target) => profile[key] + (target[key] - profile[key]) * impact;
  return { hardness: blend("hardness"), grass: blend("grass"), moisture: blend("moisture"), abrasiveness: blend("abrasiveness"), unevenness: blend("unevenness") };
}

const RECIPES = {
  "Red-soil mix": { hardness: 0.68, grass: 0.12, moisture: 0.08, abrasiveness: 0.43, unevenness: 0.22, wear_rate: 0.56 },
  "Black-clay mix": { hardness: 0.48, grass: 0.08, moisture: 0.18, abrasiveness: 0.48, unevenness: 0.17, wear_rate: 0.4 },
  "English clay loam": { hardness: 0.58, grass: 0.62, moisture: 0.34, abrasiveness: 0.2, unevenness: 0.12, wear_rate: 0.35 },
  "South African hard loam": { hardness: 0.88, grass: 0.2, moisture: 0.1, abrasiveness: 0.23, unevenness: 0.12, wear_rate: 0.28 },
  "Australian compacted loam": { hardness: 0.94, grass: 0.25, moisture: 0.08, abrasiveness: 0.2, unevenness: 0.1, wear_rate: 0.25 },
  "Red / black blend": { hardness: 0.63, grass: 0.16, moisture: 0.12, abrasiveness: 0.44, unevenness: 0.2, wear_rate: 0.44 },
} as const;
type RecipeName = keyof typeof RECIPES;
const PITCH = { x0: 60, x1: 840, y0: 58, y1: 162, cy: 110, scale: 780 / 20.12 };

function patchPoint(event: PointerEvent<SVGSVGElement>, zoom: number, focusMetres: number) {
  const bounds = event.currentTarget.getBoundingClientRect();
  const viewX = 110 + (-340 + ((event.clientX - bounds.left) / bounds.width) * 890 - 110) / zoom;
  const focusY = zoom > 1 ? 60 + focusMetres * PITCH.scale : 450;
  const viewY = focusY + (((event.clientY - bounds.top) / bounds.height) * 900 - 450) / zoom;
  const px = viewY;
  const py = 220 - viewX;
  if (px < PITCH.x0 || px > PITCH.x1 || py < PITCH.y0 || py > PITCH.y1) return null;
  return {
    x_m: (px - 450) / PITCH.scale,
    y_m: (PITCH.cy - py) / PITCH.scale,
  };
}

export function PitchWorkshop({ profile, ends, weather, onProfileChange, onWeatherChange }: Props) {
  const material = pitchMaterial(profile);
  const [tool, setTool] = useState<Tool>("rough");
  const [radius, setRadius] = useState(1.5);
  const [halfWidth, setHalfWidth] = useState(0.9);
  const [brushShape, setBrushShape] = useState<"round" | "oval">("oval");
  const [impact, setImpact] = useState(1);
  const [mobilePanel, setMobilePanel] = useState<"pitch" | "prepare">("pitch");
  const [zoom, setZoom] = useState(1);
  const [focusMetres, setFocusMetres] = useState(10.06);
  const [showEndA, setShowEndA] = useState(true);
  const [showEndB, setShowEndB] = useState(true);
  const [recipe, setRecipe] = useState<RecipeName | "">("");
  // Centre the first local treatment on a common good-length landing zone.
  const [mapCursor, setMapCursor] = useState({ x_m: -4.5, y_m: 0 });
  const lastPoint = useRef<{ x_m: number; y_m: number } | null>(null);
  function stamp(event: PointerEvent<SVGSVGElement>, tool: Tool) {
    const point = patchPoint(event, zoom, focusMetres);
    if (!point) { lastPoint.current = null; return; }
    setMapCursor(point);
    const previous = lastPoint.current;
    const distance = previous ? Math.hypot(point.x_m - previous.x_m, point.y_m - previous.y_m) : 0;
    const spacing = Math.max(0.28, Math.min(radius * 0.45, halfWidth * 0.45));
    const count = previous ? Math.max(1, Math.ceil(distance / spacing)) : 1;
    const values = treatmentValues(profile, tool, impact);
    const patches = Array.from({ length: count }, (_, index) => {
      const t = (index + 1) / count;
      return { x_m: (previous?.x_m ?? point.x_m) + (point.x_m - (previous?.x_m ?? point.x_m)) * t,
        y_m: (previous?.y_m ?? point.y_m) + (point.y_m - (previous?.y_m ?? point.y_m)) * t,
        radius_m: radius, half_width_m: brushShape === "round" ? radius : halfWidth, ...values } satisfies PitchPatch;
    });
    onProfileChange({ ...profile, patches: [...(profile.patches ?? []), ...patches].slice(-240) });
    lastPoint.current = point;
  }
  function stampAt(x_m: number, y_m: number, selectedTool: Tool) {
    const values = treatmentValues(profile, selectedTool, impact);
    const patch: PitchPatch = { x_m, y_m, radius_m: radius, half_width_m: brushShape === "round" ? radius : halfWidth, ...values };
    onProfileChange({ ...profile, patches: [...(profile.patches ?? []), patch].slice(-40) });
  }
  function roll() {
    onProfileChange({
      ...profile,
      hardness: Math.min(1, profile.hardness + 0.08),
      unevenness: Math.max(0, profile.unevenness - 0.08),
      moisture: Math.max(0, profile.moisture - 0.04),
    });
  }
  function water() {
    onProfileChange({ ...profile, moisture: Math.min(1, profile.moisture + 0.14), grass: Math.min(1, profile.grass + 0.03) });
  }
  function mow() {
    onProfileChange({ ...profile, grass: Math.max(0, profile.grass - 0.14) });
  }
  function dryInSun() {
    onProfileChange({ ...profile, moisture: Math.max(0, profile.moisture - 0.12), grass: Math.max(0, profile.grass - 0.03) });
  }
  function scarify() {
    onProfileChange({ ...profile, abrasiveness: Math.min(1, profile.abrasiveness + 0.12), unevenness: Math.min(1, profile.unevenness + 0.06), grass: Math.max(0, profile.grass - 0.06) });
  }

  return (
    <section className={`pitch-workshop mobile-view-${mobilePanel}`} aria-labelledby="pitch-workshop-title">
      <div className="workshop-heading">
        <div><p className="eyebrow">GROUNDSTAFF / MATCH PREPARATION</p><h2 id="pitch-workshop-title">Prepare the surface</h2><p>Every tool changes the pitch profile sent to the match engine. Painted patches alter bounce, friction, seam response, and turn where the ball lands.</p></div>
        <span className="workshop-badge">ENGINE-LINKED</span>
      </div>
      <div className="workshop-mobile-tabs" role="tablist" aria-label="Pitch preparation panels">
        <button type="button" role="tab" aria-selected={mobilePanel === "pitch"} onClick={() => setMobilePanel("pitch")}>Pitch &amp; brush</button>
        <button type="button" role="tab" aria-selected={mobilePanel === "prepare"} onClick={() => setMobilePanel("prepare")}>Groundstaff &amp; weather</button>
      </div>
      <div className="workshop-layout">
        <div className="pitch-map-column">
          <section className="paint-controls" aria-labelledby="paint-controls-title">
            <div className="paint-controls-heading"><span className="control-step">1</span><div><h3 id="paint-controls-title">Choose a surface treatment</h3><p>Select a finish, then drag over the pitch to apply it.</p></div><span className="active-treatment"><i style={{ background: TOOLS[tool].color }} /> {TOOLS[tool].label}</span><button className="clear-treatments" type="button" disabled={!profile.patches?.length} onClick={() => onProfileChange({ ...profile, patches: [] })}>Clear marks</button></div>
          <div className="map-toolbar" role="group" aria-label="Choose surface treatment">
            {(Object.entries(TOOLS) as [Tool, (typeof TOOLS)[Tool]][]).map(([key, config]) => (
              <button key={key} type="button" className={`paint-tool ${tool === key ? "selected" : ""}`} onClick={() => setTool(key)} data-color={config.color} aria-pressed={tool === key}>
                <span className="paint-swatch" style={{ background: config.color }} aria-hidden="true" /><span className="paint-tool-copy"><strong>{config.label}</strong><small>{config.detail}</small></span>{tool === key && <span className="paint-selected-mark" aria-hidden="true">✓</span>}
              </button>
            ))}
          </div>
          </section>
          <svg className="pitch-workshop-map" viewBox="-340 0 890 900" role="application" tabIndex={0} aria-label={`Full-length vertical cricket pitch. Drag to treat a surface area with ${TOOLS[tool].label.toLowerCase()}. Use arrow keys to move and Enter to apply.`} onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); stamp(event, tool); }} onPointerMove={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) stamp(event, tool); }} onPointerUp={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId); lastPoint.current = null; }} onPointerCancel={() => { lastPoint.current = null; }} onKeyDown={(event) => { const step = event.shiftKey ? 1 : 0.25; if (event.key === "Enter") { event.preventDefault(); stampAt(mapCursor.x_m, mapCursor.y_m, tool); } else if (event.key.startsWith("Arrow")) { event.preventDefault(); setMapCursor((current) => ({ x_m: Math.max(-9.5, Math.min(9.5, current.x_m + (event.key === "ArrowRight" ? step : event.key === "ArrowLeft" ? -step : 0))), y_m: Math.max(-1.25, Math.min(1.25, current.y_m + (event.key === "ArrowDown" ? step : event.key === "ArrowUp" ? step : 0))) })); } }}>
            <defs>
              <linearGradient id="prepared-clay" x2="1" y2="0"><stop stopColor={material.dark}/><stop offset=".18" stopColor={material.light}/><stop offset=".52" stopColor={material.base}/><stop offset=".84" stopColor={material.light}/><stop offset="1" stopColor={material.dark}/></linearGradient>
              <pattern id="soil-grain" width="13" height="17" patternUnits="userSpaceOnUse"><circle cx="2" cy="4" r=".55" fill="#56432d" opacity=".18"/><circle cx="9" cy="11" r=".7" fill="#f4ddb0" opacity=".19"/><path d="M4 15l2-1" stroke="#614b31" strokeOpacity=".14"/></pattern>
              <pattern id="fine-grass" width="5" height="8" patternUnits="userSpaceOnUse"><path d="M1 8l1-3m1 3 1-4" stroke={material.grass} strokeWidth=".75" opacity=".7"/></pattern>
              <filter id="soft-treatment" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="4"/></filter>
            </defs>
            <g transform="translate(220 0) rotate(90)">
            <g transform={`translate(110 450) scale(${zoom}) translate(-110 ${-(zoom > 1 ? 60 + focusMetres * PITCH.scale : 450)})`}>
            <rect width="900" height="220" rx="6" className="map-background" />
            <rect x="48" y="43" width="804" height="134" rx="12" className="pitch-surround" />
            <rect x="60" y="58" width="780" height="104" rx="2" fill="url(#prepared-clay)" className="map-strip" />
            <rect x="60" y="58" width="780" height="104" fill="url(#soil-grain)" opacity=".8" pointerEvents="none" />
            <rect x="60" y="58" width="780" height="104" fill="url(#fine-grass)" opacity={profile.grass * 0.42} pointerEvents="none" />
            <rect x={60 + 5 * PITCH.scale} y="59" width={3 * PITCH.scale} height="102" className="landing-guide" />
            <rect x={60 + 12.12 * PITCH.scale} y="59" width={3 * PITCH.scale} height="102" className="landing-guide" />
            <path d="M64 64v92M836 64v92" stroke="#80603d" strokeOpacity=".25" strokeWidth="3" />
            <path d="M76 68v84M824 68v84" className="map-crease" />
            <path d="M76 68h-9v12m9 72h-9v-12M824 68h9v12m-9 72h9v-12" className="crease-returns" />
            <path d="M61 101h10m-10 18h10m758-18h10m-10 18h10" className="map-stumps" />
            {profile.unevenness > .45 && profile.moisture < .3 && Array.from({length: 7}, (_, i) => <path key={i} d={`M${100 + i * 103} ${76 + i % 3 * 22}l10 3l-4 6`} className="surface-crack" />)}
            {[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20].map((metres) => {
              const left = 60 + metres * PITCH.scale;
              return <path key={metres} d={`M${left} 166v5 M${900 - left} 49v5`} className="pitch-ruler-tick" />;
            })}
            {profile.patches?.map((patch, index) => {
              const x = 450 + patch.x_m * PITCH.scale;
              const y = 110 - patch.y_m * PITCH.scale;
              const tool = Object.entries(TOOLS).find(([, value]) => value.values.abrasiveness === patch.abrasiveness && value.values.unevenness === patch.unevenness)?.[1];
              return <ellipse key={index} cx={x} cy={y} rx={Math.max(3, patch.radius_m * PITCH.scale)} ry={Math.max(4, patch.half_width_m * PITCH.scale)} fill={tool?.color ?? "#9c7048"} className={`map-patch treatment-${tool ? "known" : "custom"}`} />;
            })}
            <ellipse cx={450 + mapCursor.x_m * PITCH.scale} cy={110 - mapCursor.y_m * PITCH.scale} rx={radius * PITCH.scale} ry={(brushShape === "round" ? radius : halfWidth) * PITCH.scale} className={`map-cursor brush-${brushShape}`} />
            </g>
            </g>
            <g transform={`translate(110 450) scale(${zoom}) translate(-110 ${-(zoom > 1 ? 60 + focusMetres * PITCH.scale : 450)})`}>
            {showEndA && <text x="110" y="20" textAnchor="middle" className="vertical-end-label">{ends[0].toUpperCase()} (A) · STUMPS</text>}
            {showEndB && <text x="110" y="890" textAnchor="middle" className="vertical-end-label">{ends[1].toUpperCase()} (B) · STUMPS</text>}
            {([ ["Pace", [["Yorker", 1.25], ["Full", 3.5], ["Good", 6], ["Back of length", 8], ["Short", 10], ["Bouncer", 12]]], ["Spin", [["Yorker", 1.5], ["Full", 3], ["Good", 4.3], ["Back of length", 5.4], ["Short", 6.8], ["Bouncer", 8.5]]] ] as const).flatMap(([kind, bands], styleIndex) => (["A", "B"] as const).flatMap((end) => bands.map(([name, metres]) => {
              const y = end === "A" ? 60 + metres * PITCH.scale : 840 - metres * PITCH.scale;
              const left = styleIndex === 0;
              const labelY = y + (end === "A" ? -12 : 12);
              if (end === "A" ? !showEndA : !showEndB) return null;
              return <g key={`${end}-${kind}-${name}`} className={`length-marker length-${styleIndex}`}><line x1={left ? 48 : 172} x2={left ? 60 : 160} y1={y} y2={labelY}/><text x={left ? 44 : 176} y={labelY + 3} textAnchor={left ? "end" : "start"}>{`${end} ${kind} ${name} · ${metres} m`}</text></g>;
            }))) }
            </g>
          </svg>
          <div className="map-view-controls" aria-label="Pitch map view controls">
            <label>Zoom <output>{zoom.toFixed(1)}×</output><input aria-label="Pitch zoom" type="range" min="1" max="2" step="0.1" value={zoom} onChange={(event) => setZoom(Number(event.target.value))} /></label>
            {zoom > 1 && <><label>Pan along pitch <output>{focusMetres.toFixed(1)} m from {ends[0]}</output><input aria-label={`Pan along pitch from ${ends[0]}`} type="range" min="0" max="20.12" step="0.1" value={focusMetres} onChange={(event) => setFocusMetres(Number(event.target.value))} /></label><button type="button" onClick={() => setFocusMetres(10.06)}>Center view</button></>}
            <label><input type="checkbox" checked={showEndA} onChange={(event) => setShowEndA(event.target.checked)} /> {ends[0]} (A) labels</label>
            <label><input type="checkbox" checked={showEndB} onChange={(event) => setShowEndB(event.target.checked)} /> {ends[1]} (B) labels</label>
          </div>
          <section className="brush-panel" aria-labelledby="brush-controls-title"><div className="brush-panel-heading"><span className="control-step">2</span><div><h3 id="brush-controls-title">Set your brush</h3><p>Fine-tune the area and strength of each mark.</p></div></div><div className="brush-controls" aria-label="Brush controls">
            <div className="brush-shapes" role="group" aria-label="Brush shape"><button type="button" aria-pressed={brushShape === "round"} onClick={() => setBrushShape("round")}>Round</button><button type="button" aria-pressed={brushShape === "oval"} onClick={() => setBrushShape("oval")}>Oval</button></div>
            <label>Brush size <output>{(radius * 2).toFixed(1)} m{brushShape === "oval" ? ` long · ${(halfWidth * 2).toFixed(1)} m wide` : " diameter"}</output><input aria-label="Brush size" type="range" min="0.35" max="3.5" step="0.05" value={radius} onChange={(event) => setRadius(Number(event.target.value))} /></label>
            {brushShape === "oval" && <label>Across-strip width <output>{(halfWidth * 2).toFixed(1)} m</output><input aria-label="Across-strip width" type="range" min="0.2" max="1.32" step="0.02" value={halfWidth} onChange={(event) => setHalfWidth(Number(event.target.value))} /></label>}
            <label>Impact <output>{Math.round(impact * 100)}%</output><input aria-label="Brush impact" type="range" min="0.1" max="1" step="0.05" value={impact} onChange={(event) => setImpact(Number(event.target.value))} /></label>
          </div></section>
          <p className="map-note">The full 20.12 m pitch is shown vertically. Labels mark the engine’s pace and spin length targets from both ends; use them to place local surface treatments precisely. Stamps stay fixed to the ground when ends change.</p>
        </div>
        <div className="workshop-controls">
          <h3>Groundstaff sequence</h3>
          <div className="prep-tools">
            <button type="button" onClick={water}><strong>◉ Water the wicket</strong><span>Adds surface moisture and supports a little grass growth.</span></button>
            <button type="button" onClick={dryInSun}><strong>☀ Dry in sunlight</strong><span>Dries the surface and grass gradually between preparation steps.</span></button>
            <button type="button" onClick={roll}><strong>▰ Roll the strip</strong><span>Compacts the surface for firmer carry and more even bounce.</span></button>
            <button type="button" onClick={mow}><strong>⌁ Mow the grass</strong><span>Reduces the live grass cover across the wicket.</span></button>
            <button type="button" onClick={scarify}><strong>⟋ Scarify the surface</strong><span>Opens the top layer, increasing roughness and unevenness.</span></button>
          </div>
          <h3>Pitch material</h3>
          <label className="recipe-select">Choose soil and grass mix <select value={recipe} onChange={(event) => { const name = event.target.value as RecipeName | ""; setRecipe(name); if (name) onProfileChange({ ...profile, name, ...RECIPES[name] }); }}><option value="">Keep selected pitch preset</option>{Object.keys(RECIPES).map((name) => <option key={name}>{name}</option>)}</select></label>
          <p className="recipe-caveat">Apply groundstaff actions in sequence, then paint local areas on the wicket map.</p>
          <h3>Match weather</h3>
          <div className="weather-presets" role="group" aria-label="Weather presets">
            <button type="button" onClick={() => onWeatherChange({ ...weather, temperature_c: 24, cloud_cover: 0.1, humidity: 0.35, wind_speed_ms: 2, dew: 0.05 })}>Warm &amp; still</button>
            <button type="button" onClick={() => onWeatherChange({ ...weather, temperature_c: 17, cloud_cover: 0.85, humidity: 0.82, wind_speed_ms: 5, dew: 0.25 })}>Overcast</button>
            <button type="button" onClick={() => onWeatherChange({ ...weather, temperature_c: 34, cloud_cover: 0.05, humidity: 0.25, wind_speed_ms: 3, dew: 0.02 })}>Hot &amp; dry</button>
            <button type="button" onClick={() => onWeatherChange({ ...weather, temperature_c: 21, cloud_cover: 0.2, humidity: 0.68, wind_speed_ms: 1.5, dew: 0.82 })}>Dewy evening</button>
          </div>
          <details className="fine-tune"><summary>Fine-tune weather conditions</summary><div className="profile-controls weather-controls">
            <label>Air temperature <output>{weather.temperature_c}°C</output><input aria-label="Air temperature" type="range" min="5" max="42" step="1" value={weather.temperature_c} onChange={(event) => onWeatherChange({ ...weather, temperature_c: Number(event.target.value) })} /></label>
            <label>Air pressure <output>{Math.round(weather.pressure_hpa)} hPa</output><input aria-label="Air pressure" type="range" min="970" max="1040" step="1" value={weather.pressure_hpa} onChange={(event) => onWeatherChange({ ...weather, pressure_hpa: Number(event.target.value) })} /></label>
            <label>Cloud cover <output>{Math.round(weather.cloud_cover * 100)}%</output><input aria-label="Cloud cover" type="range" min="0" max="1" step="0.01" value={weather.cloud_cover} onChange={(event) => onWeatherChange({ ...weather, cloud_cover: Number(event.target.value) })} /></label>
            <label>Humidity <output>{Math.round(weather.humidity * 100)}%</output><input aria-label="Humidity" type="range" min="0" max="1" step="0.01" value={weather.humidity} onChange={(event) => onWeatherChange({ ...weather, humidity: Number(event.target.value) })} /></label>
            <label>Wind speed <output>{weather.wind_speed_ms.toFixed(1)} m/s</output><input aria-label="Wind speed" type="range" min="0" max="18" step="0.5" value={weather.wind_speed_ms} onChange={(event) => onWeatherChange({ ...weather, wind_speed_ms: Number(event.target.value) })} /></label>
            <label>Wind direction <output>{Math.round(weather.wind_toward_deg)}° ground frame</output><input aria-label="Wind direction" type="range" min="0" max="359" step="1" value={weather.wind_toward_deg} onChange={(event) => onWeatherChange({ ...weather, wind_toward_deg: Number(event.target.value) })} /></label>
            <label>Evening dew <output>{Math.round(weather.dew * 100)}%</output><input aria-label="Evening dew" type="range" min="0" max="1" step="0.01" value={weather.dew} onChange={(event) => onWeatherChange({ ...weather, dew: Number(event.target.value) })} /></label>
          </div></details>
          <p className="impact-note"><strong>Match impact:</strong> local friction changes spin and cutters; grass and moisture affect seam response; hardness and moisture change bounce; wear and roughness build as deliveries land. Wind and air density affect flight, while dew affects ball and outfield wetness.</p>
        </div>
      </div>
    </section>
  );
}
