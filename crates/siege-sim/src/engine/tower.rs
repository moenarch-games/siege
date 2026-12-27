//! A siege tower, simulated: a tall timber frame on four wheels, one body whose weight is where its
//! timbers, its hides and its people are. Its crew pushes it at the wheels, up a [`Route`] to a
//! stretch of wall, and there lets a bridge down on a hinge onto whatever still stands. Nothing
//! holds it upright but its own weight: it leans with the ground, rocks when it is hit, and falls
//! when it leans too far.
//!
//! What it costs to use: it is slow and high, so everybody sees where it goes. Stones stave its
//! storeys in, fire eats it if its hides are thin, and hides, height and people in its top make it
//! top-heavy on a slope.

use physics_engine::approximate::{CompoundChild, JointId, Quaternion, Shape};

use super::route::in_the_way;
use super::{EngineState, Setting, Shift};
use crate::TICK;
use crate::field::{BRIDGE, Event, Field, Hit, Pose, Role, TOWER};
use crate::hash::{Hasher, unit};
use crate::material::Material;
use crate::math::{Vector, compose, pitch, turn, undone};
use crate::moat::MARGIN;
use crate::skill::Skill;
use crate::stretch::{FACE, Lands, PARAPET, PARAPET_HEIGHT, Prospect, Stance, Stretch};

/// A tower's build. What the player turns is in its [`Setting`]s.
#[derive(Clone, Debug, PartialEq)]
pub struct TowerSpec {
    /// Where it may go.
    pub stretches: Vec<Stretch>,
    /// How well its crew knows it.
    pub skill: Skill,
}

pub const STRETCH: usize = 0;
pub const HEIGHT: usize = 1;
pub const PARTY: usize = 2;
pub const HIDES: usize = 3;
/// How fast it goes at most (m/s).
const PACE: f32 = 1.1;

/// The frame: half its width and length, its wheels' radius, and half their track and wheelbase.
pub const HALF: (f32, f32) = (1.7, 2.1);
pub const WHEEL: f32 = 0.5;
pub const TRACK: f32 = 1.55;
pub const AXLES: f32 = 1.6;
/// The floor the frame stands on, over the ground.
pub const BASE: f32 = 1.05;
pub const STOREYS: usize = 3;
/// The bridge's half extents (it lies along its +Z), and how far before the middle it is hinged.
pub const PLANK: Vector = Vector(1.1, 0.06, 1.65);
pub const HINGE: f32 = 2.2;
/// How far before the wall's middle the tower stops: its bridge reaches over the battlements.
pub const DOCK: f32 = FACE + 1.45 + HINGE;

/// Everybody who goes with it.
pub const BAND: usize = 16;
/// So many pushers are a full crew: more push harder.
pub const PUSHERS: f32 = 8.0;

/// Weights (kg): a wheel, the chassis, a metre of frame, a floor, the bridge, a layer of hides and
/// a person.
const WHEEL_MASS: f32 = 180.0;
const CHASSIS: f32 = 1500.0;
const METRE: f32 = 330.0;
/// How much longer the bridge of a tower is whose crew knows slopes: there it leans back from the wall.
const LONGER: f32 = 1.0;
const FLOOR: f32 = 220.0;
const BRIDGE_MASS: f32 = 320.0;
const HIDE: f32 = 320.0;
const PERSON: f32 = 80.0;

/// What a full crew can keep moving (N at 1 m/s), and what the wheels drag (share of the weight).
const POWER: f32 = 12_500.0;
const DRAG: f32 = 0.11;
/// The wheels' hold on the ground beside the weight on them.
const GRIP: f32 = 0.85;

/// What a storey bears before it is staved in (N·s), and what it shrugs off.
const STOREY: f32 = 3_600.0;
const SHRUG: f32 = 450.0;
/// Fire: what a layer of wet hides keeps off, from where on it feeds itself, how fast (1/s), and
/// what a pair of idle hands puts out (1/s).
const WET: f32 = 0.29;
const CATCHES: f32 = 0.25;
const SPREADS: f32 = 0.02;
const DOUSING: f32 = 0.006;

/// Past this (its up axis' height) it falls and nothing stops it.
const OVER: f32 = 0.82;
/// One can run over a bridge that rises or falls no more than this (sine of the angle).
pub const RISES: f32 = 0.5;
pub const FALLS: f32 = 0.62;
/// Ticks the bridge has to come down.
const LETTING: u16 = 150;
/// Ticks it is pushed in vain before its crew leaves it where it is.
const STUCK: u16 = 120;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Camp,
    Rolling {
        back: bool,
    },
    Clearing {
        ticks: u16,
        back: bool,
    },
    Docked,
    Letting {
        ticks: u16,
    },
    Down,
    /// Hauling the bridge up again, to go back.
    Hauling {
        ticks: u16,
    },
    Falling {
        ticks: u16,
    },
    Wrecked,
}

/// How a tower was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    Toppled,
    Broken,
    Burnt,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Tower {
    spec: TowerSpec,
    settings: [Setting; 4],
    stage: Stage,
    /// Where it stands: the frame's foot in the middle.
    pose: Pose,
    /// How far before the wall that is.
    far: f32,
    hands: f32,
    /// How sound each storey is, 1 to 0, from below.
    storeys: [f32; STOREYS],
    fire: f32,
    lost: Option<Loss>,
    hinge: Option<JointId>,
    cleared: u16,
    /// It stands at water that nobody can roll over yet.
    laying: bool,
    /// Ticks it has not moved close to the wall.
    stuck: u16,
    /// How far each wheel has rolled (metres), for whoever draws them.
    rolled: f32,
}

impl Tower {
    pub(crate) fn new(field: &mut Field, spec: TowerSpec) -> Self {
        let setting = |name, unit, value, [min, max]: [f32; 2], step| Setting {
            name,
            unit,
            value,
            min,
            max,
            step,
        };
        #[allow(clippy::cast_precision_loss)]
        let last = spec.stretches.len() as f32;
        let mut tower = Self {
            settings: [
                setting("Stretch", "", 1.0, [1.0, last], 1.0),
                setting("Bridge", "m", 5.4, [3.6, 8.4], 0.6),
                setting("Party", "", 8.0, [4.0, 12.0], 1.0),
                setting("Hides", "", 1.0, [0.0, 3.0], 1.0),
            ],
            stage: Stage::Camp,
            pose: Pose {
                position: Vector::ZERO,
                orientation: Quaternion::IDENTITY,
            },
            far: 0.0,
            hands: 1.0,
            storeys: [1.0; STOREYS],
            fire: 0.0,
            lost: None,
            hinge: None,
            cleared: 0,
            laying: false,
            stuck: 0,
            rolled: 0.0,
            spec,
        };
        tower.pitch_camp(field);
        tower
    }

    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    #[must_use]
    pub fn state(&self) -> EngineState {
        match self.stage {
            Stage::Camp => EngineState::Camped,
            Stage::Rolling { .. } | Stage::Clearing { .. } => EngineState::Rolling,
            Stage::Docked => EngineState::Ready,
            Stage::Letting { .. } => EngineState::Throwing,
            Stage::Hauling { .. } => EngineState::Winding,
            Stage::Down => EngineState::Bridged,
            Stage::Falling { .. } | Stage::Wrecked => EngineState::Wrecked,
        }
    }

    /// The stretch it is meant for.
    #[must_use]
    pub fn stretch(&self) -> &Stretch {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = self.settings[STRETCH].value as usize - 1;
        &self.spec.stretches[index]
    }

    #[must_use]
    pub fn stretches(&self) -> &[Stretch] {
        &self.spec.stretches
    }

    /// How high its bridge is hinged over its foot.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.settings[HEIGHT].value
    }

    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn party(&self) -> usize {
        self.settings[PARTY].value as usize
    }

    #[must_use]
    pub fn hides(&self) -> f32 {
        self.settings[HIDES].value
    }

    #[must_use]
    pub fn storeys(&self) -> [f32; STOREYS] {
        self.storeys
    }

    /// How far it burns, 0 to 1.
    #[must_use]
    pub fn fire(&self) -> f32 {
        self.fire
    }

    #[must_use]
    pub fn loss(&self) -> Option<Loss> {
        self.lost
    }

    #[must_use]
    pub fn is_spent(&self) -> bool {
        self.lost.is_some()
    }

    #[must_use]
    pub fn is_going_back(&self) -> bool {
        matches!(
            self.stage,
            Stage::Rolling { back: true }
                | Stage::Clearing { back: true, .. }
                | Stage::Hauling { .. }
        )
    }

    #[must_use]
    pub fn is_clearing(&self) -> bool {
        matches!(self.stage, Stage::Clearing { .. })
    }

    /// Whether it waits at the water while its people lay a causeway.
    #[must_use]
    pub fn is_laying(&self) -> bool {
        self.laying
    }

    /// How far before the wall it is, and how far out its camp is.
    #[must_use]
    pub fn way(&self) -> (f32, f32) {
        (self.far, self.stretch().route.camp)
    }

    /// How far its wheels have rolled (metres).
    #[must_use]
    pub fn rolled(&self) -> f32 {
        self.rolled
    }

    /// Where its foot is and how it leans.
    #[must_use]
    pub fn pose(&self) -> Pose {
        self.pose
    }

    /// The angle between its mast and straight up (radians).
    #[must_use]
    pub fn lean(&self) -> f32 {
        let up = self.pose.orientation.rotate(Vector::Y).1;
        libm::acosf(up.clamp(-1.0, 1.0))
    }

    #[must_use]
    pub fn stand(&self) -> (Vector, f32) {
        let ahead = self.pose.orientation.rotate(Vector::Z);
        (self.pose.position, libm::atan2f(ahead.0, -ahead.2))
    }

    /// A place in the tower's frame on the field.
    #[must_use]
    pub fn at(&self, local: Vector) -> Vector {
        self.pose.position + self.pose.orientation.rotate(local)
    }

    /// Whether a place is within its frame.
    pub(crate) fn holds(&self, at: Vector) -> bool {
        let off = undone(self.pose.orientation).rotate(at - self.pose.position);
        self.lost.is_none() && off.0.abs() < HALF.0 && off.2.abs() < HALF.1 && off.1 > -0.3
    }

    /// Its people's camp, out of reach.
    pub(crate) fn camp(&self) -> Vector {
        self.stretch().route.ground(8.0, 82.0)
    }

    /// The height of floor `floor` over the foot: 0 on the chassis, [`STOREYS`] the top.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn floor(&self, floor: usize) -> f32 {
        BASE + (self.height() - BASE) * floor as f32 / STOREYS as f32
    }

    /// Half the extents of its bridge: a crew that knows slopes builds a longer one.
    #[must_use]
    pub fn plank(&self) -> Vector {
        let longer = match self.spec.skill {
            Skill::Green => 0.0,
            _ => LONGER,
        };
        PLANK + Vector(0.0, 0.0, longer / 2.0)
    }

    /// Which storey a height over the foot is in.
    fn storey(&self, up: f32) -> usize {
        let share = (up - BASE) / (self.height() - BASE) * 3.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let storey = share.max(0.0) as usize;
        storey.min(STOREYS - 1)
    }

    /// Where its people stand in it, by their number: the party on the top floors, then those who
    /// push, inside first and then behind.
    #[must_use]
    pub fn places(&self) -> Vec<Vector> {
        let mut places = Vec::with_capacity(BAND);
        for index in 0..self.party() {
            let floor = if index < 6 { STOREYS } else { STOREYS - 1 };
            let (row, side) = ((index % 6) / 2, index % 2);
            #[allow(clippy::cast_precision_loss)]
            let z = 1.2 - 1.0 * row as f32;
            let x = if side == 0 { -0.6 } else { 0.6 };
            places.push(Vector(x, self.floor(floor), z));
        }
        for index in 0..BAND - self.party() {
            let (row, side) = (index / 2, if index % 2 == 0 { -1.0 } else { 1.0 });
            #[allow(clippy::cast_precision_loss)]
            let z = 0.8 - 1.1 * row as f32;
            let x = if index < 6 { 0.95 } else { 0.7 };
            places.push(Vector(side * x, 0.0, z));
        }
        places
    }

    /// Calls `cover` with every box that keeps arrows off, for its boards and what hangs on them.
    pub(crate) fn shelter(&self, mut cover: impl FnMut(Pose, Vector)) {
        if matches!(self.stage, Stage::Falling { .. }) || self.lost.is_some() {
            return;
        }
        let mut put = |centre: Vector, half: Vector| {
            let orientation = self.pose.orientation;
            let position = self.at(centre);
            cover(
                Pose {
                    position,
                    orientation,
                },
                half,
            );
        };
        for (centre, half) in self.boards() {
            put(centre, half);
        }
        if !matches!(self.stage, Stage::Letting { .. } | Stage::Down) {
            let plank = self.plank();
            put(
                Vector(0.0, self.height() + plank.2, HINGE),
                Vector(plank.0, plank.2, plank.1),
            );
        }
        // Hides hang down over those who push, lower with every layer.
        let hung = (0.35 * self.hides()).min(0.95) / 2.0;
        if hung > 0.0 {
            let middle = BASE + 0.1 - hung;
            for side in [-HALF.0, HALF.0] {
                put(
                    Vector(side, middle + 0.5, -0.6),
                    Vector(0.05, hung + 0.5, 2.6),
                );
            }
            put(
                Vector(0.0, BASE + 0.9 - hung, -HALF.1 - 1.4),
                Vector(1.5, hung, 0.05),
            );
        }
    }

    /// Its walls and floors, in its frame: what arrows and stones meet.
    fn boards(&self) -> [(Vector, Vector); 8] {
        let top = self.height();
        let (middle, half) = ((BASE + top) / 2.0, (top - BASE) / 2.0);
        let (x, z) = (HALF.0 - 0.08, HALF.1 - 0.1);
        [
            // The front down to the axles, and the sides up to the parapet of the top.
            (
                Vector(0.0, middle - 0.3, z),
                Vector(HALF.0, half + 0.3, 0.07),
            ),
            (Vector(-x, middle + 0.45, 0.0), Vector(0.07, half + 0.45, z)),
            (Vector(x, middle + 0.45, 0.0), Vector(0.07, half + 0.45, z)),
            (Vector(0.0, top + 0.45, -z), Vector(HALF.0, 0.45, 0.07)),
            (Vector(0.0, BASE - 0.2, 0.0), Vector(HALF.0, 0.12, HALF.1)),
            (
                Vector(0.0, self.floor(1), 0.0),
                Vector(HALF.0 - 0.1, 0.05, HALF.1 - 0.1),
            ),
            (
                Vector(0.0, self.floor(2), 0.0),
                Vector(HALF.0 - 0.1, 0.05, HALF.1 - 0.1),
            ),
            (
                Vector(0.0, top - 0.05, 0.0),
                Vector(HALF.0 - 0.1, 0.05, HALF.1 - 0.1),
            ),
        ]
    }

    /// What it weighs and where, in its frame. `raised` says whether the bridge is part of it.
    fn timbers(&self, raised: bool) -> Vec<CompoundChild> {
        let mut all = Vec::with_capacity(16);
        for x in [-TRACK, TRACK] {
            for z in [-AXLES, AXLES] {
                let at = Vector(x, WHEEL, z);
                all.push(CompoundChild::new(Shape::Sphere(WHEEL), at, WHEEL_MASS));
            }
        }
        let frame = METRE * (self.height() - BASE + 0.9);
        #[allow(clippy::cast_precision_loss)]
        let party = self.party() as f32 * PERSON;
        let hides = self.hides() * HIDE;
        // The walls carry the frame's weight and the hides', the floors the people.
        let masses = [
            frame * 0.28 + hides * 0.5,
            frame * 0.30 + hides * 0.25,
            frame * 0.30 + hides * 0.25,
            frame * 0.12,
            CHASSIS,
            FLOOR,
            FLOOR + party * 0.3,
            FLOOR + party * 0.7,
        ];
        for ((centre, half), mass) in self.boards().into_iter().zip(masses) {
            all.push(CompoundChild::new(Shape::Box(half), centre, mass));
        }
        if raised {
            let plank = self.plank();
            all.push(CompoundChild::new(
                Shape::Box(Vector(plank.0, plank.2, plank.1)),
                Vector(0.0, self.height() + plank.2, HINGE),
                BRIDGE_MASS,
            ));
        }
        all
    }

    /// Its weight (kg), and how high over its foot and how far ahead the middle of it is.
    #[must_use]
    pub fn weight(&self) -> (f32, f32, f32) {
        let timbers = self.timbers(true);
        let mass: f32 = timbers.iter().map(|part| part.mass).sum();
        let sum = |along: fn(Vector) -> f32| {
            let parts = timbers.iter().map(|part| part.mass * along(part.position));
            parts.sum::<f32>() / mass
        };
        (mass, sum(|at| at.1), sum(|at| at.2))
    }

    /// How it would go with the tower at the end of its way. `top` is the highest of what stands
    /// on the walk before its bridge, over the wall's foot, and `walk` whether the walk is there.
    #[must_use]
    pub fn prospect(&self, top: f32, walk: bool) -> Prospect {
        let stretch = self.stretch();
        let route = &stretch.route;
        let foot = route.to.origin.1;
        let (rest, lean) = route.rest(0.0, DOCK, AXLES);
        // Seen from the side: how far before the wall's middle the hinge is and how high.
        let (sin, cos) = libm::sincosf(lean);
        let up = self.height();
        let out = DOCK - HINGE * cos + up * sin;
        let hinge = rest.1 - foot + up * cos + HINGE * sin;
        let edge = if hinge > top { PARAPET[1] } else { PARAPET[0] };
        let way = libm::atan2f(top - hinge, out - edge);
        let (rise, reach) = libm::sincosf(way);
        let reaches = 2.0 * self.plank().2 * reach > out - PARAPET[1] + 0.1;
        let lands = if !walk {
            Lands::NoWalk
        } else if rise > RISES {
            Lands::TooLow
        } else if rise < -FALLS {
            Lands::TooHigh
        } else if !reaches {
            Lands::Short
        } else {
            Lands::Well
        };
        let steepest = route.steepest(0.0, DOCK, AXLES);
        // How far behind the middle the weight comes to be, beside what the wheels span.
        let (_, high, ahead) = self.weight();
        let spare = AXLES + ahead - high * libm::tanf(steepest);
        let footing = if spare > 0.55 {
            Stance::Steady
        } else if spare > 0.08 {
            Stance::TopHeavy
        } else {
            Stance::Tips
        };
        Prospect {
            lands,
            footing,
            walk: stretch.walk,
            top,
            hinge,
            steepest,
            lean,
            climb: foot - route.ground(0.0, route.camp).1,
        }
    }

    /// The steepest of the way to a stretch (radians).
    #[must_use]
    pub fn steepest(stretch: &Stretch) -> f32 {
        stretch.route.steepest(0.0, DOCK, AXLES)
    }

    /// The same tower set up another way, to ask it for its [`Self::prospect`].
    #[must_use]
    pub fn tried(&self, way: crate::gunner::Approach) -> Self {
        let mut tried = self.clone();
        #[allow(clippy::cast_precision_loss)]
        let stretch = way.stretch as f32 + 1.0;
        let values = [stretch, way.bridge, way.party, way.hides];
        for (setting, value) in tried.settings.iter_mut().zip(values) {
            setting.value = value.clamp(setting.min, setting.max);
        }
        tried
    }

    /// The same tower with a crew of another skill, to ask it for its [`Self::prospect`].
    #[must_use]
    pub(crate) fn known(&self, skill: Skill) -> Self {
        let mut tower = self.clone();
        tower.spec.skill = skill;
        tower
    }

    /// Stands it in its camp, asleep.
    fn pitch_camp(&mut self, field: &mut Field) {
        let route = self.stretch().route.clone();
        let (position, climb) = route.rest(0.0, route.camp, AXLES);
        self.far = route.camp;
        self.pose = Pose {
            position,
            orientation: facing(route.to.yaw, climb),
        };
        self.raise(field);
        field.hold(TOWER);
    }

    /// Puts the whole tower on the field where it is, its bridge up.
    fn raise(&mut self, field: &mut Field) {
        self.hinge = None;
        field.remove(BRIDGE);
        let still = (Vector::ZERO, Vector::ZERO);
        field.raise_tower(&self.timbers(true), self.pose, still, 0.03);
    }

    pub(super) fn adjust(&mut self, field: &mut Field, index: usize, steps: i16) {
        // It is set up in camp.
        if self.stage != Stage::Camp {
            return;
        }
        let Some(setting) = self.settings.get_mut(index) else {
            return;
        };
        if setting.turn(steps) {
            self.pitch_camp(field);
        }
    }

    /// What its crew does next: pushes it up to the wall, or lets the bridge down.
    pub(super) fn act(&mut self, field: &mut Field) {
        match self.stage {
            Stage::Camp | Stage::Rolling { back: true } => {
                self.stage = Stage::Rolling { back: false };
            }
            Stage::Docked => {
                let hinge = self.at(Vector(0.0, self.height(), HINGE));
                self.hinge = Some(field.lower_bridge(
                    &self.timbers(false),
                    self.pose,
                    hinge,
                    self.plank(),
                    BRIDGE_MASS,
                ));
                field.report(Event::Loosed { at: hinge });
                self.stage = Stage::Letting { ticks: 0 };
            }
            _ => {}
        }
    }

    /// Back out of reach. Its bridge has to be hauled up first.
    pub(super) fn withdraw(&mut self) {
        match self.stage {
            Stage::Rolling { .. } | Stage::Docked => self.stage = Stage::Rolling { back: true },
            Stage::Down => self.stage = Stage::Hauling { ticks: 240 },
            _ => {}
        }
    }

    /// A fire arrow or a pot of pitch has struck it.
    pub(crate) fn kindle(&mut self, heat: f32) {
        if self.lost.is_none() {
            self.fire += heat * (1.0 - WET * self.hides());
        }
    }

    /// A bolt has gone into its boards.
    pub(crate) fn pierce(&mut self, at: Vector) {
        let up = undone(self.pose.orientation)
            .rotate(at - self.pose.position)
            .1;
        let storey = self.storey(up);
        self.storeys[storey] -= 0.06;
    }

    /// The crew's work before the field moves on by a tick.
    pub(super) fn before(&mut self, field: &mut Field, shift: Shift) {
        self.hands = shift.hands;
        self.laying = false;
        if let Some(pose) = field.tower_pose() {
            let was = self.pose;
            let to = self.stretch().route.to;
            let ahead = turn(to.yaw).rotate(Vector::Z);
            self.far = (pose.position - to.origin).dot(ahead);
            self.rolled += (pose.position - was.position).dot(pose.orientation.rotate(Vector::Z));
            self.pose = pose;
        }
        self.burn(field);
        match self.stage {
            Stage::Rolling { back } => {
                let route = self.stretch().route.clone();
                let edge = shift.water.filter(|_| !back);
                let edge = edge.map(|water| water + HALF.1 + MARGIN);
                let goal = if back { route.camp } else { DOCK };
                let goal = goal.max(edge.unwrap_or(0.0));
                let left = goal - self.far;
                if let Some(id) = in_the_way(field, self.pose, (HALF.0 + 0.1, HALF.1 + 0.2), back)
                    && self.hands > 0.0
                {
                    self.cleared += 1;
                    let ticks = route.clear(field, id, self.far, self.cleared);
                    self.stage = Stage::Clearing { ticks, back };
                    self.push(field, 0.0);
                    return;
                }
                if edge.is_some() && left > -0.15 {
                    self.laying = true;
                    self.chock(field);
                    return;
                }
                // Ahead is towards the wall.
                let speed = (left.abs() * 0.9).max(0.12).min(self.pace());
                self.push(field, if back { -speed } else { speed });
                // Rubble at the wall's foot may keep it from the last bit of its way.
                let still = field.velocity(TOWER).is_none_or(|v| v.length() < 0.05);
                let near = !back && edge.is_none() && left.abs() < 1.5 && self.hands > 0.0;
                self.stuck = if near && still { self.stuck + 1 } else { 0 };
                if left.abs() < 0.03 || self.stuck > STUCK {
                    self.stuck = 0;
                    if back {
                        self.stage = Stage::Camp;
                        self.pitch_camp(field);
                    } else {
                        self.stage = Stage::Docked;
                    }
                }
            }
            Stage::Clearing { ticks, back } => {
                self.push(field, 0.0);
                if self.hands > 0.0 {
                    self.stage = if ticks == 0 {
                        Stage::Rolling { back }
                    } else {
                        Stage::Clearing {
                            ticks: ticks - 1,
                            back,
                        }
                    };
                }
            }
            Stage::Docked => self.chock(field),
            Stage::Letting { ticks } => {
                self.chock(field);
                self.stage = if ticks >= LETTING {
                    Stage::Down
                } else {
                    Stage::Letting { ticks: ticks + 1 }
                };
            }
            Stage::Down => self.chock(field),
            Stage::Hauling { ticks } => {
                self.chock(field);
                self.stage = if ticks == 0 {
                    self.raise(field);
                    Stage::Rolling { back: true }
                } else {
                    Stage::Hauling { ticks: ticks - 1 }
                };
            }
            Stage::Camp | Stage::Falling { .. } | Stage::Wrecked => {}
        }
    }

    /// How fast the crew can push it here (m/s).
    fn pace(&self) -> f32 {
        let (mass, ..) = self.weight();
        let slope = self.pose.orientation.rotate(Vector::Z).1;
        let slope = if self.is_going_back() { -slope } else { slope };
        let most = POWER * self.hands / (mass * 9.81 * (DRAG + slope.max(0.0)));
        PACE.min(most)
    }

    /// The wheels stay where they are.
    fn chock(&self, field: &mut Field) {
        if !field.asleep(TOWER) {
            self.push(field, 0.0);
        }
    }

    /// The crew's push goes into the ground through the wheels, and so does what keeps them from
    /// sliding aside: at the ground, so what pushes the tower higher up can tip it.
    fn push(&self, field: &mut Field, speed: f32) {
        let Some((mass, velocity, spin, centre)) = field.tower_motion() else {
            return;
        };
        let route = &self.stretch().route;
        let [side, up, ahead] =
            [Vector::X, Vector::Y, Vector::Z].map(|a| self.pose.orientation.rotate(a));
        let castle = turn(route.to.yaw).rotate(Vector::X);
        let quarter = mass / 4.0;
        let most = GRIP * quarter * 9.81 * TICK;
        for x in [-TRACK, TRACK] {
            for z in [-AXLES, AXLES] {
                let hub = self.at(Vector(x, WHEEL, z));
                if hub.1 - route.height(hub) > WHEEL + 0.14 {
                    continue;
                }
                let at = hub - up * WHEEL;
                let moves = velocity + spin.cross(at - centre);
                // Steered back onto the line it is meant to take.
                let axle = self.at(Vector(0.0, 0.0, z));
                let off = (axle - route.to.origin).dot(castle);
                let steer = if speed.abs() > 0.01 {
                    (off * castle.dot(side) * -0.8).clamp(-0.25, 0.25)
                } else {
                    0.0
                };
                let weight = Vector(0.0, 9.81 * TICK, 0.0);
                let force = |way: Vector, wanted: f32| {
                    let missing = wanted - moves.dot(way);
                    ((missing * 0.5 + weight.dot(way)) * quarter).clamp(-most, most)
                };
                let push = ahead * force(ahead, speed) + side * force(side, steer);
                field.push_at(TOWER, push, at);
            }
        }
    }

    /// Fire eats at it, and idle hands put it out.
    fn burn(&mut self, field: &mut Field) {
        if self.lost.is_some() || self.fire <= 0.0 {
            return;
        }
        let idle = if matches!(self.stage, Stage::Rolling { .. } | Stage::Clearing { .. }) {
            1.0
        } else {
            PUSHERS * self.hands
        };
        let spreads = if self.fire > CATCHES { SPREADS } else { 0.0 };
        self.fire = (self.fire + (spreads - DOUSING * idle) * TICK).max(0.0);
        if self.fire >= 1.0 {
            self.fire = 1.0;
            self.lose(field, Loss::Burnt);
        }
    }

    /// It is lost: broken or burnt, its legs give way.
    fn lose(&mut self, field: &mut Field, how: Loss) {
        self.lost = Some(how);
        self.stage = Stage::Falling { ticks: 0 };
        self.hinge = None;
        field.topple_tower(&self.timbers(false), self.pose);
        field.report(Event::Broke {
            at: self.at(Vector(0.0, self.height() * 0.6, 0.0)),
            material: Material::Timber,
        });
    }

    /// Reads what the tick did to it.
    pub(super) fn after(&mut self, field: &mut Field, hits: &[Hit]) {
        if let Some(pose) = field.tower_pose() {
            self.pose = pose;
        }
        if let Stage::Falling { ticks } = self.stage {
            let speed = field.velocity(TOWER).map_or(0.0, Vector::length);
            let up = self.pose.orientation.rotate(Vector::Y).1;
            let down = up < 0.35 && speed < 2.5 || ticks > 90 && speed < 0.4;
            let gives = self.lost != Some(Loss::Toppled) && ticks > 6;
            if down || gives || ticks > 420 {
                self.fall_apart(field);
                self.stage = Stage::Wrecked;
            } else {
                self.stage = Stage::Falling { ticks: ticks + 1 };
            }
            return;
        }
        if self.lost.is_some() {
            return;
        }
        for hit in hits.iter().filter(|hit| hit.on == TOWER) {
            let heavy = hit.by.is_some_and(|(_, role)| role != Role::Person);
            if !heavy {
                continue;
            }
            let up = undone(self.pose.orientation)
                .rotate(hit.at - self.pose.position)
                .1;
            let storey = self.storey(up);
            let was = self.storeys[storey];
            self.storeys[storey] -= (hit.impulse - SHRUG).max(0.0) / STOREY;
            if was > 0.0 && self.storeys[storey] <= 0.0 {
                field.report(Event::Broke {
                    at: hit.at,
                    material: Material::Timber,
                });
            }
        }
        let staved = self.storeys.iter().filter(|&&sound| sound <= 0.0).count();
        if self.storeys[0] <= 0.0 || staved > 1 {
            self.lose(field, Loss::Broken);
        } else if self.pose.orientation.rotate(Vector::Y).1 < OVER {
            self.lose(field, Loss::Toppled);
        }
    }

    /// Whether it is on its way down.
    #[must_use]
    pub fn is_falling(&self) -> bool {
        matches!(self.stage, Stage::Falling { .. })
    }

    /// Whether storey `storey` has been staved in: nobody stands there.
    #[must_use]
    pub fn is_staved(&self, storey: usize) -> bool {
        self.storeys[storey] <= 0.0
    }

    /// It comes apart into its timbers.
    fn fall_apart(&self, field: &mut Field) {
        let Some((_, velocity, spin, centre)) = field.tower_motion() else {
            return;
        };
        field.remove(TOWER);
        field.remove(BRIDGE);
        let up = self.height() + 0.9;
        for index in 0..16u8 {
            let seed = 0x70e5 + u64::from(index);
            let share = (f32::from(index / 4) + 0.5) / 4.0;
            let (x, z) =
                [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)][usize::from(index % 4)];
            let level = index % 8 > 3;
            let local = Vector(x * (HALF.0 - 0.35), share * up + 0.4, z * (HALF.1 - 0.35));
            let half = if level {
                Vector(0.13, 0.13, 1.2 + 0.5 * unit(seed, 1))
            } else {
                Vector(0.14, up / 8.0 + 0.3 * unit(seed, 1), 0.14)
            };
            let at = self.at(local);
            let moves = velocity + spin.cross(at - centre);
            let scatter = Vector(
                unit(seed, 2) - 0.5,
                0.4 * unit(seed, 3),
                unit(seed, 4) - 0.5,
            ) * 2.4;
            let pose = Pose {
                position: at,
                orientation: self.pose.orientation,
            };
            field.timbers(half, pose, moves + scatter);
        }
    }

    pub(super) fn hash_into(&self, hasher: &mut Hasher) {
        let (stage, a, b) = match self.stage {
            Stage::Camp => (0, 0, false),
            Stage::Rolling { back } => (1, 0, back),
            Stage::Clearing { ticks, back } => (2, ticks, back),
            Stage::Docked => (3, 0, false),
            Stage::Letting { ticks } => (4, ticks, false),
            Stage::Down => (5, 0, false),
            Stage::Hauling { ticks } => (6, ticks, false),
            Stage::Falling { ticks } => (7, ticks, false),
            Stage::Wrecked => (8, 0, false),
        };
        hasher.word(stage | u64::from(a) << 8 | u64::from(b) << 32);
        hasher.word(u64::from(self.cleared));
        for real in [self.far, self.hands, self.fire]
            .into_iter()
            .chain(self.storeys)
        {
            hasher.real(real);
        }
    }
}

/// The way a tower looks that goes to a wall of `yaw`, its front raised by `climb`.
fn facing(yaw: f32, climb: f32) -> Quaternion {
    compose(turn(yaw + std::f32::consts::PI), pitch(-climb))
}

/// The top of whole battlements over a wall's foot.
#[must_use]
pub fn battlements(stretch: &Stretch) -> f32 {
    stretch.walk + PARAPET_HEIGHT
}
