//! The besiegers' camp behind where the trebuchet first stands: tents, a fire, a cart and what a
//! siege is fed with. It is there for the eye; nobody in the simulation knows of it.

use super::ground::flat;
use render_engine::glam::{Mat4, Vec2, Vec3};
use siege_sim::Scenario;

/// What stands where: its name in the kit, how far to the right of the way out from the castle and
/// how far behind the engine, how far it is turned (radians), and how far around it is trampled.
const THINGS: [(&str, f32, f32, f32, f32); 24] = [
    ("thing.pavilion", -25.0, 17.0, 0.7, 3.4),
    ("thing.tent-a", -19.0, 5.0, 1.1, 2.6),
    ("thing.tent-b", -26.5, 5.5, 0.5, 2.6),
    ("thing.tent-b", -33.5, 11.0, 0.9, 2.6),
    ("thing.tent-a", 22.0, 15.0, -0.8, 2.6),
    ("thing.tent-b", 28.5, 9.0, -1.2, 2.6),
    ("thing.fire", -20.5, 11.5, 0.0, 2.4),
    ("thing.log-seats", -20.5, 11.5, 0.4, 0.0),
    ("thing.fire", 23.0, 7.5, 1.0, 2.0),
    ("thing.log-seats", 23.0, 7.5, 2.6, 0.0),
    ("camp.cart", 9.6, 7.5, 2.3, 1.5),
    ("camp.log-stack", 12.6, 11.0, 0.4, 1.3),
    ("camp.log-stack", 13.6, 12.3, 0.5, 0.0),
    ("camp.chopping-block", 15.4, 9.2, 1.3, 1.2),
    ("camp.crate-stack", -15.5, 9.5, 0.6, 1.4),
    ("camp.barrel-group", -14.6, 12.6, 2.0, 1.2),
    ("camp.grain-sacks", -16.6, 13.4, 1.2, 1.0),
    ("camp.barrel-group", 26.8, 13.6, 0.3, 1.0),
    ("thing.hurdle", -8.4, -4.6, 0.25, 0.6),
    ("thing.hurdle", -10.3, -4.0, 0.42, 0.6),
    ("thing.hurdle", 8.8, -4.8, -0.3, 0.6),
    ("thing.stakes", -13.6, -3.4, 0.2, 0.7),
    ("thing.stakes", 11.6, -4.6, -0.15, 0.7),
    ("thing.stakes", 14.2, -4.2, -0.25, 0.7),
];

/// The camp's fires, for whoever feeds them.
#[must_use]
pub fn fires(scenario: &Scenario) -> Vec<Vec3> {
    let there = places(scenario).into_iter();
    let fires = there.filter(|(name, ..)| *name == "thing.fire");
    fires
        .map(|(_, at, ..)| Vec3::new(at.x, 0.16, at.y))
        .collect()
}

/// Every thing of the camp: its name, where it stands, how it is turned and how far it is trampled
/// around it.
#[must_use]
pub fn places(scenario: &Scenario) -> Vec<(&'static str, Vec2, f32, f32)> {
    let Some(station) = scenario
        .stations
        .first()
        .filter(|_| scenario.seed.is_some())
    else {
        return Vec::new();
    };
    let foot = flat(station.foot);
    let out = foot.normalize_or(Vec2::Y);
    // To the right as seen from behind the engine, towards the castle.
    let right = Vec2::new(out.y, -out.x);
    let yaw = out.x.atan2(out.y);
    THINGS
        .into_iter()
        .map(|(name, aside, behind, turn, worn)| {
            (name, foot + right * aside + out * behind, yaw + turn, worn)
        })
        .collect()
}

/// Where a thing of the camp stands, on level ground.
#[must_use]
pub fn stand(at: Vec2, yaw: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(at.x, 0.0, at.y)) * Mat4::from_rotation_y(yaw)
}
