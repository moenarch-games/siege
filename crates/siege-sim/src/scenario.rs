//! A siege to play, as data: what stands on the field, the engines, where they may stand and how
//! much they have to spend.

use crate::castle::{Castle, Difficulty, Station};
use crate::engine::{RamSpec, Route, TowerSpec, TrebuchetSpec};
use crate::garrison::GarrisonSpec;
use crate::math::Vector;
use crate::skill::{Skill, Skills};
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
    /// How much harder than elsewhere a blow has to be to crack its masonry: 1, or more where the blocks are
    /// cramped with iron.
    pub cramps: f32,
    /// Where the trebuchet may stand; it starts at the first.
    pub stations: Vec<Station>,
    pub stones: u16,
    /// How many besiegers there are, for all engines together.
    pub company: u16,
    /// How well the crews of the engines know them, by the way in they are for.
    pub skills: Skills,
    /// How many of the company know each of them.
    pub crews: [u16; 3],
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
        Self::before(Castle::generate(seed, difficulty))
    }

    /// The same before any castle.
    #[must_use]
    pub fn before(castle: Castle) -> Self {
        let ram = castle.structure.gate.as_ref().map(|gate| {
            EngineSpec::Ram(RamSpec {
                route: Route {
                    to: gate.frame,
                    camp: CAMP,
                    mound: castle.structure.mound.clone(),
                },
                skill: Skill::Green,
            })
        });
        let stretches = stretches(&castle.structure);
        let tower = (!stretches.is_empty()).then_some(EngineSpec::Tower(TowerSpec {
            stretches,
            skill: Skill::Green,
        }));
        let trebuchet = EngineSpec::Trebuchet(TrebuchetSpec::default());
        Self {
            name: castle.name,
            seed: Some(castle.seed),
            difficulty: castle.difficulty,
            structure: castle.structure,
            engines: std::iter::once(trebuchet).chain(ram).chain(tower).collect(),
            gate_toughness: castle.gate_toughness,
            cramps: 1.0,
            stations: castle.stations,
            stones: castle.stones,
            company: castle.company,
            skills: Skills::default(),
            crews: [0; 3],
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
            cramps: 1.0,
            stations: vec![Station {
                name: "south",
                foot: Vector(0.0, 0.0, 70.0),
                towards: 0.0,
                passage: 0,
            }],
            stones: 8,
            company: 6,
            skills: Skills::default(),
            crews: [0; 3],
            daylight: None,
            garrison: GarrisonSpec::NONE,
        }
    }
}
