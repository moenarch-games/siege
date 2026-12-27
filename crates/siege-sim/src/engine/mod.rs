//! Siege engines. An [`Engine`] is one kind of thing to the rest of the simulation: it stands
//! somewhere, has [`Setting`]s the player turns, does its next piece of work when told to and
//! gets ready again. A [`Trebuchet`] throws from its station; a [`Ram`] goes up to the gate and a
//! [`Tower`] to a wall, each by a [`Route`].

pub mod ram;
pub mod route;
pub mod tower;
mod trebuchet;

use crate::field::{Field, Hit, PieceId, boulder_radius};
use crate::hash::Hasher;
use crate::math::Vector;
pub use ram::{GOOD_HEAVE, MOST_STEP, Ram, RamSpec, Timing};
pub use route::Route;
pub use tower::{Loss, Tower, TowerSpec};
pub use trebuchet::{Trebuchet, TrebuchetSpec};

/// One thing the player can adjust, with the range and the step the engine allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub unit: &'static str,
    /// The value in `unit`s.
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
}

impl Setting {
    /// Moves the value by `steps`, within the range and on the step grid. Whether it changed.
    fn turn(&mut self, steps: i16) -> bool {
        let count = ((self.value - self.min) / self.step).round() + f32::from(steps);
        let value = (self.min + count * self.step).clamp(self.min, self.max);
        let changed = value.to_bits() != self.value.to_bits();
        self.value = value;
        changed
    }
}

/// What an engine is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState {
    /// Loaded and still: it can be adjusted and loosed.
    Ready,
    /// Throwing: the stone is still in the sling, or the beam on its way.
    Throwing,
    /// Swinging out and being wound down again.
    Winding,
    /// Done: no stone to load, or a crew with no strength or nothing left to strike.
    Empty,
    /// Out of reach of the walls, not brought up yet.
    Camped,
    /// On its way to the walls or back.
    Rolling,
    /// Being set up where it was moved to.
    Moving,
    /// A tower's bridge is down.
    Bridged,
    /// Broken down.
    Wrecked,
}

/// What an engine finds when it works for a tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shift {
    /// Whether a stone is left to load once the engine is down.
    pub reload: bool,
    /// How far before the gate's middle its next obstacle is.
    pub barrier: Option<f32>,
    /// The share of its hands at work, 0 to 1.
    pub hands: f32,
    /// How far before its goal water bars its way.
    pub water: Option<f32>,
}

/// See the module.
#[derive(Clone, Debug)]
pub enum Engine {
    Trebuchet(Trebuchet),
    Ram(Ram),
    Tower(Tower),
}

impl Engine {
    /// What it is, for a list of engines.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Trebuchet(_) => "Trebuchet",
            Self::Ram(_) => "Ram",
            Self::Tower(_) => "Tower",
        }
    }

    #[must_use]
    pub fn as_ram(&self) -> Option<&Ram> {
        match self {
            Self::Ram(ram) => Some(ram),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_tower(&self) -> Option<&Tower> {
        match self {
            Self::Tower(tower) => Some(tower),
            _ => None,
        }
    }

    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        match self {
            Self::Trebuchet(engine) => engine.settings(),
            Self::Ram(engine) => engine.settings(),
            Self::Tower(engine) => engine.settings(),
        }
    }

    #[must_use]
    pub fn state(&self) -> EngineState {
        match self {
            Self::Trebuchet(engine) => engine.state(),
            Self::Ram(engine) => engine.state(),
            Self::Tower(engine) => engine.state(),
        }
    }

    /// Whether there is anything left it can do for the siege.
    #[must_use]
    pub fn is_spent(&self) -> bool {
        matches!(self.state(), EngineState::Empty | EngineState::Wrecked)
    }

    /// Turns setting `index` by `steps`; an engine at work takes it when it is next loaded.
    pub fn adjust(&mut self, field: &mut Field, index: usize, steps: i16) {
        match self {
            Self::Trebuchet(engine) => engine.adjust(field, index, steps),
            Self::Ram(engine) => engine.adjust(field, index, steps),
            Self::Tower(engine) => engine.adjust(field, index, steps),
        }
    }

    /// Hauls the engine to another place, if it stands ready; whether it did.
    pub(crate) fn haul(&mut self, field: &mut Field, foot: Vector, towards: f32) -> bool {
        match self {
            Self::Trebuchet(engine) => engine.haul(field, foot, towards),
            _ => false,
        }
    }

    /// Has the engine do its next piece of work, if it can; the boulder it throws, if it does.
    pub(crate) fn act(&mut self, field: &mut Field) -> Option<PieceId> {
        match self {
            Self::Trebuchet(engine) => engine.loose(field),
            Self::Ram(engine) => {
                engine.act(field);
                None
            }
            Self::Tower(engine) => {
                engine.act(field);
                None
            }
        }
    }

    /// Takes the engine back from the walls.
    pub(crate) fn withdraw(&mut self) {
        match self {
            Self::Trebuchet(_) => {}
            Self::Ram(engine) => engine.withdraw(),
            Self::Tower(engine) => engine.withdraw(),
        }
    }

    /// Whether it stands at the water before a wall and its people lay a causeway across.
    #[must_use]
    pub fn is_laying(&self) -> bool {
        match self {
            Self::Trebuchet(_) => false,
            Self::Ram(engine) => engine.is_laying(),
            Self::Tower(engine) => engine.is_laying(),
        }
    }

    /// Whether the engine moves the field on itself: a sling needs finer steps than a tick.
    pub(crate) fn steps_the_field(&self) -> bool {
        matches!(self, Self::Trebuchet(_))
    }

    /// Does the engine's part of a tick before the field moves on, or moves it on.
    pub(crate) fn tick(&mut self, field: &mut Field, shift: Shift) {
        match self {
            Self::Trebuchet(engine) => engine.tick(field, shift),
            Self::Ram(engine) => engine.before(field, shift),
            Self::Tower(engine) => engine.before(field, shift),
        }
    }

    /// Reads what the tick did to the engine.
    pub(crate) fn after(&mut self, field: &mut Field, hits: &[Hit]) {
        match self {
            Self::Trebuchet(_) => {}
            Self::Ram(engine) => engine.after(field, hits),
            Self::Tower(engine) => engine.after(field, hits),
        }
    }

    /// The boulder waiting or swinging in the engine.
    #[must_use]
    pub fn loaded(&self) -> Option<PieceId> {
        match self {
            Self::Trebuchet(engine) => engine.stone(),
            _ => None,
        }
    }

    /// The radius of the stones it throws; 0 if it throws none.
    #[must_use]
    pub fn stone_radius(&self) -> f32 {
        match self {
            Self::Trebuchet(engine) => boulder_radius(engine.spec().stone_mass),
            _ => 0.0,
        }
    }

    /// Where the engine stands and its heading.
    #[must_use]
    pub fn stand(&self) -> (Vector, f32) {
        match self {
            Self::Trebuchet(engine) => (engine.foot(), engine.heading()),
            Self::Ram(engine) => engine.stand(),
            Self::Tower(engine) => engine.stand(),
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for setting in self.settings() {
            hasher.real(setting.value);
        }
        match self {
            Self::Trebuchet(engine) => engine.hash_into(hasher),
            Self::Ram(engine) => engine.hash_into(hasher),
            Self::Tower(engine) => engine.hash_into(hasher),
        }
    }
}
