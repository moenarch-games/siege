//! A siege to play, as data: what stands on the field, the engines, where they may stand and how
//! much they have to spend.

use crate::castle::{Castle, Difficulty, Station};
use crate::engine::{RamSpec, Route, TowerSpec, TrebuchetSpec};
use crate::garrison::GarrisonSpec;
use crate::math::Vector;
use crate::stretch::stretches;
use crate::structure::Blueprint;

/// An engine a scenario gives the player.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineSpec {
    Trebuchet(TrebuchetSpec),
    Ram(RamSpec),
    Tower(TowerSpec),
}

/// How far out a ram is made ready (metres from the gate).
const CAMP: f32 = 34.0;

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: String,
    /// The seed of its castle, if it has one.
    pub seed: Option<u32>,
    pub difficulty: Difficulty,
    pub structure: Blueprint,
    /// The trebuchet first, then what else there is.
    pub engines: Vec<EngineSpec>,
    /// How much its gate bears, beside an ordinary one.
    pub gate_toughness: f32,
    /// Where the trebuchet may stand; it starts at the first.
    pub stations: Vec<Station>,
    pub stones: u16,
    /// How many besiegers there are, for all engines together.
    pub company: u16,
    /// How long the day lasts (seconds); a siege that is not over by then is lost. None if it does
    /// not matter.
    pub daylight: Option<u16>,
    /// Who holds the castle.
    pub garrison: GarrisonSpec,
}

impl Scenario {
    /// The castle of `seed`, a trebuchet before its gate, and a ram and a siege tower in their
    /// camps.
    #[must_use]
    pub fn castle(seed: u32, difficulty: Difficulty) -> Self {
        let castle = Castle::generate(seed, difficulty);
        let ram = castle.structure.gate.as_ref().map(|gate| {
            EngineSpec::Ram(RamSpec {
                route: Route {
                    to: gate.frame,
                    camp: CAMP,
                    mound: castle.structure.mound.clone(),
                },
            })
        });
        let stretches = stretches(&castle.structure);
        let tower = (!stretches.is_empty()).then_some(EngineSpec::Tower(TowerSpec { stretches }));
        let trebuchet = EngineSpec::Trebuchet(TrebuchetSpec::default());
        Self {
            name: castle.name,
            seed: Some(seed),
            difficulty,
            structure: castle.structure,
            engines: std::iter::once(trebuchet).chain(ram).chain(tower).collect(),
            gate_toughness: castle.gate_toughness,
            stations: castle.stations,
            stones: castle.stones,
            company: castle.company,
            daylight: Some(castle.daylight),
            garrison: castle.garrison,
        }
    }

    /// One wall between two towers on level ground, for tests and for trying shots out.
    #[must_use]
    pub fn practice() -> Self {
        Self {
            name: "Practice wall".to_owned(),
            seed: None,
            difficulty: Difficulty::Normal,
            structure: Blueprint::practice_wall(),
            engines: vec![EngineSpec::Trebuchet(TrebuchetSpec::default())],
            gate_toughness: 1.0,
            stations: vec![Station {
                name: "south",
                foot: Vector(0.0, 0.0, 70.0),
                towards: 0.0,
                passage: 0,
            }],
            stones: 8,
            company: 6,
            daylight: None,
            garrison: GarrisonSpec::NONE,
        }
    }
}
