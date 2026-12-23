//! What pieces are made of: how heavy, how rough and how hard to break.

/// The stuff of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// Dressed limestone: the face of a curtain wall.
    Ashlar,
    /// A darker, harder stone: towers and boulders.
    Granite,
    /// Seasoned oak: engines and poles.
    Timber,
}

/// A material's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Properties {
    /// Kilograms per cubic metre.
    pub density: f32,
    pub friction: f32,
    pub restitution: f32,
    /// The impact impulse (N·s) that breaks a cubic metre of it, `None` for a material that
    /// does not break.
    pub toughness: Option<f32>,
}

impl Material {
    #[must_use]
    pub const fn properties(self) -> Properties {
        match self {
            Self::Ashlar => Properties {
                density: 2200.0,
                friction: 0.5,
                restitution: 0.0,
                toughness: Some(4500.0),
            },
            Self::Granite => Properties {
                density: 2600.0,
                friction: 0.6,
                restitution: 0.05,
                toughness: Some(12_000.0),
            },
            Self::Timber => Properties {
                density: 750.0,
                friction: 0.5,
                restitution: 0.0,
                toughness: None,
            },
        }
    }
}
