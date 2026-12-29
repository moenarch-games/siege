//! Marks on the ground that say what cannot be seen: how far the garrison's bows reach, and where
//! an engine on a tower is about to shoot, and which way a siege tower would take.

use super::crowd::Things;
use super::vec3;
use crate::kit::Kit;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{MaterialId, World};
use siege_sim::engine::tower::{DOCK, HALF, PLANK};
use siege_sim::moat::{FAR, LANE, NEAR};
use siege_sim::stretch::PARAPET_HEIGHT;
use siege_sim::{EngineState, Lands, Outcome, Siege, Stance, Tower, Vector};
use std::f32::consts::TAU;

/// The line is looked for in so many directions, as far as this, and anew after so many ticks.
const DIRECTIONS: usize = 144;
const FARTHEST: f32 = 130.0;
const EVERY: u64 = 30;

/// See the module.
#[derive(Default)]
pub struct Marks {
    things: Things,
    /// The line around where bows reach, and when it was drawn.
    line: Vec<Vec3>,
    drawn: Option<u64>,
}

impl Marks {
    pub fn clear(&mut self, world: &mut World) {
        self.things.begin();
        self.things.end(world);
        self.drawn = None;
    }

    pub fn show(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        reach: bool,
        chosen: Option<usize>,
    ) {
        self.things.begin();
        let playing = siege.outcome() == Outcome::Playing;
        if reach && playing && !siege.garrison().has_yielded() {
            let turn = siege.ticks() / EVERY;
            if self.drawn != Some(turn) {
                (self.line, self.drawn) = (reach_of(siege), Some(turn));
            }
            // Every other stretch: a dashed line.
            for i in (0..self.line.len()).step_by(2) {
                let (a, b) = (self.line[i], self.line[(i + 1) % self.line.len()]);
                if a.distance(b) < 14.0 {
                    self.stroke(world, kit, a, b, 0.09);
                }
            }
        }
        if let Some((number, tower)) = siege.tower()
            && playing
            && chosen == Some(number)
            && matches!(tower.state(), EngineState::Camped | EngineState::Rolling)
        {
            self.way(world, kit, siege, tower);
        }
        self.causeways(world, kit, siege);
        for target in siege.garrison().throwers().iter().filter_map(|t| t.target) {
            let at = on_ground(siege, target.0, target.2);
            let edge = |i: usize| {
                #[allow(clippy::cast_precision_loss)]
                let (sin, cos) = (i as f32 / 16.0 * TAU).sin_cos();
                at + Vec3::new(sin, 0.0, cos) * 1.5
            };
            for i in 0..16 {
                self.stroke(world, kit, edge(i), edge(i + 1), 0.07);
            }
        }
        self.things.end(world);
    }

    /// What is laid into the water so far: bundles of brushwood from the bank on, and on them, when
    /// they reach across, planks for the wheels.
    fn causeways(&mut self, world: &mut World, kit: &Kit, siege: &Siege) {
        const BUNDLES: u8 = 9;
        const PLANKS: [(f32, &str); 3] = [
            (1.42, "thing.planks-a"),
            (-1.42, "thing.planks-b"),
            (0.0, "thing.planks-a"),
        ];
        for way in siege.causeways().all() {
            let share = if way.done { 1.0 } else { way.laid };
            let across =
                Mat4::from_translation(vec3(way.to.origin)) * Mat4::from_rotation_y(way.to.yaw);
            let filled = share / 0.8 * f32::from(BUNDLES);
            for i in (0..BUNDLES).filter(|&i| f32::from(i) < filled) {
                let far = FAR + 0.25 - (FAR - NEAR + 0.5) * f32::from(i) / f32::from(BUNDLES - 1);
                // A little uneven, every other one turned round.
                let odd = f32::from(i % 2) * 2.0 - 1.0;
                let place = across
                    * Mat4::from_translation(Vec3::new(0.10 * odd, -0.545 + 0.015 * odd, far))
                    * Mat4::from_rotation_y(0.05 * odd + 0.02 * f32::from(i));
                let name = ["thing.fascine-a", "thing.fascine-b"][usize::from(i % 2)];
                if !self.lay(world, kit, name, place) {
                    let ends = [-1.0, 1.0].map(|side| {
                        let at = Vector(side * (LANE - 0.1), 0.02, far + side * 0.1 * odd);
                        vec3(way.to.at(at))
                    });
                    self.line(world, kit, kit.plain().timber, ends, 0.13);
                }
            }
            let laid = (share - 0.8) / 0.2 * 3.0;
            for (i, (aside, name)) in PLANKS.into_iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                if laid >= i as f32 + 1.0 {
                    let middle = Vec3::new(aside, -0.105, f32::midpoint(NEAR, FAR));
                    self.lay(world, kit, name, across * Mat4::from_translation(middle));
                }
            }
        }
    }

    /// Puts one of the kit's things somewhere, if there is a kit.
    fn lay(&mut self, world: &mut World, kit: &Kit, name: &str, place: Mat4) -> bool {
        let layers = kit.land().get(name).and_then(|thing| thing.levels.first());
        for (layer, _) in layers.into_iter().flatten() {
            self.things
                .mesh(world, (layer.mesh, layer.material), place, true);
        }
        layers.is_some()
    }

    /// The tower's way up to the wall and where its bridge would lie: red where that is no good.
    fn way(&mut self, world: &mut World, kit: &Kit, siege: &Siege, tower: &Tower) {
        let stretch = tower.stretch();
        let good = siege.prospect().is_some_and(|prospect| {
            prospect.lands == Lands::Well && prospect.footing != Stance::Tips
        });
        let material = if good {
            kit.plain().traces[0]
        } else {
            kit.plain().danger
        };
        let mut far = tower.way().0;
        while far > DOCK + 1.0 {
            for side in [-HALF.0, HALF.0] {
                let ends = [far, far - 1.6]
                    .map(|far| vec3(stretch.route.ground(side, far)) + Vec3::Y * 0.12);
                self.line(world, kit, material, ends, 0.07);
            }
            far -= 3.0;
        }
        // Over the battlements, on the walk.
        let place = |x: f32, z: f32| {
            let up = stretch.walk + if z > 0.3 { PARAPET_HEIGHT } else { 0.0 };
            vec3(stretch.route.to.at(Vector(x, up + 0.08, z)))
        };
        let (wide, corners) = (
            PLANK.0,
            [(-1.0, 0.7), (-1.0, -0.4), (1.0, -0.4), (1.0, 0.7)],
        );
        for i in 0..4 {
            let ends = [corners[i], corners[(i + 1) % 4]].map(|(x, z)| place(x * wide, z));
            self.line(world, kit, material, ends, 0.07);
        }
    }

    fn stroke(&mut self, world: &mut World, kit: &Kit, a: Vec3, b: Vec3, radius: f32) {
        self.line(world, kit, kit.plain().danger, [a, b], radius);
    }

    fn line(
        &mut self,
        world: &mut World,
        kit: &Kit,
        material: MaterialId,
        [a, b]: [Vec3; 2],
        radius: f32,
    ) {
        let along = b - a;
        let long = along.length().max(1e-3);
        let place = Mat4::from_scale_rotation_translation(
            Vec3::new(radius, long, radius),
            Quat::from_rotation_arc(Vec3::Y, along / long),
            a,
        );
        let what = (kit.bar(), material);
        self.things.mesh(world, what, place, false);
    }
}

fn on_ground(siege: &Siege, x: f32, z: f32) -> Vec3 {
    let mound = siege.scenario().structure.mound.as_ref();
    let height = mound.map_or(0.0, |mound| mound.height_at(x, z));
    Vec3::new(x, height + 0.12, z)
}

/// The farthest place in every direction from the castle's middle that a bow reaches.
#[allow(clippy::cast_precision_loss)]
fn reach_of(siege: &Siege) -> Vec<Vec3> {
    let garrison = siege.garrison();
    let bears = |angle: f32, far: f32| {
        let (sin, cos) = angle.sin_cos();
        garrison.archers_on(siege.people(), Vector(sin * far, 0.0, cos * far)) > 0
    };
    let mut line = Vec::new();
    for i in 0..DIRECTIONS {
        let angle = i as f32 / DIRECTIONS as f32 * TAU;
        // From outside in, coarsely and then finely.
        let mut far = FARTHEST;
        while far > 0.0 && !bears(angle, far) {
            far -= 4.0;
        }
        if far <= 0.0 {
            continue;
        }
        let (mut inside, mut outside) = (far, far + 4.0);
        for _ in 0..5 {
            let middle = f32::midpoint(inside, outside);
            if bears(angle, middle) {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        let (sin, cos) = angle.sin_cos();
        let at = vec3(Vector(sin * inside, 0.0, cos * inside));
        line.push(on_ground(siege, at.x, at.z));
    }
    line
}
