//! The country around the siege: turf worn to earth where people walk, low hills on the horizon
//! and woods. None of it is in the simulation, whose ground is flat; where stones land it is.

use super::instance;
use crate::kit::Palette;
use crate::shape::{Dice, Shaper};
use noise_kernels::{Permutation, simplex2};
use render_engine::glam::{Mat4, Vec2, Vec3};
use render_engine::world::{Appearance, Instance, InstanceId, MeshId, ShadowCasting, World};
use siege_sim::Scenario;

/// Flat out to here from the castle's middle (metres), and how far the ground reaches.
const FLAT: f32 = 175.0;
const REACH: f32 = 420.0;
const CELLS: u32 = 220;
const TREES: u32 = 420;

/// See the module.
pub struct Country {
    ground: (InstanceId, MeshId),
}

impl Country {
    pub fn new(world: &mut World, palette: &Palette, scenario: &Scenario) -> Self {
        let lattice = Permutation::from_seed(5);
        plant(world, palette, &lattice);
        Self {
            ground: lay(world, palette, &lattice, scenario),
        }
    }

    /// Lays the ground of another castle.
    pub fn begin(&mut self, world: &mut World, palette: &Palette, scenario: &Scenario) {
        world.remove_instance(self.ground.0);
        world.remove_mesh(self.ground.1);
        self.ground = lay(world, palette, &Permutation::from_seed(5), scenario);
    }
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
    let mut ground = Shaper::new(7.0);
    #[allow(clippy::cast_precision_loss)]
    ground.sheet(CELLS, CELLS, |column, row| {
        // Cells grow outwards: a metre in the middle, a dozen at the rim.
        let spread = |i: u32| {
            let s = i as f32 / CELLS as f32 * 2.0 - 1.0;
            s * (0.32 + 0.68 * s * s) * REACH
        };
        let (x, z) = (spread(column), spread(row));
        let worn = |at: Vec2, size: f32| {
            let off = (Vec2::new(x, z) - at).length() / size;
            (1.35 - off + 0.35 * noise(x, z, 5.0)).clamp(0.0, 1.0)
        };
        let track = {
            let bend = x - 3.0 * noise(z, 0.0, 45.0) * ((z - 20.0) / 40.0).clamp(0.0, 1.0);
            (1.2 - (bend / 2.2).abs() + 0.3 * noise(x, z, 4.0)).clamp(0.0, 1.0)
                * ((z - 4.0) / 4.0).clamp(0.0, 1.0)
        };
        let ward = worn(Vec2::ZERO, reach * 0.95);
        let earth = scenario
            .stations
            .iter()
            .map(|station| worn(Vec2::new(station.foot.0, station.foot.2), 7.0))
            .fold(ward.max(0.85 * track), f32::max);
        let rise = structure
            .mound
            .as_ref()
            .map_or(0.0, |mound| mound.height_at(x, z));
        let height = rise + hill(lattice, x, z);
        let patch = 0.5 + 0.3 * noise(x, z, 34.0) + 0.2 * noise(x, z, 9.0);
        let turf = Vec3::new(0.17, 0.27, 0.085).lerp(Vec3::new(0.34, 0.38, 0.15), patch);
        let color = turf.lerp(Vec3::new(0.40, 0.31, 0.21), earth * 0.9);
        (Vec3::new(x, height, z), Vec2::new(x, z), color)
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
