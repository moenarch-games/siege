//! The siege engines' looks. What moves is posed by the simulation.

use super::{Drawn, Motion, instance};
use crate::kit::{CHEST, Kit};
use crate::shape::Shaper;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::World;
use siege_sim::engine::TrebuchetSpec;
use siege_sim::field::{ARM, COUNTERWEIGHT, MOUNT};
use siege_sim::{Engine, Form, Siege};

/// The drawn parts of the engine on the field.
pub enum Machine {
    Trebuchet(Box<Trebuchet>),
}

impl Machine {
    pub fn new(world: &mut World, kit: &mut Kit, engine: &Engine) -> Self {
        match engine {
            Engine::Trebuchet(engine) => {
                Self::Trebuchet(Box::new(Trebuchet::new(world, kit, engine.spec())))
            }
        }
    }

    pub fn show(&mut self, world: &mut World, siege: &Siege, motion: &Motion, share: f32) {
        match self {
            Self::Trebuchet(model) => model.show(world, siege, motion, share),
        }
    }
}

/// Out of sight, for a rope that is not there.
const GONE: Vec3 = Vec3::new(0.0, -50.0, 0.0);

pub struct Trebuchet {
    spec: TrebuchetSpec,
    frame: Vec<Drawn>,
    arm: Vec<Drawn>,
    chest: Vec<Drawn>,
    /// The chest's two hangers, then the sling's two ropes.
    ropes: [Drawn; 4],
    pouch: Vec<Drawn>,
}

impl Trebuchet {
    fn new(world: &mut World, kit: &mut Kit, spec: &TrebuchetSpec) -> Self {
        let away = Mat4::from_translation(GONE);
        let mut part = |world: &mut World, name: &str| -> Vec<Drawn> {
            kit.piece(world, name)
                .into_iter()
                .map(|layer| Drawn::new(world, instance(layer.mesh, layer.material, away)))
                .collect()
        };
        let [frame, arm, chest, pouch] = ["frame", "arm", "chest", "pouch"]
            .map(|name| part(world, &format!("trebuchet.{name}")));
        let mut rope = Shaper::new(0.3);
        rope.bar(Vec3::ZERO, Vec3::Y, (1.0, 1.0), 6);
        let rope = world.add_mesh(&rope.finish());
        let (iron, hemp) = (kit.plain().iron, kit.plain().rope);
        let ropes = [iron, iron, hemp, hemp]
            .map(|material| Drawn::new(world, instance(rope, material, away)));
        Self {
            spec: *spec,
            frame,
            arm,
            chest,
            ropes,
            pouch,
        }
    }

    fn show(&mut self, world: &mut World, siege: &Siege, motion: &Motion, share: f32) {
        let places = [MOUNT, ARM, COUNTERWEIGHT].map(|id| motion.place(id, share));
        let [Some(mount), Some(arm), Some(chest)] = places else {
            return;
        };
        let foot = mount * Mat4::from_translation(Vec3::NEG_Y * self.spec.axle);
        place_all(&mut self.frame, world, foot);
        place_all(&mut self.arm, world, arm);
        let side = match siege.field().piece(COUNTERWEIGHT).map(|piece| piece.form) {
            Some(Form::Box(half)) => half.0,
            _ => CHEST,
        };
        let sized = chest * Mat4::from_scale(Vec3::splat(side / CHEST));
        place_all(&mut self.chest, world, sized);

        let half = (self.spec.long_arm + self.spec.short_arm) / 2.0;
        for (rope, x) in self.ropes[..2].iter_mut().zip([-1.0, 1.0]) {
            let hook = arm.transform_point3(Vec3::new(x * 0.24, 0.0, -half));
            let eye = chest.transform_point3(Vec3::new(x * side * 0.8, side, 0.0));
            rope.place(world, stretched(hook, eye, 0.045));
        }
        let stone = siege.engine().loaded().and_then(|id| {
            let place = motion.place(id, share)?;
            Some((place.w_axis.truncate(), siege.engine().stone_radius()))
        });
        let tip = arm.transform_point3(Vec3::Z * half);
        let across = arm.transform_vector3(Vec3::X);
        for (rope, x) in self.ropes[2..].iter_mut().zip([-1.0, 1.0]) {
            let place = stone.map_or(Mat4::from_translation(GONE), |(at, radius)| {
                stretched(tip + across * x * 0.08, at + across * x * radius, 0.03)
            });
            rope.place(world, place);
        }
        // The pouch cups the stone on the side away from the beam's end.
        let pouch = stone.map_or(Mat4::from_translation(GONE), |(at, radius)| {
            let away = (at - tip).normalize_or(Vec3::NEG_Y);
            Mat4::from_scale_rotation_translation(
                Vec3::new(radius * 1.04, radius * 0.62, radius * 0.8),
                Quat::from_mat3(&render_engine::glam::Mat3::from_cols(
                    across,
                    away,
                    across.cross(away).normalize_or(Vec3::Z),
                )),
                at + away * radius * 0.48,
            )
        });
        place_all(&mut self.pouch, world, pouch);
    }
}

fn place_all(layers: &mut [Drawn], world: &mut World, place: Mat4) {
    for layer in layers {
        layer.place(world, place);
    }
}

/// The unit bar from `a` to `b`, `radius` thick.
fn stretched(a: Vec3, b: Vec3, radius: f32) -> Mat4 {
    let along = b - a;
    let length = along.length().max(1e-3);
    Mat4::from_scale_rotation_translation(
        Vec3::new(radius, length, radius),
        Quat::from_rotation_arc(Vec3::Y, along / length),
        a,
    )
}
