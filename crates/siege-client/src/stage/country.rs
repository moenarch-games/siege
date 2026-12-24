//! The country around the siege: turf worn to earth where people walk, low hills on the horizon
//! and woods. None of it is in the simulation, whose ground is flat; where stones land it is.

use super::{Palette, instance, vec3};
use crate::shape::{Dice, Shaper};
use noise_kernels::{Permutation, simplex2};
use render_engine::glam::{Mat4, Vec2, Vec3};
use render_engine::world::{Appearance, Instance, ShadowCasting, World};
use siege_sim::Siege;

/// Flat out to here from the field's middle (metres), and how far the ground reaches.
const FLAT: f32 = 175.0;
const REACH: f32 = 420.0;
const CELLS: u32 = 220;
const TREES: u32 = 420;

pub fn build(world: &mut World, palette: &Palette, siege: &Siege) {
    let engine = vec3(siege.scenario().engine_foot);
    let lattice = Permutation::from_seed(5);
    let noise = |x: f32, z: f32, size: f32| -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        let value = simplex2(&lattice, f64::from(x / size), f64::from(z / size)) as f32;
        value
    };
    let middle = engine * 0.5;
    let height = |x: f32, z: f32| {
        let far = (Vec2::new(x - middle.x, z - middle.z).length() - FLAT).max(0.0);
        let rise = (far / 160.0).min(1.0);
        rise * rise * (36.0 + 17.0 * noise(x, z, 130.0)) + rise * 2.0 * noise(x, z, 40.0)
    };
    let mut ground = Shaper::new(7.0);
    #[allow(clippy::cast_precision_loss)]
    ground.sheet(CELLS, CELLS, |column, row| {
        // Cells grow outwards: a metre in the middle, a dozen at the rim.
        let spread = |i: u32| {
            let s = i as f32 / CELLS as f32 * 2.0 - 1.0;
            s * (0.32 + 0.68 * s * s) * REACH
        };
        let (x, z) = (middle.x + spread(column), middle.z + spread(row));
        let worn = |at: Vec3, across: f32, along: f32| {
            let off = Vec2::new((x - at.x) / across, (z - at.z) / along).length();
            (1.35 - off + 0.35 * noise(x, z, 5.0)).clamp(0.0, 1.0)
        };
        let track = {
            let bend = x - middle.x - 11.0 - 5.0 * noise(z, 0.0, 60.0);
            (1.2 - (bend / 2.4).abs() + 0.3 * noise(x, z, 4.0)).clamp(0.0, 1.0)
                * f32::from(u8::from(z > 8.0))
        };
        let earth = worn(engine, 7.0, 10.0)
            .max(worn(Vec3::ZERO, 15.0, 5.5))
            .max(0.8 * track);
        let patch = 0.5 + 0.3 * noise(x, z, 34.0) + 0.2 * noise(x, z, 9.0);
        let turf = Vec3::new(0.17, 0.27, 0.085).lerp(Vec3::new(0.34, 0.38, 0.15), patch);
        let color = turf.lerp(Vec3::new(0.40, 0.31, 0.21), earth * 0.9);
        (Vec3::new(x, height(x, z), z), Vec2::new(x, z), color)
    });
    let mesh = world.add_mesh(&ground.finish());
    world.add_instance(Instance {
        shadow: ShadowCasting::NONE,
        ..instance(mesh, palette.ground, Mat4::IDENTITY)
    });

    let kinds = [conifer(1), conifer(2), broadleaf(3), broadleaf(4)]
        .map(|tree| world.add_mesh(&tree.finish()));
    let mut dice = Dice::new(99);
    let mut planted = 0;
    while planted < TREES {
        let turn = dice.between(0.0, std::f32::consts::TAU);
        let away = dice.between(85.0, 330.0);
        let (x, z) = (middle.x + turn.sin() * away, middle.z + turn.cos() * away);
        // Woods with clearings, and open ground around the field and down the range.
        let open = x.abs() < 48.0 && z > -95.0;
        planted += 1;
        if open || noise(x, z, 55.0) < dice.between(-0.5, 0.6) {
            continue;
        }
        let kind = usize::from(noise(z, x, 80.0) > 0.0) * 2 + usize::from(dice.next() > 0.5);
        let place = Mat4::from_translation(Vec3::new(x, height(x, z) - 0.2, z))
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
