//! A siege to play, as data: what stands on the field, the engine, where it may stand and how
//! many stones it has.

use crate::castle::{Castle, Station};
use crate::engine::TrebuchetSpec;
use crate::math::Vector;
use crate::structure::Blueprint;

/// The engine a scenario gives the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineSpec {
    Trebuchet(TrebuchetSpec),
}

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: String,
    /// The seed of its castle, if it has one.
    pub seed: Option<u32>,
    pub structure: Blueprint,
    pub engine: EngineSpec,
    /// Where the engine may stand; it starts at the first.
    pub stations: Vec<Station>,
    pub stones: u16,
}

impl Scenario {
    /// The castle of `seed` and a trebuchet before its gate.
    #[must_use]
    pub fn castle(seed: u32) -> Self {
        let castle = Castle::generate(seed);
        Self {
            name: castle.name,
            seed: Some(seed),
            structure: castle.structure,
            engine: EngineSpec::Trebuchet(TrebuchetSpec::default()),
            stations: castle.stations,
            stones: castle.stones,
        }
    }

    /// One wall between two towers on level ground, for tests and for trying shots out.
    #[must_use]
    pub fn practice() -> Self {
        Self {
            name: "Practice wall".to_owned(),
            seed: None,
            structure: Blueprint::practice_wall(),
            engine: EngineSpec::Trebuchet(TrebuchetSpec::default()),
            stations: vec![Station {
                name: "south",
                foot: Vector(0.0, 0.0, 70.0),
                towards: 0.0,
                passage: 0,
            }],
            stones: 8,
        }
    }
}
