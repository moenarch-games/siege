//! The country around the siege: turf worn to earth where people walk, low hills on the horizon
//! and woods. None of it is in the simulation, whose ground is flat; where stones land it is.

use super::instance;
use crate::kit::Palette;
use crate::shape::{Dice, Shaper};
use noise_kernels::{Permutation, simplex2};
use render_engine::glam::{Mat4, Vec2, Vec3};
use render_engine::world::{Appearance, Instance, InstanceId, MeshId, ShadowCasting, World};
use siege_sim::{Blueprint, Scenario};

/// Flat out to here from the castle's middle (metres), and how far the ground reaches.
const FLAT: f32 = 175.0;
const REACH: f32 = 420.0;
const CELLS: u32 = 300;
const TREES: u32 = 420;

/// See the module.
pub struct Country {
    ground: (InstanceId, MeshId),
    /// Grass and stones along the walls' feet and the track, of which there are a few models.
    litter: Vec<InstanceId>,
    tufts: [MeshId; TUFTS],
    rocks: [MeshId; 2],
}

const TUFTS: usize = 3;

impl Country {
    pub fn new(world: &mut World, palette: &Palette, scenario: &Scenario) -> Self {
        let lattice = Permutation::from_seed(5);
        plant(world, palette, &lattice);
        let tufts = [1, 2, 3].map(|seed| world.add_mesh(&tuft(seed).finish()));
        let rocks = [1, 2].map(|seed| {
            let mut rock = Shaper::new(1.0);
            rock.stone(1.0, 0.35, 70 + seed);
            world.add_mesh(&rock.finish())
        });
        let mut this = Self {
            ground: lay(world, palette, &lattice, scenario),
            litter: Vec::new(),
            tufts,
            rocks,
        };
        this.strew(world, palette, &lattice, scenario);
        this
    }

    /// Lays the ground of another castle.
    pub fn begin(&mut self, world: &mut World, palette: &Palette, scenario: &Scenario) {
        world.remove_instance(self.ground.0);
        world.remove_mesh(self.ground.1);
        for instance in self.litter.drain(..) {
            world.remove_instance(instance);
        }
        let lattice = Permutation::from_seed(5);
        self.ground = lay(world, palette, &lattice, scenario);
        self.strew(world, palette, &lattice, scenario);
    }

    /// Grass that was never cut close under the walls and beside the track, and stones that came
    /// off them, so that neither ends in a line.
    fn strew(
        &mut self,
        world: &mut World,
        palette: &Palette,
        lattice: &Permutation,
        scenario: &Scenario,
    ) {
        let mut dice = Dice::new(scenario.seed.unwrap_or(0));
        let feet = Feet::new(&scenario.structure);
        let mut spots: Vec<(Vec2, f32)> = Vec::new();
        for &(at, out) in &feet.outer {
            for _ in 0..4 {
                let off = dice.between(0.38, 1.0);
                let along = dice.between(-0.7, 0.7);
                spots.push((at + out * off + out.perp() * along, off));
            }
        }
        for _ in 0..500 {
            let z = dice.between(5.0, 75.0);
            let side = if dice.next() > 0.5 { 1.0 } else { -1.0 };
            let x = track_middle(lattice, z) + side * dice.between(1.3, 3.4);
            spots.push((Vec2::new(x, z), 1.0));
        }
        for (at, off) in spots {
            // In clumps, and nowhere that men come and go or water lies.
            if wet(&scenario.structure, at.x, at.y) > 0.0
                || noise(lattice, at.x, at.y, 4.5) < dice.between(-0.7, 0.5)
                || feet.distance(at) < 0.3
                || track(lattice, at.x, at.y) > if off < 1.0 { 0.3 } else { 0.8 }
            {
                continue;
            }
            let rise = scenario
                .structure
                .mound
                .as_ref()
                .map_or(0.0, |mound| mound.height_at(at.x, at.y));
            let turn = Mat4::from_rotation_y(dice.between(0.0, std::f32::consts::TAU));
            let ground = Mat4::from_translation(Vec3::new(at.x, rise - 0.02, at.y)) * turn;
            let shade = dice.between(0.75, 1.15);
            let (mesh, material, size, tint) = if dice.next() < 0.14 {
                let size = dice.between(0.05, 0.15);
                let grey = Vec3::new(0.40, 0.37, 0.32) * shade;
                (
                    self.rocks[usize::from(dice.next() > 0.5)],
                    palette.ground,
                    size,
                    grey,
                )
            } else {
                let kind = if dice.next() < 0.45 {
                    0
                } else {
                    1 + usize::from(dice.next() > 0.5)
                };
                let dry = Vec3::new(shade * dice.between(0.95, 1.35), shade, shade);
                (
                    self.tufts[kind],
                    palette.leaves,
                    dice.between(0.6, 1.25),
                    dry,
                )
            };
            self.litter.push(world.add_instance(Instance {
                shadow: ShadowCasting::NONE,
                appearance: Appearance {
                    tint,
                    ..Appearance::DEFAULT
                },
                ..instance(mesh, material, ground * Mat4::from_scale(Vec3::splat(size)))
            }));
        }
    }
}

/// Where the walls stand on the ground.
struct Feet {
    /// The middle of every bottom block and the way it faces: out of the castle.
    outer: Vec<(Vec2, Vec2)>,
    /// By square metre, how near the next block is.
    near: std::collections::HashMap<(i32, i32), Vec<Vec2>>,
}

impl Feet {
    fn new(structure: &Blueprint) -> Self {
        let mut this = Self {
            outer: Vec::new(),
            near: std::collections::HashMap::new(),
        };
        for block in &structure.blocks {
            let stone = matches!(block.part.spec().class, siege_sim::parts::Class::Stone);
            if !stone || block.place.course != 0 {
                continue;
            }
            let at = Vec2::new(block.position.0, block.position.2);
            let out = Vec2::new(block.yaw.sin(), block.yaw.cos());
            let along = out.perp();
            let half = block.part.single().unwrap_or(siege_sim::Vector::ZERO);
            // Some blocks reach further along the wall than into it.
            let reach = Vec2::new((half.0 - 0.3).max(0.0), (half.2 - 0.3).max(0.0));
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let part = at + along * (reach.x * x) + out * (reach.y * z);
                this.near.entry(Self::cell(part)).or_default().push(part);
            }
            this.outer.push((at + out * reach.y, out));
        }
        this
    }

    #[allow(clippy::cast_possible_truncation)]
    fn cell(at: Vec2) -> (i32, i32) {
        ((at.x / 3.0).floor() as i32, (at.y / 3.0).floor() as i32)
    }

    /// How far `at` is from the next wall's face, no more than 3 m.
    fn distance(&self, at: Vec2) -> f32 {
        let (x, z) = Self::cell(at);
        let mut nearest = 3.3f32;
        for near in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, z + j))) {
            for part in self.near.get(&near).into_iter().flatten() {
                nearest = nearest.min((*part - at).length());
            }
        }
        (nearest - 0.3).max(0.0)
    }
}

/// How deep in the water before a wall a place is, 0 to 1; its banks slope.
fn wet(structure: &Blueprint, x: f32, z: f32) -> f32 {
    let moat = structure.moat.as_ref();
    moat.map_or(0.0, |moat| {
        let within = moat.within(siege_sim::Vector(x, 0.0, z));
        ((within + 0.4) / 0.9).clamp(0.0, 1.0)
    })
}

/// Where the track to the gate runs, `z` metres before it.
fn track_middle(lattice: &Permutation, z: f32) -> f32 {
    3.0 * noise(lattice, z, 0.0, 45.0) * ((z - 20.0) / 40.0).clamp(0.0, 1.0)
}

/// How trodden the track is at a point, 0 to 1: widest before the gate.
fn track(lattice: &Permutation, x: f32, z: f32) -> f32 {
    let wide = 1.9 + 2.2 * (1.0 - (z - 5.0) / 14.0).clamp(0.0, 1.0);
    let off = (x - track_middle(lattice, z)) / wide;
    (1.35 - off.abs() + 0.35 * noise(lattice, x, z, 3.0)).clamp(0.0, 1.0)
        * ((z - 1.0) / 2.0).clamp(0.0, 1.0)
}

/// A tuft of grass: the first kind tall, the others broad and low.
fn tuft(seed: u32) -> Shaper {
    let mut tuft = Shaper::new(1.0);
    let mut dice = Dice::new(500 + seed);
    let (blades, tall, wide) = if seed == 1 {
        (16, 0.34, 0.13)
    } else {
        (20, 0.17, 0.24)
    };
    for _ in 0..blades {
        let turn = dice.between(0.0, std::f32::consts::TAU);
        let way = Vec3::new(turn.cos(), 0.0, turn.sin());
        let foot = way * dice.between(0.0, wide);
        let tip = foot + way * dice.between(0.05, 0.22) + Vec3::Y * dice.between(0.5, 1.0) * tall;
        tuft.tint(Vec3::new(0.21, 0.27, 0.09) * dice.between(0.7, 1.3));
        tuft.bar(foot, tip, (0.014, 0.002), 3);
    }
    tuft
}

fn noise(lattice: &Permutation, x: f32, z: f32, size: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let value = simplex2(lattice, f64::from(x / size), f64::from(z / size)) as f32;
    value
}

/// The hills' height; the field between them is flat.
fn hill(lattice: &Permutation, x: f32, z: f32) -> f32 {
    let far = (Vec2::new(x, z).length() - FLAT).max(0.0);
    let rise = (far / 160.0).min(1.0);
    rise * rise * (36.0 + 17.0 * noise(lattice, x, z, 130.0))
        + rise * 2.0 * noise(lattice, x, z, 40.0)
}

/// The ground of `scenario`: its mound, the ward and the engine's places worn to earth, and a
/// track to the gate.
fn lay(
    world: &mut World,
    palette: &Palette,
    lattice: &Permutation,
    scenario: &Scenario,
) -> (InstanceId, MeshId) {
    let noise = |x: f32, z: f32, size: f32| noise(lattice, x, z, size);
    let structure = &scenario.structure;
    // How far the castle reaches from its middle, towards any side.
    let reach = structure
        .blocks
        .iter()
        .map(|block| Vec2::new(block.position.0, block.position.2).length())
        .fold(8.0, f32::max);
    let feet = Feet::new(structure);
    let mut ground = Shaper::new(7.0);
    #[allow(clippy::cast_precision_loss)]
    ground.sheet(CELLS, CELLS, |column, row| {
        // Cells grow outwards: two thirds of a metre in the middle, a dozen at the rim.
        let spread = |i: u32| {
            let s = i as f32 / CELLS as f32 * 2.0 - 1.0;
            s * (0.24 + 0.76 * s * s) * REACH
        };
        let (x, z) = (spread(column), spread(row));
        let worn = |at: Vec2, size: f32| {
            let off = (Vec2::new(x, z) - at).length() / size;
            (1.35 - off + 0.35 * noise(x, z, 5.0)).clamp(0.0, 1.0)
        };
        let track = track(lattice, x, z);
        // Two ruts of the carts that went in and out.
        let rut = (x - track_middle(lattice, z)).abs() - 0.75;
        let rut = track * (1.0 - (rut / 0.45).abs()).max(0.0) * ((z - 6.0) / 6.0).clamp(0.0, 1.0);
        // Bare, damp ground with crumbled mortar along the walls.
        let away = feet.distance(Vec2::new(x, z));
        let foot = (1.25 - away / 1.1 + 0.5 * noise(x, z, 2.6)).clamp(0.0, 1.0);
        let ward = worn(Vec2::ZERO, reach * 0.95);
        let earth = scenario
            .stations
            .iter()
            .map(|station| worn(Vec2::new(station.foot.0, station.foot.2), 7.0))
            .fold(ward.max(0.9 * track), f32::max);
        let rise = structure
            .mound
            .as_ref()
            .map_or(0.0, |mound| mound.height_at(x, z));
        let height = rise + hill(lattice, x, z);
        let patch = 0.5 + 0.3 * noise(x, z, 34.0) + 0.2 * noise(x, z, 9.0);
        let turf = Vec3::new(0.17, 0.27, 0.085).lerp(Vec3::new(0.34, 0.38, 0.15), patch);
        // Dry earth is pale, wet earth dark; both wear in patches.
        let dust = Vec3::new(0.44, 0.345, 0.235) * (1.0 + 0.16 * noise(x, z, 6.0) - 0.3 * rut);
        let mire = Vec3::new(0.205, 0.17, 0.12);
        // Still water, a little paler where the sky lies on it.
        let water = Vec3::new(0.035, 0.085, 0.105) * (1.0 + 0.25 * noise(x, z, 7.0));
        let wet = wet(structure, x, z);
        let color = turf
            .lerp(dust, (earth * 1.15).min(0.95))
            .lerp(mire, foot * (0.75 - 0.3 * track))
            .lerp(mire, (3.0 * wet).min(1.0))
            .lerp(water, (2.0 * wet - 1.0).max(0.0));
        (Vec3::new(x, height - 0.08 * wet, z), Vec2::new(x, z), color)
    });
    let mesh = world.add_mesh(&ground.finish());
    let instance = world.add_instance(Instance {
        shadow: ShadowCasting::NONE,
        ..instance(mesh, palette.ground, Mat4::IDENTITY)
    });
    (instance, mesh)
}

/// Woods with clearings around the field, out of the engine's way on every side.
fn plant(world: &mut World, palette: &Palette, lattice: &Permutation) {
    let kinds = [conifer(1), conifer(2), broadleaf(3), broadleaf(4)]
        .map(|tree| world.add_mesh(&tree.finish()));
    let mut dice = Dice::new(99);
    let mut planted = 0;
    while planted < TREES {
        let turn = dice.between(0.0, std::f32::consts::TAU);
        let away = dice.between(118.0, 340.0);
        let (x, z) = (turn.sin() * away, turn.cos() * away);
        planted += 1;
        if noise(lattice, x, z, 55.0) < dice.between(-0.5, 0.6) {
            continue;
        }
        let kind =
            usize::from(noise(lattice, z, x, 80.0) > 0.0) * 2 + usize::from(dice.next() > 0.5);
        let place = Mat4::from_translation(Vec3::new(x, hill(lattice, x, z) - 0.2, z))
            * Mat4::from_rotation_y(turn * 9.0)
            * Mat4::from_scale(Vec3::splat(dice.between(0.75, 1.35)));
        let shade = dice.between(0.75, 1.2);
        world.add_instance(Instance {
            appearance: Appearance {
                tint: Vec3::new(shade * dice.between(0.9, 1.2), shade, shade),
                ..Appearance::DEFAULT
            },
            ..instance(kinds[kind], palette.leaves, place)
        });
    }
}

fn trunk(tree: &mut Shaper, height: f32) {
    tree.tint(Vec3::new(0.12, 0.085, 0.055));
    tree.bar(Vec3::ZERO, Vec3::Y * height, (0.28, 0.16), 6);
}

fn conifer(seed: u32) -> Shaper {
    let mut tree = Shaper::new(1.0);
    let mut dice = Dice::new(seed);
    trunk(&mut tree, 2.5);
    let mut base = 1.4;
    for tier in 0..4u8 {
        let size = 2.3 - 0.45 * f32::from(tier);
        let sway = Vec3::new(dice.between(-0.15, 0.15), 0.0, dice.between(-0.15, 0.15));
        tree.tint(Vec3::new(0.035, 0.075, 0.032) * (0.8 + 0.12 * f32::from(tier)));
        tree.bar(
            Vec3::Y * base + sway,
            Vec3::Y * (base + size * 1.45),
            (size, 0.03),
            9,
        );
        base += size * 0.75;
    }
    tree
}

fn broadleaf(seed: u32) -> Shaper {
    let mut tree = Shaper::new(1.0);
    let mut dice = Dice::new(seed);
    trunk(&mut tree, 3.5);
    for i in 0..5u32 {
        let at = Vec3::new(
            dice.between(-1.5, 1.5),
            dice.between(3.6, 6.2),
            dice.between(-1.5, 1.5),
        );
        let size = dice.between(1.5, 2.4);
        let mut crown = Shaper::new(1.0);
        crown.tint(Vec3::new(0.075, 0.125, 0.032) * dice.between(0.8, 1.25));
        crown.stone(size, 0.3, seed * 10 + i);
        tree.append(crown.unfinished(), Mat4::from_translation(at));
    }
    tree
}
