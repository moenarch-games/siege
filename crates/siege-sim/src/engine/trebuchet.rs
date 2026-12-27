//! A counterweight trebuchet, simulated: a beam on a hinge, a counterweight hanging from its
//! short end and a stone on a rope from its long end. Letting the beam go is all that
//! [`Trebuchet::loose`] does; the shot is what the weights and the ropes make of it.

use physics_engine::approximate::{JointId, Motor};

use super::{EngineState, Setting, Shift};
use crate::TICK;
use crate::field::{ARM, COUNTERWEIGHT, Event, Field, MOUNT, PieceId, Pose, boulder_radius};
use crate::hash::Hasher;
use crate::math::{Vector, compose, facing, forward, pitch};
use crate::skill::Skill;

/// A trebuchet's build. What the player turns is in its [`Setting`]s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrebuchetSpec {
    /// The hinge's height above the ground.
    pub axle: f32,
    /// The beam from the hinge to the sling.
    pub long_arm: f32,
    /// The beam from the hinge to the counterweight.
    pub short_arm: f32,
    pub arm_mass: f32,
    /// From the beam's end to the counterweight's centre.
    pub hanger: f32,
    /// How high the sling's end is when the beam is down.
    pub cocked_height: f32,
    pub stone_mass: f32,
}

impl Default for TrebuchetSpec {
    fn default() -> Self {
        Self {
            axle: 6.0,
            long_arm: 7.6,
            short_arm: 2.0,
            arm_mass: 600.0,
            hanger: 1.5,
            cocked_height: 0.7,
            stone_mass: 300.0,
        }
    }
}

const HEADING: usize = 0;
const WEIGHT: usize = 1;
const RELEASE: usize = 2;
const BACK: usize = 3;
/// How much heavier everything is that a crew of every skill throws with, from the stone to the windlass:
/// a heavier stone flies as the light one does.
const HEAVIER: [f32; 3] = [1.0, 1.5, 2.0];

/// The sling's length (metres).
const SLING: f32 = 6.0;
/// The mantlets its crew brings along.
const MANTLETS: u8 = 4;

/// How far the beam may swing over (radians; level is 0, the long end up is −π/2).
const OVERSWING: f32 = -2.7;
/// The field is stepped this often per tick while a stone is in the sling.
const SLICES: u8 = 4;
/// The hinge's friction once the stone is gone (N·m): the beam comes to rest.
const FRICTION: f32 = 9_000.0;
/// The windlass (radians per second with every hand at it and 7 t to lift, N·m).
const WINDING_RATE: f32 = 0.27;
const WINDING_WEIGHT: f32 = 7.0;
const WINDING_TORQUE: f32 = 600_000.0;
/// Ticks the beam swings freely before it may be wound.
const SWING_OUT: u16 = 90;
/// Ticks after which it is wound or loaded even if it is not quite there.
const PATIENCE: u16 = 600;
/// Seconds it takes to set the engine and its mantlets up where it was moved to.
const SETTING_UP: f32 = 11.0;
/// How many bolts a mantlet takes.
const BOLTS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Ready,
    Throwing,
    /// Swinging out, for so many ticks.
    Swinging(u16),
    /// On the windlass, for so many ticks.
    Winding(u16),
    Empty,
}

#[derive(Clone, Copy, Debug)]
struct Sling {
    stone: PieceId,
    rope: JointId,
    /// How far the sling trails the beam (radians, 0 in line with it), unwrapped, and how fast
    /// that changes.
    trail: f32,
    rate: f32,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Trebuchet {
    spec: TrebuchetSpec,
    foot: Vector,
    /// The heading, in radians, that the player's heading of 0° means.
    towards: f32,
    settings: [Setting; 4],
    /// One of [`HEAVIER`].
    heavier: f32,
    stage: Stage,
    axle: JointId,
    sling: Option<Sling>,
    /// Seconds of work for all hands until it stands where it was moved to.
    setting_up: f32,
    /// The hands the windlass was last set for.
    winding: f32,
    /// The mantlets that still stand, and the bolts in each.
    mantlets: u8,
    bolts: [u8; 4],
}

impl Trebuchet {
    /// Builds a loaded trebuchet at `foot`, facing `towards` (radians).
    #[must_use]
    pub fn new(
        field: &mut Field,
        mut spec: TrebuchetSpec,
        skill: Skill,
        foot: Vector,
        towards: f32,
    ) -> Self {
        let setting = |name, unit, value, [min, max]: [f32; 2], step| Setting {
            name,
            unit,
            value,
            min,
            max,
            step,
        };
        let heavier = HEAVIER[skill as usize];
        spec.stone_mass *= heavier;
        spec.arm_mass *= heavier;
        let settings = [
            setting("Heading", "°", 0.0, [-20.0, 20.0], 0.5),
            setting(
                "Counterweight",
                "t",
                7.0 * heavier,
                [4.0 * heavier, 12.0 * heavier],
                0.25 * heavier,
            ),
            // How far past the beam's line the sling's end lets go: more is later and flatter.
            setting("Release", "°", 30.0, [-40.0, 40.0], 1.0),
            setting("Stand back", "m", 0.0, [-12.0, 20.0], 4.0),
        ];
        let axle = build(field, &spec, foot, towards, &settings);
        let mut engine = Self {
            spec,
            heavier,
            foot,
            towards,
            settings,
            stage: Stage::Empty,
            axle,
            sling: None,
            setting_up: 0.0,
            winding: 0.0,
            mantlets: MANTLETS,
            bolts: [0; 4],
        };
        engine.load(field);
        engine
    }

    #[must_use]
    pub fn spec(&self) -> &TrebuchetSpec {
        &self.spec
    }

    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    #[must_use]
    pub fn foot(&self) -> Vector {
        self.foot - forward(self.towards) * self.settings[BACK].value
    }

    /// How many mantlets stand before it.
    #[must_use]
    pub fn mantlets(&self) -> usize {
        usize::from(self.mantlets)
    }

    /// How many bolts have struck the mantlet numbered so.
    #[must_use]
    pub fn bolts_in(&self, mantlet: usize) -> u8 {
        self.bolts.get(mantlet).copied().unwrap_or(0)
    }

    /// A bolt struck the mantlet numbered so; whether that broke it. It is not replaced.
    pub(crate) fn pierced(&mut self, mantlet: usize) -> bool {
        let Some(bolts) = self.bolts.get_mut(mantlet) else {
            return false;
        };
        *bolts += 1;
        if *bolts < BOLTS {
            return false;
        }
        // Those that are left close up.
        self.bolts[mantlet..].rotate_left(1);
        self.bolts[3] = 0;
        self.mantlets = self.mantlets.saturating_sub(1);
        true
    }

    /// Seconds until it is set up, if every hand helps.
    #[must_use]
    pub fn setting_up(&self) -> f32 {
        self.setting_up
    }

    /// Everything has to be put up anew.
    fn moved(&mut self) {
        self.setting_up = SETTING_UP;
    }

    /// The heading of the throw in radians.
    #[must_use]
    pub fn heading(&self) -> f32 {
        self.towards + self.settings[HEADING].value.to_radians()
    }

    #[must_use]
    pub fn state(&self) -> EngineState {
        match self.stage {
            Stage::Ready if self.setting_up > 0.0 => EngineState::Moving,
            Stage::Ready => EngineState::Ready,
            Stage::Throwing => EngineState::Throwing,
            Stage::Swinging(_) | Stage::Winding(_) => EngineState::Winding,
            Stage::Empty => EngineState::Empty,
        }
    }

    #[must_use]
    pub fn stone(&self) -> Option<PieceId> {
        self.sling.map(|sling| sling.stone)
    }

    pub(super) fn adjust(&mut self, field: &mut Field, index: usize, steps: i16) {
        // It is moved only when it is not at work.
        if index == BACK && self.stage != Stage::Ready {
            return;
        }
        let changed = self
            .settings
            .get_mut(index)
            .is_some_and(|setting| setting.turn(steps));
        if changed && self.stage == Stage::Ready {
            if index == BACK {
                self.moved();
            }
            self.load(field);
        }
    }

    pub(super) fn loose(&mut self, field: &mut Field) -> Option<PieceId> {
        if self.state() != EngineState::Ready {
            return None;
        }
        field.set_hinge_limits(self.axle, Some([OVERSWING, cocked(&self.spec)]));
        self.stage = Stage::Throwing;
        field.report(Event::Loosed { at: self.foot() });
        self.stone()
    }

    /// How much heavier its stone is than a green crew's, and its weight for the same flight.
    #[must_use]
    pub fn heavier(&self) -> f32 {
        self.heavier
    }

    /// The windlass turns as fast as there are hands at it and the weight lets them.
    fn wind(&mut self, field: &mut Field, hands: f32) {
        if self.winding.to_bits() == hands.to_bits() {
            return;
        }
        self.winding = hands;
        let rate =
            WINDING_RATE * WINDING_WEIGHT * self.heavier / self.settings[WEIGHT].value * hands;
        field.drive_hinge(
            self.axle,
            Motor::Position {
                angle: cocked(&self.spec),
                max_rate: rate.max(1e-3),
                max_torque: WINDING_TORQUE * self.heavier,
            },
        );
    }

    pub(super) fn tick(&mut self, field: &mut Field, shift: Shift) {
        let Shift { reload, hands, .. } = shift;
        if self.stage == Stage::Throwing {
            for _ in 0..SLICES {
                self.throw(field, TICK / f32::from(SLICES));
            }
            return;
        }
        field.step(TICK);
        match self.stage {
            Stage::Swinging(ticks) => {
                let (angle, rate) = field.hinge_state(self.axle);
                let hanging = (angle + std::f32::consts::FRAC_PI_2).abs() < 0.5 && rate.abs() < 0.4;
                self.stage = if ticks >= SWING_OUT && hanging || ticks >= PATIENCE {
                    self.winding = -1.0;
                    self.wind(field, hands);
                    Stage::Winding(0)
                } else {
                    Stage::Swinging(ticks + 1)
                };
            }
            Stage::Winding(ticks) => {
                let (angle, _) = field.hinge_state(self.axle);
                self.wind(field, hands);
                if (angle - cocked(&self.spec)).abs() < 0.03 || ticks >= 4 * PATIENCE {
                    if reload {
                        self.load(field);
                    } else {
                        self.stage = Stage::Empty;
                    }
                } else {
                    self.stage = Stage::Winding(ticks + u16::from(hands > 0.2));
                }
            }
            Stage::Ready => self.setting_up = (self.setting_up - hands * TICK).max(0.0),
            Stage::Throwing | Stage::Empty => {}
        }
    }

    /// One slice of the throw. The stone leaves the moment the sling passes the beam by the
    /// release angle, also within the slice, so a small turn of the setting is a small change
    /// of the shot.
    fn throw(&mut self, field: &mut Field, seconds: f32) {
        let Some(sling) = self.sling else {
            field.step(seconds);
            return;
        };
        let release = -self.settings[RELEASE].value.to_radians();
        let until = if sling.rate < 0.0 {
            (release - sling.trail) / sling.rate
        } else {
            f32::INFINITY
        };
        if until >= seconds {
            field.step(seconds);
            self.follow(field, seconds);
            return;
        }
        let until = until.max(0.0);
        if until > 1e-5 {
            field.step(until);
        }
        field.untie(sling.rope);
        self.sling = None;
        if let Some(pose) = field.pose(sling.stone) {
            field.report(Event::Released { at: pose.position });
        }
        field.drive_hinge(
            self.axle,
            Motor::Velocity {
                rate: 0.0,
                max_torque: FRICTION * self.heavier,
            },
        );
        self.stage = Stage::Swinging(0);
        if seconds - until > 1e-5 {
            field.step(seconds - until);
        }
    }

    /// Hauls the engine to `foot`, facing `towards`; only while it stands loaded.
    pub(super) fn haul(&mut self, field: &mut Field, foot: Vector, towards: f32) -> bool {
        if self.stage != Stage::Ready {
            return false;
        }
        (self.foot, self.towards) = (foot, towards);
        self.moved();
        self.load(field);
        true
    }

    /// Reads how far the sling trails the beam after a step of `seconds`.
    fn follow(&mut self, field: &Field, seconds: f32) {
        let raw = self.trail(field);
        if let Some(sling) = &mut self.sling {
            let turn = std::f32::consts::TAU;
            let change = raw - sling.trail;
            let change = change - (change / turn).round() * turn;
            sling.trail += change;
            sling.rate = change / seconds;
        }
    }

    /// The angle from the beam to the sling in the plane of the throw, up to whole turns.
    fn trail(&self, field: &Field) -> f32 {
        let Some([tip, stone]) = self.sling(field) else {
            return 0.0;
        };
        let ahead = forward(self.heading());
        let hinge = self.foot() + Vector(0.0, self.spec.axle, 0.0);
        let angle = |v: Vector| libm::atan2f(v.1, v.dot(ahead));
        angle(stone - tip) - angle(tip - hinge)
    }

    /// The sling from the beam's end to the stone in it.
    pub(super) fn sling(&self, field: &Field) -> Option<[Vector; 2]> {
        let stone = field.pose(self.sling?.stone)?.position;
        Some([self.tip(field)?, stone])
    }

    fn tip(&self, field: &Field) -> Option<Vector> {
        let arm = field.pose(ARM)?;
        Some(arm.position + arm.orientation.rotate(tip_anchor(&self.spec)))
    }

    /// Puts the engine down as the settings say, with a new stone in the sling. It is built
    /// anew, so a shot depends on the settings alone and not on the shots before.
    fn load(&mut self, field: &mut Field) {
        if let Some(sling) = self.sling.take() {
            field.remove(sling.stone);
        }
        let foot = self.foot();
        self.axle = build(field, &self.spec, foot, self.towards, &self.settings);
        let ahead = forward(self.heading());
        let length = SLING;
        let radius = boulder_radius(self.spec.stone_mass);
        let tip = self.tip(field).unwrap_or(foot);
        let drop = tip.1 - foot.1 - radius;
        // On the ground under the beam, the sling just taut.
        let reach = (length * length - drop * drop).max(0.0).sqrt();
        let place = Vector(tip.0, foot.1 + radius, tip.2) + ahead * reach;
        let stone = field.boulder(self.spec.stone_mass, place);
        let rope = field.tie((ARM, tip_anchor(&self.spec)), stone, length);
        self.sling = Some(Sling {
            stone,
            rope,
            trail: 0.0,
            rate: 0.0,
        });
        let turn = std::f32::consts::TAU;
        let trail = self.trail(field);
        if let Some(sling) = &mut self.sling {
            sling.trail = trail - (trail / turn).floor() * turn;
        }
        // Held at its limit by a hinge, a counterweight this much heavier than the beam never
        // quite comes to rest (it jitters and creeps), so the loaded engine sleeps until it is
        // loosed.
        for part in [ARM, COUNTERWEIGHT, stone] {
            field.hold(part);
        }
        self.stage = Stage::Ready;
    }

    pub(super) fn hash_into(&self, hasher: &mut Hasher) {
        let (stage, ticks) = match self.stage {
            Stage::Ready => (0, 0),
            Stage::Throwing => (1, 0),
            Stage::Swinging(ticks) => (2, ticks),
            Stage::Winding(ticks) => (3, ticks),
            Stage::Empty => (4, 0),
        };
        hasher.word(stage);
        hasher.word(u64::from(ticks));
        hasher.real(self.setting_up);
        hasher.word(u64::from(u32::from_le_bytes(self.bolts)));
        if let Some(sling) = self.sling {
            hasher.real(sling.trail);
            hasher.real(sling.rate);
        }
    }
}

/// The beam's angle when it is down.
fn cocked(spec: &TrebuchetSpec) -> f32 {
    libm::asinf((spec.axle - spec.cocked_height) / spec.long_arm)
}

/// The hinge and the sling's end in the beam's frame (long end towards +Z).
fn hinge_anchor(spec: &TrebuchetSpec) -> Vector {
    Vector(0.0, 0.0, -(spec.long_arm - spec.short_arm) / 2.0)
}

fn tip_anchor(spec: &TrebuchetSpec) -> Vector {
    Vector(0.0, 0.0, (spec.long_arm + spec.short_arm) / 2.0)
}

/// Puts up the frame, the beam and the counterweight, the beam held down; returns the hinge.
fn build(
    field: &mut Field,
    spec: &TrebuchetSpec,
    foot: Vector,
    towards: f32,
    settings: &[Setting],
) -> JointId {
    let facing = facing(towards + settings[HEADING].value.to_radians());
    let hinge = foot + Vector(0.0, spec.axle, 0.0);
    let down = cocked(spec);
    let beam = compose(facing, pitch(down));
    let weight = settings[WEIGHT].value * 1000.0;
    // A chest of earth and lead: as deep as it is wide, growing with what is in it.
    let side = libm::cbrtf(weight / 3200.0) / 2.0;
    let end = -tip_anchor(spec);
    let part = |position, orientation| Pose {
        position,
        orientation,
    };
    field.engine_part(MOUNT, Vector(0.9, 0.15, 0.15), 0.0, part(hinge, facing));
    field.engine_part(
        ARM,
        Vector(0.17, 0.22, (spec.long_arm + spec.short_arm) / 2.0),
        spec.arm_mass,
        part(hinge - beam.rotate(hinge_anchor(spec)), beam),
    );
    let hook = hinge + beam.rotate(end - hinge_anchor(spec));
    field.engine_part(
        COUNTERWEIGHT,
        Vector(side, side, side),
        weight,
        part(hook - Vector(0.0, spec.hanger, 0.0), facing),
    );
    let axle = field.hinge(
        Vector::X,
        (MOUNT, Vector::ZERO),
        (ARM, hinge_anchor(spec)),
        Some([down, down]),
    );
    // On chains, not on a second hinge: a hinge would align this heavy a chest with the beam, and
    // off the world's axes the joint solver then shakes the light beam apart.
    field.tie((ARM, end), COUNTERWEIGHT, spec.hanger);
    axle
}
