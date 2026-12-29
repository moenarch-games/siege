//! What stands on the field, as render-engine instances: the simulation's pieces, the engine
//! ([`machine`]), the traces of the last shots and the country around. It only reads the
//! simulation.

mod acting;
pub mod camp;
mod country;
mod crowd;
mod ground;
mod machine;
mod marks;
mod tower;

use crate::kit::{Kit, Kits, Look, wear_stage};
use crate::shape::{Dice, Shaper};
use country::Country;
use crowd::Crowd;
use ground::Ground;
use machine::Machine;
use marks::Marks;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::grass::GrassInteractor;
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, World,
};
use siege_sim::field::{RAM_FRAME, TOWER};
use siege_sim::{Block, Form, PieceId, Place, Pose, Role, Siege, Vector};
use std::collections::HashMap;

pub fn vec3(v: Vector) -> Vec3 {
    Vec3::new(v.0, v.1, v.2)
}

pub fn instance(mesh: MeshId, material: MaterialId, place: Mat4) -> Instance {
    Instance {
        mesh,
        material,
        world_from_local: place,
        skin: None,
        shadow: ShadowCasting::ALL,
        appearance: Appearance::DEFAULT,
        previous_world_from_local: None,
    }
}

/// Where the pieces were a tick ago and are now, to draw them in between.
#[derive(Default)]
pub struct Motion {
    before: HashMap<PieceId, Pose>,
    now: HashMap<PieceId, Pose>,
    /// Where everybody's feet were and are.
    stood: Vec<Vector>,
    stand: Vec<Vector>,
}

/// A piece that moves farther than this in a tick was put somewhere else (metres).
const JUMP: f32 = 2.5;

impl Motion {
    /// Reads the pieces after a tick.
    pub fn read(&mut self, siege: &Siege) {
        std::mem::swap(&mut self.before, &mut self.now);
        self.now.clear();
        let field = siege.field();
        self.now.extend(
            field
                .pieces()
                .filter_map(|(id, _)| Some((id, field.pose(id)?))),
        );
        std::mem::swap(&mut self.stood, &mut self.stand);
        self.stand.clear();
        self.stand
            .extend(siege.people().all().iter().map(|person| person.at));
    }

    /// Where the feet of the person numbered `who` are, `share` of a tick after the earlier
    /// reading.
    pub fn stand(&self, who: usize, share: f32) -> Option<Vec3> {
        let now = vec3(*self.stand.get(who)?);
        let before = self.stood.get(who).map_or(now, |&at| vec3(at));
        Some(if before.distance(now) > JUMP {
            now
        } else {
            before.lerp(now, share)
        })
    }

    /// The piece's place, `share` of a tick after the earlier reading.
    pub fn place(&self, id: PieceId, share: f32) -> Option<Mat4> {
        let now = self.now.get(&id)?;
        let before = self.before.get(&id).unwrap_or(now);
        let turn = |pose: &Pose| {
            let q = pose.orientation;
            Quat::from_xyzw(q.0, q.1, q.2, q.3)
        };
        let (from, to) = (vec3(before.position), vec3(now.position));
        if from.distance(to) > JUMP {
            return Some(Mat4::from_rotation_translation(turn(now), to));
        }
        Some(Mat4::from_rotation_translation(
            turn(before).lerp(turn(now), share),
            from.lerp(to, share),
        ))
    }
}

/// An instance and where it was last put.
struct Drawn {
    id: InstanceId,
    instance: Instance,
}

impl Drawn {
    fn new(world: &mut World, instance: Instance) -> Self {
        Self {
            id: world.add_instance(instance),
            instance,
        }
    }

    /// Tells the world only of real changes: a resting wall costs nothing.
    fn set(&mut self, world: &mut World, instance: Instance) {
        if self.instance != instance {
            self.instance = instance;
            world.set_instance(self.id, instance);
        }
    }

    fn place(&mut self, world: &mut World, place: Mat4) {
        self.set(
            world,
            Instance {
                world_from_local: place,
                ..self.instance
            },
        );
    }
}

/// A dot of a trace every so many ticks.
const DOT_EVERY: usize = 6;

/// A piece on the stage: its layers and how its mesh is stretched.
struct Shown {
    layers: Vec<Drawn>,
    scale: Vec3,
    /// How battered it is shown ([`wear_stage`]).
    wear: u8,
}

impl Shown {
    fn new(world: &mut World, look: &Look, place: Mat4, tint: Vec3) -> Self {
        let place = place * Mat4::from_scale(look.scale);
        let layers = look
            .layers
            .iter()
            .map(|layer| {
                let mut drawn = instance(layer.mesh, layer.material, place);
                drawn.appearance.tint = tint;
                Drawn::new(world, drawn)
            })
            .collect();
        Self {
            layers,
            scale: look.scale,
            wear: 0,
        }
    }

    fn place(&mut self, world: &mut World, place: Mat4) {
        for layer in &mut self.layers {
            layer.place(world, place * Mat4::from_scale(self.scale));
        }
    }

    fn remove(self, world: &mut World) {
        for layer in self.layers {
            world.remove_instance(layer.id);
        }
    }
}

/// See the module.
pub struct Stage {
    kit: Kit,
    pieces: HashMap<PieceId, Shown>,
    /// The structure's block every piece of it began as.
    blocks: HashMap<PieceId, usize>,
    machines: Vec<Machine>,
    crowd: Crowd,
    marks: Marks,
    country: Country,
    /// The cloth on the standard and the piece it flies from.
    banner: Option<(PieceId, Vec<Drawn>)>,
    dot: MeshId,
    /// The dots of the last shot and of the one before, and which shot the last is.
    traces: [Vec<InstanceId>; 2],
    traced: usize,
    /// The stones waiting beside the engine, and where the engine stood when they were laid there.
    pile: Vec<Shown>,
    piled_at: Vec3,
}

impl Stage {
    pub fn new(world: &mut World, siege: &Siege, kits: &Kits) -> Self {
        let kit = Kit::new(world, kits);
        let country = Country::new(world, &kit, siege.scenario());
        let mut dot = Shaper::new(1.0);
        dot.stone(1.0, 0.0, 0);
        let dot = world.add_mesh(&dot.finish());
        Self {
            kit,
            pieces: HashMap::new(),
            blocks: HashMap::new(),
            machines: Vec::new(),
            crowd: Crowd::default(),
            marks: Marks::default(),
            country,
            banner: None,
            dot,
            traces: Default::default(),
            traced: 0,
            pile: Vec::new(),
            piled_at: Vec3::ZERO,
        }
    }

    /// Clears the stage for `siege`, which may be about another castle.
    pub fn begin(&mut self, world: &mut World, siege: &Siege) {
        self.clear(world);
        self.country.begin(world, &self.kit, siege.scenario());
    }

    /// Lays a plainer country, for who draws slowly.
    #[cfg(target_arch = "wasm32")]
    pub fn simplify(&mut self, world: &mut World, siege: &Siege) {
        self.country.simplify(world, &self.kit, siege.scenario());
    }

    /// Takes the siege off the stage.
    fn clear(&mut self, world: &mut World) {
        for (_, shown) in self.pieces.drain() {
            shown.remove(world);
        }
        self.blocks.clear();
        for machine in self.machines.drain(..) {
            machine.remove(world);
        }
        self.crowd.clear(world);
        self.marks.clear(world);
        for drawn in self.banner.take().into_iter().flat_map(|banner| banner.1) {
            world.remove_instance(drawn.id);
        }
        for id in self.traces.iter_mut().flat_map(std::mem::take) {
            world.remove_instance(id);
        }
        self.traced = 0;
        for stone in self.pile.drain(..) {
            stone.remove(world);
        }
    }

    /// Brings the instances to where the siege is, `share` of a tick after the last but one.
    pub fn show(
        &mut self,
        world: &mut World,
        siege: &Siege,
        motion: &Motion,
        share: f32,
        (seconds, eye): (f32, Vec3),
    ) {
        if self.blocks.is_empty() {
            let numbered = siege.blocks().iter().enumerate();
            self.blocks = numbered.map(|(index, &id)| (id, index)).collect();
        }
        if self.machines.is_empty() {
            let engines = siege.engines().iter();
            let machines = engines.map(|engine| Machine::new(world, &mut self.kit, engine));
            self.machines = machines.collect();
        }
        self.country.show(world, eye);
        self.tread(world, siege, motion, share);
        self.show_pieces(world, siege, motion, share);
        for (machine, engine) in self.machines.iter_mut().zip(siege.engines()) {
            machine.show(world, &self.kit, siege, engine, motion, share);
        }
        let ground = self.country.ground();
        self.crowd
            .show(world, (&self.kit, ground), siege, motion, share, eye);
        self.fly(world, siege, motion, share, seconds);
        self.show_traces(world, siege);
        self.show_pile(world, siege);
    }

    /// What fell into the water in the tick just read: where, and how fast.
    pub fn splashes(&self, motion: &Motion) -> Vec<(Vec3, f32)> {
        /// As high over the field as this a stone meets the water.
        const MEETS: f32 = 0.75;
        let ground = self.country.ground();
        let fallen = motion.now.iter().filter_map(|(id, now)| {
            let before = motion.before.get(id)?;
            let fell = before.position.1 - now.position.1;
            (before.position.1 > MEETS && now.position.1 <= MEETS && fell > 0.02)
                .then(|| (vec3(now.position), fell / siege_sim::TICK))
        });
        fallen
            .filter(|(at, _)| ground.depth(at.x, at.z) > 0.25)
            .map(|(at, speed)| (Vec3::new(at.x, ground::WATER, at.z), speed))
            .collect()
    }

    /// Lets the grass feel who goes through it: engines, people and stones near the ground.
    fn tread(&self, world: &mut World, siege: &Siege, motion: &Motion, share: f32) {
        let ball = |at: Vec3, radius| GrassInteractor::sphere(at + Vec3::Y * radius * 0.6, radius);
        let mut treads: Vec<GrassInteractor> = Vec::new();
        for (who, person) in siege.people().all().iter().enumerate() {
            if person.body.is_none() && person.at.1 < 0.6 {
                let at = motion.stand(who, share).unwrap_or(vec3(person.at));
                treads.push(ball(at, 0.27));
            }
        }
        for (id, piece) in siege.field().pieces() {
            let radius = match (piece.role, piece.form) {
                (Role::Boulder, Form::Ball(radius)) => radius * 1.2,
                _ => continue,
            };
            if let Some(place) = motion.place(id, share)
                && place.w_axis.y < 2.0
            {
                treads.push(GrassInteractor::sphere(place.w_axis.truncate(), radius));
            }
        }
        for (id, wide, long) in [(RAM_FRAME, 1.44, 2.4), (TOWER, 1.9, 2.4)] {
            let Some(place) = motion.place(id, share) else {
                continue;
            };
            for side in [-wide, wide] {
                let end = |z: f32| place.transform_point3(Vec3::new(side, 0.25, z));
                treads.push(GrassInteractor::capsule(end(-long), end(long), 0.35));
            }
        }
        world.set_grass_interactors(&treads);
    }

    /// Draws what helps to decide: how far the garrison's bows reach, if `reach`, where the
    /// engines on the towers aim, and the siege tower's way while `chosen` is its number.
    pub fn mark(&mut self, world: &mut World, siege: &Siege, reach: bool, chosen: Option<usize>) {
        self.marks.show(world, &self.kit, siege, reach, chosen);
    }

    fn show_pieces(&mut self, world: &mut World, siege: &Siege, motion: &Motion, share: f32) {
        let field = siege.field();
        let gone: Vec<PieceId> = self
            .pieces
            .keys()
            .copied()
            .filter(|&id| field.piece(id).is_none())
            .collect();
        for id in gone {
            if let Some(shown) = self.pieces.remove(&id) {
                shown.remove(world);
            }
        }
        for (id, piece) in field.pieces() {
            let Some(place) = motion.place(id, share) else {
                continue;
            };
            // Engines are drawn by their models, people and what they work by the crowd.
            if matches!(
                piece.role,
                Role::Engine | Role::Person | Role::Wreck | Role::Tower
            ) {
                continue;
            }
            let place = if piece.is_fixed() {
                place
            } else {
                let sunk = sink(siege, self.country.ground(), place.w_axis.truncate());
                Mat4::from_translation(Vec3::NEG_Y * sunk) * place
            };
            let worn = siege.gate().and_then(|gate| gate.wear(id)).unwrap_or(0.0);
            let wear = piece.part.map_or(0, |part| wear_stage(part, worn));
            if let Some(shown) = self.pieces.get_mut(&id) {
                // The bar's bursting does not mend the doors.
                if shown.wear >= wear {
                    shown.place(world, place);
                    continue;
                }
                if let Some(shown) = self.pieces.remove(&id) {
                    shown.remove(world);
                }
            }
            let index = self.blocks.get(&id);
            let block = index.map(|&index| &siege.scenario().structure.blocks[index]);
            // Rubble and roofs differ from their neighbours, whatever order they came in.
            let mut dice = Dice::new(id.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pick = (dice.next() * 60.0) as u32;
            let look = match (piece.part, piece.form) {
                (Some(part), _) | (None, Form::Boxes(part)) => {
                    let place = block.map_or(Place::default(), |block| block.place);
                    let pick = block.map_or(pick, |block| pick + u32::from(block.place.along));
                    self.kit
                        .part(world, (part, piece.material), place, worn, pick)
                }
                (None, Form::Box(half)) => {
                    self.kit.fragment(world, piece.material, vec3(half), pick)
                }
                (None, Form::Ball(radius)) => self.kit.boulder(world, radius, pick),
                (None, Form::Tower) => continue,
            };
            let foot = siege.scenario().structure.mound.as_ref();
            let foot = foot.map_or(0.0, |mound| mound.height);
            let tint = block.map_or(Vec3::ONE, |block| weather(block, foot));
            let mut shown = Shown::new(world, &look, place, tint);
            shown.wear = wear;
            self.pieces.insert(id, shown);
        }
    }

    /// The cloth on the standard, in the wind.
    fn fly(&mut self, world: &mut World, siege: &Siege, motion: &Motion, share: f32, time: f32) {
        if self.banner.is_none() {
            let mut pieces = siege.field().pieces();
            let Some((id, _)) = pieces.find(|(_, piece)| piece.role == Role::Standard) else {
                return;
            };
            let layers = self.kit.piece(world, "standard.cloth");
            let drawn = layers.into_iter().map(|layer| {
                Drawn::new(world, instance(layer.mesh, layer.material, Mat4::IDENTITY))
            });
            self.banner = Some((id, drawn.collect()));
        }
        if let Some((id, layers)) = &mut self.banner
            && let Some(place) = motion.place(*id, share)
        {
            let (positions, normals) = self.kit.cloth_at(time);
            for layer in layers {
                let mesh = layer.instance.mesh;
                world.set_mesh_positions_normals(mesh, &positions, &normals);
                layer.place(world, place);
            }
        }
    }

    fn show_traces(&mut self, world: &mut World, siege: &Siege) {
        let shots = siege.shots();
        if self.traced != shots.len() {
            self.traced = shots.len();
            for id in self.traces.iter_mut().flat_map(std::mem::take) {
                world.remove_instance(id);
            }
        }
        for (age, shot) in shots.iter().rev().take(2).enumerate() {
            let dots = &mut self.traces[age];
            while let Some(&at) = shot.path.get(dots.len() * DOT_EVERY) {
                let size = [0.13, 0.09][age];
                let place = Mat4::from_scale_rotation_translation(
                    Vec3::splat(size),
                    Quat::IDENTITY,
                    vec3(at),
                );
                dots.push(world.add_instance(Instance {
                    shadow: ShadowCasting::NONE,
                    ..instance(self.dot, self.kit.plain().traces[age], place)
                }));
            }
        }
    }

    fn show_pile(&mut self, world: &mut World, siege: &Siege) {
        let loaded = siege.engine().loaded();
        let waiting = usize::from(siege.stones()) - usize::from(loaded.is_some());
        let foot = vec3(siege.engine().stand().0);
        if self.piled_at != foot {
            self.piled_at = foot;
            for stone in self.pile.drain(..) {
                stone.remove(world);
            }
        }
        while self.pile.len() > waiting {
            if let Some(stone) = self.pile.pop() {
                stone.remove(world);
            }
        }
        let radius = siege.engine().stone_radius();
        let station = siege.scenario().stations[siege.station()];
        while self.pile.len() < waiting {
            #[allow(clippy::cast_precision_loss)]
            let i = self.pile.len() as f32;
            let beside = Vec3::new(
                4.6 + (i % 2.0) * 0.8,
                radius * 0.95,
                1.0 + (i / 2.0).floor() * 0.85,
            );
            let place = Mat4::from_translation(foot)
                * Mat4::from_rotation_y(-station.towards)
                * Mat4::from_translation(beside)
                * Mat4::from_rotation_y(i * 1.7);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let look = self.kit.boulder(world, radius, i as u32);
            self.pile.push(Shown::new(world, &look, place, Vec3::ONE));
        }
    }
}

/// How far something at `at` is drawn below where the simulation has it: into the water, unless a
/// causeway carries it there.
fn sink(siege: &Siege, ground: &Ground, at: Vec3) -> f32 {
    let sunk = ground.sink(at);
    if sunk <= 0.0 {
        return 0.0;
    }
    let laid = siege.causeways().all().iter().filter_map(|way| {
        let off = at - vec3(way.to.origin);
        let across = off.dot(Vec3::new(way.to.yaw.cos(), 0.0, -way.to.yaw.sin()));
        (across.abs() < siege_sim::moat::LANE).then_some(if way.done { 1.0 } else { way.laid })
    });
    sunk * (1.0 - laid.fold(0.0, f32::max).min(1.0))
}

/// What the years did to a wall where `block` stands in it, `foot` the height of its foot: a
/// slow drift of tone along and up it, never a step from one block to the next, so that blocks
/// do not read as tiles. The masonry's own differences are in the kit's textures.
fn weather(block: &Block, foot: f32) -> Vec3 {
    if !matches!(block.part.spec().class, siege_sim::parts::Class::Stone) {
        return Vec3::ONE;
    }
    let at = vec3(block.position);
    let round = block.yaw * 6.0;
    let drift = (at.x * 0.31 + round).sin() * (at.z * 0.27 + at.y * 0.45).cos();
    let warm = (at.z * 0.19 - at.x * 0.13 + at.y * 0.3).sin();
    // Damp climbs out of the ground.
    let damp = (1.0 - (at.y - foot) / 2.6).clamp(0.0, 1.0);
    let shade = 1.0 + 0.045 * drift - 0.17 * damp * damp;
    Vec3::new(
        shade * (1.0 + 0.018 * warm - 0.03 * damp),
        shade,
        shade * (1.0 - 0.03 * warm - 0.05 * damp),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::{Command, EngineState, Scenario};

    /// Everything a stage puts up for a siege goes with it, whatever the siege looked like.
    #[test]
    fn a_new_siege_starts_on_a_clean_stage() {
        let mut world = World::mirrored();
        let mut siege = Siege::new(Scenario::practice());
        let mut stage = Stage::new(&mut world, &siege, &Kits::default());
        let mut motion = Motion::default();
        motion.read(&siege);
        stage.show(&mut world, &siege, &motion, 0.5, (0.0, Vec3::ZERO));
        let whole = stage.pieces.len();
        // The blocks, the standard and the stone in the sling.
        assert_eq!(whole, siege.scenario().structure.blocks.len() + 2);
        assert_eq!(stage.pile.len(), 7);

        // Two degrees right and into the wall.
        for (setting, steps) in [(0, 4), (2, -9)] {
            siege.tick(&[Command::Adjust {
                engine: 0,
                setting,
                steps,
            }]);
        }
        while siege.shots().first().is_none_or(|shot| shot.broken == 0) {
            let ready = siege.engine().state() == EngineState::Ready;
            siege.tick(if ready {
                &[Command::Act { engine: 0 }]
            } else {
                &[]
            });
            assert!(siege.ticks() < 900, "nothing broke");
            motion.read(&siege);
            stage.show(&mut world, &siege, &motion, 0.5, (0.0, Vec3::ZERO));
        }
        assert!(stage.pieces.len() > whole);
        assert!(!stage.traces[0].is_empty());

        stage.clear(&mut world);
        assert!(stage.machines.is_empty() && stage.blocks.is_empty());
        assert!(stage.pieces.is_empty() && stage.banner.is_none() && stage.pile.is_empty());
        siege = Siege::new(siege.scenario().clone());
        motion = Motion::default();
        motion.read(&siege);
        stage.show(&mut world, &siege, &motion, 0.0, (0.0, Vec3::ZERO));
        assert_eq!(stage.pieces.len(), whole);
        assert!(stage.traces.iter().all(Vec::is_empty));
    }
}
