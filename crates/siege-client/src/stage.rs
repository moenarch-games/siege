//! What stands on the field, as render-engine instances: the simulation's pieces, the engine
//! ([`machine`]), the traces of the last shots and the country around. It only reads the
//! simulation.

mod country;
mod machine;

use crate::shape::{Dice, Shaper};
use crate::texture::{self, Surface};
use machine::Machine;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::material::{Sampler, StandardMaterial};
use render_engine::mesh::MeshData;
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, World,
};
use siege_sim::field::{PLINTH, POLE, STANDARD_HEIGHT};
use siege_sim::{Form, Material, PieceId, Pose, Role, Siege, Vector};
use std::collections::HashMap;

pub fn vec3(v: Vector) -> Vec3 {
    Vec3::new(v.0, v.1, v.2)
}

/// Materials the whole stage shares.
pub struct Palette {
    pub ashlar: MaterialId,
    pub granite: MaterialId,
    pub timber: MaterialId,
    pub iron: MaterialId,
    pub rope: MaterialId,
    pub cloth: MaterialId,
    pub ground: MaterialId,
    pub leaves: MaterialId,
    /// The dots of the last shot's trace, and of the one before.
    pub traces: [MaterialId; 2],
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
        let ashlar = textured(&texture::stone(), [0.66, 0.57, 0.43], 0.92);
        let timber = textured(&texture::timber(), [0.50, 0.32, 0.17], 0.85);
        let ground = textured(&texture::ground(), [1.0, 1.0, 1.0], 1.0);
        let granite = StandardMaterial {
            base_color: Vec3::new(0.40, 0.41, 0.43).extend(1.0),
            ..ashlar
        };
        let glow = |color: [f32; 3]| StandardMaterial {
            unlit: true,
            ..plain(color, 1.0)
        };
        Self {
            ashlar: world.add_material(&ashlar),
            granite: world.add_material(&granite),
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
            traces: [[1.0, 0.36, 0.05], [0.62, 0.66, 0.72]]
                .map(|color| world.add_material(&glow(color))),
        }
    }

    fn stone(&self, material: Material) -> MaterialId {
        match material {
            Material::Ashlar => self.ashlar,
            Material::Granite => self.granite,
            Material::Timber => self.timber,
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

pub fn instance(mesh: MeshId, material: MaterialId, place: Mat4) -> Instance {
    Instance {
        mesh,
        material,
        world_from_local: place,
        skin: None,
        shadow: ShadowCasting::ALL,
        appearance: Appearance::DEFAULT,
        previous_world_from_local: None,
    }
}

/// Where the pieces were a tick ago and are now, to draw them in between.
#[derive(Default)]
pub struct Motion {
    before: HashMap<PieceId, Pose>,
    now: HashMap<PieceId, Pose>,
}

/// A piece that moves farther than this in a tick was put somewhere else (metres).
const JUMP: f32 = 2.5;

impl Motion {
    /// Reads the pieces after a tick.
    pub fn read(&mut self, siege: &Siege) {
        std::mem::swap(&mut self.before, &mut self.now);
        self.now.clear();
        let field = siege.field();
        self.now.extend(
            field
                .pieces()
                .filter_map(|(id, _)| Some((id, field.pose(id)?))),
        );
    }

    /// The piece's place, `share` of a tick after the earlier reading.
    pub fn place(&self, id: PieceId, share: f32) -> Option<Mat4> {
        let now = self.now.get(&id)?;
        let before = self.before.get(&id).unwrap_or(now);
        let turn = |pose: &Pose| {
            let q = pose.orientation;
            Quat::from_xyzw(q.0, q.1, q.2, q.3)
        };
        let (from, to) = (vec3(before.position), vec3(now.position));
        if from.distance(to) > JUMP {
            return Some(Mat4::from_rotation_translation(turn(now), to));
        }
        Some(Mat4::from_rotation_translation(
            turn(before).lerp(turn(now), share),
            from.lerp(to, share),
        ))
    }
}

/// An instance and where it was last put.
struct Drawn {
    id: InstanceId,
    instance: Instance,
}

impl Drawn {
    fn new(world: &mut World, instance: Instance) -> Self {
        Self {
            id: world.add_instance(instance),
            instance,
        }
    }

    /// Tells the world only of real changes: a resting wall costs nothing.
    fn set(&mut self, world: &mut World, instance: Instance) {
        if self.instance != instance {
            self.instance = instance;
            world.set_instance(self.id, instance);
        }
    }

    fn place(&mut self, world: &mut World, place: Mat4) {
        self.set(
            world,
            Instance {
                world_from_local: place,
                ..self.instance
            },
        );
    }
}

/// Meshes by what they show; blocks and fragments of one size share theirs.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    /// Half extents in millimetres, whether it is a fragment, and which of a few variants.
    Block([i32; 3], bool, u32),
    /// Radius in millimetres and variant.
    Stone(i32, u32),
}

const VARIANTS: u32 = 4;
/// A dot of a trace every so many ticks.
const DOT_EVERY: usize = 6;

/// See the module.
pub struct Stage {
    palette: Palette,
    shapes: HashMap<Shape, MeshId>,
    pieces: HashMap<PieceId, Drawn>,
    machine: Machine,
    /// The defenders' standard: pole and cloth.
    standard: Option<(PieceId, [Drawn; 2])>,
    cloth: MeshId,
    dot: MeshId,
    /// The dots of the last shot and of the one before, and which shot the last is.
    traces: [Vec<InstanceId>; 2],
    traced: usize,
    /// The stones waiting beside the engine.
    pile: Vec<InstanceId>,
}

impl Stage {
    pub fn new(world: &mut World, siege: &Siege) -> Self {
        let palette = Palette::new(world);
        country::build(world, &palette, siege);
        let machine = Machine::new(world, &palette, siege.engine());
        let cloth = world.add_mesh(&cloth_at(0.0));
        let mut dot = Shaper::new(1.0);
        dot.stone(1.0, 0.0, 0);
        let dot = world.add_mesh(&dot.finish());
        Self {
            palette,
            shapes: HashMap::new(),
            pieces: HashMap::new(),
            machine,
            standard: None,
            cloth,
            dot,
            traces: Default::default(),
            traced: 0,
            pile: Vec::new(),
        }
    }

    /// Takes a siege off the stage, for the next one.
    pub fn clear(&mut self, world: &mut World) {
        for (_, drawn) in self.pieces.drain() {
            world.remove_instance(drawn.id);
        }
        for drawn in self.standard.take().into_iter().flat_map(|s| s.1) {
            world.remove_instance(drawn.id);
        }
        for id in self.traces.iter_mut().flat_map(std::mem::take) {
            world.remove_instance(id);
        }
        self.traced = 0;
        for id in self.pile.drain(..) {
            world.remove_instance(id);
        }
    }

    /// Brings the instances to where the siege is, `share` of a tick after the last but one.
    pub fn show(
        &mut self,
        world: &mut World,
        siege: &Siege,
        motion: &Motion,
        share: f32,
        seconds: f32,
    ) {
        self.show_pieces(world, siege, motion, share);
        self.machine
            .show(world, &self.palette, siege, motion, share);
        if self.standard.is_some() {
            let cloth = cloth_at(seconds);
            world.set_mesh_positions_normals(self.cloth, &cloth.positions, &cloth.normals);
        }
        self.show_traces(world, siege);
        self.show_pile(world, siege);
    }

    fn show_pieces(&mut self, world: &mut World, siege: &Siege, motion: &Motion, share: f32) {
        let field = siege.field();
        self.pieces.retain(|&id, drawn| {
            let stays = field.piece(id).is_some();
            if !stays {
                world.remove_instance(drawn.id);
            }
            stays
        });
        for (id, piece) in field.pieces() {
            let Some(place) = motion.place(id, share) else {
                continue;
            };
            if piece.role == Role::Engine {
                continue;
            }
            if piece.form == Form::Standard {
                self.show_standard(world, id, place);
                continue;
            }
            if let Some(drawn) = self.pieces.get_mut(&id) {
                drawn.place(world, place);
                continue;
            }
            let variant = id.0 % VARIANTS;
            let shape = match piece.form {
                Form::Box(half) => Shape::Block(
                    [half.0, half.1, half.2].map(millimetres),
                    piece.role == Role::Rubble,
                    variant,
                ),
                Form::Ball(radius) => Shape::Stone(millimetres(radius), variant),
                Form::Standard => continue,
            };
            let mesh = self.shape(world, shape);
            // Each stone of the quarry a little different.
            let mut dice = Dice::new(id.0);
            let shade = dice.between(0.80, 1.12);
            let warm = dice.between(-0.05, 0.05);
            let mut drawn = instance(mesh, self.palette.stone(piece.material), place);
            drawn.appearance.tint =
                Vec3::new(shade * (1.0 + warm), shade, shade * (1.0 - 1.5 * warm));
            self.pieces.insert(id, Drawn::new(world, drawn));
        }
    }

    fn shape(&mut self, world: &mut World, shape: Shape) -> MeshId {
        *self
            .shapes
            .entry(shape)
            .or_insert_with(|| world.add_mesh(&mesh_of(shape)))
    }

    fn show_standard(&mut self, world: &mut World, id: PieceId, place: Mat4) {
        if self.standard.as_ref().is_none_or(|(known, _)| *known != id) {
            let mut pole = Shaper::new(1.5);
            let plinth = Mat4::from_translation(Vec3::Y * PLINTH.1);
            pole.tint(Vec3::splat(0.8));
            pole.block(plinth, vec3(PLINTH), 0.04, 0.03, 3);
            pole.bar(
                Vec3::Y * PLINTH.1,
                Vec3::Y * STANDARD_HEIGHT,
                (POLE, POLE * 0.7),
                8,
            );
            pole.tint(Vec3::new(1.6, 1.2, 0.3));
            pole.bar(
                Vec3::Y * STANDARD_HEIGHT,
                Vec3::Y * (STANDARD_HEIGHT + 0.3),
                (0.12, 0.01),
                6,
            );
            let mesh = world.add_mesh(&pole.finish());
            let parts = [
                instance(mesh, self.palette.ashlar, place),
                instance(self.cloth, self.palette.cloth, place),
            ];
            self.standard = Some((id, parts.map(|part| Drawn::new(world, part))));
        }
        if let Some((_, parts)) = &mut self.standard {
            for part in parts {
                part.place(world, place);
            }
        }
    }

    fn show_traces(&mut self, world: &mut World, siege: &Siege) {
        let shots = siege.shots();
        if self.traced != shots.len() {
            self.traced = shots.len();
            for id in self.traces.iter_mut().flat_map(std::mem::take) {
                world.remove_instance(id);
            }
        }
        for (age, shot) in shots.iter().rev().take(2).enumerate() {
            let dots = &mut self.traces[age];
            while let Some(&at) = shot.path.get(dots.len() * DOT_EVERY) {
                let size = [0.13, 0.09][age];
                let place = Mat4::from_scale_rotation_translation(
                    Vec3::splat(size),
                    Quat::IDENTITY,
                    vec3(at),
                );
                dots.push(world.add_instance(Instance {
                    shadow: ShadowCasting::NONE,
                    ..instance(self.dot, self.palette.traces[age], place)
                }));
            }
        }
    }

    fn show_pile(&mut self, world: &mut World, siege: &Siege) {
        let loaded = siege.engine().loaded();
        let waiting = usize::from(siege.stones()) - usize::from(loaded.is_some());
        while self.pile.len() > waiting {
            if let Some(id) = self.pile.pop() {
                world.remove_instance(id);
            }
        }
        let radius = siege.engine().stone_radius();
        while self.pile.len() < waiting {
            #[allow(clippy::cast_precision_loss)]
            let i = self.pile.len() as f32;
            let foot = siege.scenario().engine_foot;
            let at = vec3(foot)
                + Vec3::new(
                    4.6 + (i % 2.0) * 0.8,
                    radius * 0.95,
                    1.0 + (i / 2.0).floor() * 0.85,
                );
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mesh = self.shape(
                world,
                Shape::Stone(millimetres(radius), i as u32 % VARIANTS),
            );
            let place = Mat4::from_translation(at) * Mat4::from_rotation_y(i * 1.7);
            self.pile
                .push(world.add_instance(instance(mesh, self.palette.granite, place)));
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn millimetres(metres: f32) -> i32 {
    (metres * 1000.0).round() as i32
}

#[allow(clippy::cast_precision_loss)]
fn mesh_of(shape: Shape) -> MeshData {
    let mut shaper = Shaper::new(1.6);
    match shape {
        Shape::Block(half, broken, variant) => {
            let half = Vec3::from(half.map(|mm| mm as f32 / 1000.0));
            if broken {
                // Drawn a little larger than it collides: its corners are knocked off.
                let half = half * 1.12;
                shaper.block(Mat4::IDENTITY, half, 0.02, 0.42, 100 + variant);
            } else {
                shaper.block(Mat4::IDENTITY, half, 0.035, 0.035, variant);
            }
        }
        Shape::Stone(radius, variant) => shaper.stone(radius as f32 / 1000.0, 0.22, variant),
    }
    shaper.finish()
}

/// The standard's cloth in the wind, on its pole.
#[allow(clippy::cast_precision_loss)]
fn cloth_at(seconds: f32) -> MeshData {
    const LONG: u32 = 12;
    const HIGH: u32 = 6;
    let mut shaper = Shaper::new(1.0);
    shaper.sheet(LONG, HIGH, |column, row| {
        let (u, v) = (column as f32 / LONG as f32, row as f32 / HIGH as f32);
        let wave = (u * 7.0 - seconds * 5.0 + v * 1.2).sin() * 0.16 * u.sqrt();
        // A swallow-tailed banner.
        let tail = 1.0 - 0.28 * (1.0 - (v * 2.0 - 1.0).abs()) * u;
        let at = Vec3::new(
            POLE + u * 2.3 * tail,
            STANDARD_HEIGHT - 0.1 - v * 1.35 - 0.12 * u * u,
            wave,
        );
        let bar = if (0.34..0.66).contains(&v) {
            Vec3::new(1.4, 14.0, 4.0)
        } else {
            Vec3::ONE
        };
        (at, render_engine::glam::Vec2::new(u, v), bar)
    });
    shaper.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::{Command, EngineState, Scenario};

    /// Everything a stage puts up for a siege goes with it, whatever the siege looked like.
    #[test]
    fn a_new_siege_starts_on_a_clean_stage() {
        let mut world = World::mirrored();
        let mut siege = Siege::new(Scenario::first_breach());
        let mut stage = Stage::new(&mut world, &siege);
        let mut motion = Motion::default();
        motion.read(&siege);
        stage.show(&mut world, &siege, &motion, 0.5, 0.0);
        let whole = stage.pieces.len();
        assert_eq!(whole, siege.scenario().structure.blocks.len() + 1);
        assert_eq!(stage.pile.len(), 7);

        // Two degrees right and into the wall.
        for (setting, steps) in [(0, 4), (3, -9)] {
            siege.tick(&[Command::Adjust { setting, steps }]);
        }
        while siege.shots().first().is_none_or(|shot| shot.broken == 0) {
            let ready = siege.engine().state() == EngineState::Ready;
            siege.tick(if ready { &[Command::Loose] } else { &[] });
            assert!(siege.ticks() < 900, "nothing broke");
            motion.read(&siege);
            stage.show(&mut world, &siege, &motion, 0.5, 0.0);
        }
        assert!(stage.pieces.len() > whole);
        assert!(!stage.traces[0].is_empty());

        stage.clear(&mut world);
        assert!(stage.pieces.is_empty() && stage.standard.is_none() && stage.pile.is_empty());
        siege = Siege::new(siege.scenario().clone());
        motion = Motion::default();
        motion.read(&siege);
        stage.show(&mut world, &siege, &motion, 0.0, 0.0);
        assert_eq!(stage.pieces.len(), whole);
        assert!(stage.traces.iter().all(Vec::is_empty));
    }
}
