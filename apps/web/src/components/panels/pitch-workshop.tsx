"use client";

import { useState, type MouseEvent } from "react";
import type { PitchPatch, PitchProfile, Weather } from "@cricket-sim/engine";
import { pitchMaterial } from "@/game/pitch-material";

type Props = {
  profile: PitchProfile;
  weather: Weather;
  onProfileChange(profile: PitchProfile): void;
  onWeatherChange(weather: Weather): void;
};

const TOOLS = {
  rough: { label: "Rough / grip", color: "#9c7048", values: { hardness: 0.38, grass: 0.02, moisture: 0.02, abrasiveness: 0.95, unevenness: 0.72 } },
  firm: { label: "Firm / true", color: "#c9ae6c", values: { hardness: 0.96, grass: 0.12, moisture: 0.04, abrasiveness: 0.2, unevenness: 0.04 } },
  damp: { label: "Damp patch", color: "#64899a", values: { hardness: 0.32, grass: 0.22, moisture: 0.88, abrasiveness: 0.16, unevenness: 0.2 } },
  cracked: { label: "Cracked / uneven", color: "#906348", values: { hardness: 0.56, grass: 0.01, moisture: 0.01, abrasiveness: 0.74, unevenness: 0.98 } },
} as const;

type Tool = keyof typeof TOOLS;

const RECIPES = {
  "Red-soil mix": { hardness: 0.68, grass: 0.12, moisture: 0.08, abrasiveness: 0.43, unevenness: 0.22, wear_rate: 0.56 },
  "Black-clay mix": { hardness: 0.48, grass: 0.08, moisture: 0.18, abrasiveness: 0.48, unevenness: 0.17, wear_rate: 0.4 },
  "English clay loam": { hardness: 0.58, grass: 0.62, moisture: 0.34, abrasiveness: 0.2, unevenness: 0.12, wear_rate: 0.35 },
  "South African hard loam": { hardness: 0.88, grass: 0.2, moisture: 0.1, abrasiveness: 0.23, unevenness: 0.12, wear_rate: 0.28 },
  "Australian compacted loam": { hardness: 0.94, grass: 0.25, moisture: 0.08, abrasiveness: 0.2, unevenness: 0.1, wear_rate: 0.25 },
  "Red / black blend": { hardness: 0.63, grass: 0.16, moisture: 0.12, abrasiveness: 0.44, unevenness: 0.2, wear_rate: 0.44 },
} as const;
type RecipeName = keyof typeof RECIPES;

function patchPoint(event: MouseEvent<SVGSVGElement>) {
  const bounds = event.currentTarget.getBoundingClientRect();
  const px = ((event.clientX - bounds.left) / bounds.width) * 180;
  const py = ((event.clientY - bounds.top) / bounds.height) * 420;
  if (px < 64 || px > 116 || py < 10 || py > 410) return null;
  return {
    x_m: Math.max(-10.06, Math.min(10.06, 10.06 - ((py - 10) / 400) * 20.12)),
    y_m: Math.max(-1.32, Math.min(1.32, (90 - px) / 19.7)),
  };
}

export function PitchWorkshop({ profile, weather, onProfileChange, onWeatherChange }: Props) {
  const material = pitchMaterial(profile);
  const [tool, setTool] = useState<Tool>("rough");
  const [radius, setRadius] = useState(1.5);
  const [halfWidth, setHalfWidth] = useState(0.9);
  const [recipe, setRecipe] = useState<RecipeName | "">("");
  // Centre the first local treatment on a common good-length landing zone.
  const [mapCursor, setMapCursor] = useState({ x_m: -4.5, y_m: 0 });
  function setProfile<K extends keyof PitchProfile>(key: K, value: PitchProfile[K]) {
    onProfileChange({ ...profile, [key]: value });
  }
  function stamp(event: MouseEvent<SVGSVGElement>, tool: Tool) {
    const point = patchPoint(event);
    if (!point) return;
    setMapCursor(point);
    stampAt(point.x_m, point.y_m, tool);
  }
  function stampAt(x_m: number, y_m: number, selectedTool: Tool) {
    const patch: PitchPatch = { x_m, y_m, radius_m: radius, half_width_m: halfWidth, ...TOOLS[selectedTool].values };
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

  return (
    <section className="pitch-workshop" aria-labelledby="pitch-workshop-title">
      <div className="workshop-heading">
        <div><p className="eyebrow">GROUNDSTAFF / MATCH PREPARATION</p><h2 id="pitch-workshop-title">Prepare the surface</h2><p>Every tool changes the pitch profile sent to the match engine. Painted patches alter bounce, friction, seam response, and turn where the ball lands.</p></div>
        <span className="workshop-badge">ENGINE-LINKED</span>
      </div>
      <div className="workshop-layout">
        <div className="pitch-map-column">
          <div className="map-toolbar" role="group" aria-label="Surface treatments">
            {(Object.entries(TOOLS) as [Tool, (typeof TOOLS)[Tool]][]).map(([key, config]) => (
              <button key={key} type="button" className={`paint-tool ${tool === key ? "selected" : ""}`} onClick={() => setTool(key)} data-color={config.color} aria-pressed={tool === key}>
                <span style={{ background: config.color }} />{config.label}
              </button>
            ))}
          </div>
          <svg className="pitch-workshop-map" viewBox="0 0 180 420" role="application" tabIndex={0} aria-label={`Real-scale top-down pitch. Click to treat a surface area with ${TOOLS[tool].label.toLowerCase()}. Use arrow keys to move and Enter to apply.`} onClick={(event) => stamp(event, tool)} onKeyDown={(event) => { const step = event.shiftKey ? 1 : 0.25; if (event.key === "Enter") { event.preventDefault(); stampAt(mapCursor.x_m, mapCursor.y_m, tool); } else if (event.key.startsWith("Arrow")) { event.preventDefault(); setMapCursor((current) => ({ x_m: Math.max(-9.5, Math.min(9.5, current.x_m + (event.key === "ArrowDown" ? -step : event.key === "ArrowUp" ? step : 0))), y_m: Math.max(-1.25, Math.min(1.25, current.y_m + (event.key === "ArrowLeft" ? step : event.key === "ArrowRight" ? -step : 0))) })); } }}>
            <defs>
              <linearGradient id="prepared-clay" x2="1" y2="0"><stop stopColor={material.dark}/><stop offset=".18" stopColor={material.light}/><stop offset=".52" stopColor={material.base}/><stop offset=".84" stopColor={material.light}/><stop offset="1" stopColor={material.dark}/></linearGradient>
              <pattern id="soil-grain" width="13" height="17" patternUnits="userSpaceOnUse"><circle cx="2" cy="4" r=".55" fill="#56432d" opacity=".18"/><circle cx="9" cy="11" r=".7" fill="#f4ddb0" opacity=".19"/><path d="M4 15l2-1" stroke="#614b31" strokeOpacity=".14"/></pattern>
              <pattern id="fine-grass" width="5" height="8" patternUnits="userSpaceOnUse"><path d="M1 8l1-3m1 3 1-4" stroke={material.grass} strokeWidth=".75" opacity=".7"/></pattern>
            </defs>
            <rect width="180" height="420" rx="6" className="map-background" />
            <rect x="54" y="7" width="72" height="406" rx="4" className="pitch-surround" />
            <rect x="64" y="10" width="52" height="400" rx="1" fill="url(#prepared-clay)" className="map-strip" />
            <rect x="64" y="10" width="52" height="400" fill="url(#soil-grain)" opacity=".8" pointerEvents="none" />
            <rect x="64" y="10" width="52" height="400" fill="url(#fine-grass)" opacity={profile.grass * 0.42} pointerEvents="none" />
            <rect x="64" y="250" width="52" height="60" className="landing-guide" />
            <text x="90" y="246" textAnchor="middle" className="landing-guide-label">COMMON GOOD-LENGTH ZONE · 5–8 M</text>
            <path d="M66 22h48M66 398h48" stroke="#80603d" strokeOpacity=".25" strokeWidth="2" />
            <path d="M67 36h46M67 384h46" className="map-crease" />
            <path d="M67 36v-10h8m-8 358v10h8M113 36v-10h-8m8 358v10h-8" className="crease-returns" />
            <path d="M86 11h12m-12 398h12" className="map-stumps" />
            {profile.unevenness > .45 && profile.moisture < .3 && Array.from({length: 7}, (_, i) => <path key={i} d={`M${69 + (i * 7) % 39} ${52 + i * 43}l${(i % 2 ? -1 : 1) * (2 + i % 3)} 5l${i % 2 ? 2 : -2} 4`} className="surface-crack" />)}
            {profile.patches?.map((patch, index) => {
              const x = 90 - patch.y_m * 19.7;
              const y = 10 + ((10.06 - patch.x_m) / 20.12) * 400;
              const tool = Object.entries(TOOLS).find(([, value]) => value.values.abrasiveness === patch.abrasiveness && value.values.unevenness === patch.unevenness)?.[1];
              return <ellipse key={index} cx={x} cy={y} rx={Math.max(3, patch.half_width_m * 19.7)} ry={Math.max(4, patch.radius_m * 20)} fill={tool?.color ?? "#9c7048"} className={`map-patch treatment-${tool ? "known" : "custom"}`} />;
            })}
            <ellipse cx={90 - mapCursor.y_m * 19.7} cy={10 + ((10.06 - mapCursor.x_m) / 20.12) * 400} rx={halfWidth * 19.7} ry={radius * 20} className="map-cursor" />
            <text x="90" y="8" textAnchor="middle" className="map-end-label">END B · 2.64 M WIDE</text><text x="90" y="419" textAnchor="middle" className="map-end-label">END A</text>
          </svg>
          <div className="map-actions"><button type="button" onClick={() => setProfile("patches", [])}>Remove local treatments</button><label>Treatment length <select value={radius} onChange={(event) => setRadius(Number(event.target.value))}><option value="0.8">1.6 m</option><option value="1.5">3 m</option><option value="2.5">5 m</option></select></label><label>Across-strip width <select value={halfWidth} onChange={(event) => setHalfWidth(Number(event.target.value))}><option value="0.22">Narrow lane</option><option value="0.55">Bowler marks</option><option value="1.32">Full strip</option></select></label></div>
          <p className="map-note">Selected centre: {(10.06 + mapCursor.x_m).toFixed(1)} m from End A stumps. Local treatments affect balls landing in their area; good-length deliveries usually land 5–8 m from the striker. The strip is drawn at its real 20.12 m × 2.64 m proportions and stays fixed when ends change.</p>
        </div>
        <div className="workshop-controls">
          <h3>Preparation tools</h3>
          <div className="prep-tools">
            <button type="button" onClick={roll}><strong>▰ Roll the strip</strong><span>Compacts the full prepared wicket: firmer carry, less variable bounce, and a drier surface.</span></button>
            <button type="button" onClick={water}><strong>◉ Water</strong><span>Raises surface moisture and slightly supports grass cover.</span></button>
            <button type="button" onClick={mow}><strong>⌁ Mow</strong><span>Reduces live grass, changing the seam response.</span></button>
          </div>
          <h3>Base profile</h3>
          <label className="recipe-select">Starting material recipe <select value={recipe} onChange={(event) => { const name = event.target.value as RecipeName | ""; setRecipe(name); if (name) onProfileChange({ ...profile, name, ...RECIPES[name] }); }}><option value="">Keep selected pitch preset</option>{Object.keys(RECIPES).map((name) => <option key={name}>{name}</option>)}</select></label>
          <p className="recipe-caveat">These are editable gameplay starting profiles, not fixed claims about every ground in a country.</p>
          <div className="profile-controls">
            {([ ["hardness", "Hardness / carry"], ["grass", "Grass / seam"], ["moisture", "Moisture"], ["abrasiveness", "Abrasiveness / grip"], ["unevenness", "Uneven bounce"], ["wear_rate", "Wear rate"] ] as const).map(([key, label]) => (
              <label key={key}>{label}<output>{profile[key].toFixed(2)}</output><input aria-label={label} type="range" min="0" max="1" step="0.01" value={profile[key]} onChange={(event) => setProfile(key, Number(event.target.value))} /></label>
            ))}
          </div>
          <h3>Match weather</h3>
          <div className="profile-controls weather-controls">
            <label>Air temperature <output>{weather.temperature_c}°C</output><input aria-label="Air temperature" type="range" min="5" max="42" step="1" value={weather.temperature_c} onChange={(event) => onWeatherChange({ ...weather, temperature_c: Number(event.target.value) })} /></label>
            <label>Air pressure <output>{Math.round(weather.pressure_hpa)} hPa</output><input aria-label="Air pressure" type="range" min="970" max="1040" step="1" value={weather.pressure_hpa} onChange={(event) => onWeatherChange({ ...weather, pressure_hpa: Number(event.target.value) })} /></label>
            <label>Cloud cover <output>{Math.round(weather.cloud_cover * 100)}%</output><input aria-label="Cloud cover" type="range" min="0" max="1" step="0.01" value={weather.cloud_cover} onChange={(event) => onWeatherChange({ ...weather, cloud_cover: Number(event.target.value) })} /></label>
            <label>Humidity <output>{Math.round(weather.humidity * 100)}%</output><input aria-label="Humidity" type="range" min="0" max="1" step="0.01" value={weather.humidity} onChange={(event) => onWeatherChange({ ...weather, humidity: Number(event.target.value) })} /></label>
            <label>Wind speed <output>{weather.wind_speed_ms.toFixed(1)} m/s</output><input aria-label="Wind speed" type="range" min="0" max="18" step="0.5" value={weather.wind_speed_ms} onChange={(event) => onWeatherChange({ ...weather, wind_speed_ms: Number(event.target.value) })} /></label>
            <label>Wind direction <output>{Math.round(weather.wind_toward_deg)}° ground frame</output><input aria-label="Wind direction" type="range" min="0" max="359" step="1" value={weather.wind_toward_deg} onChange={(event) => onWeatherChange({ ...weather, wind_toward_deg: Number(event.target.value) })} /></label>
            <label>Evening dew <output>{Math.round(weather.dew * 100)}%</output><input aria-label="Evening dew" type="range" min="0" max="1" step="0.01" value={weather.dew} onChange={(event) => onWeatherChange({ ...weather, dew: Number(event.target.value) })} /></label>
          </div>
          <p className="impact-note"><strong>Match impact:</strong> local friction changes spin and cutters; grass and moisture affect seam response; hardness and moisture change bounce; wear and roughness build as deliveries land. Wind and air density affect flight, while dew affects ball and outfield wetness.</p>
        </div>
      </div>
    </section>
  );
}
