//! WebAssembly bindings for [`cts_engine::session`].
//!
//! A deliberately thin layer: every method takes and returns plain JS objects
//! whose shapes are the engine's TypeScript types (generated with ts-rs into
//! `packages/engine/src/generated`). Errors are thrown as typed objects —
//! `CommandError` or `SessionError` — never strings, so callers can switch on
//! their `type`.

use cts_engine::delivery::DeliveryIntent;
use cts_engine::math::Vec2;
use cts_engine::session::{
    Command, FieldSpot, MatchConfig, MatchSession, Perspective, SavedMatch, SessionError,
    API_VERSION,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

fn to_js<T: Serialize>(value: &T) -> JsValue {
    // json_compatible: plain objects instead of Maps, numbers instead of BigInts.
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .expect("engine types serialise to JS")
}

/// Parse a JS value, reporting shape errors as an `invalid_input` error object.
fn from_js<T: DeserializeOwned>(value: JsValue, what: &str) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value).map_err(|e| {
        to_js(&InvalidInput {
            r#type: "invalid_input",
            what: what.to_string(),
            reason: e.to_string(),
        })
    })
}

#[derive(Serialize)]
struct InvalidInput {
    r#type: &'static str,
    what: String,
    reason: String,
}

fn session_error(e: SessionError) -> JsValue {
    to_js(&e)
}

/// Version of the session API (bumped on breaking changes).
#[wasm_bindgen(js_name = apiVersion)]
pub fn api_version() -> u32 {
    API_VERSION
}

/// Engine crate version.
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    cts_engine::ENGINE_VERSION.to_string()
}

/// Identifies the simulation model; saves only replay under the same fingerprint.
#[wasm_bindgen(js_name = modelFingerprint)]
pub fn model_fingerprint() -> String {
    cts_engine::model_fingerprint()
}

/// Bundled squads, grounds and pitch presets (`Catalog`).
#[wasm_bindgen]
pub fn catalog() -> JsValue {
    to_js(&cts_engine::content::catalog())
}

/// A match in progress. See `cts_engine::session::MatchSession`.
#[wasm_bindgen]
pub struct Session {
    inner: MatchSession,
}

#[wasm_bindgen]
impl Session {
    /// Start a match from a `MatchConfig`. Throws `SessionError`.
    #[wasm_bindgen(constructor)]
    pub fn new(config: JsValue) -> Result<Session, JsValue> {
        let config: MatchConfig = from_js(config, "MatchConfig")?;
        MatchSession::new(config)
            .map(|inner| Session { inner })
            .map_err(session_error)
    }

    /// Resume from a `SavedMatch`. Throws `SessionError`.
    pub fn load(saved: JsValue) -> Result<Session, JsValue> {
        let saved: SavedMatch = from_js(saved, "SavedMatch")?;
        MatchSession::load(saved)
            .map(|inner| Session { inner })
            .map_err(session_error)
    }

    /// `Decision[]` awaited from human-controlled sides.
    pub fn pending(&self) -> JsValue {
        to_js(&self.inner.pending())
    }

    /// Answer a decision with a `Command`. Throws `CommandError`.
    pub fn submit(&mut self, command: JsValue) -> Result<(), JsValue> {
        let command: Command = from_js(command, "Command")?;
        self.inner.submit(command).map_err(|e| to_js(&e))
    }

    /// Make the automatic decisions and bowl at most one ball. Returns a `Step`.
    pub fn step(&mut self) -> JsValue {
        to_js(&self.inner.step())
    }

    /// Step until human input is needed, the match ends, or `max_deliveries` balls. Returns a `Step`.
    pub fn run(&mut self, max_deliveries: u32) -> JsValue {
        to_js(&self.inner.run(max_deliveries))
    }

    /// `MatchView` for a `Perspective`.
    pub fn view(&self, perspective: JsValue) -> Result<JsValue, JsValue> {
        let p: Perspective = from_js(perspective, "Perspective")?;
        Ok(to_js(&self.inner.view(p)))
    }

    /// The bowling side's `DeliveryIntent` as they imagine it, bowled with no
    /// error: a `DeliveryPreview`. Pure. Throws `CommandError`.
    #[wasm_bindgen(js_name = previewDelivery)]
    pub fn preview_delivery(&self, team: usize, intent: JsValue) -> Result<JsValue, JsValue> {
        let intent: DeliveryIntent = from_js(intent, "DeliveryIntent")?;
        self.inner
            .preview_delivery(team, &intent)
            .map(|p| to_js(&p))
            .map_err(|e| to_js(&e))
    }

    /// Resolve a `FieldSetting` for the current batter: `FieldPreview`, or `null` between innings.
    #[wasm_bindgen(js_name = previewField)]
    pub fn preview_field(&self, field: JsValue) -> Result<JsValue, JsValue> {
        let field = from_js(field, "FieldSetting")?;
        Ok(to_js(&self.inner.preview_field(&field)))
    }

    /// The field an AI bowling side will set for the next ball: `FieldSetting`,
    /// or `null` when no AI ball is next. Pure.
    #[wasm_bindgen(js_name = autoField)]
    pub fn auto_field(&self) -> JsValue {
        to_js(&self.inner.auto_field())
    }

    /// Ground-frame point → batter-frame `FieldSpot` (or `null`).
    #[wasm_bindgen(js_name = fieldSpot)]
    pub fn field_spot(&self, x: f64, y: f64) -> JsValue {
        to_js(&self.inner.field_spot(Vec2::new(x, y)))
    }

    /// Batter-frame `FieldSpot` → ground-frame `Vec2` (or `null`).
    #[wasm_bindgen(js_name = spotToGround)]
    pub fn spot_to_ground(&self, spot: JsValue) -> Result<JsValue, JsValue> {
        let spot: FieldSpot = from_js(spot, "FieldSpot")?;
        Ok(to_js(&self.inner.spot_to_ground(spot)))
    }

    /// `SavedMatch`: config + accepted commands + state hash.
    pub fn save(&self) -> JsValue {
        to_js(&self.inner.save())
    }

    #[wasm_bindgen(js_name = stateHash)]
    pub fn state_hash(&self) -> String {
        self.inner.state_hash()
    }

    #[wasm_bindgen(js_name = isComplete)]
    pub fn is_complete(&self) -> bool {
        self.inner.is_complete()
    }
}
