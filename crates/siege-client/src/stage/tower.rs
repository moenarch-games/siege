//! A siege tower's looks: its base and wheels, three storeys stretched to its height, what hangs
//! before them, and its bridge, each where the simulation has it.

use super::Motion;
use super::crowd::{Things, ahead};
use crate::kit::Kit;
use render_engine::glam::{Mat4, Vec3};
use render_engine::world::World;
use siege_sim::Tower;
use siege_sim::engine::tower::{AXLES, HINGE, PLANK, STOREYS, TRACK, WHEEL};
use siege_sim::field::{BRIDGE, TOWER};
use std::f32::consts::FRAC_PI_2;

/// So far burnt a tower is black, and so sound a storey still has all its boards.
const CHARRED: f32 = 0.55;
const SOUND: f32 = 0.6;

pub fn show(
    things: &mut Things,
    world: &mut World,
    kit: &Kit,
    tower: &Tower,
    motion: &Motion,
    share: f32,
) {
    // Once it has fallen apart its timbers lie about as rubble.
    let Some(place) = motion.place(TOWER, share) else {
        return;
    };
    let burnt = tower.fire() > CHARRED;
    let mut put = |name: &str, at: Mat4| things.piece(world, kit, name, place * at * ahead());
    put("tower.base", Mat4::IDENTITY);
    // As the kit's wheels look along +X, they turn before they are turned ahead.
    let turned = Mat4::from_rotation_x(tower.rolled() / WHEEL);
    for (x, z) in [
        (-TRACK, -AXLES),
        (TRACK, -AXLES),
        (-TRACK, AXLES),
        (TRACK, AXLES),
    ] {
        put(
            "tower.wheel",
            Mat4::from_translation(Vec3::new(x, WHEEL, z)) * turned,
        );
    }
    let hides = tower.hides().round();
    for storey in 0..STOREYS {
        let (from, to) = (tower.floor(storey), tower.floor(storey + 1));
        let at = Mat4::from_translation(Vec3::Y * from)
            * Mat4::from_scale(Vec3::new(1.0, to - from, 1.0));
        let look = match tower.storeys()[storey] {
            sound if sound <= 0.0 => "staved",
            _ if burnt => "burnt",
            sound if sound < SOUND => "holed",
            _ => "whole",
        };
        put(&format!("tower.storey-{look}"), at);
        if hides > 0.0 && !burnt && look != "staved" {
            put(&format!("tower.hides-{hides}"), at);
        }
    }
    if hides > 0.0 && !burnt {
        put(&format!("tower.curtain-{hides}"), Mat4::IDENTITY);
    }
    let top = Mat4::from_translation(Vec3::Y * tower.height());
    let look = if burnt { "burnt" } else { "whole" };
    put(&format!("tower.top-{look}"), top);
    // The bridge lies along +X from its hinge, a longer one drawn out of the same planks.
    let plank = tower.plank().2;
    let drawn = ahead() * Mat4::from_scale(Vec3::new(plank / PLANK.2, 1.0, 1.0));
    if let Some(down) = motion.place(BRIDGE, share) {
        let hinge = down * Mat4::from_translation(Vec3::NEG_Z * plank);
        things.piece(world, kit, "tower.bridge", hinge * drawn);
    } else if tower.loss().is_none() {
        let hinge = Vec3::new(0.0, tower.height(), HINGE);
        let raised = Mat4::from_translation(hinge) * Mat4::from_rotation_x(-FRAC_PI_2);
        things.piece(world, kit, "tower.bridge", place * raised * drawn);
    }
}
