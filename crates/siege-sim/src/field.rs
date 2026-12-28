//! The field: the ground and every rigid piece on it, on physics-engine. Engines, structures and
//! boulders all add their pieces here; the field steps them, breaks what is hit too hard and
//! reports what happened.

use std::collections::BTreeMap;

use physics_engine::BodyId;
use physics_engine::CollisionLayers3d;
use physics_engine::approximate::{
    Body, CombineRule, CompoundChild, Config, ContactGeneration, DistanceJoint, JointId, Motor,
    PreparedCompound, RevoluteJoint, Shape, World,
};

use crate::hash::{Hasher, unit};
use crate::material::Material;
use crate::math::{Quaternion, Vector, compose, turn, undone};
use crate::mound::Mound;
use crate::parts::{Part, volume};
use crate::people::Mover;
use crate::structure::{Block, JOINT};

/// A piece's number, stable while it exists. Engine parts keep theirs when the engine is
/// loaded again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PieceId(pub u32);

/// The engine's parts, below every other piece.
pub const MOUNT: PieceId = PieceId(1);
pub const ARM: PieceId = PieceId(2);
pub const COUNTERWEIGHT: PieceId = PieceId(3);
pub const RAM_FRAME: PieceId = PieceId(4);
pub const RAM_BEAM: PieceId = PieceId(5);
/// The keys of the ram's frame after its first box: a body moved by hand has one shape
/// (physics-engine#663: its compounds are dynamic only), so each box is a body of its own.
const FRAME_KEYS: std::ops::Range<u32> = 6..14;
/// A siege tower, one body however many timbers it has, and its bridge.
pub const TOWER: PieceId = PieceId(14);
pub const BRIDGE: PieceId = PieceId(15);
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
    /// Part of an engine. A trebuchet's touch nothing on the field; what falls on a ram's roof
    /// lands there, and its beam strikes.
    Engine,
    /// The defenders' standard.
    Standard,
    /// A stone the defenders drop.
    Dropped,
    /// Somebody who falls ([`crate::people`]).
    Person,
    /// An engine of the defenders that has lost its place.
    Wreck,
    /// A siege tower or its bridge: it stands and falls on the field like anything else.
    Tower,
}

/// A piece's shape, about its pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Half extents.
    Box(Vector),
    /// Radius.
    Ball(f32),
    /// The boxes of a part that has several, its pose at the part's foot.
    Boxes(Part),
    /// A siege tower, its pose at its foot: [`crate::engine::Tower`] says what it consists of.
    Tower,
}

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
    /// Which part of a structure it is, for blocks and the standard.
    pub part: Option<Part>,
    body: BodyId,
    /// The breaking impulse left (N·s); `None` never breaks.
    strength: Option<f32>,
    /// What it was before any crack.
    whole: Option<f32>,
    /// Its velocity before the current step.
    before: Vector,
    /// Held by more than its weight, like a barred door: nothing moves it until it is freed.
    fixed: bool,
}

/// A blow on something that does not simply break: the gate's timbers and the ram's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hit {
    pub on: PieceId,
    /// What struck, and what it was: it may be gone when the hit is read.
    pub by: Option<(PieceId, Role)>,
    pub at: Vector,
    pub impulse: f32,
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
    /// The ram's beam met the gate with this much behind it (N·s).
    Rammed { at: Vector, impulse: f32 },
    /// An archer let go, or the engine on a tower.
    Shot { at: Vector, bolt: bool },
    /// Somebody was hit; whether of the garrison.
    Hurt { at: Vector, garrison: bool },
    /// Somebody of the garrison finished mending something.
    Mended { at: Vector },
    /// The garrison gave up.
    Yielded { at: Vector },
    /// The crew threw their weight behind the beam.
    Heaved { at: Vector },
    /// The gate gave way.
    Opened { at: Vector },
}

/// Contacts closing slower than this (m/s) only carry load: they never strike or break.
const STRIKING_SPEED: f32 = 1.5;
/// The same for blows on the gate and the ram, which are added up instead.
const SOFT_SPEED: f32 = 0.6;
/// Below this share of a block's whole strength a blow leaves no crack; of one that is cramped, below more.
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
const FIELD_LAYER: CollisionLayers3d = CollisionLayers3d::new(0b01, 0b1101);
/// The ram's beam strikes the field and not the frame it hangs in; the frame bears what falls.
const BEAM_LAYER: CollisionLayers3d = CollisionLayers3d::new(0b0100, 0b01);
const FRAME_LAYER: CollisionLayers3d = CollisionLayers3d::new(0b1000, 0b01);

/// See the module.
#[derive(Clone, Debug)]
pub struct Field {
    world: World,
    pieces: BTreeMap<PieceId, Piece>,
    next: u32,
    /// Parts of several boxes, made ready once for each material.
    compounds: Vec<(Part, Material, PreparedCompound)>,
    events: Vec<Event>,
    hits: Vec<Hit>,
    /// The ram's frame, box by box; its piece's body is the first.
    frame: Vec<BodyId>,
    /// The siege tower as it was last put together.
    tower: Option<PreparedCompound>,
    /// What moved fast in the last step.
    pub(crate) movers: Vec<Mover>,
    /// The blows of boulders on the castle since they were last asked for.
    blows: Vec<(Vector, f32)>,
    /// Whether a part of the castle was awake in the last step.
    stirred: bool,
}

/// What moves faster than this (m/s) can throw somebody.
const FAST: f32 = 3.0;
/// A person who falls: half extents and mass (kg).
const PERSON: Vector = Vector(0.24, 0.85, 0.15);
const PERSON_MASS: f32 = 80.0;

/// Blocks lose this much of their speed a second (0.2 is a fifth). Dry masonry grinds away its own swaying; without
/// it the free end of a high wall sways on for many seconds, too faint to see, and never sleeps.
const SWAY_DAMPING: f32 = 0.2;

impl Piece {
    /// Whether nobody waits for it to come to rest: engines are worked, and fixed pieces never move.
    fn settled_by_itself(&self) -> bool {
        matches!(self.role, Role::Engine | Role::Person | Role::Tower) || self.fixed
    }

    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed
    }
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
        Self {
            world,
            pieces: BTreeMap::new(),
            next: FIRST_FREE,
            compounds: Vec::new(),
            events: Vec::new(),
            hits: Vec::new(),
            frame: Vec::new(),
            tower: None,
            movers: Vec::new(),
            blows: Vec::new(),
            stirred: false,
        }
    }

    /// Whether something of the castle was awake in the last step.
    #[must_use]
    pub fn stirred(&self) -> bool {
        self.stirred
    }

    /// Takes the blows of boulders on the castle: where and how hard (N·s).
    pub(crate) fn drain_blows(&mut self) -> Vec<(Vector, f32)> {
        std::mem::take(&mut self.blows)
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
        let (position, orientation) = match piece.form {
            Form::Boxes(part) if id == RAM_FRAME => {
                let first = body.orientation.rotate(part.spec().boxes[0].centre);
                (body.position - first, body.orientation)
            }
            Form::Tower => self
                .tower
                .as_ref()?
                .origin_pose(body.position, body.orientation),
            Form::Boxes(part) => self
                .compound(part, piece.material)?
                .origin_pose(body.position, body.orientation),
            _ => (body.position, body.orientation),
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

    /// A piece's mass (kg); 0 for what is fixed or gone.
    #[must_use]
    pub fn weight(&self, id: PieceId) -> f32 {
        self.body(id).map_or(0.0, |body| body.mass)
    }

    fn body(&self, id: PieceId) -> Option<&Body> {
        self.world.body(self.pieces.get(&id)?.body)
    }

    /// Whether nothing but the engine's own parts is awake.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        self.pieces
            .values()
            .all(|piece| piece.settled_by_itself() || self.world.is_sleeping(piece.body))
    }

    /// Whether the solver leaves a piece alone.
    #[must_use]
    pub fn asleep(&self, id: PieceId) -> bool {
        self.pieces
            .get(&id)
            .is_none_or(|piece| self.world.is_sleeping(piece.body))
    }

    /// Pieces the solver still works on, but for the engine's.
    #[must_use]
    pub fn awake(&self) -> usize {
        self.pieces
            .values()
            .filter(|piece| !piece.settled_by_itself() && !self.world.is_sleeping(piece.body))
            .count()
    }

    /// Takes the events since the last call.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Takes the blows on the gate and the ram since the last call.
    pub(crate) fn drain_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    pub(crate) fn report(&mut self, event: Event) {
        self.events.push(event);
    }

    /// The boxes a piece is made of: their centres and orientation on the field, and half
    /// extents. None for a ball.
    pub fn boxes(&self, id: PieceId) -> impl Iterator<Item = (Pose, Vector)> {
        let known = self.pieces.get(&id).zip(self.pose(id));
        let single = known.and_then(|(piece, pose)| match piece.form {
            Form::Box(half) => Some((pose, half)),
            _ => None,
        });
        let several = known.into_iter().flat_map(|(piece, pose)| {
            let boxes = match piece.form {
                Form::Boxes(part) => part.spec().boxes,
                _ => &[],
            };
            boxes.iter().map(move |solid| {
                let position = pose.position + pose.orientation.rotate(solid.centre);
                (Pose { position, ..pose }, solid.half)
            })
        });
        single.into_iter().chain(several)
    }

    /// Raises the ground into `mound`.
    pub fn raise(&mut self, mound: &Mound) {
        for solid in mound.solids() {
            let shape = if solid.wedge {
                Shape::wedge(solid.half)
            } else {
                Shape::Box(solid.half)
            };
            let mut body = Body::new(shape, solid.centre, 0.0);
            body.orientation = turn(solid.yaw);
            body.friction = 0.8;
            body.layers = FIELD_LAYER;
            self.world.add_body(body).expect("a mound's solid is valid");
        }
    }

    /// Stands a structure's block.
    pub fn stand(&mut self, block: &Block) -> PieceId {
        let role = if block.part == Part::Standard {
            Role::Standard
        } else {
            Role::Block
        };
        let pose = Pose {
            position: block.position,
            orientation: turn(block.yaw),
        };
        let id = match block.part.single() {
            Some(half) => {
                let half = Vector(half.0 - JOINT, half.1, half.2 - JOINT);
                self.add_box(role, block.material, half, pose)
            }
            None => self.add_compound(role, block.part, block.material, pose),
        };
        let strength = block.part.spec().strength;
        if let Some(piece) = self.pieces.get_mut(&id) {
            piece.part = Some(block.part);
            piece.strength = piece.strength.map(|whole| whole * strength);
            piece.whole = piece.strength;
        }
        id
    }

    /// Cramps a block to its neighbours with iron: only a blow so many times as hard as elsewhere cracks it.
    pub(crate) fn cramp(&mut self, id: PieceId, cramps: f32) {
        if let Some(piece) = self.pieces.get_mut(&id) {
            piece.whole = piece.whole.map(|whole| whole * cramps);
        }
    }

    /// Stands a block that nothing moves until it is [freed](Self::free).
    pub(crate) fn stand_fixed(&mut self, block: &Block) -> PieceId {
        let id = self.number();
        self.fix(
            id,
            block.part,
            Pose {
                position: block.position,
                orientation: turn(block.yaw),
            },
        );
        id
    }

    /// Puts the timber `part` numbered `id` at `pose` for good.
    pub(crate) fn fix(&mut self, id: PieceId, part: Part, pose: Pose) {
        self.timber(id, part, pose, true);
    }

    /// Lets go of a fixed piece `off` from where it was: it stands and falls like any other.
    pub(crate) fn free(&mut self, id: PieceId, off: Vector) {
        if let (Some(part), Some(pose)) = (self.pieces.get(&id).and_then(|p| p.part), self.pose(id))
        {
            let position = pose.position + off;
            let pose = Pose { position, ..pose };
            self.timber(id, part, pose, false);
        }
    }

    fn timber(&mut self, id: PieceId, part: Part, pose: Pose, fixed: bool) {
        self.remove(id);
        let half = part.single().expect("a gate's timbers are one box each");
        let half = Vector(half.0 - JOINT, half.1, half.2 - JOINT);
        let material = Material::Timber;
        let mass = if fixed {
            0.0
        } else {
            volume(half) * part.spec().fill * material.properties().density
        };
        let mut body = Body::new(Shape::Box(half), pose.position, mass);
        body.orientation = pose.orientation;
        self.insert(id, Role::Block, Form::Box(half), material, None, body);
        if let Some(piece) = self.pieces.get_mut(&id) {
            (piece.part, piece.fixed) = (Some(part), fixed);
        }
    }

    /// Breaks a piece up where it is, its fragments going on at `velocity`.
    pub(crate) fn burst(&mut self, id: PieceId, velocity: Vector) {
        self.shatter(id, velocity);
    }

    /// Rolls the ram's frame up at `pose`.
    pub(crate) fn ram_frame(&mut self, pose: Pose) {
        self.remove(RAM_FRAME);
        let part = Part::RamFrame;
        let keys = std::iter::once(RAM_FRAME.0).chain(FRAME_KEYS);
        for (solid, key) in part.spec().boxes.iter().zip(keys) {
            let position = pose.position + pose.orientation.rotate(solid.centre);
            let mass =
                volume(solid.half) * part.spec().fill * Material::Timber.properties().density;
            let mut body = Body::keyed(u64::from(key), Shape::Box(solid.half), position, mass);
            body.orientation = pose.orientation;
            body.layers = FRAME_LAYER;
            body.external = true;
            body.friction = 0.5;
            let body = self.world.add_body(body);
            self.frame.push(body.expect("the ram's frame is valid"));
        }
        self.pieces.insert(
            RAM_FRAME,
            Piece {
                role: Role::Engine,
                form: Form::Boxes(part),
                material: Material::Timber,
                part: Some(part),
                body: self.frame[0],
                strength: None,
                whole: None,
                before: Vector::ZERO,
                fixed: false,
            },
        );
    }

    /// Moves the ram's frame to `pose` during the next step.
    pub(crate) fn move_ram(&mut self, pose: Pose) {
        for (&body, solid) in self.frame.iter().zip(Part::RamFrame.spec().boxes) {
            let position = pose.position + pose.orientation.rotate(solid.centre);
            self.world
                .set_next_kinematic_pose(body, position, pose.orientation)
                .expect("the ram's frame is moved by its crew");
        }
    }

    /// Stands a siege tower of `parts` at `pose` in place of the one there is.
    pub(crate) fn raise_tower(
        &mut self,
        parts: &[CompoundChild],
        pose: Pose,
        (velocity, spin): (Vector, Vector),
        friction: f32,
    ) {
        self.remove(TOWER);
        let compound = PreparedCompound::new(parts).expect("a tower's timbers are valid");
        let (position, orientation) = compound.body_pose(pose.position, pose.orientation);
        let shape = Shape::Compound(compound.shape());
        let mut body = Body::keyed(u64::from(TOWER.0), shape, position, compound.mass());
        body.orientation = orientation;
        (body.velocity, body.angular_velocity) = (velocity, spin);
        body.layers = FIELD_LAYER;
        body.friction = friction;
        // Its wheels roll: what holds them is up to its crew.
        body.friction_combine = CombineRule::Min;
        // Timber creaks and gives.
        body.angular_damping = 0.25;
        let body = self.world.add_compound(&compound, body);
        let body = body.expect("a tower's body is valid");
        self.tower = Some(compound);
        self.pieces.insert(
            TOWER,
            Piece {
                role: Role::Tower,
                form: Form::Tower,
                material: Material::Timber,
                part: None,
                body,
                strength: None,
                whole: None,
                before: velocity,
                fixed: false,
            },
        );
    }

    /// Where the siege tower's foot is.
    pub(crate) fn tower_pose(&self) -> Option<Pose> {
        self.pose(TOWER)
    }

    /// The siege tower's mass, its velocity and spin, and the middle of its weight.
    pub(crate) fn tower_motion(&self) -> Option<(f32, Vector, Vector, Vector)> {
        let body = self.body(TOWER)?;
        Some((
            body.mass,
            body.velocity,
            body.angular_velocity,
            body.position,
        ))
    }

    /// Puts the tower together anew from `parts` as it moves, without its bridge, and hinges the
    /// bridge of `half` extents upright at the point `hinge`, given a push to come down.
    pub(crate) fn lower_bridge(
        &mut self,
        parts: &[CompoundChild],
        pose: Pose,
        hinge: Vector,
        half: Vector,
        mass: f32,
    ) -> JointId {
        let moves = self.tower_motion();
        let moves = moves.map_or((Vector::ZERO, Vector::ZERO), |(_, v, spin, _)| (v, spin));
        self.raise_tower(parts, pose, moves, 0.03);
        self.remove(BRIDGE);
        let up = pose.orientation.rotate(Vector::Y);
        let orientation = compose(
            pose.orientation,
            crate::math::pitch(-std::f32::consts::FRAC_PI_2),
        );
        let mut body = Body::new(Shape::Box(half), hinge + up * half.2, mass);
        body.orientation = orientation;
        // Let down on ropes, not dropped.
        body.angular_damping = 1.1;
        let across = pose.orientation.rotate(Vector::X);
        body.angular_velocity = across * 0.5;
        body.velocity = body.angular_velocity.cross(up * half.2);
        let form = Form::Box(half);
        self.insert(BRIDGE, Role::Tower, form, Material::Timber, None, body);
        let tower = self.tower.as_ref().expect("raised above");
        let local = undone(pose.orientation).rotate(hinge - pose.position);
        let axis = tower.body_direction(Vector::X);
        let mut joint = RevoluteJoint::new(
            self.pieces[&TOWER].body,
            self.pieces[&BRIDGE].body,
            Vector::X,
        );
        joint.anchor_a = tower.body_point(local);
        joint.anchor_b = Vector(0.0, 0.0, -half.2);
        joint.axis_a = axis;
        joint.reference_a = tower.body_direction(Vector::Z);
        joint.reference_b = Vector::Z;
        self.world
            .add_revolute_joint(joint)
            .expect("a bridge is hinged to its tower")
    }

    /// Nobody holds the tower's wheels any more: it falls the way it leans, its bridge loose.
    pub(crate) fn topple_tower(&mut self, parts: &[CompoundChild], pose: Pose) {
        let Some((_, velocity, spin, _)) = self.tower_motion() else {
            return;
        };
        self.raise_tower(parts, pose, (velocity, spin), 0.6);
    }

    /// A loose timber of a broken engine.
    pub(crate) fn timbers(&mut self, half: Vector, pose: Pose, velocity: Vector) {
        let id = self.add_box(Role::Rubble, Material::Timber, half, pose);
        self.send(id, velocity);
    }

    /// Pushes a piece at a point of the field (N·s).
    pub(crate) fn push_at(&mut self, id: PieceId, impulse: Vector, at: Vector) {
        if let Some(piece) = self.pieces.get(&id) {
            self.world
                .apply_impulse(piece.body, impulse, at)
                .expect("what is pushed can move");
        }
    }

    /// Hangs a beam of `mass` at `pose`.
    pub(crate) fn ram_beam(&mut self, half: Vector, mass: f32, pose: Pose) {
        self.remove(RAM_BEAM);
        let mut body = Body::new(Shape::Box(half), pose.position, mass);
        body.orientation = pose.orientation;
        // It hangs in four slings and does not swing across them.
        body.angular_damping = 6.0;
        self.insert(
            RAM_BEAM,
            Role::Engine,
            Form::Box(half),
            Material::Timber,
            None,
            body,
        );
        let body = self.pieces[&RAM_BEAM].body;
        self.world
            .set_layers(body, BEAM_LAYER)
            .expect("the beam is live");
    }

    pub(crate) fn push(&mut self, id: PieceId, impulse: Vector) {
        if let Some(body) = self.body(id) {
            let velocity = body.velocity + impulse * (1.0 / body.mass);
            self.send(id, velocity);
        }
    }

    /// Wakes a piece and gives it `velocity`.
    pub(crate) fn send(&mut self, id: PieceId, velocity: Vector) {
        if let Some(piece) = self.pieces.get(&id).filter(|piece| !piece.fixed) {
            let body = piece.body;
            self.world
                .set_sleeping(body, false)
                .expect("a piece that moves can wake");
            self.world
                .set_velocity(body, velocity)
                .expect("a piece that moves has a velocity");
        }
    }

    /// Carries a loose piece to `position`, where it lies down.
    pub(crate) fn carry(&mut self, id: PieceId, position: Vector) {
        let Some(piece) = self.pieces.get(&id).cloned() else {
            return;
        };
        let Some(mass) = self.body(id).map(|body| body.mass) else {
            return;
        };
        let shape = match piece.form {
            Form::Box(half) => Shape::Box(half),
            Form::Ball(radius) => Shape::Sphere(radius),
            Form::Boxes(_) | Form::Tower => return self.remove(id),
        };
        self.remove(id);
        let mut body = Body::new(shape, position, mass);
        body.angular_damping = 0.8;
        self.insert(
            id,
            piece.role,
            piece.form,
            piece.material,
            piece.strength,
            body,
        );
        if let Some(carried) = self.pieces.get_mut(&id) {
            (carried.part, carried.whole) = (piece.part, piece.whole);
        }
    }

    fn compound(&self, part: Part, material: Material) -> Option<&PreparedCompound> {
        self.compounds
            .iter()
            .find(|(p, m, _)| (*p, *m) == (part, material))
            .map(|(_, _, compound)| compound)
    }

    /// A part of several boxes in `material`, made ready once.
    fn prepared(&mut self, part: Part, material: Material) -> PreparedCompound {
        let properties = material.properties();
        let spec = part.spec();
        if self.compound(part, material).is_none() {
            let children: Vec<CompoundChild> = spec
                .boxes
                .iter()
                .enumerate()
                .map(|(index, solid)| {
                    // The standard stands on a stone.
                    let density = if part == Part::Standard && index == 0 {
                        Material::Granite.properties().density
                    } else {
                        properties.density
                    };
                    CompoundChild {
                        shape: Shape::Box(solid.half),
                        position: solid.centre,
                        orientation: Quaternion::IDENTITY,
                        mass: volume(solid.half) * density * spec.fill,
                    }
                })
                .collect();
            let compound = PreparedCompound::new(&children).expect("a part's boxes are valid");
            self.compounds.push((part, material, compound));
        }
        self.compound(part, material)
            .expect("made ready above")
            .clone()
    }

    fn add_compound(&mut self, role: Role, part: Part, material: Material, pose: Pose) -> PieceId {
        let properties = material.properties();
        let compound = self.prepared(part, material);
        let id = self.number();
        let (position, orientation) = compound.body_pose(pose.position, pose.orientation);
        let shape = Shape::Compound(compound.shape());
        let mut body = Body::keyed(u64::from(id.0), shape, position, compound.mass());
        body.orientation = orientation;
        body.layers = FIELD_LAYER;
        body.friction = properties.friction;
        body.linear_damping = SWAY_DAMPING;
        let body = self
            .world
            .add_compound(&compound, body)
            .expect("a part's body is valid");
        let strength = toughness(role, material).map(|toughness| toughness * part.volume());
        self.pieces.insert(
            id,
            Piece {
                role,
                form: Form::Boxes(part),
                material,
                part: None,
                body,
                strength,
                whole: strength,
                before: Vector::ZERO,
                fixed: false,
            },
        );
        id
    }

    fn add_box(&mut self, role: Role, material: Material, half: Vector, pose: Pose) -> PieceId {
        let properties = material.properties();
        let volume = volume(half);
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

    /// Lets go of a stone of `mass` over a wall.
    pub(crate) fn dropped(&mut self, mass: f32, position: Vector, velocity: Vector) -> PieceId {
        let material = Material::Limestone;
        let radius = boulder_radius(mass);
        let mut body = Body::new(Shape::Sphere(radius), position, mass);
        body.angular_damping = 1.5;
        body.velocity = velocity;
        let id = self.number();
        self.insert(id, Role::Dropped, Form::Ball(radius), material, None, body)
    }

    /// Somebody who has lost their footing, their middle at `position`.
    pub(crate) fn person(
        &mut self,
        position: Vector,
        orientation: Quaternion,
        velocity: Vector,
    ) -> PieceId {
        let mut body = Body::new(Shape::Box(PERSON), position, PERSON_MASS);
        body.orientation = orientation;
        body.velocity = velocity;
        // Head over heels, the way they go.
        body.angular_velocity = Vector(velocity.2, 0.0, -velocity.0) * 0.5;
        body.angular_damping = 0.6;
        body.linear_damping = 0.05;
        let id = self.number();
        let form = Form::Box(PERSON);
        self.insert(id, Role::Person, form, Material::Timber, None, body)
    }

    /// A timber engine of `half` extents that goes down with its tower.
    pub(crate) fn wreck(&mut self, half: Vector, pose: Pose, velocity: Vector) -> PieceId {
        let mass = volume(half) * 0.35 * Material::Timber.properties().density;
        let mut body = Body::new(Shape::Box(half), pose.position, mass);
        body.orientation = pose.orientation;
        body.velocity = velocity;
        let id = self.number();
        let form = Form::Box(half);
        self.insert(id, Role::Wreck, form, Material::Timber, None, body)
    }

    /// Timber smashed at `at`: splinters that fly on at `velocity`.
    pub(crate) fn splinter(&mut self, at: Vector, yaw: f32, half: Vector, velocity: Vector) {
        self.events.push(Event::Broke {
            at,
            material: Material::Timber,
        });
        let turned = turn(yaw);
        for i in 0..6u8 {
            let seed = u64::from(self.next);
            let across = (f32::from(i) - 2.5) / 3.0 * half.0;
            let up = (unit(seed, 1) - 0.5) * half.1;
            let piece = Vector(0.1, half.1 * (0.35 + 0.3 * unit(seed, 2)), 0.07);
            let pose = Pose {
                position: at + turned.rotate(Vector(across, up, 0.0)),
                orientation: compose(turned, crate::math::roll(unit(seed, 3) - 0.5)),
            };
            let id = self.add_box(Role::Rubble, Material::Timber, piece, pose);
            let scatter = Vector(unit(seed, 4) - 0.5, unit(seed, 5), unit(seed, 6) - 0.5) * 3.0;
            self.send(id, velocity * 0.4 + scatter);
        }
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
        if role == Role::Block {
            body.linear_damping = SWAY_DAMPING;
        }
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
                part: None,
                body,
                strength,
                whole: strength,
                before,
                fixed: false,
            },
        );
        id
    }

    /// Takes a piece, and the joints on it, off the field.
    pub(crate) fn remove(&mut self, id: PieceId) {
        if let Some(piece) = self.pieces.remove(&id) {
            let frame = if id == RAM_FRAME {
                std::mem::take(&mut self.frame)
            } else {
                vec![piece.body]
            };
            // Not `remove_body`: at the pinned revision that can leave the island graph pointing at
            // the removed body and panic (physics-engine#659).
            self.world
                .remove_bodies(&frame)
                .expect("a listed piece's body is live");
        }
    }

    /// Hinges `b` to `a` about the same local `axis` of both.
    pub(crate) fn hinge(
        &mut self,
        axis: Vector,
        (a, anchor_a): (PieceId, Vector),
        (b, anchor_b): (PieceId, Vector),
        limits: Option<[f32; 2]>,
    ) -> JointId {
        let mut joint = RevoluteJoint::new(self.pieces[&a].body, self.pieces[&b].body, axis);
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

    /// Ties a point of `b` to a point of `a` by a rope; both are points on the field.
    pub(crate) fn sling(
        &mut self,
        (a, from): (PieceId, Vector),
        (b, to): (PieceId, Vector),
        length: f32,
    ) -> JointId {
        let local = |id: PieceId, at: Vector| {
            self.body(id).map_or(Vector::ZERO, |body| {
                undone(body.orientation).rotate(at - body.position)
            })
        };
        let joint = DistanceJoint {
            a: self.pieces[&a].body,
            b: self.pieces[&b].body,
            anchor_a: local(a, from),
            anchor_b: local(b, to),
            max_length: length,
        };
        self.world
            .add_joint(joint)
            .expect("a sling joins two live pieces")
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

    /// Wakes the structure.
    pub(crate) fn wake(&mut self) {
        let stands = |role| matches!(role, Role::Block | Role::Standard);
        for piece in self.pieces.values().filter(|p| stands(p.role) && !p.fixed) {
            self.world
                .set_sleeping(piece.body, false)
                .expect("every piece is dynamic");
        }
    }

    /// Moves everything on by `seconds` and breaks the blocks that were hit too hard.
    ///
    /// # Panics
    ///
    /// If the physics step fails, which leaves no field to go on with.
    pub fn step(&mut self, seconds: f32) {
        self.movers.clear();
        self.stirred = false;
        for (&id, piece) in &mut self.pieces {
            let Some(body) = self.world.body(piece.body) else {
                piece.before = Vector::ZERO;
                continue;
            };
            piece.before = body.velocity;
            if piece.role == Role::Engine || piece.fixed || body.is_sleeping() {
                continue;
            }
            self.stirred |= matches!(piece.role, Role::Block | Role::Standard);
            if piece.role != Role::Person && body.velocity.length() > FAST {
                let reach = match piece.form {
                    Form::Ball(radius) => radius,
                    Form::Box(half) => half.length() * 0.7,
                    Form::Boxes(_) => 1.0,
                    Form::Tower => 2.0,
                };
                self.movers.push(Mover {
                    id,
                    at: body.position,
                    velocity: body.velocity,
                    mass: body.mass,
                    reach,
                });
            }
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
                let id = match u32::try_from(key).ok()? {
                    key if FRAME_KEYS.contains(&key) => RAM_FRAME,
                    key => PieceId(key),
                };
                self.pieces.contains_key(&id).then_some(id)
            };
            let sides = [side(contact.a), side(contact.b)];
            // Nobody who falls cracks a stone.
            let person = |id: &PieceId| self.pieces[id].role == Role::Person;
            if sides.iter().flatten().any(person) {
                continue;
            }
            if sides.contains(&Some(RAM_BEAM)) || sides.iter().flatten().any(|id| self.guarded(*id))
            {
                self.note(sides, contact.point, contact.normal, contact.normal_impulse);
                // Nothing goes through what is fixed, and it does not crack like a block.
                for id in sides.into_iter().flatten() {
                    if self.pieces[&id].role == Role::Boulder {
                        through.insert(id, None);
                    }
                }
                continue;
            }
            let before = sides.map(|id| id.map_or(Vector::ZERO, |id| self.pieces[&id].before));
            let closing = (before[0] - before[1]).dot(contact.normal);
            // What strikes a siege tower also counts for the tower.
            if closing > SOFT_SPEED
                && let [Some(a), Some(b)] = sides
            {
                for (on, by) in [(a, b), (b, a)] {
                    if on == TOWER && by != BRIDGE {
                        self.hits.push(Hit {
                            on,
                            by: Some((by, self.pieces[&by].role)),
                            at: contact.point,
                            impulse: contact.normal_impulse,
                        });
                    }
                }
            }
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
        self.blows.extend_from_slice(&shocks);
        for (at, impulse) in shocks {
            self.shock(at, impulse, &mut broken);
        }
        for (id, velocity) in broken {
            self.shatter(id, velocity);
        }
    }

    /// Whether blows on a piece are counted instead of cracking it.
    fn guarded(&self, id: PieceId) -> bool {
        id == RAM_FRAME
            || matches!(
                self.pieces[&id].part,
                Some(Part::Door | Part::Bar | Part::Portcullis)
            )
    }

    /// Keeps a blow on the gate or the ram.
    fn note(&mut self, sides: [Option<PieceId>; 2], at: Vector, normal: Vector, impulse: f32) {
        let before = sides.map(|id| id.map_or(Vector::ZERO, |id| self.pieces[&id].before));
        if (before[0] - before[1]).dot(normal) < SOFT_SPEED || impulse <= 0.0 {
            return;
        }
        if impulse > AUDIBLE_IMPULSE {
            self.events.push(Event::Struck { at, impulse });
        }
        for (side, id) in sides.into_iter().enumerate() {
            if let Some(on) = id.filter(|&id| self.guarded(id)) {
                let by = sides[1 - side].map(|by| (by, self.pieces[&by].role));
                self.hits.push(Hit {
                    on,
                    by,
                    at,
                    impulse,
                });
            }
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
        if left <= 0.0 || impulse < piece.whole? * CRACKING_SHARE {
            return None;
        }
        piece.strength = Some(left - impulse);
        (left <= impulse).then_some(left)
    }

    /// Breaks a block into fragments moving on at `velocity`, spread a little; a fragment is
    /// crushed and gone.
    fn shatter(&mut self, id: PieceId, velocity: Vector) {
        let (Some(pose), Some(piece)) = (self.pose(id), self.pieces.get(&id).cloned()) else {
            return;
        };
        let boxes: Vec<(Pose, Vector)> = self.boxes(id).collect();
        self.remove(id);
        if piece.role != Role::Block {
            self.events.push(Event::Crushed { at: pose.position });
            return;
        }
        self.events.push(Event::Broke {
            at: boxes.first().map_or(pose, |(pose, _)| *pose).position,
            material: piece.material,
        });
        for (index, (pose, half)) in (0u64..).zip(boxes) {
            let seed = u64::from(id.0) | index << 32;
            for (offset, fragment, stream) in cut(half, piece.material, seed) {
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

/// The fragments a box of `half` extents falls into: where each is in it, its half extents and
/// the stream its scatter comes from. Stone is cut twice across its longer sides, off centre;
/// timber and what lies on it splits into lengths.
fn cut(half: Vector, material: Material, seed: u64) -> Vec<(Vector, Vector, u64)> {
    let axis = [Vector::X, Vector::Y, Vector::Z];
    let mut order = [0, 1, 2];
    order.sort_by(|&a, &b| half.at(a).total_cmp(&half.at(b)));
    let [thin, middle, long] = order.map(|i| (axis[i], half.at(i)));
    // The part of a side on either hand of a cut: its half length and where its middle is.
    let share = |cut: f32, far: bool| {
        if far {
            (1.0 - cut, cut)
        } else {
            (cut, -1.0 + cut)
        }
    };
    let cutting = |stream: u64| 0.35 + 0.3 * unit(seed, stream);
    let mut fragments = Vec::with_capacity(4);
    if matches!(
        material,
        Material::Timber | Material::Tile | Material::Slate
    ) {
        for i in 0..4u8 {
            // Four lengths side by side, some broken shorter.
            let place = f32::from(i) * 0.5 - 0.75;
            let short = 0.6 + 0.35 * unit(seed, 4 + u64::from(i));
            fragments.push((
                middle.0 * (middle.1 * place) + long.0 * (long.1 * (1.0 - short) * (place * 1.3)),
                thin.0 * (thin.1.min(0.12) * 0.9)
                    + middle.0 * (middle.1 * 0.25 * SHRUNK)
                    + long.0 * (long.1 * short * 0.9),
                8 + u64::from(i) * 3,
            ));
        }
        return fragments;
    }
    let across = cutting(0);
    for i in 0..2u8 {
        let along = cutting(1 + u64::from(i));
        for j in 0..2u8 {
            let (size_a, middle_a) = share(across, i == 1);
            let (size_b, middle_b) = share(along, j == 1);
            fragments.push((
                middle.0 * (middle.1 * middle_a) + long.0 * (long.1 * middle_b),
                (thin.0 * thin.1 + middle.0 * (middle.1 * size_a) + long.0 * (long.1 * size_b))
                    * SHRUNK,
                8 + u64::from(i * 2 + j) * 3,
            ));
        }
    }
    fragments
}

/// The impulse (N·s) that breaks a cubic metre of `material` in a piece of `role`.
fn toughness(role: Role, material: Material) -> Option<f32> {
    let share = match role {
        Role::Block => 1.0,
        Role::Rubble => RUBBLE_TOUGHNESS,
        _ => return None,
    };
    Some(material.properties().toughness * share)
}

/// The radius of a granite boulder of `mass`.
#[must_use]
pub fn boulder_radius(mass: f32) -> f32 {
    let density = Material::Granite.properties().density;
    libm::cbrtf(mass / density * 0.75 / std::f32::consts::PI)
}
