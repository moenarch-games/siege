//! The country around the siege: the ground with its wear, grass, woods, undergrowth and rocks, and
//! the water before the walls. None of it is in the simulation; where everything is, [`Ground`] says.

use super::camp;
use super::ground::{Ground, Spot, WATER};
use super::instance;
use crate::kit::Kit;
use crate::kit::land::{self, Growth};
use crate::shape::Dice;
use render_engine::glam::{Mat4, Vec2, Vec3};
use render_engine::grass::{GrassSpecies, GrassTile, ScatterLevel, ScatterSpecies, TileSplit};
use render_engine::material::{Sampler, TextureData};
use render_engine::mesh::MeshData;
use render_engine::wgpu::{AddressMode, TextureFormat};
use render_engine::world::{
    Appearance, GrassTileId, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, TextureId,
    World,
};
use siege_sim::{EngineSpec, Scenario, Vector};

/// The field's ground reaches so far to every side, in so many cells, its wear in so many texels.
const FIELD: f32 = 120.0;
const CELLS: u32 = 300;
const WEAR: usize = 640;
/// The land beyond: how far, in how many rings of how many corners, and how far its wear is known.
const LAND: f32 = 1500.0;
const RINGS: u32 = 64;
const AROUND: u32 = 4 * 100;
const LAND_WEAR: f32 = 560.0;
const LAND_WEAR_SIDE: usize = 512;
/// Grass grows in squares of this size, out to this far.
const TILE: f32 = 32.0;
const GRASS: f32 = 192.0;
/// Trees stand from here on, farther apart from there, and up to there; undergrowth from here.
const WOODS: [f32; 3] = [112.0, 330.0, 900.0];
const THICKET: f32 = 94.0;
const SCRUB: f32 = 46.0;
/// Which level of detail something is drawn in is looked at when the eye has moved so far.
const STEP: f32 = 2.0;

/// Something that grows, and at which level it is drawn.
struct Planted {
    kind: usize,
    at: Vec3,
    size: f32,
    place: Mat4,
    tint: Vec3,
    level: usize,
    drawn: Vec<InstanceId>,
}

/// What is laid for one castle.
#[derive(Default)]
struct Laid {
    instances: Vec<InstanceId>,
    meshes: Vec<MeshId>,
    materials: Vec<MaterialId>,
    textures: Vec<TextureId>,
    tiles: Vec<GrassTileId>,
    planted: Vec<Planted>,
}

/// See the module.
pub struct Country {
    kinds: Vec<Growth>,
    water: MaterialId,
    ground: Ground,
    laid: Laid,
    /// The ground is one texture and bare of grass, for who draws slowly.
    is_plain: bool,
    /// Where the eye was when levels were last chosen.
    eye: Option<Vec3>,
}

/// Everything that grows, by its name in the kit.
const KINDS: [&str; 17] = [
    "tree.oak-1",
    "tree.oak-2",
    "tree.birch",
    "tree.alder",
    "tree.spruce-1",
    "tree.spruce-2",
    "tree.pine",
    "bush.hazel",
    "bush.hawthorn",
    "bush.bramble",
    "rock.block-1",
    "rock.block-2",
    "rock.outcrop",
    "water.reeds",
    "water.rushes",
    "water.sedge",
    "water.lilies",
];

fn kind_of(name: &str) -> usize {
    KINDS.iter().position(|&kind| kind == name).unwrap_or(0)
}

impl Country {
    pub fn new(world: &mut World, kit: &Kit, scenario: &Scenario) -> Self {
        let water = land::water(world);
        world.set_grass_species(&species());
        world.set_grass_scatter(&flowers(kit));
        let kinds = KINDS.map(|name| kit.land().get(name).cloned().unwrap_or_default());
        let mut this = Self {
            kinds: kinds.into(),
            water,
            ground: Ground::new(scenario),
            laid: Laid::default(),
            is_plain: false,
            eye: None,
        };
        this.lay(world, kit, scenario);
        this
    }

    /// Lays the land around another castle.
    pub fn begin(&mut self, world: &mut World, kit: &Kit, scenario: &Scenario) {
        let old = std::mem::take(&mut self.laid);
        let grown = old.planted.into_iter().flat_map(|one| one.drawn);
        for instance in old.instances.into_iter().chain(grown) {
            world.remove_instance(instance);
        }
        for tile in old.tiles {
            world.remove_grass_tile(tile);
        }
        for mesh in old.meshes {
            world.remove_mesh(mesh);
        }
        for material in old.materials {
            world.remove_material(material);
        }
        for texture in old.textures {
            world.remove_texture(texture);
        }
        self.eye = None;
        self.ground = Ground::new(scenario);
        self.lay(world, kit, scenario);
    }

    /// From now on, draws a country that takes a fraction of the work.
    #[cfg(target_arch = "wasm32")]
    pub fn simplify(&mut self, world: &mut World, kit: &Kit, scenario: &Scenario) {
        self.is_plain = true;
        self.begin(world, kit, scenario);
    }

    /// Draws what grows as finely as is seen from `eye`.
    pub fn show(&mut self, world: &mut World, eye: Vec3) {
        if self.eye.is_some_and(|last| last.distance(eye) < STEP) {
            return;
        }
        self.eye = Some(eye);
        let coarser = if self.is_plain { 3.0 } else { 1.0 };
        for one in &mut self.laid.planted {
            let growth = &self.kinds[one.kind];
            let away = one.at.distance(eye) / one.size * coarser;
            let level = growth.ends.iter().filter(|&&end| away > end).count();
            if level == one.level {
                continue;
            }
            one.level = level;
            for id in one.drawn.drain(..) {
                world.remove_instance(id);
            }
            for &(layer, shadow) in growth.levels.get(level).into_iter().flatten() {
                one.drawn.push(world.add_instance(Instance {
                    shadow,
                    appearance: Appearance {
                        tint: one.tint,
                        ..Appearance::DEFAULT
                    },
                    ..instance(layer.mesh, layer.material, one.place)
                }));
            }
        }
    }

    /// The lie of the land.
    pub fn ground(&self) -> &Ground {
        &self.ground
    }

    fn lay(&mut self, world: &mut World, kit: &Kit, scenario: &Scenario) {
        let grown = kit.land().get(KINDS[0]).is_some();
        self.lay_ground(world, kit, grown && !self.is_plain);
        if scenario.structure.moat.is_some() {
            let mesh = world.add_mesh(&surface(&self.ground));
            self.laid.meshes.push(mesh);
            self.laid.instances.push(world.add_instance(Instance {
                shadow: ShadowCasting::NONE,
                ..instance(mesh, self.water, Mat4::IDENTITY)
            }));
        }
        if grown && !self.is_plain {
            self.sow(world);
        }
        if grown {
            self.plant(world, scenario);
            self.pitch(world, kit, scenario);
        }
    }

    /// The field, finely, and the land beyond it to the horizon, in layers or in one texture.
    fn lay_ground(&mut self, world: &mut World, kit: &Kit, grown: bool) {
        let ground = &self.ground;
        for (reach, texels, mesh) in [
            (FIELD, WEAR, field_mesh(ground, grown)),
            (LAND_WEAR, LAND_WEAR_SIDE, land_mesh(ground, grown)),
        ] {
            let mut material = kit.plain().ground;
            if grown {
                let wear = world.add_texture(&wear(ground, reach, texels));
                self.laid.textures.push(wear);
                if let Some(layers) = kit.land().ground(wear) {
                    material = world.add_material(&layers);
                    self.laid.materials.push(material);
                }
            }
            let mesh = world.add_mesh(&mesh);
            self.laid.meshes.push(mesh);
            self.laid.instances.push(world.add_instance(Instance {
                shadow: ShadowCasting::NONE,
                ..instance(mesh, material, Mat4::IDENTITY)
            }));
        }
    }

    /// Sows the grass.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn sow(&mut self, world: &mut World) {
        let ground = &self.ground;
        let reach = if world.is_mirrored() {
            GRASS / 2.0
        } else {
            GRASS
        };
        let share = |grown: f32| (grown.clamp(0.0, 1.0) * 255.0) as u8;
        let tiles = (reach * 2.0 / TILE) as u32;
        for tile in 0..tiles * tiles {
            let origin = Vec2::new((tile % tiles) as f32, (tile / tiles) as f32) * TILE - reach;
            let middle = origin + TILE / 2.0;
            if middle.length() > reach + TILE / 4.0 {
                continue;
            }
            // Finer where paths and walls are.
            let samples: u32 = if middle.length() < 100.0 { 65 } else { 33 };
            let step = TILE / (samples - 1) as f32;
            let spots: Vec<Spot> = (0..samples * samples)
                .map(|i| {
                    let at = Vec2::new((i % samples) as f32, (i / samples) as f32) * step + origin;
                    ground.spot(at.x, at.y)
                })
                .collect();
            let coverage = spots.iter().map(|spot| {
                let [short, high, grain] = spot.grass.map(share);
                [short, high, grain, 0]
            });
            self.laid.tiles.push(
                world.add_grass_tile(&GrassTile {
                    origin,
                    size: TILE,
                    samples,
                    heights: spots.iter().map(|spot| spot.height - 0.01).collect(),
                    coverage: coverage.collect(),
                    coverage_1: Vec::new(),
                    scatter: spots
                        .iter()
                        .map(|spot| [share(spot.flowers), 0, 0, 0])
                        .collect(),
                    split: TileSplit::AntiDiagonal,
                }),
            );
        }
    }

    /// Woods with clearings, thickets at their edges, rocks, and reeds in the water.
    fn plant(&mut self, world: &World, scenario: &Scenario) {
        let mut dice = Dice::new(scenario.seed.unwrap_or(0) ^ 0x77);
        // On WebGL 2 every tree is an upload and a draw: fewer of them.
        let (spacing, wide) = if self.is_plain {
            (17.0, 40.0)
        } else if world.is_mirrored() {
            (12.5, 27.0)
        } else {
            (8.5, 15.0)
        };
        for (from, to, spacing) in [(0.0, WOODS[1], spacing), (WOODS[1], WOODS[2], wide)] {
            let mut at = Vec2::splat(-to);
            while at.y < to {
                let spot = at + Vec2::new(dice.next(), dice.next()) * spacing;
                if (from..to).contains(&spot.length()) {
                    self.tree(spot, &mut dice);
                    self.thicket(spot + spacing * 0.5, &mut dice);
                }
                at.x += spacing;
                if at.x >= to {
                    at = Vec2::new(-to, at.y + spacing);
                }
            }
        }
        self.plant_water(scenario, &mut dice);
    }

    fn tree(&mut self, at: Vec2, dice: &mut Dice) {
        let far = at.length();
        let chance = dice.next();
        if far < WOODS[0] {
            return;
        }
        let wood = self.ground.wood(at.x, at.y);
        // A few stand alone in the pastures.
        if chance > wood * 0.92 + 0.008 {
            return;
        }
        // Firs up the hills and in stands of their own, oaks below, birches at the edges.
        let dark = self.ground.noise(at.y, at.x, 120.0)
            + 0.02 * self.ground.hill(at.x, at.y)
            + dice.between(-0.25, 0.25);
        let draw = dice.next();
        let name = if wood < 0.3 {
            match draw {
                d if d < 0.45 => "tree.oak-1",
                d if d < 0.75 => "tree.birch",
                _ => "tree.oak-2",
            }
        } else if dark > 0.35 {
            match draw {
                d if d < 0.55 => "tree.spruce-1",
                d if d < 0.75 => "tree.pine",
                d if d < 0.92 => "tree.spruce-2",
                _ => "tree.birch",
            }
        } else {
            match draw {
                d if d < 0.40 => "tree.oak-1",
                d if d < 0.72 => "tree.oak-2",
                d if d < 0.86 => "tree.alder",
                _ => "tree.birch",
            }
        };
        let size = dice.between(0.78, 1.22);
        let shade = dice.between(0.82, 1.15);
        let tint = Vec3::new(shade * dice.between(0.92, 1.16), shade, shade * 0.95);
        self.put(name, at, (size, tint), dice);
    }

    fn thicket(&mut self, at: Vec2, dice: &mut Dice) {
        let far = at.length();
        let (chance, draw) = (dice.next(), dice.next());
        if !(SCRUB..260.0).contains(&far) {
            return;
        }
        if far < THICKET {
            // Low scrub where neither beasts nor besiegers have been.
            if chance < 0.16 && self.ground.is_waste(at) {
                let tint = Vec3::splat(dice.between(0.75, 1.05));
                let name = if draw < 0.7 {
                    "bush.bramble"
                } else {
                    "bush.hazel"
                };
                self.put(name, at, (dice.between(0.32, 0.62), tint), dice);
            }
            return;
        }
        let wood = self.ground.wood(at.x, at.y);
        let edge = (wood * (1.0 - wood) * 4.0).min(1.0);
        let clump = self.ground.noise(at.x + 300.0, at.y, 24.0);
        let stony = self.ground.noise(at.x, at.y + 500.0, 40.0);
        let bush = 0.55 * edge + if clump > 0.55 { 0.35 } else { 0.0 };
        let tint = Vec3::splat(dice.between(0.85, 1.15));
        if chance < bush {
            let name = match draw {
                d if d < 0.4 => "bush.hazel",
                d if d < 0.7 => "bush.hawthorn",
                _ => "bush.bramble",
            };
            self.put(name, at, (dice.between(0.8, 1.5), tint), dice);
        } else if stony > 0.62 && chance > 0.72 {
            let name = match draw {
                d if d < 0.45 => "rock.block-1",
                d if d < 0.85 => "rock.block-2",
                _ => "rock.outcrop",
            };
            self.put(name, at, (dice.between(0.5, 1.05), tint * 0.9), dice);
        }
    }

    /// Reeds and lilies, but where somebody will want to cross.
    fn plant_water(&mut self, scenario: &Scenario, dice: &mut Dice) {
        use siege_sim::moat::{FAR, NEAR};
        let Some(moat) = &scenario.structure.moat else {
            return;
        };
        let mut ways = Vec::new();
        for engine in &scenario.engines {
            match engine {
                EngineSpec::Ram(ram) => ways.push(ram.route.to),
                EngineSpec::Tower(tower) => ways.extend(tower.stretches.iter().map(|s| s.route.to)),
                EngineSpec::Trebuchet(_) => {}
            }
        }
        let count = moat.outline.len();
        for side in (0..count).filter(|&side| moat.sides[side]) {
            let (from, to) = (moat.outline[side], moat.outline[(side + 1) % count]);
            let length = (to - from).length();
            let along = (to - from).unit();
            let out = Vector(-along.2, 0.0, along.0);
            let mut far = -5.0;
            while far < length + 5.0 {
                far += dice.between(0.5, 1.6);
                let edge = dice.next();
                let across = match edge {
                    // At the outer bank, or the wall's, or out in the water.
                    e if e < 0.62 => FAR - dice.between(-0.2, 0.6),
                    e if e < 0.8 => NEAR + dice.between(-0.1, 0.5),
                    _ => dice.between(NEAR + 0.9, FAR - 0.9),
                };
                let at = from + along * far + out * across;
                let at = Vec2::new(at.0, at.2);
                let depth = self.ground.depth(at.x, at.y);
                let clumped = self.ground.noise(at.x, at.y, 7.0) + dice.between(-0.4, 0.4);
                let crossed = ways.iter().any(|way| {
                    let ahead = Vec2::new(way.yaw.sin(), way.yaw.cos());
                    let off = at - Vec2::new(way.origin.0, way.origin.2);
                    off.dot(ahead.perp()).abs() < 3.0 && (0.0..12.0).contains(&off.dot(ahead))
                });
                if clumped < 0.0 || crossed {
                    continue;
                }
                let draw = dice.next();
                let (name, size) = if depth > 0.6 && edge >= 0.8 {
                    ("water.lilies", dice.between(0.7, 1.1))
                } else if (0.08..0.6).contains(&depth) {
                    match draw {
                        d if d < 0.35 => ("water.reeds", dice.between(0.40, 0.62)),
                        d if d < 0.75 => ("water.rushes", dice.between(0.6, 1.0)),
                        _ => ("water.sedge", dice.between(0.6, 1.0)),
                    }
                } else {
                    continue;
                };
                let tint = Vec3::splat(dice.between(0.8, 1.1));
                self.put(name, at, (size, tint), dice);
                if name == "water.lilies"
                    && let Some(lily) = self.laid.planted.last_mut()
                {
                    let up = WATER + 0.01 - lily.at.y;
                    lily.place = Mat4::from_translation(Vec3::Y * up) * lily.place;
                }
            }
        }
    }

    /// Pitches the camp.
    fn pitch(&mut self, world: &mut World, kit: &Kit, scenario: &Scenario) {
        for (name, at, yaw, _) in camp::places(scenario) {
            let layers = kit.land().get(name).and_then(|thing| thing.levels.first());
            for &(layer, shadow) in layers.into_iter().flatten() {
                self.laid.instances.push(world.add_instance(Instance {
                    shadow,
                    ..instance(layer.mesh, layer.material, camp::stand(at, yaw))
                }));
            }
        }
    }

    /// Has something grow at a place, so large and of such a colour.
    fn put(&mut self, name: &str, at: Vec2, (size, tint): (f32, Vec3), dice: &mut Dice) {
        let sunk = if name.starts_with("rock.") {
            0.18
        } else {
            0.05
        };
        let at = Vec3::new(at.x, self.ground.height(at.x, at.y) - sunk * size, at.y);
        self.laid.planted.push(Planted {
            kind: kind_of(name),
            at,
            size,
            place: Mat4::from_translation(at)
                * Mat4::from_rotation_y(dice.between(0.0, std::f32::consts::TAU))
                * Mat4::from_scale(Vec3::splat(size)),
            tint,
            level: usize::MAX,
            drawn: Vec::new(),
        });
    }
}

/// The pasture, cropped by beasts, what grew high in it, and the manor's grain.
fn species() -> [GrassSpecies; 3] {
    [
        GrassSpecies {
            density: 900.0,
            height: [0.05, 0.15],
            dryness: 0.30,
            tip_color: Vec3::new(0.21, 0.31, 0.065),
            root_color: Vec3::new(0.030, 0.055, 0.014),
            ..GrassSpecies::SHORT
        },
        GrassSpecies {
            density: 520.0,
            height: [0.16, 0.42],
            dryness: 0.38,
            tip_color: Vec3::new(0.25, 0.34, 0.075),
            ..GrassSpecies::MEADOW
        },
        GrassSpecies {
            density: 420.0,
            height: [0.55, 0.85],
            clumping: 0.35,
            cover_clumping: 0.3,
            tip_color: Vec3::new(0.52, 0.40, 0.14),
            root_color: Vec3::new(0.16, 0.13, 0.045),
            dry_color: Vec3::new(0.55, 0.40, 0.16),
            ..GrassSpecies::TALL_DRY
        },
    ]
}

/// What flowers in the high grass, in drifts of a colour each.
fn flowers(kit: &Kit) -> Vec<ScatterSpecies> {
    let kinds = [
        ("flower.yellow", 0.34),
        ("flower.white", 0.38),
        ("flower.red", 0.14),
    ];
    let kinds = kinds.into_iter().filter_map(|(name, coverage)| {
        let growth = kit.land().get(name)?;
        let levels = growth.levels.iter().zip([26.0, 80.0]);
        let levels = levels.map(|(parts, distance)| ScatterLevel {
            parts: parts
                .iter()
                .map(|(layer, _)| (layer.mesh, layer.material))
                .collect(),
            distance,
        });
        Some(ScatterSpecies {
            coverage,
            scale: [0.45, 0.8],
            drift_size: 5.0,
            grass: None,
            lushness: 0.0,
            tint: Vec3::splat(2.0),
            near: 30.0,
            distance: 80.0,
            ..ScatterSpecies::flowers(levels.collect(), 0.55)
        })
    });
    kinds.collect()
}

/// The colour a place's ground is multiplied by, or without the kit its own.
fn color(spot: &Spot, grown: bool) -> Vec3 {
    let bare = (spot.earth.max(spot.mud).max(spot.straw).max(spot.litter)).min(1.0);
    if grown {
        // Earth, straw and litter keep the colours they have; mud under water is dark.
        let wet = 1.0 - 0.45 * (spot.depth / 0.3).min(1.0);
        let other = Vec3::splat(0.86).lerp(Vec3::new(0.42, 0.52, 0.55), spot.litter);
        return spot.tint.lerp(other, bare) * wet;
    }
    let turf = Vec3::new(0.26, 0.30, 0.13) * spot.tint;
    turf.lerp(Vec3::new(0.44, 0.345, 0.235), spot.earth.max(spot.straw))
        .lerp(Vec3::new(0.205, 0.17, 0.12), spot.mud.max(spot.litter))
}

/// How the ground within `reach` of the castle's middle is worn, as the layers' masks.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn wear(ground: &Ground, reach: f32, texels: usize) -> TextureData {
    let level: Vec<u8> = (0..texels * texels)
        .flat_map(|i| {
            let (column, row) = (i % texels, i / texels);
            let at = |n: usize| ((n as f32 + 0.5) / texels as f32 * 2.0 - 1.0) * reach;
            // The rim is repeated for ever.
            if column.min(row) == 0 || column.max(row) == texels - 1 {
                return [0; 4];
            }
            let spot = ground.spot(at(column), at(row));
            [spot.earth, spot.mud, spot.straw, spot.litter]
                .map(|share| (share.clamp(0.0, 1.0) * 255.0) as u8)
        })
        .collect();
    let mut levels = vec![level];
    let mut side = texels;
    while side > 1 {
        let (fine, half) = (&levels[levels.len() - 1], side / 2);
        let coarse = (0..half * half)
            .flat_map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                std::array::from_fn::<u8, 4, _>(|c| {
                    let at = |x: usize, y: usize| u32::from(fine[(y * side + x) * 4 + c]);
                    ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4) as u8
                })
            })
            .collect();
        levels.push(coarse);
        side = half;
    }
    TextureData {
        width: texels as u32,
        height: texels as u32,
        format: TextureFormat::Rgba8Unorm,
        levels,
        sampler: Sampler {
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    }
}

/// A mesh of a grid of `columns`×`rows` corners, `at` saying where each is; its wear is known
/// within `reach`.
fn grid(
    (columns, rows): (u32, u32),
    (reach, grown): (f32, bool),
    ground: &Ground,
    at: impl Fn(u32, u32) -> Vec2,
) -> MeshData {
    let mut mesh = MeshData::default();
    for row in 0..rows {
        for column in 0..columns {
            let at = at(column, row);
            let spot = ground.spot(at.x, at.y);
            mesh.positions.push(Vec3::new(at.x, spot.height, at.y));
            mesh.uvs.push(if grown {
                at / (2.0 * reach) + 0.5
            } else {
                at / 7.0
            });
            mesh.colors.push(color(&spot, grown).extend(1.0));
        }
    }
    for row in 0..rows - 1 {
        for column in 0..columns - 1 {
            let p = row * columns + column;
            let q = p + columns;
            mesh.indices.extend([p, q, p + 1, p + 1, q, q + 1]);
        }
    }
    mesh.normals = vec![Vec3::ZERO; mesh.positions.len()];
    for corners in mesh.indices.chunks(3) {
        let [a, b, c] = [corners[0], corners[1], corners[2]].map(|i| mesh.positions[i as usize]);
        let normal = (b - a).cross(c - a);
        for &i in corners {
            mesh.normals[i as usize] += normal;
        }
    }
    for normal in &mut mesh.normals {
        *normal = normal.normalize_or(Vec3::Y);
    }
    if !grown {
        mesh.generate_tangents()
            .expect("the ground has texture coordinates");
    }
    mesh
}

#[allow(clippy::cast_precision_loss)]
fn field_mesh(ground: &Ground, grown: bool) -> MeshData {
    // Cells grow outwards: a third of a metre in the middle, a metre and a half at the rim.
    let spread = |i: u32| {
        let s = i as f32 / CELLS as f32 * 2.0 - 1.0;
        s * (0.42 + 0.58 * s * s) * FIELD
    };
    let corners = (CELLS + 1, CELLS + 1);
    grid(corners, (FIELD, grown), ground, |column, row| {
        Vec2::new(spread(column), spread(row))
    })
}

/// Rings around the field: the first is its rim, the others round to circles as they widen.
#[allow(clippy::cast_precision_loss)]
fn land_mesh(ground: &Ground, grown: bool) -> MeshData {
    let rim = |i: u32| {
        let side = i % AROUND / (AROUND / 4);
        let along = (i % (AROUND / 4)) as f32 / (AROUND / 4) as f32 * 2.0 - 1.0;
        match side {
            0 => Vec2::new(-1.0, along),
            1 => Vec2::new(along, 1.0),
            2 => Vec2::new(1.0, -along),
            _ => Vec2::new(-along, -1.0),
        }
    };
    let widest = LAND / FIELD;
    let corners = (AROUND + 1, RINGS + 1);
    let mut mesh = grid(corners, (LAND_WEAR, grown), ground, |column, row| {
        let rim = rim(column);
        let out = widest.powf(row as f32 / RINGS as f32);
        let round = (row as f32 / 10.0).min(1.0);
        rim.lerp(rim.normalize() * 1.25, round) * out * FIELD
    });
    // The seam's normals meet.
    let columns = (AROUND + 1) as usize;
    for row in 0..=RINGS as usize {
        let (first, last) = (row * columns, row * columns + columns - 1);
        let normal = (mesh.normals[first] + mesh.normals[last]).normalize_or(Vec3::Y);
        (mesh.normals[first], mesh.normals[last]) = (normal, normal);
    }
    mesh
}

/// The water's face: wherever its bed is lower.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn surface(ground: &Ground) -> MeshData {
    const CELL: f32 = 0.6;
    let mut mesh = MeshData::default();
    let cells = ((ground.reach() + 14.0) / CELL).ceil() as i32;
    for row in -cells..cells {
        for column in -cells..cells {
            let corners = [(0, 0), (0, 1), (1, 0), (1, 1)]
                .map(|(i, j)| Vec2::new((column + i) as f32, (row + j) as f32) * CELL);
            if corners.iter().all(|at| ground.depth(at.x, at.y) < 0.04) {
                continue;
            }
            let first = u32::try_from(mesh.positions.len()).expect("a small mesh");
            for at in corners {
                mesh.positions.push(Vec3::new(at.x, WATER, at.y));
                mesh.normals.push(Vec3::Y);
                mesh.uvs.push(at);
                mesh.colors.push(Vec3::ONE.extend(1.0));
            }
            mesh.indices
                .extend([0, 1, 2, 2, 1, 3].map(|corner| first + corner));
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::Difficulty;

    /// Needs `scripts/fetch-kits.sh`, which CI runs first.
    #[test]
    fn the_pinned_field_has_all_that_grows_and_lies_about() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/siege-field/kit.tar"
        );
        let Ok(tar) = std::fs::read(path) else {
            assert!(std::env::var_os("CI").is_none(), "no {path}");
            return;
        };
        let land = crate::kit::Land::read(&tar).unwrap();
        let grown = land.hang(&mut World::mirrored());
        let camp = camp::places(&Scenario::castle(1, Difficulty::Normal));
        let laid = [
            "fascine-a",
            "fascine-b",
            "planks-a",
            "planks-b",
            "rope",
            "hanger",
        ];
        let laid = laid.map(|name| format!("thing.{name}"));
        let flowers = ["yellow", "white", "red"].map(|name| format!("flower.{name}"));
        let named = KINDS.into_iter().chain(camp.iter().map(|place| place.0));
        for name in named.map(str::to_owned).chain(laid).chain(flowers) {
            let growth = grown.get(&name).unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(growth.levels.len(), growth.ends.len() + 1, "{name}");
        }
        assert!(grown.rope(Vec3::ZERO, Vec3::Y * 3.2, 0.03).is_some());
        let clips = land.movements();
        for name in super::super::acting::MOVEMENTS {
            assert!(clips.contains_key(name), "nobody can {name}");
        }
        assert!((clips["walk"].stride - 1.36).abs() < 0.1 && !clips["die-a"].loops);
    }

    #[test]
    fn the_land_goes_on_from_the_field_without_a_gap() {
        let scenario = Scenario::castle(3, Difficulty::Normal);
        let ground = Ground::new(&scenario);
        let land = land_mesh(&ground, true);
        let faces_up = land.normals.iter().all(|normal| normal.y > 0.0);
        assert!(faces_up, "the rings are wound the wrong way");
        for at in &land.positions[..=AROUND as usize] {
            assert!((at.x.abs().max(at.z.abs()) - FIELD).abs() < 1e-2, "{at}");
        }
        assert!(land.positions.iter().any(|at| at.y > 40.0), "no hills");
    }
}
