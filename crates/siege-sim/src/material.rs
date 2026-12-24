//! What pieces are made of: how heavy, how rough and how hard to break.

/// The stuff of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// Dressed limestone.
    Limestone,
    /// Softer and lighter than limestone.
    Sandstone,
    /// Brickwork in lime mortar, a block at a time: the lightest wall and the easiest to break.
    Brick,
    /// The hardest and heaviest stone; also the boulders.
    Granite,
    /// Seasoned oak: engines, doors, floors and poles.
    Timber,
    /// Roof tiles and slates, on their rafters.
    Tile,
    Slate,
}

/// A material's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Properties {
    /// Kilograms per cubic metre.
    pub density: f32,
    pub friction: f32,
    pub restitution: f32,
    /// The impact impulse (N·s) that breaks a cubic metre of it.
    pub toughness: f32,
}

impl Material {
    pub const ALL: [Self; 7] = [
        Self::Limestone,
        Self::Sandstone,
        Self::Brick,
        Self::Granite,
        Self::Timber,
        Self::Tile,
        Self::Slate,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Limestone => "limestone",
            Self::Sandstone => "sandstone",
            Self::Brick => "brick",
            Self::Granite => "granite",
            Self::Timber => "timber",
            Self::Tile => "tile",
            Self::Slate => "slate",
        }
    }

    #[must_use]
    pub const fn properties(self) -> Properties {
        let (density, friction, restitution, toughness) = match self {
            Self::Limestone => (2200.0, 0.5, 0.0, 4500.0),
            Self::Sandstone => (2000.0, 0.55, 0.0, 3600.0),
            Self::Brick => (1800.0, 0.6, 0.0, 2800.0),
            Self::Granite => (2600.0, 0.6, 0.05, 7500.0),
            Self::Timber => (750.0, 0.5, 0.0, 8000.0),
            Self::Tile => (900.0, 0.6, 0.0, 6000.0),
            Self::Slate => (1000.0, 0.5, 0.0, 6000.0),
        };
        Properties {
            density,
            friction,
            restitution,
            toughness,
        }
    }
}
