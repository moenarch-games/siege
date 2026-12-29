//! What rises where stones strike and blocks burst, in the colours of what they are made of, where
//! something falls into the water, and what burns, on a siege tower or in the camp.

use crate::gpu::Gpu;
use crate::shape::Dice;
use crate::stage::{camp, vec3};
use render_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use render_engine::material::{Sampler, TextureData};
use render_engine::particles::{
    ColorBlend, ColorOverLife, Emitter, Gradient, InitModifier, Orient, ParticleBlend,
    ShapeDimension, Spawner, Value,
};
use render_engine::wgpu::{AddressMode, TextureFormat};
use siege_sim::engine::tower::{BASE, HALF};
use siege_sim::{Event, Material, Scenario, Tower, Vector};

/// Blows weaker than this (N·s) raise no dust.
const DUSTY: f32 = 1500.0;
/// At most so many bursts a tick.
const BURSTS: usize = 10;
/// A fire is fed every so many ticks, and a tower's shows from so much of it on.
const FEED: u64 = 4;
const SMOULDERS: f32 = 0.04;
/// Lower than this over the ground a blow raises earth (metres).
const GROUND: f32 = 0.9;

/// What something breaks into: a cloud and the bits in it.
#[derive(Clone, Copy)]
struct Debris {
    dust: usize,
    grit: usize,
}

pub struct Effects {
    pale: Debris,
    red: Debris,
    grey: Debris,
    wood: Debris,
    earth: Debris,
    flames: usize,
    smoke: usize,
    embers: usize,
    spray: usize,
    drops: usize,
}

/// A soft, ragged puff, white, thinner outwards.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn puff() -> TextureData {
    const SIDE: usize = 64;
    let mut dice = Dice::new(41);
    let lobes: Vec<(Vec2, f32)> = (0..11)
        .map(|_| {
            let way = Vec2::from_angle(dice.between(0.0, std::f32::consts::TAU));
            (way * dice.between(0.0, 0.52), dice.between(0.22, 0.46))
        })
        .collect();
    let mut level: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| {
            let at = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) + 0.5;
            let at = at / SIDE as f32 * 2.0 - 1.0;
            let thick = lobes.iter().map(|&(middle, size)| {
                let off = (at - middle).length() / size;
                0.55 * (1.0 - off * off).max(0.0)
            });
            let edge = (1.0 - at.length()).clamp(0.0, 1.0);
            (1.0 - (-1.7 * thick.sum::<f32>()).exp()) * (edge * 2.4).min(1.0)
        })
        .collect();
    let (mut levels, mut side) = (Vec::new(), SIDE);
    loop {
        levels.push(
            level
                .iter()
                .flat_map(|alpha| [255, 255, 255, (alpha * 255.0) as u8])
                .collect(),
        );
        if side == 1 {
            break;
        }
        let half = side / 2;
        level = (0..half * half)
            .map(|i| {
                let at = i / half * 2 * side + i % half * 2;
                (level[at] + level[at + 1] + level[at + side] + level[at + side + 1]) / 4.0
            })
            .collect();
        side = half;
    }
    TextureData {
        width: SIDE as u32,
        height: SIDE as u32,
        format: TextureFormat::Rgba8UnormSrgb,
        levels,
        sampler: Sampler {
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    }
}

/// How something fades over its life.
fn fading(color: Vec3, keys: [(f32, f32); 3]) -> Option<ColorOverLife> {
    let keys = keys.map(|(at, alpha)| (at, color.extend(alpha)));
    Some(ColorOverLife {
        gradient: Gradient::new(keys.to_vec()),
        blend: ColorBlend::Overwrite,
    })
}

fn growing(keys: &[(f32, f32)]) -> Option<Gradient<Vec2>> {
    let keys = keys.iter().map(|&(at, size)| (at, Vec2::splat(size)));
    Some(Gradient::new(keys.collect()))
}

/// Where new ones are, within `radius` of a place, how fast they leave it and how long they last.
/// They fly from `below` it.
fn thrown(
    radius: f32,
    below: f32,
    (slow, fast): (f32, f32),
    (short, long): (f32, f32),
) -> Vec<InitModifier> {
    vec![
        InitModifier::PositionSphere {
            center: Vec3::ZERO,
            radius,
            dimension: ShapeDimension::Volume,
        },
        InitModifier::VelocitySphere {
            center: Vec3::NEG_Y * below,
            speed: Value::Uniform {
                min: slow,
                max: fast,
            },
        },
        InitModifier::Lifetime(Value::Uniform {
            min: short,
            max: long,
        }),
    ]
}

/// What is thrown up out of the water, `wide` (radians) about straight up.
fn spouting(
    radius: f32,
    wide: f32,
    (slow, fast): (f32, f32),
    (short, long): (f32, f32),
) -> Vec<InitModifier> {
    let mut init = thrown(radius, 0.0, (slow, fast), (short, long));
    init[1] = InitModifier::VelocityCone {
        direction: Vec3::Y,
        spread: wide,
        speed: Value::Uniform {
            min: slow,
            max: fast,
        },
    };
    init
}

/// A cloud of puffs that spread and fade; only [`Gpu::burst`] starts them.
fn puffs(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        capacity,
        spawner: Spawner::once(0.0),
        seed,
        init: thrown(0.6, 0.5, (0.5, 2.8), (1.1, 3.0)),
        // The wind takes it.
        accel: Vec3::new(0.45, 0.10, 0.1),
        size_over_life: growing(&[(0.0, 0.7), (0.2, 2.0), (1.0, 4.2)]),
        color_over_life: fading(color, [(0.0, 0.62), (0.3, 0.34), (1.0, 0.0)]),
        orient: Orient::CameraPlane,
        texture: None,
        roundness: 0.0,
        depth_fade: 0.8,
        lighting: None,
        fog: false,
        blend: ParticleBlend::Alpha,
        active: false,
        cosmetic: false,
    }
}

/// Bits that fly and fall.
fn bits(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        init: thrown(0.35, 0.4, (2.0, 9.0), (0.6, 1.5)),
        accel: Vec3::new(0.0, -9.8, 0.0),
        size_over_life: growing(&[(0.0, 0.13), (1.0, 0.07)]),
        color_over_life: fading(color, [(0.0, 1.0), (0.85, 1.0), (1.0, 0.0)]),
        depth_fade: 0.0,
        roundness: 0.35,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What rises from a fire: flames that shrink as they go.
fn flames(capacity: u32, seed: u32, size: f32) -> Emitter {
    let gradient = Gradient::new(vec![
        (0.0, Vec4::new(1.0, 0.66, 0.22, 0.95)),
        (0.45, Vec4::new(1.0, 0.30, 0.05, 0.8)),
        (1.0, Vec4::new(0.35, 0.04, 0.0, 0.0)),
    ]);
    Emitter {
        init: thrown(0.5 * size, size, (0.8 * size, 2.0 * size), (0.35, 0.9)),
        accel: Vec3::new(0.35, 1.6, 0.0),
        size_over_life: growing(&[(0.0, 0.7 * size), (0.3, 0.95 * size), (1.0, 0.15 * size)]),
        color_over_life: Some(ColorOverLife {
            gradient,
            blend: ColorBlend::Overwrite,
        }),
        depth_fade: 0.25 * size,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// Smoke that grows and drifts.
fn smoke(capacity: u32, seed: u32) -> Emitter {
    Emitter {
        init: thrown(0.45, 1.0, (0.8, 1.9), (2.2, 4.6)),
        accel: Vec3::new(0.42, 0.7, 0.08),
        size_over_life: growing(&[(0.0, 0.6), (0.4, 2.1), (1.0, 4.4)]),
        color_over_life: fading(Vec3::splat(0.10), [(0.0, 0.0), (0.15, 0.42), (1.0, 0.0)]),
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

impl Effects {
    pub fn new(gpu: &mut Gpu) -> Self {
        let soft = gpu.add_puff(&puff());
        let mut seed = 0;
        let mut debris = |gpu: &mut Gpu, dust: Vec3, grit: Vec3| {
            seed += 2;
            Debris {
                dust: gpu.add_emitter(&puffs(512, seed, dust), soft),
                grit: gpu.add_emitter(&bits(512, seed + 1, grit), None),
            }
        };
        Self {
            pale: debris(
                gpu,
                Vec3::new(0.60, 0.54, 0.44),
                Vec3::new(0.46, 0.40, 0.31),
            ),
            red: debris(
                gpu,
                Vec3::new(0.52, 0.34, 0.26),
                Vec3::new(0.32, 0.12, 0.07),
            ),
            grey: debris(
                gpu,
                Vec3::new(0.48, 0.48, 0.48),
                Vec3::new(0.26, 0.26, 0.27),
            ),
            wood: debris(
                gpu,
                Vec3::new(0.42, 0.34, 0.24),
                Vec3::new(0.30, 0.19, 0.10),
            ),
            earth: debris(
                gpu,
                Vec3::new(0.36, 0.29, 0.20),
                Vec3::new(0.11, 0.08, 0.045),
            ),
            flames: gpu.add_emitter(&flames(512, 31, 1.0), soft),
            smoke: gpu.add_emitter(&smoke(512, 32), soft),
            embers: gpu.add_emitter(&flames(128, 33, 0.42), soft),
            spray: gpu.add_emitter(
                &Emitter {
                    init: spouting(0.4, 0.42, (1.5, 6.5), (0.45, 1.0)),
                    accel: Vec3::new(0.2, -7.5, 0.0),
                    size_over_life: growing(&[(0.0, 0.35), (0.4, 0.95), (1.0, 1.5)]),
                    ..puffs(256, 34, Vec3::new(0.72, 0.78, 0.80))
                },
                soft,
            ),
            drops: gpu.add_emitter(
                &Emitter {
                    init: spouting(0.3, 0.75, (2.5, 8.5), (0.6, 1.5)),
                    size_over_life: growing(&[(0.0, 0.10), (1.0, 0.05)]),
                    ..bits(512, 35, Vec3::new(0.66, 0.74, 0.78))
                },
                None,
            ),
        }
    }

    fn of(&self, material: Material) -> Debris {
        match material {
            Material::Limestone | Material::Sandstone => self.pale,
            Material::Brick | Material::Tile => self.red,
            Material::Granite | Material::Slate => self.grey,
            Material::Timber => self.wood,
        }
    }

    /// Feeds the camp's fires.
    pub fn warm(&self, gpu: &mut Gpu, scenario: &Scenario, tick: u64) {
        if !tick.is_multiple_of(2 * FEED) {
            return;
        }
        for (index, at) in camp::fires(scenario).into_iter().enumerate() {
            let place = Mat4::from_translation(at);
            gpu.burst(self.embers, 1, place);
            if (tick / (2 * FEED) + index as u64).is_multiple_of(5) {
                let above = Mat4::from_translation(at + Vec3::Y * 0.7);
                gpu.burst(self.smoke, 1, above * Mat4::from_scale(Vec3::splat(0.5)));
            }
        }
    }

    /// Throws up the water where something fell into it, so fast.
    pub fn splash(&self, gpu: &mut Gpu, at: Vec3, speed: f32) {
        let place = Mat4::from_translation(at);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let much = |share: f32, most: f32| (speed * share).clamp(2.0, most) as u32;
        gpu.burst(self.spray, much(0.9, 14.0), place);
        gpu.burst(self.drops, much(2.4, 40.0), place);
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

    /// Raises what a tick's events raise; a blow whose stone is not said is on the castle's own.
    pub fn tick(&self, gpu: &mut Gpu, events: &[Event], castle: Material) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let raised = events.iter().filter_map(|event| match *event {
            Event::Broke { at, material } => Some((at, self.of(material), 5, 14)),
            Event::Crushed { at } => Some((at, self.of(castle), 2, 5)),
            // Splinters more than dust.
            Event::Rammed { at, impulse } => {
                Some((at, self.wood, 2, (impulse / 350.0).min(26.0) as u32))
            }
            Event::Opened { at } => Some((at, self.wood, 12, 40)),
            Event::Struck { at, impulse } if impulse > DUSTY => {
                let what = if at.1 < GROUND {
                    self.earth
                } else {
                    self.of(castle)
                };
                Some((at, what, (impulse / 900.0).min(14.0) as u32, 5))
            }
            _ => None,
        });
        for (at, what, dust, grit) in raised.take(BURSTS) {
            let place = Mat4::from_translation(vec3(at));
            gpu.burst(what.dust, dust, place);
            gpu.burst(what.grit, grit, place);
        }
    }
}
