//! A siege to play, as data: what stands on the field, the engine and how many stones it has.

use crate::engine::TrebuchetSpec;
use crate::math::Vector;
use crate::structure::Blueprint;

/// The engine a scenario gives the player and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineSpec {
    Trebuchet(TrebuchetSpec),
}

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: &'static str,
    pub structure: Blueprint,
    pub engine: EngineSpec,
    /// Where the engine stands, and the heading (radians) its 0° means.
    pub engine_foot: Vector,
    pub towards: f32,
    pub stones: u16,
}

impl Scenario {
    /// The first milestone: one curtain wall, one trebuchet, a handful of stones.
    #[must_use]
    pub fn first_breach() -> Self {
        Self {
            name: "First breach",
            structure: Blueprint::curtain_wall(),
            engine: EngineSpec::Trebuchet(TrebuchetSpec::default()),
            engine_foot: Vector(0.0, 0.0, 70.0),
            towards: 0.0,
            stones: 8,
        }
    }
}
