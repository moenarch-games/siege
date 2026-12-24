//! The field: the ground and every rigid piece on it, on physics-engine. Engines, structures and
//! boulders all add their pieces here; the field steps them, breaks what is hit too hard and
//! reports what happened.

use std::collections::BTreeMap;

use physics_engine::BodyId;
use physics_engine::CollisionLayers3d;
use physics_engine::approximate::{
    Body, CompoundChild, Config, ContactGeneration, DistanceJoint, JointId, Motor,
    PreparedCompound, RevoluteJoint, Shape, World,
};

use crate::hash::{Hasher, unit};
use crate::material::Material;
use crate::math::{Quaternion, Vector};
use crate::structure::Block;

/// A piece's number, stable while it exists. Engine parts keep theirs when the engine is
/// loaded again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PieceId(pub u32);

/// The engine's parts, below every other piece.
pub const MOUNT: PieceId = PieceId(1);
pub const ARM: PieceId = PieceId(2);
pub const COUNTERWEIGHT: PieceId = PieceId(3);
/// The first number given to blocks, boulders and rubble.
const FIRST_FREE: u32 = 16;
/// The ground's key, below every piece's.
const GROUND_KEY: u64 = 0;

/// What a piece is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// A structure's block.
    Block,
    /// A fragment of a broken block.
    Rubble,
    /// A stone an engine throws.
    Boulder,
    /// Part of an engine; it touches nothing on the field.
    Engine,
    /// The defenders' standard.
    Standard,
}

/// A piece's shape, about its pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Half extents.
    Box(Vector),
    /// Radius.
    Ball(f32),
    /// A pole on a plinth, [`STANDARD_HEIGHT`] tall, its pose at the foot.
    Standard,
}

/// The standard's height in metres, its plinth's half extents and its pole's half width.
pub const STANDARD_HEIGHT: f32 = 5.0;
pub const PLINTH: Vector = Vector(0.55, 0.2, 0.55);
pub const POLE: f32 = 0.07;

/// Where a piece is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vector,
    pub orientation: Quaternion,
}

/// A rigid piece of the field.
#[derive(Clone, Debug)]
pub struct Piece {
    pub role: Role,
    pub form: Form,
    pub material: Material,
    body: BodyId,
    /// The breaking impulse left (N·s); `None` never breaks.
    strength: Option<f32>,
    /// Its velocity before the current step.
    before: Vector,
}

/// Something that happened during a tick, for sounds and dust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The engine was let go.
    Loosed { at: Vector },
    /// The stone left the sling.
    Released { at: Vector },
    /// Two pieces, or a piece and the ground, met hard.
    Struck { at: Vector, impulse: f32 },
    /// A block broke up.
    Broke { at: Vector, material: Material },
    /// A fragment was crushed to dust.
    Crushed { at: Vector },
}

/// Contacts closing slower than this (m/s) only carry load: they never strike or break.
const STRIKING_SPEED: f32 = 1.5;
/// Below this share of a block's whole strength a blow leaves no crack.
const CRACKING_SHARE: f32 = 0.2;
/// A boulder's blow also cracks the blocks around it: all of it at the blow, none this far away
/// (metres).
const SHOCK_REACH: f32 = 1.5;
/// Fragments are this much tougher than the block they came from (its cracks are what they are
/// not), so a fall leaves a heap; what does crush them leaves dust.
const RUBBLE_TOUGHNESS: f32 = 8.0;
/// Fragments are this much smaller than the space they came from: the rest is dust, and what
/// stood on the block slumps.
const SHRUNK: f32 = 0.66;
/// Fragments fly apart at least this fast (m/s).
const BURST: f32 = 1.6;
/// The least impulse (N·s) reported as a blow.
const AUDIBLE_IMPULSE: f32 = 250.0;

/// Engine parts touch nothing; the stone in the sling is a boulder and does.
const ENGINE_LAYER: CollisionLayers3d = CollisionLayers3d::new(0b10, 0);
const FIELD_LAYER: CollisionLayers3d = CollisionLayers3d::new(0b01, 0b01);

/// See the module.
#[derive(Clone, Debug)]
pub struct Field {
    world: World,
    pieces: BTreeMap<PieceId, Piece>,
    next: u32,
    standard: PreparedCompound,
    events: Vec<Event>,
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

impl Field {
    /// Level, empty ground.
    ///
    /// # Panics
    ///
    /// Never: the configuration is constant and valid.
    #[must_use]
    pub fn new() -> Self {
        let mut world = World::new(Config {
            report_contact_impulses: true,
            // Equal walls and falls at less cost than `Adaptive` (measured on this wall).
            contact_generation: ContactGeneration::PerStep,
            ..Config::default()
        })
        .expect("the field's physics configuration is valid");
        let mut ground = Body::keyed(GROUND_KEY, Shape::HalfSpace, Vector::ZERO, 0.0);
        ground.friction = 0.8;
        ground.layers = FIELD_LAYER;
        world.add_body(ground).expect("the ground is valid");
        let pole = (STANDARD_HEIGHT - 2.0 * PLINTH.1) / 2.0;
        let child = |half: Vector, height: f32, density: f32| CompoundChild {
            shape: Shape::Box(half),
            position: Vector(0.0, height, 0.0),
            orientation: Quaternion::IDENTITY,
            mass: 8.0 * half.0 * half.1 * half.2 * density,
        };
        let standard = PreparedCompound::new(&[
            child(PLINTH, PLINTH.1, Material::Granite.properties().density),
            child(
                Vector(POLE, pole, POLE),
                2.0 * PLINTH.1 + pole,
                Material::Timber.properties().density,
            ),
        ])
        .expect("the standard's shape is valid");
        Self {
            world,
            pieces: BTreeMap::new(),
            next: FIRST_FREE,
            standard,
            events: Vec::new(),
        }
    }

    /// Every piece, in number order.
    pub fn pieces(&self) -> impl Iterator<Item = (PieceId, &Piece)> {
        self.pieces.iter().map(|(&id, piece)| (id, piece))
    }

    #[must_use]
    pub fn piece(&self, id: PieceId) -> Option<&Piece> {
        self.pieces.get(&id)
    }

    /// Where a piece is; `None` once it is gone.
    #[must_use]
    pub fn pose(&self, id: PieceId) -> Option<Pose> {
        let piece = self.pieces.get(&id)?;
        let body = self.world.body(piece.body)?;
        let (position, orientation) = if piece.form == Form::Standard {
            self.standard.origin_pose(body.position, body.orientation)
        } else {
            (body.position, body.orientation)
        };
        Some(Pose {
            position,
            orientation,
        })
    }

    #[must_use]
    pub fn velocity(&self, id: PieceId) -> Option<Vector> {
        self.body(id).map(|body| body.velocity)
    }

    fn body(&self, id: PieceId) -> Option<&Body> {
        self.world.body(self.pieces.get(&id)?.body)
    }

    /// Whether nothing but the engine's own parts is awake.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        self.pieces
            .values()
            .all(|piece| piece.role == Role::Engine || self.world.is_sleeping(piece.body))
    }

    /// Pieces the solver still works on.
    #[must_use]
    pub fn awake(&self) -> usize {
        self.pieces
            .values()
            .filter(|piece| !self.world.is_sleeping(piece.body))
            .count()
    }

    /// Takes the events since the last call.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn report(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Stands a structure's block.
    pub fn stand(&mut self, block: &Block) -> PieceId {
        self.add_box(
            Role::Block,
            block.material,
            block.half,
            Pose {
                position: block.position,
                orientation: Quaternion::IDENTITY,
            },
        )
    }

    fn add_box(&mut self, role: Role, material: Material, half: Vector, pose: Pose) -> PieceId {
        let properties = material.properties();
        let volume = 8.0 * half.0 * half.1 * half.2;
        let mut body = Body::new(Shape::Box(half), pose.position, volume * properties.density);
        body.orientation = pose.orientation;
        let strength = toughness(role, material).map(|toughness| toughness * volume);
        let id = self.number();
        self.insert(id, role, Form::Box(half), material, strength, body)
    }

    /// Lays a boulder down.
    pub(crate) fn boulder(&mut self, mass: f32, position: Vector) -> PieceId {
        let material = Material::Granite;
        let radius = boulder_radius(mass);
        let mut body = Body::new(Shape::Sphere(radius), position, mass);
        // Boulders are not true spheres: they stop rolling.
        body.angular_damping = 0.8;
        let id = self.number();
        self.insert(id, Role::Boulder, Form::Ball(radius), material, None, body)
    }

    /// Plants the standard with its foot at `foot`.
    pub(crate) fn plant_standard(&mut self, foot: Vector) -> PieceId {
        let id = self.number();
        let (position, orientation) = self.standard.body_pose(foot, Quaternion::IDENTITY);
        let mut body = Body::keyed(
            u64::from(id.0),
            Shape::Compound(self.standard.shape()),
            position,
            self.standard.mass(),
        );
        body.orientation = orientation;
        body.layers = FIELD_LAYER;
        body.friction = 0.6;
        let body = self
            .world
            .add_compound(&self.standard, body)
            .expect("the standard is valid");
        self.pieces.insert(
            id,
            Piece {
                role: Role::Standard,
                form: Form::Standard,
                material: Material::Timber,
                body,
                strength: None,
                before: Vector::ZERO,
            },
        );
        id
    }

    /// Adds an engine part of `mass`, or a fixed one for 0, replacing the one numbered `id`.
    pub(crate) fn engine_part(&mut self, id: PieceId, half: Vector, mass: f32, pose: Pose) {
        self.remove(id);
        let mut body = Body::new(Shape::Box(half), pose.position, mass);
        body.orientation = pose.orientation;
        // Engines creak: loose parts stop swinging.
        body.angular_damping = 0.05;
        self.insert(
            id,
            Role::Engine,
            Form::Box(half),
            Material::Timber,
            None,
            body,
        );
    }

    fn number(&mut self) -> PieceId {
        let id = PieceId(self.next);
        self.next += 1;
        id
    }

    fn insert(
        &mut self,
        id: PieceId,
        role: Role,
        form: Form,
        material: Material,
        strength: Option<f32>,
        mut body: Body,
    ) -> PieceId {
        let properties = material.properties();
        body.key = Some(u64::from(id.0));
        body.friction = properties.friction;
        body.restitution = properties.restitution;
        body.layers = if role == Role::Engine {
            ENGINE_LAYER
        } else {
            FIELD_LAYER
        };
        let before = body.velocity;
        let body = self
            .world
            .add_body(body)
            .expect("a piece's body is finite and its number unused");
        self.pieces.insert(
            id,
            Piece {
                role,
                form,
                material,
                body,
                strength,
                before,
            },
        );
        id
    }

    /// Takes a piece, and the joints on it, off the field.
    pub(crate) fn remove(&mut self, id: PieceId) {
        if let Some(piece) = self.pieces.remove(&id) {
            // Not `remove_body`: at the pinned revision that can leave the island graph pointing at
            // the removed body and panic (physics-engine#659).
            self.world
                .remove_bodies(&[piece.body])
                .expect("a listed piece's body is live");
        }
    }

    /// Hinges `b` to `a` about both their local X axes.
    pub(crate) fn hinge(
        &mut self,
        (a, anchor_a): (PieceId, Vector),
        (b, anchor_b): (PieceId, Vector),
        limits: Option<[f32; 2]>,
    ) -> JointId {
        let mut joint = RevoluteJoint::new(self.pieces[&a].body, self.pieces[&b].body, Vector::X);
        joint.anchor_a = anchor_a;
        joint.anchor_b = anchor_b;
        joint.limits = limits;
        self.world
            .add_revolute_joint(joint)
            .expect("an engine's hinge joins two live parts")
    }

    pub(crate) fn set_hinge_limits(&mut self, hinge: JointId, limits: Option<[f32; 2]>) {
        self.world
            .set_revolute_limits(hinge, limits)
            .expect("the hinge is live");
    }

    pub(crate) fn drive_hinge(&mut self, hinge: JointId, motor: Motor) {
        self.world
            .set_revolute_motor(hinge, motor)
            .expect("the hinge is live");
    }

    /// A hinge's angle (radians) and rate.
    pub(crate) fn hinge_state(&self, hinge: JointId) -> (f32, f32) {
        self.world
            .revolute_state(hinge)
            .map_or((0.0, 0.0), |state| (state.angle, state.rate))
    }

    /// Ties `b`'s centre to a point of `a` by a rope.
    pub(crate) fn tie(
        &mut self,
        (a, anchor): (PieceId, Vector),
        b: PieceId,
        length: f32,
    ) -> JointId {
        self.world
            .add_joint(DistanceJoint {
                a: self.pieces[&a].body,
                b: self.pieces[&b].body,
                anchor_a: anchor,
                anchor_b: Vector::ZERO,
                max_length: length,
            })
            .expect("a rope joins two live pieces")
    }

    pub(crate) fn untie(&mut self, rope: JointId) {
        self.world.remove_joint(rope);
    }

    /// Puts a piece to sleep where it is until something wakes it.
    pub(crate) fn hold(&mut self, id: PieceId) {
        if let Some(piece) = self.pieces.get(&id) {
            self.world
                .set_sleeping(piece.body, true)
                .expect("only moving pieces are held");
        }
    }

    /// Moves everything on by `seconds` and breaks the blocks that were hit too hard.
    ///
    /// # Panics
    ///
    /// If the physics step fails, which leaves no field to go on with.
    pub fn step(&mut self, seconds: f32) {
        for piece in self.pieces.values_mut() {
            piece.before = self
                .world
                .body(piece.body)
                .map_or(Vector::ZERO, |body| body.velocity);
        }
        let report = self
            .world
            .step(f64::from(seconds))
            .expect("the field's physics step failed");
        let mut broken: Vec<(PieceId, Vector)> = Vec::new();
        let mut shocks: Vec<(Vector, f32)> = Vec::new();
        // What each boulder still carries through the blocks it broke this step; `None` once
        // something held.
        let mut through: BTreeMap<PieceId, Option<Vector>> = BTreeMap::new();
        for contact in &report.contact_impulses {
            let side = |body: BodyId| {
                let key = self.world.body(body)?.key?;
                let id = PieceId(u32::try_from(key).ok()?);
                self.pieces.contains_key(&id).then_some(id)
            };
            let sides = [side(contact.a), side(contact.b)];
            let before = sides.map(|id| id.map_or(Vector::ZERO, |id| self.pieces[&id].before));
            let closing = (before[0] - before[1]).dot(contact.normal);
            if closing < STRIKING_SPEED {
                continue;
            }
            if contact.normal_impulse > AUDIBLE_IMPULSE {
                self.events.push(Event::Struck {
                    at: contact.point,
                    impulse: contact.normal_impulse,
                });
            }
            for (at, id) in sides.into_iter().enumerate() {
                // The push on this side, and who gave it.
                let push = contact.normal * if at == 0 { -1.0 } else { 1.0 };
                let taken = id.and_then(|id| {
                    let taken = self.strain(id, contact.normal_impulse)?;
                    let mass = self.body(id)?.mass;
                    broken.push((id, before[at] + push * (taken / mass)));
                    Some(taken)
                });
                if let Some(other) = sides[1 - at]
                    && self.pieces[&other].role == Role::Boulder
                {
                    if id.is_some_and(|id| self.pieces[&id].role == Role::Block) {
                        shocks.push((contact.point, taken.unwrap_or(contact.normal_impulse)));
                    }
                    let carried = through
                        .entry(other)
                        .or_insert(Some(self.pieces[&other].before));
                    *carried = carried.zip(taken).and_then(|(velocity, taken)| {
                        Some(velocity - push * (taken / self.body(other)?.mass))
                    });
                }
            }
        }
        // A block stops a boulder only as hard as it takes to break it.
        for (id, velocity) in through {
            if let Some(velocity) = velocity {
                let body = self.pieces[&id].body;
                self.world
                    .set_velocity(body, velocity)
                    .expect("a boulder is dynamic");
            }
        }
        for (at, impulse) in shocks {
            self.shock(at, impulse, &mut broken);
        }
        for (id, velocity) in broken {
            self.shatter(id, velocity);
        }
    }

    /// Cracks the blocks around a blow of `impulse` at `at`; those it breaks join `broken`.
    fn shock(&mut self, at: Vector, impulse: f32, broken: &mut Vec<(PieceId, Vector)>) {
        let near: Vec<(PieceId, f32)> = self
            .pieces()
            .filter(|(_, piece)| piece.role == Role::Block)
            .filter_map(|(id, _)| {
                let far = (self.pose(id)?.position - at).length() / SHOCK_REACH;
                (far < 1.0).then_some((id, impulse * (1.0 - far)))
            })
            .collect();
        for (id, impulse) in near {
            if self.strain(id, impulse).is_some() {
                broken.push((id, self.pieces[&id].before));
            }
        }
    }

    /// Cracks `id` by a blow of `impulse`; the impulse it took if that broke it.
    fn strain(&mut self, id: PieceId, impulse: f32) -> Option<f32> {
        let piece = self.pieces.get_mut(&id)?;
        let left = piece.strength?;
        let Form::Box(half) = piece.form else {
            return None;
        };
        let whole = toughness(piece.role, piece.material)? * 8.0 * half.0 * half.1 * half.2;
        if left <= 0.0 || impulse < whole * CRACKING_SHARE {
            return None;
        }
        piece.strength = Some(left - impulse);
        (left <= impulse).then_some(left)
    }

    /// Breaks a block into four fragments moving on at `velocity`, spread a little; a fragment
    /// is crushed and gone.
    fn shatter(&mut self, id: PieceId, velocity: Vector) {
        let (Some(pose), Some(piece)) = (self.pose(id), self.pieces.get(&id).cloned()) else {
            return;
        };
        let Form::Box(half) = piece.form else {
            return;
        };
        self.remove(id);
        let at = pose.position;
        if piece.role != Role::Block {
            self.events.push(Event::Crushed { at });
            return;
        }
        self.events.push(Event::Broke {
            at,
            material: piece.material,
        });
        // Cut the two longer sides, off centre.
        let shortest = if half.0 <= half.1 && half.0 <= half.2 {
            0
        } else if half.1 <= half.2 {
            1
        } else {
            2
        };
        let axis = [Vector::X, Vector::Y, Vector::Z];
        let (first, second) = (axis[(shortest + 1) % 3], axis[(shortest + 2) % 3]);
        let thickness = axis[shortest] * half.at(shortest);
        let seed = u64::from(id.0);
        let across = 0.35 + 0.3 * unit(seed, 0);
        for i in 0..2u8 {
            let along = 0.35 + 0.3 * unit(seed, 1 + u64::from(i));
            for j in 0..2u8 {
                let share = |cut: f32, far: bool| {
                    if far {
                        (1.0 - cut, cut)
                    } else {
                        (cut, -1.0 + cut)
                    }
                };
                let (size_a, middle_a) = share(across, i == 1);
                let (size_b, middle_b) = share(along, j == 1);
                let fragment = thickness * SHRUNK
                    + first * (half.dot(first) * size_a * SHRUNK)
                    + second * (half.dot(second) * size_b * SHRUNK);
                let offset =
                    first * (half.dot(first) * middle_a) + second * (half.dot(second) * middle_b);
                let stream = 8 + u64::from(i * 2 + j) * 3;
                let turned = pose.orientation.rotate(offset);
                let scatter = Vector(
                    unit(seed, stream) - 0.5,
                    unit(seed, stream + 1) * 0.6 - 0.3,
                    unit(seed, stream + 2) - 0.5,
                ) + turned.unit();
                let scatter = scatter * (velocity.length() * 0.4).clamp(BURST, 2.0 * BURST);
                let fragment = self.add_box(
                    Role::Rubble,
                    piece.material,
                    fragment,
                    Pose {
                        position: pose.position + turned,
                        orientation: pose.orientation,
                    },
                );
                let body = self.pieces[&fragment].body;
                self.world
                    .set_velocity(body, velocity + scatter)
                    .expect("a fragment is dynamic");
            }
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for (id, piece) in &self.pieces {
            hasher.word(u64::from(id.0));
            hasher.real(piece.strength.unwrap_or(-1.0));
            if let Some(body) = self.world.body(piece.body) {
                for Vector(x, y, z) in [body.position, body.velocity, body.angular_velocity] {
                    hasher.real(x);
                    hasher.real(y);
                    hasher.real(z);
                }
                let Quaternion(x, y, z, w) = body.orientation;
                for part in [x, y, z, w] {
                    hasher.real(part);
                }
            }
        }
    }
}

/// The impulse (N·s) that breaks a cubic metre of `material` in a piece of `role`.
fn toughness(role: Role, material: Material) -> Option<f32> {
    let share = match role {
        Role::Block => 1.0,
        Role::Rubble => RUBBLE_TOUGHNESS,
        Role::Boulder | Role::Engine | Role::Standard => return None,
    };
    Some(material.properties().toughness? * share)
}

/// The radius of a granite boulder of `mass`.
#[must_use]
pub fn boulder_radius(mass: f32) -> f32 {
    let density = Material::Granite.properties().density;
    libm::cbrtf(mass / density * 0.75 / std::f32::consts::PI)
}
