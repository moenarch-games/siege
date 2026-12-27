//! Siege's simulation: a field of rigid pieces, the siege engines that shoot at them, the
//! structures they stand in and the rules of a siege. It draws nothing and reads no input: a
//! client sends [`Command`]s, calls [`Siege::tick`] 60 times a second and draws
//! [`Field::pieces`].
//!
//! Units are metres, kilograms and seconds; Y is up. Heading 0 looks along −Z, and a positive
//! heading turns right as seen from above.

pub mod breach;
pub mod campaign;
pub mod castle;
pub mod crew;
pub mod engine;
pub mod field;
pub mod garrison;
pub mod gate;
pub mod gunner;
mod hash;
pub mod material;
pub mod math;
pub mod missile;
pub mod moat;
pub mod mound;
pub mod parts;
pub mod people;
pub mod posts;
pub mod scenario;
pub mod scout;
pub mod siege;
pub mod skill;
pub mod storm;
pub mod stretch;
pub mod structure;

pub use campaign::Campaign;
pub use castle::{Castle, Difficulty, Station, Strong, Style};
pub use crew::{Besiegers, Muster};
pub use engine::{Engine, EngineState, Loss, Ram, Setting, Timing, Tower};
pub use field::{Event, Field, Form, Piece, PieceId, Pose, Role};
pub use garrison::{Garrison, GarrisonSpec};
pub use gate::{Barrier, Blow, Gateway};
pub use material::Material;
pub use math::{Quaternion, Vector};
pub use parts::Part;
pub use people::{Doing, Health, People, Person, Side, Trade};
pub use scenario::{EngineSpec, Scenario};
pub use scout::{Asks, Costs, Ease, Means, Scout, WayIn};
pub use siege::{Banner, Command, Outcome, Shot, Siege, WonBy};
pub use skill::{Crew, Skill, Skills};
pub use storm::Storm;
pub use stretch::{Lands, Prospect, Stance, Stretch};
pub use structure::{Block, Blueprint, Corner, Passage, PassageKind, Place, Trim};

/// Simulation ticks per second.
pub const TICK_HZ: u16 = 60;

/// Seconds per tick.
pub const TICK: f32 = 1.0 / TICK_HZ as f32;
