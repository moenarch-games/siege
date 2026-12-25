//! Pieces built in code: dressed blocks, beams and boulders of the kit's names and sizes.

use super::Layer;
use crate::shape::Shaper;
use crate::texture::{self, Surface};
use render_engine::glam::{Mat4, Vec3};
use render_engine::material::{Sampler, StandardMaterial};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, World};
use siege_sim::engine::TrebuchetSpec;
use siege_sim::{Material, Part};

pub const VARIANTS: u32 = 4;

/// Materials the whole stage shares.
pub struct Palette {
    limestone: MaterialId,
    sandstone: MaterialId,
    brick: MaterialId,
    granite: MaterialId,
    tile: MaterialId,
    slate: MaterialId,
    pub timber: MaterialId,
    pub iron: MaterialId,
    pub rope: MaterialId,
    cloth: MaterialId,
    pub ground: MaterialId,
    pub leaves: MaterialId,
    /// The dots of the last shot's trace, and of the one before.
    pub traces: [MaterialId; 2],
    /// Lines on the ground where the garrison can harm.
    pub danger: MaterialId,
}

impl Palette {
    fn new(world: &mut World) -> Self {
        let mut textured = |surface: &Surface, color: [f32; 3], roughness: f32| {
            let sampler = Sampler {
                anisotropy_clamp: Some(8),
                ..Sampler::default()
            };
            let mut add = |texture: &render_engine::material::TextureData| {
                world.add_texture(&render_engine::material::TextureData {
                    sampler,
                    ..texture.clone()
                })
            };
            StandardMaterial {
                base_color_texture: Some(add(&surface.color)),
                normal_map_texture: Some(add(&surface.normal)),
                ..plain(color, roughness)
            }
        };
        let limestone = textured(&texture::stone(), [0.66, 0.57, 0.43], 0.92);
        let timber = textured(&texture::timber(), [0.50, 0.32, 0.17], 0.85);
        let ground = textured(&texture::ground(), [1.0, 1.0, 1.0], 1.0);
        let tinted = |color: [f32; 3]| StandardMaterial {
            base_color: Vec3::from(color).extend(1.0),
            ..limestone
        };
        let glow = |color: [f32; 3]| StandardMaterial {
            unlit: true,
            ..plain(color, 1.0)
        };
        Self {
            limestone: world.add_material(&limestone),
            sandstone: world.add_material(&tinted([0.62, 0.40, 0.22])),
            brick: world.add_material(&tinted([0.46, 0.17, 0.10])),
            granite: world.add_material(&tinted([0.40, 0.41, 0.43])),
            tile: world.add_material(&tinted([0.42, 0.13, 0.07])),
            slate: world.add_material(&tinted([0.16, 0.18, 0.22])),
            timber: world.add_material(&timber),
            ground: world.add_material(&ground),
            iron: world.add_material(&StandardMaterial {
                metallic: 0.8,
                ..plain([0.16, 0.15, 0.15], 0.55)
            }),
            rope: world.add_material(&plain([0.42, 0.32, 0.19], 0.95)),
            leaves: world.add_material(&plain([1.0, 1.0, 1.0], 0.95)),
            cloth: world.add_material(&StandardMaterial {
                double_sided: true,
                ..plain([0.62, 0.03, 0.03], 0.9)
            }),
            danger: world.add_material(&glow([0.75, 0.05, 0.03])),
            traces: [[1.0, 0.36, 0.05], [0.62, 0.66, 0.72]]
                .map(|color| world.add_material(&glow(color))),
        }
    }

    fn stone(&self, material: Material) -> MaterialId {
        match material {
            Material::Limestone => self.limestone,
            Material::Sandstone => self.sandstone,
            Material::Brick => self.brick,
            Material::Granite => self.granite,
            Material::Timber => self.timber,
            Material::Tile => self.tile,
            Material::Slate => self.slate,
        }
    }
}

fn plain(color: [f32; 3], roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Vec3::from(color).extend(1.0),
        perceptual_roughness: roughness,
        reflectance: 0.3,
        ..StandardMaterial::default()
    }
}

/// Builds pieces by name.
pub struct Standin {
    palette: Palette,
}

impl Standin {
    pub fn new(world: &mut World) -> Self {
        Self {
            palette: Palette::new(world),
        }
    }

    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    pub fn build(&self, world: &mut World, name: &str, variant: u32) -> Vec<Layer> {
        let (group, piece) = name.split_once('.').unwrap_or((name, ""));
        let spec = TrebuchetSpec::default();
        let two = |(wood, iron): (Shaper, Shaper)| {
            vec![(wood, self.palette.timber), (iron, self.palette.iron)]
        };
        let shapes = match (group, piece) {
            ("trebuchet", "frame") => two(frame(&spec)),
            ("trebuchet", "arm") => two(arm(&spec)),
            ("trebuchet", "chest") => two(chest()),
            ("trebuchet", "pouch") => {
                let mut pouch = Shaper::new(1.0);
                pouch.stone(1.0, 0.0, 0);
                vec![(pouch, self.palette.rope)]
            }
            ("ram", "frame") => vec![(ram_frame(), self.palette.timber)],
            ("ram", "beam") => two(ram_beam()),
            ("ram", "wheel") => {
                let mut wheel = Shaper::new(1.0);
                wheel.bar(Vec3::X * -0.07, Vec3::X * 0.07, (0.42, 0.42), 14);
                vec![(wheel, self.palette.timber)]
            }
            ("standard", "cloth") => {
                return vec![Layer {
                    mesh: world.add_mesh(&cloth()),
                    material: self.palette.cloth,
                }];
            }
            ("standard", _) => vec![(pole(), self.palette.limestone)],
            _ => {
                let mut shape = Shaper::new(1.6);
                let material = Material::ALL
                    .into_iter()
                    .find(|material| material.name() == group)
                    .unwrap_or(Material::Limestone);
                match piece {
                    // Drawn a little larger than it collides: its corners are knocked off.
                    "fragment" => {
                        let half = Vec3::splat(1.12);
                        shape.block(Mat4::IDENTITY, half, 0.08, 0.42, 100 + variant);
                    }
                    "boulder" => shape.stone(1.0, 0.22, variant),
                    _ => {
                        if let Some(part) =
                            Part::ALL.into_iter().find(|part| part.spec().name == piece)
                        {
                            solid(&mut shape, part, variant);
                        }
                    }
                }
                vec![(shape, self.palette.stone(material))]
            }
        };
        shapes
            .into_iter()
            .map(|(shape, material)| Layer {
                mesh: world.add_mesh(&shape.finish()),
                material,
            })
            .collect()
    }
}

/// A part from its boxes; what tapers in the kit tapers here.
fn solid(shape: &mut Shaper, part: Part, variant: u32) {
    let corners = match part {
        Part::Voussoir8 | Part::RoofR8 => 8,
        Part::Voussoir10 | Part::RoofR10 => 10,
        Part::Voussoir12 | Part::RoofR12 => 12,
        Part::RoofS2 | Part::RoofS3 => 4,
        _ => 0,
    };
    let boxes = part.spec().boxes;
    if part.single().is_none() && corners > 0 {
        let top = boxes
            .iter()
            .map(|b| b.centre.1 + b.half.1)
            .fold(0.0, f32::max);
        shape.bar(
            Vec3::ZERO,
            Vec3::Y * top,
            (
                boxes[0].half.0 * if corners == 4 { 1.65 } else { 1.3 },
                0.02,
            ),
            corners,
        );
        return;
    }
    for solid in boxes {
        let half = Vec3::new(solid.half.0, solid.half.1, solid.half.2);
        let centre = Vec3::new(solid.centre.0, solid.centre.1, solid.centre.2);
        let place = Mat4::from_translation(centre);
        let bevel = 0.035f32.min(half.min_element() * 0.3);
        shape.block(place, half, bevel, 0.035, variant);
    }
    if corners > 0 {
        // As wide at its outer face as the ring is there.
        #[allow(clippy::cast_precision_loss)]
        let spread = (std::f32::consts::PI / corners as f32).tan();
        shape.reshape(|p| Vec3::new(p.x * (1.0 + (p.z + 0.3) * spread / 0.6), p.y, p.z));
    }
}

/// The ram's shed, box by box as it collides.
fn ram_frame() -> Shaper {
    let mut shape = Shaper::new(1.6);
    solid(&mut shape, Part::RamFrame, 0);
    shape
}

/// The trunk and its iron head, which looks along +Z.
fn ram_beam() -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(2.0), Shaper::new(1.0));
    let half = Part::RamBeam.single().map_or(3.3, |half| half.2);
    wood.bar(Vec3::Z * -half, Vec3::Z * (half - 0.4), (0.21, 0.23), 10);
    iron.bar(Vec3::Z * (half - 0.45), Vec3::Z * half, (0.25, 0.16), 10);
    (wood, iron)
}

/// The standard's pole on its plinth, and how high its cloth hangs.
const POLE: f32 = 0.07;
const HEIGHT: f32 = 5.0;

fn pole() -> Shaper {
    let mut pole = Shaper::new(1.5);
    pole.tint(Vec3::splat(0.8));
    pole.block(
        Mat4::from_translation(Vec3::Y * 0.2),
        Vec3::new(0.55, 0.2, 0.55),
        0.04,
        0.03,
        3,
    );
    pole.bar(Vec3::Y * 0.2, Vec3::Y * HEIGHT, (POLE, POLE * 0.7), 8);
    pole.tint(Vec3::new(1.6, 1.2, 0.3));
    pole.bar(Vec3::Y * HEIGHT, Vec3::Y * (HEIGHT + 0.3), (0.12, 0.01), 6);
    pole
}

/// How long and high the standard's cloth is.
const CLOTH: (f32, f32) = (2.3, 1.35);

/// The standard's cloth at rest, on its pole.
#[allow(clippy::cast_precision_loss)]
pub fn cloth() -> MeshData {
    const LONG: u32 = 12;
    const HIGH: u32 = 6;
    let mut shaper = Shaper::new(1.0);
    shaper.sheet(LONG, HIGH, |column, row| {
        let (u, v) = (column as f32 / LONG as f32, row as f32 / HIGH as f32);
        // A swallow-tailed banner.
        let tail = 1.0 - 0.28 * (1.0 - (v * 2.0 - 1.0).abs()) * u;
        let at = Vec3::new(POLE + u * CLOTH.0 * tail, HEIGHT - 0.1 - v * CLOTH.1, 0.0);
        let bar = if (0.34..0.66).contains(&v) {
            Vec3::new(1.4, 14.0, 4.0)
        } else {
            Vec3::ONE
        };
        (at, render_engine::glam::Vec2::new(u, v), bar)
    });
    shaper.finish()
}

/// Where the wind has a point of the resting cloth after so many seconds, and the normal there.
pub fn wave(seconds: f32, at: Vec3, normal: Vec3) -> (Vec3, Vec3) {
    let u = ((at.x - POLE) / CLOTH.0).max(0.0);
    let v = (HEIGHT - 0.1 - at.y) / CLOTH.1;
    let (sin, cos) = (u * 7.0 - seconds * 5.0 + v * 1.2).sin_cos();
    let reach = 0.16 * u.sqrt();
    let by_u = 7.0 * cos * reach + sin * 0.08 / u.max(0.05).sqrt();
    let by_v = 1.2 * cos * reach;
    let front = Vec3::new(-by_u / CLOTH.0, by_v / CLOTH.1, 1.0).normalize();
    (
        at + Vec3::new(0.0, -0.12 * u * u, sin * reach),
        front * normal.z.signum(),
    )
}

/// The chest is modelled for this half size and scaled to what is in it.
pub const CHEST: f32 = 0.65;

/// Two trestles on a sledge, with the windlass behind; timber and iron. The beam swings between
/// the trestles, its long end towards +Z when it is down.
fn frame(spec: &TrebuchetSpec) -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(2.0), Shaper::new(1.0));
    let mut seed = 0;
    let mut beam = |a: [f32; 3], b: [f32; 3], width: f32, depth: f32| {
        seed += 1;
        let up = if (b[1] - a[1]).abs() > 1.0 {
            Vec3::X
        } else {
            Vec3::Y
        };
        wood.beam(Vec3::from(a), Vec3::from(b), width, depth, up, seed);
    };
    let top = spec.axle;
    for x in [-1.25f32, 1.25] {
        let out = x * 1.25;
        beam([out, 0.18, -4.2], [out, 0.18, 6.6], 0.36, 0.36);
        for z in [-3.2f32, 3.2] {
            beam([out, 0.3, z], [x, top - 0.1, z * 0.05], 0.26, 0.3);
        }
        beam([out, 0.3, 0.0], [x, top - 0.25, 0.0], 0.24, 0.26);
        // Braces between the legs, and the shores that keep the trestle from falling sideways.
        for (height, reach) in [(0.36, 2.05), (0.66, 1.12)] {
            let lean = out + (x - out) * height;
            beam(
                [lean, top * height, -reach],
                [lean, top * height, reach],
                0.16,
                0.2,
            );
        }
        beam([x * 2.6, 0.15, 0.0], [x * 1.05, top * 0.72, 0.0], 0.18, 0.2);
        beam([x * 2.7, 0.12, 0.0], [out, 0.12, 0.0], 0.24, 0.24);
        beam([x, top + 0.02, -0.5], [x, top + 0.02, 0.5], 0.3, 0.34);
        let bearing = Vec3::new(x, top, 0.0);
        let step = Vec3::X * x.signum();
        iron.bar(
            bearing - step * 0.2,
            bearing + step * 0.28,
            (0.24, 0.24),
            12,
        );
    }
    for z in [-3.9, -2.2, 2.9, 4.6, 6.3] {
        beam([-1.75, 0.32, z], [1.75, 0.32, z], 0.24, 0.2);
    }
    // The trough the stone is drawn along.
    for x in [-0.45, -0.15, 0.15, 0.45] {
        beam([x, 0.06, -3.6], [x, 0.06, 6.4], 0.27, 0.08);
    }
    iron.bar(
        Vec3::new(-1.5, top, 0.0),
        Vec3::new(1.5, top, 0.0),
        (0.13, 0.13),
        12,
    );
    // The windlass: a drum with handspikes.
    let drum = Vec3::new(0.0, 0.95, 6.1);
    for x in [-1.56, 1.56] {
        beam([x, 0.3, 6.1], [x, 1.25, 6.1], 0.26, 0.4);
    }
    wood.bar(
        drum - Vec3::X * 1.75,
        drum + Vec3::X * 1.75,
        (0.17, 0.17),
        10,
    );
    for x in [-1.95f32, 1.95] {
        for turn in 0..4u8 {
            let angle = f32::from(turn) * std::f32::consts::FRAC_PI_2 + 0.4;
            let way = Vec3::new(0.0, angle.sin(), angle.cos());
            let hub = Vec3::new(x, drum.y, drum.z);
            wood.bar(hub, hub + way * 0.8, (0.05, 0.04), 6);
        }
        wood.bar(
            Vec3::new(x * 0.88, drum.y, drum.z),
            Vec3::new(x * 1.05, drum.y, drum.z),
            (0.22, 0.22),
            10,
        );
    }
    (wood, iron)
}

/// The throwing beam, thick at the short end, bound with iron.
fn arm(spec: &TrebuchetSpec) -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(2.0), Shaper::new(1.0));
    let half = (spec.long_arm + spec.short_arm) / 2.0;
    let hinge = -half + spec.short_arm;
    let mut spar = |from: f32, to: f32, width: f32, depth: f32, seed| {
        wood.beam(Vec3::Z * from, Vec3::Z * to, width, depth, Vec3::Y, seed);
    };
    spar(-half - 0.15, hinge + 1.4, 0.44, 0.56, 1);
    spar(-half + 0.1, hinge + 3.4, 0.34, 0.42, 2);
    spar(-half + 0.4, half, 0.22, 0.27, 3);
    for (at, width, depth) in [
        (-half + 0.2, 0.47, 0.59),
        (hinge - 0.55, 0.47, 0.59),
        (hinge + 0.55, 0.47, 0.59),
        (hinge + 1.3, 0.47, 0.59),
        (hinge + 2.4, 0.37, 0.45),
        (hinge + 3.3, 0.37, 0.45),
        (half - 0.5, 0.25, 0.30),
    ] {
        iron.beam(
            Vec3::Z * (at - 0.05),
            Vec3::Z * (at + 0.05),
            width,
            depth,
            Vec3::Y,
            0,
        );
    }
    iron.bar(Vec3::Z * half, Vec3::Z * (half + 0.22), (0.05, 0.03), 8);
    iron.bar(
        Vec3::new(-0.3, 0.0, -half),
        Vec3::new(0.3, 0.0, -half),
        (0.07, 0.07),
        8,
    );
    (wood, iron)
}

/// The counterweight: a planked chest with iron straps.
fn chest() -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(1.6), Shaper::new(1.0));
    let plank = CHEST * 2.0 / 5.0;
    for i in 0..5u8 {
        let y = -CHEST + plank * (f32::from(i) + 0.5);
        let half = Vec3::new(CHEST, plank / 2.0 - 0.006, CHEST);
        wood.block(
            Mat4::from_translation(Vec3::Y * y),
            half,
            0.02,
            0.01,
            u32::from(i),
        );
    }
    for x in [-0.8, 0.8] {
        let half = Vec3::new(0.05, CHEST + 0.025, CHEST + 0.025);
        iron.block(
            Mat4::from_translation(Vec3::X * CHEST * x),
            half,
            0.01,
            0.0,
            0,
        );
    }
    (wood, iron)
}
