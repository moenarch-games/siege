//! The siege engines' looks. What moves is posed by the simulation.

use super::{Drawn, Motion, instance};
use crate::kit::{CHEST, Kit, Layer};
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{Instance, World};
use siege_sim::engine::TrebuchetSpec;
use siege_sim::engine::ram;
use siege_sim::field::{ARM, COUNTERWEIGHT, MOUNT, RAM_BEAM, RAM_FRAME};
use siege_sim::{Engine, EngineState, Form, Siege};

/// The drawn parts of the engine on the field.
pub enum Machine {
    Trebuchet(Box<Trebuchet>),
    Ram(Box<Ram>),
    /// Drawn with its people ([`super::tower`]): its parts come and go.
    Tower,
}

impl Machine {
    pub fn new(world: &mut World, kit: &mut Kit, engine: &Engine) -> Self {
        match engine {
            Engine::Trebuchet(engine) => {
                Self::Trebuchet(Box::new(Trebuchet::new(world, kit, engine.spec())))
            }
            Engine::Ram(_) => Self::Ram(Box::new(Ram::new(world, kit))),
            Engine::Tower(_) => Self::Tower,
        }
    }

    pub fn show(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        engine: &Engine,
        motion: &Motion,
        share: f32,
    ) {
        match self {
            Self::Trebuchet(model) => model.show(world, kit, siege, motion, share),
            Self::Ram(model) => model.show(world, kit, engine, motion, share),
            Self::Tower => {}
        }
    }

    pub fn remove(self, world: &mut World) {
        let drawn = match self {
            Self::Trebuchet(model) => model.drawn(),
            Self::Ram(model) => model.drawn(),
            Self::Tower => Vec::new(),
        };
        for drawn in drawn {
            world.remove_instance(drawn.id);
        }
    }
}

/// Out of sight, for a rope that is not there.
pub const GONE: Vec3 = Vec3::new(0.0, -50.0, 0.0);

/// A kit piece's layers, out of sight.
fn hidden(world: &mut World, kit: &mut Kit, name: &str) -> Vec<Drawn> {
    let away = Mat4::from_translation(GONE);
    kit.piece(world, name)
        .into_iter()
        .map(|layer| Drawn::new(world, instance(layer.mesh, layer.material, away)))
        .collect()
}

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
        let [frame, arm, chest, pouch] = ["frame", "arm", "chest", "pouch"]
            .map(|name| hidden(world, kit, &format!("trebuchet.{name}")));
        let layer = kit.rope_between(Vec3::ZERO, Vec3::Y, 1.0).0;
        let ropes = [(); 4].map(|()| Drawn::new(world, instance(layer.mesh, layer.material, away)));
        Self {
            spec: *spec,
            frame,
            arm,
            chest,
            ropes,
            pouch,
        }
    }

    fn drawn(self) -> Vec<Drawn> {
        let parts = [self.frame, self.arm, self.chest, self.pouch];
        parts.into_iter().flatten().chain(self.ropes).collect()
    }

    fn show(&mut self, world: &mut World, kit: &Kit, siege: &Siege, motion: &Motion, share: f32) {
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
            rig(rope, world, kit.strap_between(hook, eye, 0.05));
        }
        let stone = siege.engine().loaded().and_then(|id| {
            let place = motion.place(id, share)?;
            Some((place.w_axis.truncate(), siege.engine().stone_radius()))
        });
        let tip = arm.transform_point3(Vec3::Z * half);
        let across = arm.transform_vector3(Vec3::X);
        for (rope, x) in self.ropes[2..].iter_mut().zip([-1.0, 1.0]) {
            match stone {
                Some((at, radius)) => {
                    let (from, to) = (tip + across * x * 0.08, at + across * x * radius);
                    rig(rope, world, kit.rope_between(from, to, 0.032));
                }
                None => rope.place(world, Mat4::from_translation(GONE)),
            }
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

/// The ram: its house, the trunk in its slings, and four wheels that turn as it rolls.
pub struct Ram {
    frame: Vec<Drawn>,
    beam: Vec<Drawn>,
    wheels: [Vec<Drawn>; 4],
    slings: [Drawn; 4],
}

/// The wheels' radius and where they stand to either side (metres), as the kit has them.
const WHEEL: f32 = 0.42;
const TRACK: f32 = 1.44;

impl Ram {
    fn new(world: &mut World, kit: &mut Kit) -> Self {
        let rope = kit.rope_between(Vec3::ZERO, Vec3::Y, 1.0).0;
        let away = Mat4::from_translation(GONE);
        Self {
            frame: hidden(world, kit, "ram.frame"),
            beam: hidden(world, kit, "ram.beam"),
            wheels: std::array::from_fn(|_| hidden(world, kit, "ram.wheel")),
            slings: std::array::from_fn(|_| {
                Drawn::new(world, instance(rope.mesh, rope.material, away))
            }),
        }
    }

    fn drawn(self) -> Vec<Drawn> {
        let wheels = self.wheels.into_iter().flatten();
        let parts = self.frame.into_iter().chain(self.beam);
        parts.chain(wheels).chain(self.slings).collect()
    }

    fn show(&mut self, world: &mut World, kit: &Kit, engine: &Engine, motion: &Motion, share: f32) {
        let places = [RAM_FRAME, RAM_BEAM].map(|id| motion.place(id, share));
        let ([Some(frame), Some(beam)], Some(engine)) = (places, engine.as_ram()) else {
            return;
        };
        place_all(&mut self.frame, world, frame);
        place_all(&mut self.beam, world, beam);
        let turned = Mat4::from_rotation_x(-engine.way().0 / WHEEL);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)];
        for (wheel, (side, end)) in self.wheels.iter_mut().zip(corners) {
            let hub = Vec3::new(side * TRACK, WHEEL, end * ram::AXLES);
            let place = frame * Mat4::from_translation(hub) * turned;
            place_all(wheel, world, place);
        }
        let hung = engine.state() != EngineState::Wrecked;
        for (sling, (side, end)) in self.slings.iter_mut().zip(corners) {
            let along = ram::HANGS[usize::from(end > 0.0)];
            let hook = Vec3::new(side * ram::APART, ram::HANG_HEIGHT, along);
            let eye = Vec3::new(side * 0.22, 0.0, along - ram::AHEAD);
            if hung {
                let (hook, eye) = (frame.transform_point3(hook), beam.transform_point3(eye));
                rig(sling, world, kit.rope_between(hook, eye, 0.032));
            } else {
                sling.place(world, Mat4::from_translation(GONE));
            }
        }
    }
}

fn place_all(layers: &mut [Drawn], world: &mut World, place: Mat4) {
    for layer in layers {
        layer.place(world, place);
    }
}

/// Draws a rope or a strap as the kit has it for its length now.
fn rig(drawn: &mut Drawn, world: &mut World, (layer, place): (Layer, Mat4)) {
    let wanted = Instance {
        mesh: layer.mesh,
        material: layer.material,
        world_from_local: place,
        ..drawn.instance
    };
    drawn.set(world, wanted);
}
