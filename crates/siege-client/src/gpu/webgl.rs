//! The page's bridge to render-engine's WebGL 2 `WorldMirror` (`web/webgl.js`). The mirror owns
//! the scene; the page paints the UI items over it in frame pixels.

use crate::ui::Item;
use render_engine::{
    particles::{ColorBlend, Emitter, InitModifier, Orient, ParticleBlend, ShapeDimension, Value},
    renderer::ViewSettings,
    scene::Scene,
    world::World,
};
use serde_json::{Value as Json, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "./webgl.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    pub async fn start(canvas: JsValue) -> Result<JsValue, JsValue>;
    fn add_emitter(description: &str) -> u32;
    pub fn puff(side: u32, pixels: &[u8]);
    pub fn burst(id: u32, count: u32, transform: &[f32]);
    pub fn is_warming_up() -> bool;
    pub fn hurry();
    pub fn is_software() -> bool;
    #[wasm_bindgen(catch)]
    fn draw(
        commands: &str,
        data: &[u8],
        ui: &[f32],
        width: u32,
        height: u32,
        steps: u32,
        dt: f32,
    ) -> Result<(), JsValue>;
}

pub fn error(reason: JsValue) -> String {
    format!("WebGL 2: {}", js_sys::Error::from(reason).to_string())
}

fn mapped<T>(value: Value<T>, encode: impl Fn(T) -> Json) -> Json {
    match value {
        Value::Const(v) => encode(v),
        Value::Uniform { min, max } => json!({"min": encode(min), "max": encode(max)}),
    }
}

/// Describes a burst-only emitter to three-lighting's `ParticleEmitter`.
pub fn emitter(e: &Emitter, soft: bool) -> u32 {
    let scalar = |value| mapped(value, |v: f32| json!(v));
    let vector = |value| mapped(value, |v: render_engine::glam::Vec3| json!(v.to_array()));
    let init: Vec<_> = e
        .init
        .iter()
        .map(|&modifier| match modifier {
            InitModifier::PositionSphere { center, radius, dimension } => {
                let dimension = if dimension == ShapeDimension::Volume { "volume" } else { "surface" };
                json!({"kind": "positionSphere", "center": center.to_array(), "radius": radius, "dimension": dimension})
            }
            InitModifier::VelocitySphere { center, speed } => {
                json!({"kind": "velocitySphere", "center": center.to_array(), "speed": scalar(speed)})
            }
            InitModifier::VelocityCone { direction, spread, speed } => {
                json!({"kind": "velocityCone", "direction": direction.to_array(), "spread": spread, "speed": scalar(speed)})
            }
            InitModifier::Velocity(v) => json!({"kind": "velocity", "value": vector(v)}),
            InitModifier::Position(v) => json!({"kind": "position", "value": vector(v)}),
            InitModifier::Color(v) => {
                json!({"kind": "color", "value": mapped(v, |x| json!(x.to_array()))})
            }
            InitModifier::Lifetime(v) => json!({"kind": "lifetime", "value": scalar(v)}),
            InitModifier::Size(v) => json!({"kind": "size", "value": scalar(v)}),
            InitModifier::Age(v) => json!({"kind": "age", "value": scalar(v)}),
        })
        .collect();
    let sizes = e.size_over_life.as_ref().map(|g| {
        let keys = g.keys.iter().map(|(t, v)| (*t, v.to_array()));
        keys.collect::<Vec<_>>()
    });
    let colors = e.color_over_life.as_ref().map(|g| {
        let keys = g.gradient.keys.iter().map(|(t, v)| (*t, v.to_array()));
        let blend = match g.blend {
            ColorBlend::Overwrite => "overwrite",
            ColorBlend::Multiply => "multiply",
            ColorBlend::Add => "add",
        };
        json!({"gradient": keys.collect::<Vec<_>>(), "blend": blend})
    });
    add_emitter(
        &json!({
            "capacity": e.capacity, "seed": e.seed, "init": init, "active": e.active,
            "spawner": {"count": e.spawner.count, "spawnDuration": e.spawner.spawn_duration, "period": e.spawner.period, "cycles": e.spawner.cycles},
            "accel": e.accel.to_array(), "roundness": e.roundness, "depthFade": e.depth_fade,
            "orient": if e.orient == Orient::AlongVelocity { "alongVelocity" } else { "cameraPlane" },
            "blend": if e.blend == ParticleBlend::Alpha { "alpha" } else { "add" },
            "sizeOverLife": sizes, "colorOverLife": colors, "soft": soft
        })
        .to_string(),
    )
}

/// The reused packing buffer of the UI items.
#[derive(Default)]
pub struct Hud(Vec<f32>);

#[allow(clippy::cast_precision_loss)]
pub fn render(
    hud: &mut Hud,
    (world, view): (&mut World, &ViewSettings),
    scene: &Scene,
    ui: &[Item],
    size: (u32, u32),
    steps: u32,
) -> Result<(), String> {
    let changes = world.mirror_frame(scene, view, &[]);
    // Ten floats an item: a negative tag is a glyph's character, zero a filled rectangle.
    hud.0.clear();
    for &item in ui {
        let (tag, at, extent, radius, color) = match item {
            Item::Glyph {
                pen,
                character,
                size,
                color,
            } => (
                -(character as u32 as f32),
                pen,
                render_engine::glam::Vec2::splat(size),
                0.0,
                color,
            ),
            Item::Rect {
                position,
                size,
                radius,
                color,
            } => (0.0, position, size, radius, color),
        };
        hud.0.extend([
            tag, at.x, at.y, extent.x, extent.y, radius, color.x, color.y, color.z, color.w,
        ]);
    }
    draw(
        &changes.commands,
        &changes.data.contiguous(),
        &hud.0,
        size.0,
        size.1,
        steps,
        siege_sim::TICK,
    )
    .map_err(error)
}
