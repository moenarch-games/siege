//! Dust where stones strike and blocks burst, from the simulation's events, and what burns on a siege
//! tower.

use crate::gpu::Gpu;
use crate::stage::vec3;
use render_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use render_engine::particles::{
    ColorBlend, ColorOverLife, Emitter, Gradient, InitModifier, Orient, ParticleBlend,
    ShapeDimension, Spawner, Value,
};
use siege_sim::engine::tower::{BASE, HALF};
use siege_sim::{Event, Tower, Vector};

/// Blows weaker than this (N·s) raise no dust.
const DUSTY: f32 = 1500.0;
/// At most so many bursts a tick.
const BURSTS: usize = 10;
/// A tower's fire is fed every so many ticks, and shows from so much of it on.
const FEED: u64 = 4;
const SMOULDERS: f32 = 0.04;

pub struct Effects {
    dust: usize,
    grit: usize,
    flames: usize,
    smoke: usize,
}

/// A cloud of round puffs that spread and fade; only [`Gpu::burst`] starts them.
fn puffs(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        capacity,
        spawner: Spawner::once(0.0),
        seed,
        init: vec![
            InitModifier::PositionSphere {
                center: Vec3::ZERO,
                radius: 0.6,
                dimension: ShapeDimension::Volume,
            },
            InitModifier::VelocitySphere {
                center: Vec3::new(0.0, -0.5, 0.0),
                speed: Value::Uniform { min: 0.5, max: 2.6 },
            },
            InitModifier::Lifetime(Value::Uniform { min: 0.9, max: 2.4 }),
        ],
        accel: Vec3::new(0.25, 0.15, 0.0),
        size_over_life: Some(Gradient::new(vec![
            (0.0, Vec2::splat(0.5)),
            (0.25, Vec2::splat(1.5)),
            (1.0, Vec2::splat(3.0)),
        ])),
        color_over_life: Some(ColorOverLife {
            gradient: Gradient::new(vec![
                (0.0, color.extend(0.42)),
                (0.3, color.extend(0.22)),
                (1.0, color.extend(0.0)),
            ]),
            blend: ColorBlend::Overwrite,
        }),
        orient: Orient::CameraPlane,
        texture: None,
        roundness: 1.0,
        depth_fade: 0.6,
        lighting: None,
        fog: false,
        blend: ParticleBlend::Alpha,
        active: false,
        cosmetic: false,
    }
}

/// Chips that fly and fall.
fn chips(capacity: u32, seed: u32) -> Emitter {
    let shade = Vec4::new(0.30, 0.26, 0.20, 1.0);
    Emitter {
        init: vec![
            InitModifier::PositionSphere {
                center: Vec3::ZERO,
                radius: 0.35,
                dimension: ShapeDimension::Volume,
            },
            InitModifier::VelocitySphere {
                center: Vec3::new(0.0, -0.4, 0.0),
                speed: Value::Uniform { min: 2.0, max: 9.0 },
            },
            InitModifier::Lifetime(Value::Uniform { min: 0.5, max: 1.3 }),
        ],
        accel: Vec3::new(0.0, -9.8, 0.0),
        size_over_life: Some(Gradient::new(vec![
            (0.0, Vec2::splat(0.11)),
            (1.0, Vec2::splat(0.06)),
        ])),
        color_over_life: Some(ColorOverLife {
            gradient: Gradient::new(vec![(0.0, shade), (0.8, shade), (1.0, shade.with_w(0.0))]),
            blend: ColorBlend::Overwrite,
        }),
        depth_fade: 0.0,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What rises from a fire: flames that shrink as they go, or smoke that grows and drifts.
fn rising(capacity: u32, seed: u32, smoke: bool) -> Emitter {
    let (life, sizes, colors) = if smoke {
        let soot = Vec3::splat(0.07);
        (
            [2.0, 4.0],
            vec![(0.0, 0.5), (0.4, 1.8), (1.0, 3.4)],
            vec![
                (0.0, soot.extend(0.0)),
                (0.15, soot.extend(0.34)),
                (1.0, soot.extend(0.0)),
            ],
        )
    } else {
        (
            [0.35, 0.9],
            vec![(0.0, 0.55), (0.3, 0.75), (1.0, 0.1)],
            vec![
                (0.0, Vec4::new(1.0, 0.62, 0.18, 0.9)),
                (0.5, Vec4::new(1.0, 0.28, 0.04, 0.75)),
                (1.0, Vec4::new(0.35, 0.04, 0.0, 0.0)),
            ],
        )
    };
    let [min, max] = life;
    Emitter {
        init: vec![
            InitModifier::PositionSphere {
                center: Vec3::ZERO,
                radius: 0.5,
                dimension: ShapeDimension::Volume,
            },
            InitModifier::VelocitySphere {
                center: Vec3::new(0.0, -1.0, 0.0),
                speed: Value::Uniform { min: 0.8, max: 2.0 },
            },
            InitModifier::Lifetime(Value::Uniform { min, max }),
        ],
        accel: Vec3::new(0.35, 1.6, 0.0),
        size_over_life: Some(Gradient::new(
            sizes
                .into_iter()
                .map(|(at, size)| (at, Vec2::splat(size)))
                .collect(),
        )),
        color_over_life: Some(ColorOverLife {
            gradient: Gradient::new(colors),
            blend: ColorBlend::Overwrite,
        }),
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

impl Effects {
    pub fn new(gpu: &mut Gpu) -> Self {
        Self {
            dust: gpu.add_emitter(&puffs(1024, 1, Vec3::new(0.55, 0.49, 0.40))),
            grit: gpu.add_emitter(&chips(1024, 2)),
            flames: gpu.add_emitter(&rising(512, 3, false)),
            smoke: gpu.add_emitter(&rising(512, 4, true)),
        }
    }

    /// Feeds the fire on a siege tower that stands: higher and more of it the farther it has got.
    pub fn burn(&self, gpu: &mut Gpu, tower: &Tower, tick: u64) {
        let fire = tower.fire();
        if fire < SMOULDERS || tower.loss().is_some() || !tick.is_multiple_of(FEED) {
            return;
        }
        // It starts in front, low, and goes round and up; where, wanders with the ticks.
        let turn = (tick / FEED % 97) as f32 * 2.399_963;
        let share = (tick / FEED * 7 % 11) as f32 / 10.0;
        let round = turn * fire;
        let at = Vector(
            HALF.0 * round.sin(),
            BASE + 0.4 + (tower.height() - BASE) * share * (0.35 + 0.65 * fire),
            HALF.1 * round.cos(),
        );
        let place = Mat4::from_translation(vec3(tower.at(at)));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        gpu.burst(self.flames, 1 + (fire * 6.0) as u32, place);
        gpu.burst(self.smoke, 1 + u32::from(fire > 0.5), place);
    }

    /// Raises what a tick's events raise.
    pub fn tick(&self, gpu: &mut Gpu, events: &[Event]) {
        let raised = events.iter().filter_map(|event| match *event {
            Event::Broke { at, .. } => Some((at, 5, 12)),
            Event::Crushed { at } => Some((at, 2, 5)),
            // Splinters more than dust.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Event::Rammed { at, impulse } => Some((at, 3, (impulse / 350.0).min(26.0) as u32)),
            Event::Opened { at } => Some((at, 12, 40)),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Event::Struck { at, impulse } if impulse > DUSTY => {
                Some((at, (impulse / 900.0).min(14.0) as u32, 4))
            }
            _ => None,
        });
        for (at, dust, grit) in raised.take(BURSTS) {
            let place = Mat4::from_translation(vec3(at));
            gpu.burst(self.dust, dust, place);
            gpu.burst(self.grit, grit, place);
        }
    }
}
