//! Siege engines. An [`Engine`] is one kind of thing to the rest of the simulation: it stands
//! somewhere, has [`Setting`]s the player turns, is loosed and gets ready again. A ram or a
//! siege tower is another variant with other settings.

mod trebuchet;

use crate::field::{Field, PieceId, boulder_radius};
use crate::hash::Hasher;
use crate::math::Vector;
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
    /// Throwing: the stone is still in the sling.
    Throwing,
    /// Swinging out and being wound down again.
    Winding,
    /// Down, with no stone to load.
    Empty,
}

/// See the module.
#[derive(Clone, Debug)]
pub enum Engine {
    Trebuchet(Trebuchet),
}

impl Engine {
    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        match self {
            Self::Trebuchet(engine) => engine.settings(),
        }
    }

    #[must_use]
    pub fn state(&self) -> EngineState {
        match self {
            Self::Trebuchet(engine) => engine.state(),
        }
    }

    /// Turns setting `index` by `steps`; an engine at work takes it when it is next loaded.
    pub fn adjust(&mut self, field: &mut Field, index: usize, steps: i16) {
        match self {
            Self::Trebuchet(engine) => engine.adjust(field, index, steps),
        }
    }

    /// Hauls the engine to another place, if it stands ready; whether it did.
    pub(crate) fn haul(&mut self, field: &mut Field, foot: Vector, towards: f32) -> bool {
        match self {
            Self::Trebuchet(engine) => engine.haul(field, foot, towards),
        }
    }

    /// Lets the engine go if it is ready; the boulder it throws.
    pub(crate) fn loose(&mut self, field: &mut Field) -> Option<PieceId> {
        match self {
            Self::Trebuchet(engine) => engine.loose(field),
        }
    }

    /// Moves the field and the engine on by one tick. `reload` says whether a stone is left to
    /// load once the engine is down.
    pub(crate) fn tick(&mut self, field: &mut Field, reload: bool) {
        match self {
            Self::Trebuchet(engine) => engine.tick(field, reload),
        }
    }

    /// The boulder waiting or swinging in the engine.
    #[must_use]
    pub fn loaded(&self) -> Option<PieceId> {
        match self {
            Self::Trebuchet(engine) => engine.stone(),
        }
    }

    /// The radius of the stones it throws.
    #[must_use]
    pub fn stone_radius(&self) -> f32 {
        match self {
            Self::Trebuchet(engine) => boulder_radius(engine.spec().stone_mass),
        }
    }

    /// Where the engine stands and its heading.
    #[must_use]
    pub fn stand(&self) -> (Vector, f32) {
        match self {
            Self::Trebuchet(engine) => (engine.foot(), engine.heading()),
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for setting in self.settings() {
            hasher.real(setting.value);
        }
        match self {
            Self::Trebuchet(engine) => engine.hash_into(hasher),
        }
    }
}
