import type { DeliveryEvent, MatchView, PitchProfile } from "@cricket-sim/engine";
import { pitchMaterial } from "@/game/pitch-material";

function profileColor(pitch: PitchProfile): string {
  return pitchMaterial(pitch).base;
}

function movementText(deliveries: readonly DeliveryEvent[]): string {
  const sample = deliveries.slice(-12).filter((item) => item.record.flight.pitched_at !== null);
  if (sample.length === 0) return "No bounce readings yet";
  const cm = sample.reduce((sum, item) => sum + Math.abs(item.record.flight.pitch_movement), 0) / sample.length * 100;
  return `${cm.toFixed(1)} cm avg. off-pitch movement · last ${sample.length} balls`;
}

export function PitchConditionCard({ view, deliveries }: { view: MatchView; deliveries: readonly DeliveryEvent[] }) {
  const { pitch, weather } = view.venue;
  const marks = deliveries.slice(-18).flatMap((item) => {
    const length = item.record.flight.pitched_at;
    if (length === null) return [];
    const fromA = item.record.striker_end === "A" ? length : 20.12 - length;
    return [{ y: 12 + (20.12 - Math.max(0, Math.min(20.12, fromA))) / 20.12 * 166, title: `${item.record.over + 1}.${item.record.ball}: pitch movement ${Math.abs(item.record.flight.pitch_movement * 100).toFixed(1)} cm` }];
  });
  const color = profileColor(pitch);
  const readings = [
    ["Carry", pitch.hardness],
    ["Grass", pitch.grass],
    ["Moisture", pitch.moisture],
    ["Grip", pitch.abrasiveness],
    ["Wear tendency", pitch.wear_rate],
  ] as const;
  return (
    <section className="pitch-condition-card" aria-label="Live pitch and weather conditions">
      <div className="pitch-condition-header">
        <div><p className="eyebrow">SURFACE REPORT</p><h2>{pitch.name}</h2><p>{movementText(deliveries)}</p></div>
        <span className="condition-live">LIVE MATCH</span>
      </div>
      <div className="pitch-condition-body">
        <div className="live-pitch-figure" role="img" aria-label={`Prepared pitch, ${pitch.name}, with recent ball pitching marks`}>
          <div className="live-pitch-grass" />
          <div className="live-pitch-strip" style={{ backgroundColor: color }}>
            {pitch.unevenness > 0.45 && pitch.moisture < 0.3 && <div className="live-pitch-cracks" />}
            {pitch.patches.map((patch, index) => { const width = Math.min(100, patch.half_width_m / 1.32 * 100); return <span key={index} className="live-pitch-treatment" style={{ top: `${(10.06 - patch.x_m) / 20.12 * 100}%`, height: `${Math.max(3, patch.radius_m / 20.12 * 200)}%`, left: `${50 - (patch.y_m / 2.64) * 100 - width / 2}%`, width: `${width}%` }} />; })}
            {marks.map((mark, index) => <i key={index} title={mark.title} style={{ top: `${mark.y / 190 * 100}%` }} />)}
            <span className="live-crease live-crease-top" /><span className="live-crease live-crease-bottom" />
          </div>
          <div className="live-pitch-grass" />
          <div className="live-pitch-ends"><span>{view.venue.ends[1].toUpperCase()}</span><span>{view.venue.ends[0].toUpperCase()}</span></div>
        </div>
        <div className="pitch-readings">
          <div className="pitch-condition-bars">{readings.map(([label, value]) => <div className="condition-row" key={label}><span>{label}</span><span className="condition-track"><i style={{ width: `${value * 100}%` }} /></span><output>{Math.round(value * 100)}</output></div>)}</div>
          <div className="weather-readout"><strong>Weather</strong><span>{weather.temperature_c}°C · {Math.round(weather.cloud_cover * 100)}% cloud</span><span>{Math.round(weather.humidity * 100)}% humidity · {weather.wind_speed_ms.toFixed(1)} m/s wind</span><span>{Math.round(weather.dew * 100)}% dew setting</span></div>
        </div>
      </div>
      <p className="pitch-condition-note">Strip values are the prepared surface sent to the physics model. Marks show where recent deliveries landed; the movement reading comes from the engine’s delivery records.</p>
    </section>
  );
}
