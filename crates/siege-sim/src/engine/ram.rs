//! A battering ram, simulated: a trunk shod with iron that hangs in four slings under a roof on
//! wheels. Its crew rolls it up to the gate, draws the trunk back and lets it go; what the gate
//! gets is what weight and speed it has when it arrives.
//!
//! The crew can also throw their weight behind the swing, once. The push is the same whenever it
//! comes, but only what is done before the head strikes goes into the gate, and a push into a
//! fast beam does more work than one into a slow beam: so it belongs right before the strike.
//! Crews that keep hitting that moment fall into step and push harder.
//!
//! What it costs to use: people. The defenders shoot at its crew all the way up and drop stones on
//! its roof at the gate, and every blow shakes the battlements loose over it. The roof keeps off
//! what comes from above; [`Setting`] "Hides" is how far wet hides hang down its sides, which keep
//! off the rest and make it slower. A siege tower would come up the same [`Route`] and be exposed
//! in the same way.

use physics_engine::approximate::JointId;

use super::{EngineState, Setting, Shift};
use crate::TICK;
use crate::field::{Event, Field, Hit, PieceId, Pose, RAM_BEAM, RAM_FRAME, Role};
use crate::hash::Hasher;
use crate::math::{Vector, compose, pitch, turn, undone};
use crate::mound::Mound;
use crate::parts::Part;
use crate::structure::Frame;

/// The way an engine comes up to a castle: straight at a gate, from out in the field.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// The middle of the gate's sill, its outer side towards +Z.
    pub gate: Frame,
    /// How far out the engine is made ready (metres from the gate).
    pub camp: f32,
    /// What it has to climb.
    pub mound: Option<Mound>,
}

impl Route {
    /// The ground `far` before the gate and `aside` to the right of it, as seen from the castle.
    fn ground(&self, aside: f32, far: f32) -> Vector {
        let at = self.gate.at(Vector(aside, 0.0, far));
        let height = self
            .mound
            .as_ref()
            .map_or(0.0, |mound| mound.height_at(at.0, at.2));
        Vector(at.0, height, at.2)
    }
}

/// A ram's build. What the player turns is in its [`Setting`]s.
#[derive(Clone, Debug, PartialEq)]
pub struct RamSpec {
    pub route: Route,
}

const DRAW: usize = 0;
const TRUNK: usize = 1;
const STRIKE: usize = 2;
const HIDES: usize = 3;

/// The slings: how high they hang, how long they are, and where along the frame.
pub const HANG_HEIGHT: f32 = 2.85;
pub const DROP: f32 = 1.5;
pub const HANGS: [f32; 2] = [-1.0, 2.4];
/// How far the trunk's middle is before the frame's.
pub const AHEAD: f32 = 0.7;
/// Half the slings' distance across the trunk.
pub const APART: f32 = 0.3;
/// How far past the lowest point of its swing the head meets the gate: most of the speed is
/// still there, and a trunk at rest does not lean on the doors.
const REACH: f32 = 0.12;
/// Half the distance between the axles.
pub const AXLES: f32 = 1.9;

/// The crew's push on the beam (N), and for how many ticks they keep it up.
const HEAVE: f32 = 11_000.0;
const HEAVE_TICKS: u16 = 14;
/// A heave that ends within so many ticks before the strike, or so many too late, was in time.
const EARLY: u16 = 3;
const LATE: u16 = 4;
/// What that comes to on the clock of [`Ram::until_strike`] (seconds before the strike), for a
/// player to aim at.
pub const GOOD_HEAVE: [f32; 2] = [0.25, 0.41];
/// How much harder a crew in step pushes, for each good heave in a row, up to so many.
const STEP_GAIN: f32 = 0.18;
pub const MOST_STEP: u8 = 3;

/// Metres a second on level ground with a 1.6 t trunk.
const PACE: f32 = 1.25;
/// Ticks it takes to clear one piece out of the way, and more for every tonne of it.
const CLEARING_TICKS: u16 = 40;
const CLEARING_TONNE: f32 = 60.0;
/// How much a metre of hides holds the ram up.
const DRAG: f32 = 0.28;
/// How fast the crew draws the beam back (m/s), and the longest a swing may last (ticks).
const DRAWING: f32 = 0.75;
const LONGEST_SWING: u16 = 110;

/// What the frame bears before it breaks down (N·s), and what it shrugs off.
const FRAME: f32 = 22_000.0;
const SHRUG: f32 = 600.0;
/// What it shrugs off of a stone the defenders drop, and with every metre of hides more.
const SHRUG_DROPPED: f32 = 150.0;
const SHRUG_HIDES: f32 = 130.0;
/// Where the hides hang, from their upper edge (metres, in the frame).
pub const EAVES: f32 = 2.6;
pub const HIDES_AT: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Out of reach, being made ready.
    Camp,
    /// On its way; whether back out.
    Rolling {
        back: bool,
    },
    /// Dragging something out of the way, for so many ticks yet.
    Clearing {
        ticks: u16,
        back: bool,
    },
    /// Drawing the beam back.
    Drawing,
    Ready,
    Swinging {
        ticks: u16,
        /// The tick of the swing the crew threw themselves in at.
        heaved: Option<u16>,
        struck: Option<u16>,
    },
    /// The crew has nothing left, or nothing to do.
    Done,
    Wrecked,
}

/// How a heave was timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// The beam was let swing.
    None,
    Early,
    Good,
    Late,
}

/// Beyond every bow, from the gate (metres): there the ram's people wait until they are called.
const OUT_OF_REACH: f32 = 84.0;

/// See the module.
#[derive(Clone, Debug)]
pub struct Ram {
    spec: RamSpec,
    settings: [Setting; 4],
    stage: Stage,
    /// How far before the gate its middle is.
    far: f32,
    /// The share of its hands at work.
    hands: f32,
    /// What the frame still bears.
    frame: f32,
    /// Good heaves in a row.
    step: u8,
    timing: Timing,
    slings: Vec<JointId>,
    cleared: u16,
}

/// The beam's half extents.
fn trunk() -> Vector {
    Part::RamBeam.single().unwrap_or(Vector(0.23, 0.23, 3.3))
}

impl Ram {
    #[must_use]
    pub fn new(field: &mut Field, spec: RamSpec) -> Self {
        let setting = |name, unit, value, [min, max]: [f32; 2], step| Setting {
            name,
            unit,
            value,
            min,
            max,
            step,
        };
        let mut ram = Self {
            settings: [
                setting("Draw", "m", 1.0, [0.3, 1.2], 0.1),
                setting("Trunk", "t", 1.6, [1.2, 2.8], 0.2),
                setting("Strike", "m", 0.0, [-0.9, 0.9], 0.1),
                setting("Hides", "m", 0.4, [0.0, 1.6], 0.4),
            ],
            stage: Stage::Camp,
            far: spec.route.camp,
            hands: 1.0,
            frame: FRAME,
            step: 0,
            timing: Timing::None,
            slings: Vec::new(),
            cleared: 0,
            spec,
        };
        field.ram_frame(ram.frame_pose());
        ram.hang(field, 0.0);
        ram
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
            Stage::Drawing => EngineState::Winding,
            Stage::Ready => EngineState::Ready,
            Stage::Swinging { .. } => EngineState::Throwing,
            Stage::Done => EngineState::Empty,
            Stage::Wrecked => EngineState::Wrecked,
        }
    }

    /// How far the hides hang down its sides (metres).
    #[must_use]
    pub fn hides(&self) -> f32 {
        self.settings[HIDES].value
    }

    /// Where its people gather out of reach.
    pub(crate) fn camp(&self) -> Vector {
        self.spec.route.ground(9.0, OUT_OF_REACH)
    }

    /// Calls `cover` with every box that keeps arrows off the crew.
    pub(crate) fn shelter(&self, mut cover: impl FnMut(Pose, Vector)) {
        let frame = self.frame_pose();
        let mut put = |centre: Vector, half: Vector| {
            let position = frame.position + frame.orientation.rotate(centre);
            cover(Pose { position, ..frame }, half);
        };
        for solid in Part::RamFrame.spec().boxes {
            put(solid.centre, solid.half);
        }
        let half = self.hides() / 2.0;
        if half > 0.0 {
            let middle = EAVES - half;
            for side in [-HIDES_AT, HIDES_AT] {
                put(Vector(side, middle, 0.0), Vector(0.05, half, 2.8));
            }
            // Before and behind they leave room for the beam and for whoever steps out.
            let half = half.min(0.5);
            for end in [-2.8, 2.8] {
                put(Vector(0.0, EAVES - half, end), Vector(1.5, half, 0.05));
            }
        }
    }

    /// How sound the frame is, 1 to 0.
    #[must_use]
    pub fn soundness(&self) -> f32 {
        (self.frame / FRAME).clamp(0.0, 1.0)
    }

    /// Good heaves in a row, up to [`MOST_STEP`], and how the last one was timed.
    #[must_use]
    pub fn rhythm(&self) -> (u8, Timing) {
        (self.step, self.timing)
    }

    /// Whether it can do no more: it is wrecked, or the gate is open.
    #[must_use]
    pub fn is_spent(&self) -> bool {
        matches!(self.stage, Stage::Done | Stage::Wrecked)
    }

    /// Whether the crew has thrown its weight behind the beam in this swing.
    #[must_use]
    pub fn has_heaved(&self) -> bool {
        matches!(
            self.stage,
            Stage::Swinging {
                heaved: Some(_),
                ..
            }
        )
    }

    /// Whether the crew is dragging something out of the way.
    #[must_use]
    pub fn is_clearing(&self) -> bool {
        matches!(self.stage, Stage::Clearing { .. })
    }

    #[must_use]
    pub fn is_going_back(&self) -> bool {
        matches!(
            self.stage,
            Stage::Rolling { back: true } | Stage::Clearing { back: true, .. }
        )
    }

    /// How far before the gate it stands, and how far out its camp is.
    #[must_use]
    pub fn way(&self) -> (f32, f32) {
        (self.far, self.spec.route.camp)
    }

    /// Where it stands and its heading.
    #[must_use]
    pub fn stand(&self) -> (Vector, f32) {
        let foot = self.spec.route.ground(self.aside(), self.far);
        (foot, -self.spec.route.gate.yaw)
    }

    /// How far through its swing the beam is, for whoever has to time the heave: seconds until
    /// it would strike if nobody pushed. None while it does not swing or has struck.
    #[must_use]
    pub fn until_strike(&self, field: &Field) -> Option<f32> {
        let Stage::Swinging { struck: None, .. } = self.stage else {
            return None;
        };
        let (offset, rate) = self.swing(field)?;
        // A pendulum on from here to where the gate is.
        let pace = (9.81 / DROP).sqrt();
        let phase = libm::atan2f(offset * pace, rate);
        let reach = libm::hypotf(offset, rate / pace);
        let strike = libm::asinf((REACH / reach.max(1e-3)).min(1.0));
        Some(((strike - phase) / pace).max(0.0))
    }

    /// The half of the ram's offset that the frame takes; the slings take the rest.
    fn aside(&self) -> f32 {
        self.settings[STRIKE].value * 0.5
    }

    /// The frame on the ground, leaning with it.
    pub(crate) fn frame_pose(&self) -> Pose {
        let route = &self.spec.route;
        // It faces the gate: its own +Z looks along the route's −Z.
        let front = route.ground(self.aside(), self.far - AXLES);
        let rear = route.ground(self.aside(), self.far + AXLES);
        let climb = libm::atan2f(front.1 - rear.1, 2.0 * AXLES);
        let facing = turn(route.gate.yaw + std::f32::consts::PI);
        let mut orientation = compose(facing, pitch(-climb));
        if self.stage == Stage::Wrecked {
            // An axle gone.
            orientation = compose(orientation, crate::math::roll(0.13));
        }
        Pose {
            position: (front + rear) * 0.5,
            orientation,
        }
    }

    /// Where the beam's middle hangs at rest, and which way it strikes.
    fn rest(&self) -> (Vector, Vector) {
        let frame = self.frame_pose();
        // Seen from the ram, the castle's right is left.
        let side = -(self.settings[STRIKE].value - self.aside());
        let hang = frame.position + frame.orientation.rotate(Vector(side, HANG_HEIGHT, AHEAD));
        (
            hang - Vector(0.0, DROP, 0.0),
            frame.orientation.rotate(Vector::Z),
        )
    }

    /// Hangs the beam `offset` metres before where it rests, still.
    fn hang(&mut self, field: &mut Field, offset: f32) {
        let frame = self.frame_pose();
        let (rest, ahead) = self.rest();
        let lift = DROP - (DROP * DROP - offset * offset).max(0.01).sqrt();
        let middle = rest + ahead * offset + Vector(0.0, lift, 0.0);
        self.slings.clear();
        let mass = self.settings[TRUNK].value * 1000.0;
        field.ram_beam(
            trunk(),
            mass,
            Pose {
                position: middle,
                orientation: frame.orientation,
            },
        );
        let across = frame.orientation.rotate(Vector::X);
        for along in HANGS {
            for side in [-APART, APART] {
                let to = middle + ahead * (along - AHEAD) + across * side;
                let from = to - ahead * offset + Vector(0.0, DROP - lift, 0.0);
                self.slings
                    .push(field.sling((RAM_FRAME, from), (RAM_BEAM, to), DROP));
            }
        }
        field.hold(RAM_BEAM);
    }

    /// How far the beam is before where it rests, and how fast it goes ahead.
    fn swing(&self, field: &Field) -> Option<(f32, f32)> {
        let (rest, ahead) = self.rest();
        let at = field.pose(RAM_BEAM)?.position;
        Some(((at - rest).dot(ahead), field.velocity(RAM_BEAM)?.dot(ahead)))
    }

    pub(super) fn adjust(&mut self, field: &mut Field, index: usize, steps: i16) {
        // Another trunk or more hides can only be hung out of reach of the walls.
        if matches!(index, TRUNK | HIDES) && self.stage != Stage::Camp {
            return;
        }
        let changed = self
            .settings
            .get_mut(index)
            .is_some_and(|setting| setting.turn(steps));
        if !changed {
            return;
        }
        match self.stage {
            Stage::Camp => {
                field.ram_frame(self.frame_pose());
                self.hang(field, 0.0);
            }
            Stage::Ready => {
                field.ram_frame(self.frame_pose());
                self.hang(field, -self.settings[DRAW].value);
            }
            _ => {}
        }
    }

    /// What the crew does next: roll up, let the beam go, or throw themselves behind it.
    pub(super) fn act(&mut self, field: &mut Field) {
        match self.stage {
            Stage::Camp | Stage::Rolling { back: true } => {
                self.stage = Stage::Rolling { back: false };
            }
            Stage::Ready => {
                field.send(RAM_BEAM, Vector::ZERO);
                field.report(Event::Loosed {
                    at: self.stand().0 + Vector(0.0, 1.5, 0.0),
                });
                self.stage = Stage::Swinging {
                    ticks: 0,
                    heaved: None,
                    struck: None,
                };
            }
            Stage::Swinging {
                ticks,
                heaved: None,
                struck,
            } => {
                field.report(Event::Heaved {
                    at: self.stand().0 + Vector(0.0, 1.5, 0.0),
                });
                self.stage = Stage::Swinging {
                    ticks,
                    heaved: Some(ticks),
                    struck,
                };
            }
            _ => {}
        }
    }

    /// Back out of reach of the walls.
    pub(super) fn withdraw(&mut self) {
        if matches!(
            self.stage,
            Stage::Rolling { .. } | Stage::Drawing | Stage::Ready
        ) {
            self.stage = Stage::Rolling { back: true };
            self.step = 0;
        }
    }

    /// Does the crew's work before the field moves on by a tick. `barrier` is how far before the
    /// gate's middle the next thing to strike is.
    pub(super) fn before(&mut self, field: &mut Field, shift: Shift) {
        let Shift { barrier, hands, .. } = shift;
        self.hands = hands;
        let post = barrier.map(|face| face + AHEAD + trunk().2 + REACH);
        match self.stage {
            Stage::Rolling { back } => self.roll(field, post, back),
            Stage::Clearing { ticks, back } => {
                self.follow(field, 0.0, DRAWING);
                if hands <= 0.0 {
                    return;
                }
                self.stage = if ticks == 0 {
                    Stage::Rolling { back }
                } else {
                    Stage::Clearing {
                        ticks: ticks - 1,
                        back,
                    }
                };
            }
            Stage::Drawing => {
                let Some(post) = post else {
                    self.stage = Stage::Done;
                    return;
                };
                if (self.far - post).abs() > 0.02 {
                    self.stage = Stage::Rolling { back: false };
                    return;
                }
                let back = -self.settings[DRAW].value;
                field.move_ram(self.frame_pose());
                if self.follow(field, back, self.drawing()) {
                    self.hang(field, back);
                    self.stage = Stage::Ready;
                }
            }
            Stage::Swinging {
                ticks,
                heaved: Some(since),
                ..
            } if ticks < since + HEAVE_TICKS => {
                let push = HEAVE * hands * (1.0 + STEP_GAIN * f32::from(self.step));
                field.push(RAM_BEAM, self.rest().1 * (push * TICK));
            }
            // Something bars the way again.
            Stage::Done if post.is_some() => self.draw(),
            Stage::Done => {
                self.follow(field, 0.0, DRAWING);
            }
            _ => {}
        }
    }

    /// Reads what the tick did to the ram.
    pub(super) fn after(&mut self, field: &mut Field, hits: &[Hit]) {
        for hit in hits.iter().filter(|hit| hit.on == RAM_FRAME) {
            let shrug = if hit.by.is_some_and(|(_, role)| role == Role::Dropped) {
                SHRUG_DROPPED + SHRUG_HIDES * self.hides()
            } else {
                SHRUG
            };
            self.frame -= (hit.impulse - shrug).max(0.0);
        }
        if self.frame <= 0.0 && self.stage != Stage::Wrecked {
            self.stage = Stage::Wrecked;
            for sling in self.slings.drain(..) {
                field.untie(sling);
            }
            field.send(RAM_BEAM, Vector::ZERO);
            field.move_ram(self.frame_pose());
            field.report(Event::Broke {
                at: self.stand().0 + Vector(0.0, 2.5, 0.0),
                material: crate::material::Material::Timber,
            });
            return;
        }
        let Stage::Swinging {
            ticks,
            heaved,
            struck,
        } = self.stage
        else {
            return;
        };
        let hit = hits
            .iter()
            .any(|hit| hit.by.is_some_and(|(by, _)| by == RAM_BEAM));
        let struck = struck.or(hit.then_some(ticks));
        let falling_back = self.swing(field).is_none_or(|(_, rate)| rate < -0.05);
        let over = match struck {
            Some(at) => ticks > at + 14,
            // Nothing there to hit.
            None => ticks > 20 && falling_back || ticks > LONGEST_SWING,
        };
        if !over {
            self.stage = Stage::Swinging {
                ticks: ticks + 1,
                heaved,
                struck,
            };
            return;
        }
        self.timing = match (heaved, struck) {
            (None, _) => Timing::None,
            (Some(at), Some(struck)) if at + HEAVE_TICKS > struck + LATE => Timing::Late,
            (Some(at), Some(struck)) if at + HEAVE_TICKS + EARLY < struck => Timing::Early,
            (Some(_), Some(_)) => Timing::Good,
            (Some(_), None) => Timing::Late,
        };
        self.step = if self.timing == Timing::Good {
            (self.step + 1).min(MOST_STEP)
        } else {
            0
        };
        self.draw();
    }

    /// Starts drawing the beam back.
    fn draw(&mut self) {
        self.stage = Stage::Drawing;
    }

    /// How fast the beam is drawn back: a heavy trunk and few hands take longer.
    fn drawing(&self) -> f32 {
        DRAWING * (self.hands * 1.6 / self.settings[TRUNK].value).min(1.2)
    }

    fn roll(&mut self, field: &mut Field, post: Option<f32>, back: bool) {
        if self.hands <= 0.0 {
            field.move_ram(self.frame_pose());
            self.follow(field, 0.0, 2.0);
            return;
        }
        let goal = if back {
            self.spec.route.camp
        } else {
            post.unwrap_or(self.far)
        };
        if let Some(id) = self.in_the_way(field, back) {
            let mass = field.weight(id);
            self.cleared += 1;
            // Dragged off to the side of the way it came.
            let side = if self.cleared.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let row = f32::from(self.cleared % 7);
            let beside = Vector(side * (4.0 + 0.2 * row), 0.0, self.far + 1.0 + 1.1 * row);
            let ground = self.spec.route.ground(beside.0, beside.2);
            field.carry(id, ground + Vector(0.0, 0.7, 0.0));
            self.stage = Stage::Clearing {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                ticks: CLEARING_TICKS + (CLEARING_TONNE * (mass / 1000.0).min(4.0)) as u16,
                back,
            };
            return;
        }
        let trunk = self.settings[TRUNK].value / 1.6;
        let route = &self.spec.route;
        let towards = (goal - self.far).signum();
        let ahead = route.ground(0.0, self.far + towards * AXLES).1;
        let behind = route.ground(0.0, self.far - towards * AXLES).1;
        let slope = (ahead - behind) / (2.0 * AXLES);
        let pace = PACE * self.hands
            / trunk.sqrt()
            / (1.0 + 2.5 * slope.max(0.0))
            / (1.0 + DRAG * self.hides());
        let by = (pace * TICK).min((goal - self.far).abs());
        self.far += towards * by;
        field.move_ram(self.frame_pose());
        self.follow(field, 0.0, 2.0);
        if (goal - self.far).abs() < 1e-4 {
            if back {
                self.stage = Stage::Camp;
                self.hang(field, 0.0);
            } else {
                self.draw();
            }
        }
    }

    /// Something loose that lies before the wheels.
    fn in_the_way(&self, field: &Field, back: bool) -> Option<PieceId> {
        let frame = self.frame_pose();
        let to_local = undone(frame.orientation);
        let half = 2.8;
        field
            .pieces()
            .filter(|(_, piece)| {
                matches!(
                    piece.role,
                    Role::Rubble | Role::Boulder | Role::Dropped | Role::Block | Role::Wreck
                ) && !piece.is_fixed()
                    && piece.part != Some(Part::Door)
            })
            .map(|(id, _)| id)
            .find(|&id| {
                field.pose(id).is_some_and(|pose| {
                    let at = to_local.rotate(pose.position - frame.position);
                    let ahead = if back { -at.2 } else { at.2 };
                    at.0.abs() < 1.45 && at.1 < 2.0 && (half - 0.6..half + 0.7).contains(&ahead)
                })
            })
    }

    /// The crew's hands on the beam: moves it with the frame towards `offset` at up to `pace`;
    /// whether it is there.
    fn follow(&self, field: &mut Field, offset: f32, pace: f32) -> bool {
        let Some((at, _)) = self.swing(field) else {
            return true;
        };
        let (rest, ahead) = self.rest();
        let next = at + (offset - at).clamp(-pace * TICK, pace * TICK);
        let lift = DROP - (DROP * DROP - next * next).max(0.01).sqrt();
        let to = rest + ahead * next + Vector(0.0, lift, 0.0);
        if let Some(pose) = field.pose(RAM_BEAM) {
            field.send(RAM_BEAM, (to - pose.position) * (1.0 / TICK));
        }
        (offset - at).abs() < 0.015
    }

    pub(super) fn hash_into(&self, hasher: &mut Hasher) {
        let (stage, a, b) = match self.stage {
            Stage::Camp => (0, 0, 0),
            Stage::Rolling { back } => (1, u16::from(back), 0),
            Stage::Clearing { ticks, back } => (2, ticks, u16::from(back)),
            Stage::Drawing => (3, 0, 0),
            Stage::Ready => (4, 0, 0),
            Stage::Swinging {
                ticks,
                heaved,
                struck,
            } => (
                5 + u64::from(struck.is_some()),
                ticks,
                heaved.map_or(0, |at| at + 1),
            ),
            Stage::Done => (7, 0, 0),
            Stage::Wrecked => (8, 0, 0),
        };
        for word in [
            stage,
            u64::from(a),
            u64::from(b),
            u64::from(self.step),
            u64::from(self.cleared),
        ] {
            hasher.word(word);
        }
        for real in [self.far, self.hands, self.frame] {
            hasher.real(real);
        }
    }
}
