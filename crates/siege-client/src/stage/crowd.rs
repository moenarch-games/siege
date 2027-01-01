//! The people of a siege and what they have around them: every figure in a pose that follows from
//! what the simulation says they are doing, the arrows, the engines on the towers, mantlets, hides
//! and what has been mended. Figures move only as the simulation's time does.

use super::acting::{Actor, Mood, flinch, size};
use super::ground::Ground;
use super::{Drawn, Motion, instance, sink, vec3};
use crate::kit::Kit;
use crate::kit::folk::{Node, PIVOT, Pose, clip_of, posed};
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{MaterialId, MeshId, ShadowCasting, World};
use siege_sim::field::{RAM_BEAM, RAM_FRAME};
use siege_sim::garrison::thrower::AIMING;
use siege_sim::garrison::works::Mending;
use siege_sim::missile::{Kind, lay};
use siege_sim::people::TALL;
use siege_sim::{Doing, Engine, Health, Outcome, Person, Role, Side, Siege, TICK, Trade, crew};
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
    piece: &'static str,
    parts: Vec<Option<Drawn>>,
    pose: Pose,
    /// The pose they came from when they began what they do, and its start tick.
    from: Pose,
    doing: Doing,
    began: u64,
    /// Steps taken, in strides.
    strides: f32,
    at: Vec3,
    yaw: f32,
    /// They lie where they fell from somewhere, their head where they face.
    fell: bool,
    /// How the siege goes for them.
    mood: Mood,
    /// How far they stand from where the simulation lines them up in the camp.
    aside: Vec3,
    /// The movement they are shown in, and since when (seconds).
    act: &'static str,
    acting: f32,
    /// How they were, and when they were last hurt (seconds).
    health: Health,
    hurt: f32,
}

/// Which figure of the kit somebody is.
fn piece_of(who: usize, person: &Person) -> &'static str {
    match person.trade {
        Trade::Archer => "person.archer",
        Trade::Guard => "person.guard",
        Trade::Gunner => "person.gunner",
        Trade::Stormer => "person.stormer",
        Trade::Crew if who.is_multiple_of(2) => "person.crew-1",
        Trade::Crew => "person.crew-2",
    }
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

/// All hands on one ram follow the same beam this frame. Blends and
/// elapsed action time remain local to each person.
struct Frame {
    now: f32,
    by: f32,
    heave: f32,
    /// The middle of those who rest.
    camp: Vec3,
    stroke: std::cell::OnceCell<Pose>,
}

impl Frame {
    fn new((now, by): (f32, f32), heave: f32) -> Self {
        Self {
            now,
            by,
            heave,
            camp: Vec3::ZERO,
            stroke: std::cell::OnceCell::new(),
        }
    }
}

impl Figure {
    fn new(piece: &'static str, nodes: &[Node], person: &Person) -> Self {
        Self {
            piece,
            parts: nodes.iter().map(|_| None).collect(),
            pose: Pose::STILL,
            from: Pose::STILL,
            doing: person.doing,
            began: person.since,
            strides: 0.0,
            at: vec3(person.at),
            yaw: person.facing,
            fell: false,
            mood: Mood::default(),
            aside: Vec3::ZERO,
            act: "",
            acting: 0.0,
            health: person.health,
            hurt: -10.0,
        }
    }

    /// Moves on to `now`: which pose, and where the figure stands.
    fn move_on(
        &mut self,
        kit: &Kit,
        (who, person): (usize, &Person),
        body: Option<Mat4>,
        at: Vec3,
        frame: &Frame,
    ) -> Mat4 {
        let Frame { now, by, .. } = *frame;
        // Stones are dropped with bare hands.
        let doing = match person.doing {
            Doing::Loose if person.trade != Trade::Archer => Doing::Work,
            doing => doing,
        };
        let anew = doing != self.doing || self.began != person.since || self.act.is_empty();
        if anew {
            let fell = matches!(doing, Doing::Lie | Doing::Reel) && self.doing == Doing::Fall;
            if self.fell && !fell {
                // Up again, and facing the way they lay.
                self.yaw += PI;
            }
            self.fell = fell;
            (self.from, self.doing, self.began) = (self.pose, doing, person.since);
        }
        // A late draw must sample the action at the same age as an on-time draw.
        #[allow(clippy::cast_precision_loss)]
        let since = (now - self.began as f32 * TICK).max(0.0);
        let moved = (at - self.at).length();
        self.at = at;
        if person.health != self.health {
            if person.health == Health::Wounded {
                self.hurt = now;
            }
            self.health = person.health;
        }
        let actor = Actor {
            who,
            person,
            doing,
            since,
            now,
            mood: self.mood,
            fell: self.fell,
        };
        let acted = actor.act(kit.folk());
        let name = acted.map_or(clip_of(doing), |(act, _)| act.clip);
        if anew || name != self.act {
            self.from = self.pose;
            self.act = name;
            self.acting = if anew { now - since } else { now };
        }
        let clip = kit.folk().clip(doing);
        #[allow(clippy::cast_precision_loss)]
        let beat = who as f32 * 0.37;
        let share = match (doing, stride(doing)) {
            _ if acted.is_some() => 0.0,
            (_, Some(stride)) => {
                self.strides += moved / stride;
                self.strides + beat
            }
            (Doing::Draw, _) => since / DRAWS,
            (Doing::Loose, _) => since / LETS_GO,
            (Doing::Reel | Doing::Fall, _) => since / clip.seconds,
            // With the beam: back as far as it is drawn, and forward as it strikes.
            (Doing::Heave, _) => 0.6 - 0.35 * frame.heave,
            _ => now / clip.seconds + beat,
        };
        let target = if let Some((act, stride)) = acted {
            if stride > 0.0 {
                self.strides += moved / stride;
                act.after(self.strides + beat).pose(kit.folk())
            } else {
                act.pose(kit.folk())
            }
        } else if doing == Doing::Heave {
            *frame.stroke.get_or_init(|| clip.at(share))
        } else {
            clip.at(share)
        };
        let blend = ((now - self.acting) / BLEND).clamp(0.0, 1.0);
        self.pose = self.from.towards(&target, blend);
        if body.is_none() && doing != Doing::Lie {
            self.pose = flinch(kit.folk(), self.pose, now - self.hurt);
        }
        if let Some(body) = body {
            return body * Mat4::from_translation(Vec3::NEG_Y * TALL / 2.0) * ahead();
        }
        // In the camp they stand as they like, together.
        let (facing, aside) = if self.mood.resting && doing == Doing::Watch {
            let turn = beat * 7.7;
            let aside = (at - frame.camp) * 0.55 + Vec3::new(turn.sin(), 0.0, turn.cos()) * 0.5;
            (person.facing + 2.4 * (beat * 2.7).sin(), aside)
        } else {
            (person.facing, Vec3::ZERO)
        };
        let quick = if anew && self.pose == Pose::STILL {
            1.0
        } else {
            1.0 - (-2.0 * by).exp()
        };
        self.aside = self.aside.lerp(aside, quick);
        let left = facing - self.yaw;
        let left = left - (left / (2.0 * PI)).round() * 2.0 * PI;
        self.yaw += if doing == Doing::Lie {
            left
        } else {
            left * (1.0 - (-9.0 * by).exp())
        };
        let turned = if self.fell { self.yaw + PI } else { self.yaw };
        Mat4::from_translation(at + self.aside)
            * Mat4::from_rotation_y(turned)
            * Mat4::from_scale(Vec3::splat(size(who)))
            * ahead()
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
        (kit, ground): (&Kit, &Ground),
        siege: &Siege,
        motion: &Motion,
        share: f32,
        eye: Vec3,
    ) {
        #[allow(clippy::cast_precision_loss)]
        let now = (siege.ticks() as f32 + share) * TICK;
        let by = (now - self.shown).max(0.0);
        self.shown = now;
        self.show_people(world, (kit, ground), siege, motion, share, (now, by), eye);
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
        (kit, ground): (&Kit, &Ground),
        siege: &Siege,
        motion: &Motion,
        share: f32,
        time: (f32, f32),
        eye: Vec3,
    ) {
        let mut frame = Frame::new(time, drawn_back(motion, share));
        frame.camp = rest_of(siege);
        for (who, person) in siege.people().all().iter().enumerate() {
            if self.figures.len() == who {
                let piece = piece_of(who, person);
                let nodes = kit.folk().piece(piece);
                self.figures.push(Figure::new(piece, nodes, person));
            }
            // Who goes over the bridge and who pushes is settled only when the tower sets out.
            let piece = piece_of(who, person);
            if self.figures[who].piece != piece {
                let nodes = kit.folk().piece(piece);
                let new = Figure::new(piece, nodes, person);
                let old = std::mem::replace(&mut self.figures[who], new);
                for drawn in old.parts.into_iter().flatten() {
                    world.remove_instance(drawn.id);
                }
            }
            let figure = &mut self.figures[who];
            let body = person.body.and_then(|body| motion.place(body, share));
            let at = motion.stand(who, share).unwrap_or(vec3(person.at));
            // Whoever is in the water wades.
            let at = at - Vec3::Y * sink(siege, ground, at);
            let engine = siege.besiegers().engine_of(who);
            figure.mood = Mood {
                glad: match siege.outcome() {
                    Outcome::Playing => false,
                    Outcome::Won(_) => person.side == Side::Besiegers,
                    Outcome::Lost => person.side == Side::Garrison,
                },
                resting: person.side == Side::Besiegers && engine.is_none(),
                heavy: engine.is_some_and(|engine| {
                    matches!(siege.engines().get(engine), Some(Engine::Tower(_)))
                }),
            };
            let place = figure.move_on(kit, (who, person), body, at, &frame);
            let nodes = kit.folk().piece(figure.piece);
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
            let what = (kit.bar(), kit.plain().traces[trace]);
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

/// The middle of where the company rests.
fn rest_of(siege: &Siege) -> Vec3 {
    let people = siege.people().all().iter().enumerate();
    let resting = people.filter(|(who, person)| {
        person.side == Side::Besiegers
            && person.doing == Doing::Watch
            && siege.besiegers().engine_of(*who).is_none()
    });
    let (sum, count) = resting.fold((Vec3::ZERO, 0.0), |(sum, count), (_, person)| {
        (sum + vec3(person.at), count + 1.0)
    });
    sum / f32::max(count, 1.0)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{Figures, Kits};
    use siege_sim::Scenario;

    fn garrison(world: &mut World) -> Kit {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/kits/siege-garrison/kit.tar"
        );
        let garrison =
            Figures::read(&std::fs::read(path).expect("run scripts/pack-kits.sh")).unwrap();
        Kit::new(
            world,
            &Kits {
                garrison: Some(garrison),
                ..Kits::default()
            },
        )
    }

    #[test]
    fn formation_turn_takes_the_same_time_on_a_late_frame() {
        let kit = Kit::new(&mut World::mirrored(), &Kits::default());
        let mut person = Siege::new(Scenario::practice()).people().all()[0].clone();
        person.facing = 3.;
        let first = Figure::new(piece_of(0, &person), &[], &person);
        person.facing = -2.;
        let turn = |frames: u16| {
            let mut f = Figure::new(piece_of(0, &person), &[], &person);
            f.yaw = first.yaw;
            let dt = 0.15 / f32::from(frames);
            for i in 1..=frames {
                f.move_on(
                    &kit,
                    (0, &person),
                    None,
                    Vec3::ZERO,
                    &Frame::new((dt * f32::from(i), dt), 0.),
                );
            }
            f.yaw
        };
        println!("single={} split={}", turn(1), turn(9));
        assert!((turn(1) - turn(9)).abs() < 1e-5);
        assert!(turn(1) > 3. && turn(1) < 2. * PI - 2.);
    }

    #[test]
    #[ignore = "requires scripts/pack-kits.sh"]
    fn late_reactions_stay_on_each_archers_own_clock() {
        let kit = garrison(&mut World::mirrored());
        let mut person = Siege::new(Scenario::practice()).people().all()[0].clone();
        person.trade = Trade::Archer;
        let mut poses = vec![];
        for tick in [60_u16, 74] {
            person.doing = Doing::Watch;
            let mut figure = Figure::new(piece_of(0, &person), &[], &person);
            person.doing = Doing::Draw;
            person.since = u64::from(tick);
            figure.move_on(
                &kit,
                (0, &person),
                None,
                Vec3::ZERO,
                &Frame::new((100. * TICK, 0.1), 0.),
            );
            let expected = kit
                .folk()
                .clip(Doing::Draw)
                .at((100. * TICK - f32::from(tick) * TICK) / DRAWS);
            assert_eq!(figure.pose, expected);
            poses.push(figure.pose);
        }
        assert_ne!(poses[0], poses[1]);
    }

    #[test]
    #[ignore = "requires scripts/pack-kits.sh"]
    fn sharing_a_stroke_keeps_individual_blends_and_a_cut_keeps_clocks() {
        let mut world = World::mirrored();
        let kit = garrison(&mut world);
        let mut siege = Siege::new(Scenario::practice());
        for _ in 0..60 {
            siege.tick(&[]);
        }
        let mut motion = Motion::default();
        motion.read(&siege);
        let mut crowd = Crowd::default();
        let ground = Ground::new(siege.scenario());
        let mut person = siege.people().all()[0].clone();
        let mut a = Figure::new(piece_of(0, &person), &[], &person);
        let mut b = Figure::new(piece_of(1, &person), &[], &person);
        let frame = Frame::new((2., 0.1), 0.2);
        person.doing = Doing::Heave;
        person.since = 60;
        a.move_on(&kit, (0, &person), None, Vec3::ZERO, &frame);
        let expected = kit.folk().clip(Doing::Heave).at(0.6 - 0.35 * 0.2);
        assert_eq!(frame.stroke.get(), Some(&expected));
        assert_eq!(a.pose, expected);
        person.since = 118;
        b.move_on(&kit, (1, &person), None, Vec3::ZERO, &frame);
        assert_ne!(a.pose, b.pose);
        let frame = Frame::new((2.3, 0.3), -0.2);
        for f in [&mut a, &mut b] {
            f.move_on(&kit, (0, &person), None, Vec3::ZERO, &frame);
        }
        assert_eq!(a.pose, b.pose);
        assert_ne!(a.pose, expected);

        let mut people = Vec::new();
        for eye in [Vec3::ZERO, Vec3::splat(500.), Vec3::ZERO] {
            crowd.show(&mut world, (&kit, &ground), &siege, &motion, 0.5, eye);
            let poses = crowd
                .figures
                .iter()
                .map(|f| (f.pose, f.strides, f.began, f.yaw))
                .collect::<Vec<_>>();
            if people.is_empty() {
                people = poses;
            } else {
                assert_eq!(people, poses);
            }
        }
    }

    #[test]
    #[ignore = "timing with the fetched garrison"]
    fn sample_formation() {
        let kit = garrison(&mut World::mirrored());
        let siege = Siege::new(Scenario::practice());
        for doing in [Doing::Heave, Doing::Watch] {
            let mut people = siege.people().all().to_vec();
            for p in &mut people {
                p.doing = doing;
            }
            let mut figures: Vec<_> = people
                .iter()
                .enumerate()
                .map(|(i, p)| Figure::new(piece_of(i, p), &[], p))
                .collect();
            let start = std::time::Instant::now();
            for frame in 1..=12000_u16 {
                let time = f32::from(frame) * TICK;
                let frame = Frame::new((time, TICK), time.sin());
                for (i, (f, p)) in figures.iter_mut().zip(&people).enumerate() {
                    std::hint::black_box(f.move_on(&kit, (i, p), None, vec3(p.at), &frame));
                    std::hint::black_box(f.pose);
                }
            }
            println!("{doing:?} {} actors {:?}", figures.len(), start.elapsed());
        }
    }
}
