//! The siege engines' looks. What moves is posed by the simulation.

use super::{Drawn, Motion, Palette, instance};
use crate::shape::Shaper;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{MeshId, World};
use siege_sim::engine::TrebuchetSpec;
use siege_sim::field::{ARM, COUNTERWEIGHT, MOUNT};
use siege_sim::{Engine, Form, Siege};

/// The drawn parts of the engine on the field.
pub enum Machine {
    Trebuchet(Box<Trebuchet>),
}

impl Machine {
    pub fn new(world: &mut World, palette: &Palette, engine: &Engine) -> Self {
        match engine {
            Engine::Trebuchet(engine) => {
                Self::Trebuchet(Box::new(Trebuchet::new(world, palette, engine.spec())))
            }
        }
    }

    pub fn show(
        &mut self,
        world: &mut World,
        palette: &Palette,
        siege: &Siege,
        motion: &Motion,
        share: f32,
    ) {
        match self {
            Self::Trebuchet(model) => model.show(world, palette, siege, motion, share),
        }
    }
}

/// The chest is modelled for this half size and scaled to what is in it.
const CHEST: f32 = 0.65;
/// Out of sight, for a rope that is not there.
const GONE: Vec3 = Vec3::new(0.0, -50.0, 0.0);

pub struct Trebuchet {
    spec: TrebuchetSpec,
    frame: Drawn,
    fittings: Drawn,
    arm: Drawn,
    bands: Drawn,
    chest: Drawn,
    straps: Drawn,
    /// The chest's two hangers, then the sling's two ropes.
    ropes: [Drawn; 4],
    pouch: Drawn,
}

impl Trebuchet {
    fn new(world: &mut World, palette: &Palette, spec: &TrebuchetSpec) -> Self {
        let mut add = |shaper: Shaper, material| {
            let mesh: MeshId = world.add_mesh(&shaper.finish());
            Drawn::new(
                world,
                instance(mesh, material, Mat4::from_translation(GONE)),
            )
        };
        let (frame, fittings) = frame(spec);
        let (arm, bands) = arm(spec);
        let (chest, straps) = chest();
        let rope = || {
            let mut rope = Shaper::new(0.3);
            rope.bar(Vec3::ZERO, Vec3::Y, (1.0, 1.0), 6);
            rope
        };
        let mut pouch = Shaper::new(1.0);
        pouch.stone(1.0, 0.0, 0);
        Self {
            spec: *spec,
            frame: add(frame, palette.timber),
            fittings: add(fittings, palette.iron),
            arm: add(arm, palette.timber),
            bands: add(bands, palette.iron),
            chest: add(chest, palette.timber),
            straps: add(straps, palette.iron),
            ropes: [
                add(rope(), palette.iron),
                add(rope(), palette.iron),
                add(rope(), palette.rope),
                add(rope(), palette.rope),
            ],
            pouch: add(pouch, palette.rope),
        }
    }

    fn show(&mut self, world: &mut World, _: &Palette, siege: &Siege, motion: &Motion, share: f32) {
        let places = [MOUNT, ARM, COUNTERWEIGHT].map(|id| motion.place(id, share));
        let [Some(mount), Some(arm), Some(chest)] = places else {
            return;
        };
        let foot = mount * Mat4::from_translation(Vec3::NEG_Y * self.spec.axle);
        self.frame.place(world, foot);
        self.fittings.place(world, foot);
        self.arm.place(world, arm);
        self.bands.place(world, arm);
        let side = match siege.field().piece(COUNTERWEIGHT).map(|piece| piece.form) {
            Some(Form::Box(half)) => half.0,
            _ => CHEST,
        };
        let sized = chest * Mat4::from_scale(Vec3::splat(side / CHEST));
        self.chest.place(world, sized);
        self.straps.place(world, sized);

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
        self.pouch.place(world, pouch);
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

/// Two trestles on a sledge, with the windlass behind; timber and iron. The beam swings between
/// the trestles, its long end towards +Z when it is down.
fn frame(spec: &TrebuchetSpec) -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(2.0), Shaper::new(1.0));
    let mut seed = 0;
    let mut beam = |a: [f32; 3], b: [f32; 3], width: f32, depth: f32| {
        seed += 1;
        let up = if (b[1] - a[1]).abs() > 1.0 {
            Vec3::X
        } else {
            Vec3::Y
        };
        wood.beam(Vec3::from(a), Vec3::from(b), width, depth, up, seed);
    };
    let top = spec.axle;
    for x in [-1.25f32, 1.25] {
        let out = x * 1.25;
        beam([out, 0.18, -4.2], [out, 0.18, 6.6], 0.36, 0.36);
        for z in [-3.2f32, 3.2] {
            beam([out, 0.3, z], [x, top - 0.1, z * 0.05], 0.26, 0.3);
        }
        beam([out, 0.3, 0.0], [x, top - 0.25, 0.0], 0.24, 0.26);
        // Braces between the legs, and the shores that keep the trestle from falling sideways.
        for (height, reach) in [(0.36, 2.05), (0.66, 1.12)] {
            let lean = out + (x - out) * height;
            beam(
                [lean, top * height, -reach],
                [lean, top * height, reach],
                0.16,
                0.2,
            );
        }
        beam([x * 2.6, 0.15, 0.0], [x * 1.05, top * 0.72, 0.0], 0.18, 0.2);
        beam([x * 2.7, 0.12, 0.0], [out, 0.12, 0.0], 0.24, 0.24);
        beam([x, top + 0.02, -0.5], [x, top + 0.02, 0.5], 0.3, 0.34);
        let bearing = Vec3::new(x, top, 0.0);
        let step = Vec3::X * x.signum();
        iron.bar(
            bearing - step * 0.2,
            bearing + step * 0.28,
            (0.24, 0.24),
            12,
        );
    }
    for z in [-3.9, -2.2, 2.9, 4.6, 6.3] {
        beam([-1.75, 0.32, z], [1.75, 0.32, z], 0.24, 0.2);
    }
    // The trough the stone is drawn along.
    for x in [-0.45, -0.15, 0.15, 0.45] {
        beam([x, 0.06, -3.6], [x, 0.06, 6.4], 0.27, 0.08);
    }
    iron.bar(
        Vec3::new(-1.5, top, 0.0),
        Vec3::new(1.5, top, 0.0),
        (0.13, 0.13),
        12,
    );
    // The windlass: a drum with handspikes.
    let drum = Vec3::new(0.0, 0.95, 6.1);
    for x in [-1.56, 1.56] {
        beam([x, 0.3, 6.1], [x, 1.25, 6.1], 0.26, 0.4);
    }
    wood.bar(
        drum - Vec3::X * 1.75,
        drum + Vec3::X * 1.75,
        (0.17, 0.17),
        10,
    );
    for x in [-1.95f32, 1.95] {
        for turn in 0..4u8 {
            let angle = f32::from(turn) * std::f32::consts::FRAC_PI_2 + 0.4;
            let way = Vec3::new(0.0, angle.sin(), angle.cos());
            let hub = Vec3::new(x, drum.y, drum.z);
            wood.bar(hub, hub + way * 0.8, (0.05, 0.04), 6);
        }
        wood.bar(
            Vec3::new(x * 0.88, drum.y, drum.z),
            Vec3::new(x * 1.05, drum.y, drum.z),
            (0.22, 0.22),
            10,
        );
    }
    (wood, iron)
}

/// The throwing beam, thick at the short end, bound with iron.
fn arm(spec: &TrebuchetSpec) -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(2.0), Shaper::new(1.0));
    let half = (spec.long_arm + spec.short_arm) / 2.0;
    let hinge = -half + spec.short_arm;
    let mut spar = |from: f32, to: f32, width: f32, depth: f32, seed| {
        wood.beam(Vec3::Z * from, Vec3::Z * to, width, depth, Vec3::Y, seed);
    };
    spar(-half - 0.15, hinge + 1.4, 0.44, 0.56, 1);
    spar(-half + 0.1, hinge + 3.4, 0.34, 0.42, 2);
    spar(-half + 0.4, half, 0.22, 0.27, 3);
    for (at, width, depth) in [
        (-half + 0.2, 0.47, 0.59),
        (hinge - 0.55, 0.47, 0.59),
        (hinge + 0.55, 0.47, 0.59),
        (hinge + 1.3, 0.47, 0.59),
        (hinge + 2.4, 0.37, 0.45),
        (hinge + 3.3, 0.37, 0.45),
        (half - 0.5, 0.25, 0.30),
    ] {
        iron.beam(
            Vec3::Z * (at - 0.05),
            Vec3::Z * (at + 0.05),
            width,
            depth,
            Vec3::Y,
            0,
        );
    }
    iron.bar(Vec3::Z * half, Vec3::Z * (half + 0.22), (0.05, 0.03), 8);
    iron.bar(
        Vec3::new(-0.3, 0.0, -half),
        Vec3::new(0.3, 0.0, -half),
        (0.07, 0.07),
        8,
    );
    (wood, iron)
}

/// The counterweight: a planked chest with iron straps.
fn chest() -> (Shaper, Shaper) {
    let (mut wood, mut iron) = (Shaper::new(1.6), Shaper::new(1.0));
    let plank = CHEST * 2.0 / 5.0;
    for i in 0..5u8 {
        let y = -CHEST + plank * (f32::from(i) + 0.5);
        let half = Vec3::new(CHEST, plank / 2.0 - 0.006, CHEST);
        wood.block(
            Mat4::from_translation(Vec3::Y * y),
            half,
            0.02,
            0.01,
            u32::from(i),
        );
    }
    for x in [-0.8, 0.8] {
        let half = Vec3::new(0.05, CHEST + 0.025, CHEST + 0.025);
        iron.block(
            Mat4::from_translation(Vec3::X * CHEST * x),
            half,
            0.01,
            0.0,
            0,
        );
    }
    (wood, iron)
}
