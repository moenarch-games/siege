//! What a crew learns by bringing the company in with its engine. Every step takes away one of the
//! things that make a castle strong against that engine, and [`crate::scout`] says so.

use crate::scout::WayIn;

/// How well a crew knows its engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skill {
    #[default]
    Green,
    /// It has taken a castle.
    Seasoned,
    /// It has taken another.
    Veteran,
}

impl Skill {
    pub const ALL: [Self; 3] = [Self::Green, Self::Seasoned, Self::Veteran];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Seasoned => "seasoned",
            Self::Veteran => "veteran",
        }
    }

    /// The step after this one.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Green => Self::Seasoned,
            Self::Seasoned | Self::Veteran => Self::Veteran,
        }
    }

    /// What a crew that has come so far can do at the engine of a way in, beside what it could before.
    #[must_use]
    pub fn gives(self, way: WayIn) -> Option<&'static str> {
        Some(match (self, way) {
            (Self::Green, _) => return None,
            (Self::Seasoned, WayIn::Wall) => "throws stones of 450 kg",
            (Self::Veteran, WayIn::Wall) => "throws stones of 600 kg",
            (Self::Seasoned, WayIn::Gate) => "hangs screens around the ram",
            (Self::Veteran, WayIn::Gate) => "brings planks over the water",
            (Self::Seasoned, WayIn::Over) => "builds a longer bridge, for slopes",
            (Self::Veteran, WayIn::Over) => "brings planks over the water",
        })
    }
}

/// The skill of the crew for each [`WayIn`], in their order.
pub type Skills = [Skill; 3];

/// How many of those who know an engine it takes for the others to work it as they do: half a band of the
/// trebuchet's and the ram's, and of a tower's those who push it.
pub const ENOUGH: [u16; 3] = [3, 4, 6];

/// Those of a company who know the engine of a way in. What they know goes with them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crew {
    pub skill: Skill,
    /// How many of them are fit, and those among the hurt, by the castles they miss.
    pub fit: u16,
    pub hurt: [u16; 2],
}
