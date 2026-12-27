//! The people of a siege and what they have around them: every figure in a pose that follows from
//! what the simulation says they are doing, the arrows, the engines on the towers, mantlets, hides
//! and what has been mended. Figures move only as the simulation's time does.

use super::{Drawn, Motion, instance, vec3};
use crate::kit::Kit;
use crate::kit::folk::{Node, PIVOT, Pose, posed};
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{MaterialId, MeshId, ShadowCasting, World};
use siege_sim::field::{RAM_BEAM, RAM_FRAME};
use siege_sim::garrison::thrower::AIMING;
use siege_sim::garrison::works::Mending;
use siege_sim::missile::{Kind, lay};
use siege_sim::people::TALL;
use siege_sim::{Doing, Engine, Health, Person, Role, Siege, TICK, Trade, crew};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

/// Farther from the camera than this a figure is drawn with its simpler meshes (metres).
const NEAR: f32 = 42.0;
/// Seconds in which one pose becomes the next.
const BLEND: f32 = 0.22;

/// Turns what looks ahead along +X, as the kit has it, to look along +Z, as the simulation does.
pub fn ahead() -> Mat4 {
    Mat4::from_rotation_y(-FRAC_PI_2)
}

/// One person as drawn.
struct Figure {
    piece: String,
    parts: Vec<Option<Drawn>>,
    pose: Pose,
    /// The pose they came from when they began what they do, and when that was (seconds).
    from: Pose,
    doing: Doing,
    began: f32,
    /// Steps taken, in strides.
    strides: f32,
    at: Vec3,
    yaw: f32,
    /// They lie where they fell from somewhere, their head where they face.
    fell: bool,
}

/// Which figure of the kit somebody is.
fn piece_of(who: usize, person: &Person) -> String {
    let name = match person.trade {
        Trade::Archer => "archer",
        Trade::Guard => "guard",
        Trade::Gunner => "gunner",
        Trade::Stormer => "stormer",
        Trade::Crew if who.is_multiple_of(2) => "crew-1",
        Trade::Crew => "crew-2",
    };
    format!("person.{name}")
}

/// Metres of a stride at what somebody is doing; none where the feet stay.
fn stride(doing: Doing) -> Option<f32> {
    match doing {
        Doing::Walk | Doing::Carry | Doing::Push => Some(1.35),
        Doing::Run | Doing::Cross => Some(2.2),
        Doing::Climb => Some(0.7),
        _ => None,
    }
}

/// What the archer's hands take to let go, and to draw (seconds).
const LETS_GO: f32 = 0.5;
const DRAWS: f32 = 1.1;

impl Figure {
    fn new(piece: String, nodes: &[Node], person: &Person) -> Self {
        Self {
            piece,
            parts: nodes.iter().map(|_| None).collect(),
            pose: Pose::STILL,
            from: Pose::STILL,
            doing: person.doing,
            began: -1.0,
            strides: 0.0,
            at: vec3(person.at),
            yaw: person.facing,
            fell: false,
        }
    }

    /// Moves on to `now`: which pose, and where the figure stands.
    fn move_on(
        &mut self,
        kit: &Kit,
        (who, person): (usize, &Person),
        body: Option<Mat4>,
        at: Vec3,
        (now, by): (f32, f32),
        heave: f32,
    ) -> Mat4 {
        // Stones are dropped with bare hands.
        let doing = match person.doing {
            Doing::Loose if person.trade != Trade::Archer => Doing::Work,
            doing => doing,
        };
        if doing != self.doing {
            self.fell = doing == Doing::Lie && self.doing == Doing::Fall;
            (self.from, self.doing, self.began) = (self.pose, doing, now);
        }
        let since = now - self.began;
        let moved = (at - self.at).length();
        self.at = at;
        let clip = kit.folk().clip(doing);
        #[allow(clippy::cast_precision_loss)]
        let beat = who as f32 * 0.37;
        let share = match (doing, stride(doing)) {
            (_, Some(stride)) => {
                self.strides += moved / stride;
                self.strides + beat
            }
            (Doing::Draw, _) => since / DRAWS,
            (Doing::Loose, _) => since / LETS_GO,
            // With the beam: back as far as it is drawn, and forward as it strikes.
            (Doing::Heave, _) => 0.6 - 0.35 * heave,
            _ => now / clip.seconds + beat,
        };
        let target = clip.at(share);
        let blend = (since / BLEND).clamp(0.0, 1.0);
        self.pose = self.from.towards(&target, blend);
        if let Some(body) = body {
            return body * Mat4::from_translation(Vec3::NEG_Y * TALL / 2.0) * ahead();
        }
        let left = person.facing - self.yaw;
        let left = left - (left / (2.0 * PI)).round() * 2.0 * PI;
        self.yaw += if doing == Doing::Lie {
            left
        } else {
            left * (by * 9.0).clamp(0.0, 1.0)
        };
        let turned = if self.fell { self.yaw + PI } else { self.yaw };
        Mat4::from_translation(at) * Mat4::from_rotation_y(turned) * ahead()
    }
}

/// Whether a part that is not always there is now.
fn is_shown(part: &str, person: &Person) -> bool {
    match part {
        "hurt.head" => person.health != Health::Fit,
        "hurt.arm" => person.health == Health::Wounded,
        "nock" => person.doing == Doing::Draw,
        "timber" => person.doing == Doing::Carry,
        _ => true,
    }
}

/// Pieces of which there are now more, now fewer: each kind has as many instances as it needs.
#[derive(Default)]
pub struct Things {
    pools: HashMap<(MeshId, MaterialId), (Vec<Drawn>, usize)>,
}

impl Things {
    pub fn begin(&mut self) {
        for pool in self.pools.values_mut() {
            pool.1 = 0;
        }
    }

    pub fn mesh(
        &mut self,
        world: &mut World,
        what: (MeshId, MaterialId),
        place: Mat4,
        casts: bool,
    ) {
        let (drawn, used) = self.pools.entry(what).or_default();
        if let Some(drawn) = drawn.get_mut(*used) {
            drawn.place(world, place);
        } else {
            let mut new = instance(what.0, what.1, place);
            if !casts {
                new.shadow = ShadowCasting::NONE;
            }
            drawn.push(Drawn::new(world, new));
        }
        *used += 1;
    }

    pub fn piece(&mut self, world: &mut World, kit: &Kit, name: &str, place: Mat4) {
        for node in kit.folk().piece(name) {
            if let Some(look) = node.looks[0] {
                let place = place * Mat4::from_translation(node.origin);
                self.mesh(world, (look.mesh, look.material), place, true);
            }
        }
    }

    /// Takes away what was not put anywhere since [`Self::begin`].
    pub fn end(&mut self, world: &mut World) {
        for (drawn, used) in self.pools.values_mut() {
            for drawn in drawn.drain(*used..) {
                world.remove_instance(drawn.id);
            }
        }
    }
}

/// See the module.
#[derive(Default)]
pub struct Crowd {
    figures: Vec<Figure>,
    things: Things,
    /// The time shown last (seconds of the siege).
    shown: f32,
    places: Vec<Mat4>,
}

impl Crowd {
    pub fn clear(&mut self, world: &mut World) {
        let parts = self.figures.drain(..).flat_map(|figure| figure.parts);
        for drawn in parts.flatten() {
            world.remove_instance(drawn.id);
        }
        self.things.begin();
        self.things.end(world);
        self.shown = 0.0;
    }

    pub fn show(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        motion: &Motion,
        share: f32,
        eye: Vec3,
    ) {
        #[allow(clippy::cast_precision_loss)]
        let now = (siege.ticks() as f32 + share) * TICK;
        let by = (now - self.shown).max(0.0);
        self.shown = now;
        self.show_people(world, kit, siege, motion, share, (now, by), eye);
        self.things.begin();
        self.show_missiles(world, kit, siege, share);
        self.show_garrison(world, kit, siege, motion, share);
        self.show_shelter(world, kit, siege, motion, share);
        self.things.end(world);
    }

    #[allow(clippy::too_many_arguments)]
    fn show_people(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        motion: &Motion,
        share: f32,
        time: (f32, f32),
        eye: Vec3,
    ) {
        let heave = drawn_back(motion, share);
        for (who, person) in siege.people().all().iter().enumerate() {
            if self.figures.len() == who {
                let piece = piece_of(who, person);
                let nodes = kit.folk().piece(&piece);
                self.figures.push(Figure::new(piece, nodes, person));
            }
            // Who goes over the bridge and who pushes is settled only when the tower sets out.
            let piece = piece_of(who, person);
            if self.figures[who].piece != piece {
                let nodes = kit.folk().piece(&piece);
                let new = Figure::new(piece, nodes, person);
                let old = std::mem::replace(&mut self.figures[who], new);
                for drawn in old.parts.into_iter().flatten() {
                    world.remove_instance(drawn.id);
                }
            }
            let figure = &mut self.figures[who];
            let body = person.body.and_then(|body| motion.place(body, share));
            let at = motion.stand(who, share).unwrap_or(vec3(person.at));
            let place = figure.move_on(kit, (who, person), body, at, time, heave);
            let nodes = kit.folk().piece(&figure.piece);
            posed(nodes, place, &figure.pose, &mut self.places);
            let far = usize::from(place.w_axis.truncate().distance(eye) > NEAR);
            for ((node, drawn), &place) in nodes.iter().zip(&mut figure.parts).zip(&self.places) {
                let look = node.looks[far].filter(|_| is_shown(&node.name, person));
                match (look, &mut *drawn) {
                    (Some(look), Some(known)) => {
                        let wanted = instance(look.mesh, look.material, place);
                        known.set(world, wanted);
                    }
                    (Some(look), None) => {
                        let wanted = instance(look.mesh, look.material, place);
                        *drawn = Some(Drawn::new(world, wanted));
                    }
                    (None, Some(known)) => {
                        world.remove_instance(known.id);
                        *drawn = None;
                    }
                    (None, None) => {}
                }
            }
        }
    }

    fn show_missiles(&mut self, world: &mut World, kit: &Kit, siege: &Siege, share: f32) {
        let along =
            |velocity: Vec3| Quat::from_rotation_arc(Vec3::X, velocity.normalize_or(Vec3::X));
        let name = |kind| match kind {
            Kind::Arrow => "arrow",
            Kind::Bolt => "bolt",
            Kind::Fire => "arrow.fire",
            Kind::Pot => "pot",
        };
        for missile in siege.missiles().flying() {
            let velocity = vec3(missile.velocity);
            let at = vec3(missile.at) - velocity * (TICK * (1.0 - share));
            // Larger than life, and a pale streak behind: they are seen from far away.
            let place =
                Mat4::from_scale_rotation_translation(Vec3::splat(1.35), along(velocity), at);
            self.things.piece(world, kit, name(missile.kind), place);
            let (radius, long, trace) = match missile.kind {
                Kind::Arrow => (0.018, 0.055, 1),
                Kind::Bolt => (0.05, 0.07, 0),
                Kind::Fire => (0.04, 0.05, 0),
                Kind::Pot => (0.07, 0.06, 0),
            };
            let streak = Mat4::from_scale_rotation_translation(
                Vec3::new(radius, velocity.length() * long, radius),
                Quat::from_rotation_arc(Vec3::Y, -velocity.normalize_or(Vec3::Y)),
                at,
            );
            let what = (kit.rope(), kit.plain().traces[trace]);
            self.things.mesh(world, what, streak, false);
        }
        for missile in siege.missiles().spent() {
            let velocity = vec3(missile.velocity);
            // It sticks in what it struck by its head.
            let at = vec3(missile.at) - velocity.normalize_or(Vec3::X) * 0.4;
            let place = Mat4::from_rotation_translation(along(velocity), at);
            self.things.piece(world, kit, name(missile.kind), place);
        }
    }

    /// The engines on the towers and what the garrison has mended.
    fn show_garrison(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        motion: &Motion,
        share: f32,
    ) {
        let garrison = siege.garrison();
        let things = &mut self.things;
        for thrower in garrison
            .throwers()
            .iter()
            .filter(|thrower| !thrower.is_lost())
        {
            let foot = Mat4::from_translation(vec3(thrower.at));
            things.piece(world, kit, "thrower.base", foot);
            let aim = thrower.target.and_then(|target| {
                let way = lay(thrower.at, target, Kind::Bolt.speed())?;
                Some(way.1.atan2(way.0.hypot(way.2)))
            });
            let pivot = Vec3::Y * PIVOT;
            let place = foot
                * Mat4::from_rotation_y(thrower.yaw)
                * ahead()
                * Mat4::from_translation(pivot)
                * Mat4::from_rotation_z(aim.unwrap_or(0.0))
                * Mat4::from_translation(-pivot);
            things.piece(world, kit, "thrower.stock", place);
            if thrower.ready <= AIMING {
                let bolt = place * Mat4::from_translation(Vec3::new(0.15, PIVOT + 0.23, 0.0));
                things.piece(world, kit, "bolt", bolt);
            }
        }
        for (id, piece) in siege.field().pieces() {
            if piece.role == Role::Wreck
                && let Some(place) = motion.place(id, share)
            {
                things.piece(world, kit, "thrower.wreck", place * ahead());
            }
        }
        let barred = |foot: Vec3, yaw: f32, high: f32| {
            Mat4::from_translation(foot)
                * Mat4::from_rotation_y(yaw)
                * ahead()
                * Mat4::from_scale(Vec3::new(1.0, high / 2.0, 1.0))
        };
        for barricade in garrison.barricades() {
            let half = barricade.half().1;
            let foot = vec3(barricade.pose.position) - Vec3::Y * half;
            let place = barred(foot, barricade.yaw, 2.0 * half);
            things.piece(world, kit, "barricade", place);
        }
        for work in garrison.works().iter().filter(|work| work.done > 0.0) {
            if let Mending::Barricade { foot, top, .. } = work.what {
                // It grows out of the gap as it is built.
                let high = (top - foot) * (0.15 + 0.85 * work.done / work.need);
                let at = vec3(work.place()) + Vec3::Y * foot;
                things.piece(world, kit, "barricade", barred(at, work.yaw, high));
            }
        }
        if let Some(gate) = siege.gate() {
            let frame = gate.gate().frame;
            for i in 0..gate.props() {
                let aside = [0.0, 0.85, -0.85, 1.4][usize::from(i) % 4];
                let place = Mat4::from_translation(vec3(frame.origin))
                    * Mat4::from_rotation_y(frame.yaw)
                    * Mat4::from_translation(Vec3::new(aside, 0.0, -DOORS))
                    * ahead();
                things.piece(world, kit, "prop", place);
            }
        }
    }

    /// The besiegers' mantlets, and the hides on the ram.
    fn show_shelter(
        &mut self,
        world: &mut World,
        kit: &Kit,
        siege: &Siege,
        motion: &Motion,
        share: f32,
    ) {
        for engine in siege.engines() {
            match engine {
                Engine::Trebuchet(trebuchet) => {
                    for (index, pose) in crew::mantlets(engine).into_iter().enumerate() {
                        let name = if trebuchet.bolts_in(index) > 0 {
                            "mantlet.pierced"
                        } else {
                            "mantlet.whole"
                        };
                        let q = pose.orientation;
                        let turned = Quat::from_xyzw(q.0, q.1, q.2, q.3);
                        // The engine throws towards its own −Z.
                        let place = Mat4::from_rotation_translation(turned, vec3(pose.position))
                            * Mat4::from_rotation_y(FRAC_PI_2);
                        self.things.piece(world, kit, name, place);
                    }
                }
                Engine::Tower(tower) => {
                    super::tower::show(&mut self.things, world, kit, tower, motion, share);
                }
                Engine::Ram(ram) => {
                    #[allow(clippy::cast_possible_truncation)]
                    let steps = (ram.hangings() / 0.4).round() as i32;
                    if steps > 0
                        && let Some(frame) = motion.place(RAM_FRAME, share)
                    {
                        let name = format!("hides.{}", steps.min(4));
                        self.things.piece(world, kit, &name, frame * ahead());
                    }
                }
            }
        }
    }
}

/// How far behind the gate's face its doors' backs are (metres).
const DOORS: f32 = 0.35;

/// How far the ram's beam is drawn back, 0 to 1.
fn drawn_back(motion: &Motion, share: f32) -> f32 {
    let places = [RAM_FRAME, RAM_BEAM].map(|id| motion.place(id, share));
    let [Some(frame), Some(beam)] = places else {
        return 0.0;
    };
    let ahead = frame.z_axis.truncate();
    let off = (beam.w_axis - frame.w_axis).truncate().dot(ahead);
    ((siege_sim::engine::ram::AHEAD - off) / 1.0).clamp(-0.3, 1.0)
}
