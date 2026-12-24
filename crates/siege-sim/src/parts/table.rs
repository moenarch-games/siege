//! Every part, written by `scripts/gen-parts.py` from the kit's descriptor; see [`super`].

use super::{Class, PartBox, Spec};
use crate::material::Material;
use crate::math::Vector;

/// A kind of piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Stretcher,
    Header,
    Half,
    Loop,
    Merlon,
    Voussoir8,
    Voussoir10,
    Voussoir12,
    Arch,
    Door,
    DeckR8,
    DeckR10,
    DeckR12,
    DeckS2,
    DeckS3,
    DeckS4,
    DeckS5,
    RoofR8,
    RoofR10,
    RoofR12,
    RoofS2,
    RoofS3,
    RoofBay,
    Standard,
    Bar,
    Portcullis,
    RamFrame,
    RamBeam,
}

/// Kilograms per cubic metre.
pub const fn density(material: Material) -> f32 {
    match material {
        Material::Limestone => 2200.0,
        Material::Sandstone => 2000.0,
        Material::Brick => 1800.0,
        Material::Granite => 2600.0,
        Material::Timber => 750.0,
        Material::Tile => 900.0,
        Material::Slate => 1000.0,
    }
}

const fn solid(centre: [f32; 3], size: [f32; 3]) -> PartBox {
    PartBox {
        centre: Vector(centre[0], centre[1], centre[2]),
        half: Vector(size[0] / 2.0, size[1] / 2.0, size[2] / 2.0),
    }
}

impl Part {
    pub const ALL: [Self; 28] = [
        Self::Stretcher,
        Self::Header,
        Self::Half,
        Self::Loop,
        Self::Merlon,
        Self::Voussoir8,
        Self::Voussoir10,
        Self::Voussoir12,
        Self::Arch,
        Self::Door,
        Self::DeckR8,
        Self::DeckR10,
        Self::DeckR12,
        Self::DeckS2,
        Self::DeckS3,
        Self::DeckS4,
        Self::DeckS5,
        Self::RoofR8,
        Self::RoofR10,
        Self::RoofR12,
        Self::RoofS2,
        Self::RoofS3,
        Self::RoofBay,
        Self::Standard,
        Self::Bar,
        Self::Portcullis,
        Self::RamFrame,
        Self::RamBeam,
    ];

    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub const fn spec(self) -> Spec {
        match self {
            Self::Stretcher => Spec {
                name: "stretcher",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Header => Spec {
                name: "header",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [0.6, 0.6, 1.2])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Half => Spec {
                name: "half",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [0.6, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Loop => Spec {
                name: "loop",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Merlon => Spec {
                name: "merlon",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.9, 0.4])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Voussoir8 => Spec {
                name: "voussoir-8",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Voussoir10 => Spec {
                name: "voussoir-10",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Voussoir12 => Spec {
                name: "voussoir-12",
                class: Class::Stone,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.2, 0.6, 0.6])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Arch => Spec {
                name: "arch",
                class: Class::Stone,
                boxes: const {
                    &[
                        solid([-1.65, 0.6, 0.0], [0.9, 1.2, 0.6]),
                        solid([1.65, 0.6, 0.0], [0.9, 1.2, 0.6]),
                        solid([0.0, 0.9, 0.0], [2.4, 0.6, 0.6]),
                    ]
                },
                fill: 1.0,
                strength: 1.2,
            },
            Self::Door => Spec {
                name: "door",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [1.6, 3.3, 0.14])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::DeckR8 => Spec {
                name: "deck-r8",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [2.3, 0.18, 2.3])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckR10 => Spec {
                name: "deck-r10",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [2.8, 0.18, 2.8])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckR12 => Spec {
                name: "deck-r12",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [3.4, 0.18, 3.4])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckS2 => Spec {
                name: "deck-s2",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [2.1, 0.18, 2.1])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckS3 => Spec {
                name: "deck-s3",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [3.3, 0.18, 3.3])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckS4 => Spec {
                name: "deck-s4",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [4.5, 0.18, 4.5])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::DeckS5 => Spec {
                name: "deck-s5",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [5.7, 0.18, 5.7])] },
                fill: 1.0,
                strength: 0.3,
            },
            Self::RoofR8 => Spec {
                name: "roof-r8",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.5167, 0.0], [3.12, 1.033, 3.12]),
                        solid([0.0, 1.55, 0.0], [1.99, 1.033, 1.99]),
                        solid([0.0, 2.5833, 0.0], [0.86, 1.033, 0.86]),
                    ]
                },
                fill: 0.16,
                strength: 0.6,
            },
            Self::RoofR10 => Spec {
                name: "roof-r10",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.6167, 0.0], [3.73, 1.233, 3.73]),
                        solid([0.0, 1.85, 0.0], [2.38, 1.233, 2.38]),
                        solid([0.0, 3.0833, 0.0], [1.03, 1.233, 1.03]),
                    ]
                },
                fill: 0.16,
                strength: 0.6,
            },
            Self::RoofR12 => Spec {
                name: "roof-r12",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.7167, 0.0], [4.33, 1.433, 4.33]),
                        solid([0.0, 2.15, 0.0], [2.76, 1.433, 2.76]),
                        solid([0.0, 3.5833, 0.0], [1.19, 1.433, 1.19]),
                    ]
                },
                fill: 0.16,
                strength: 0.6,
            },
            Self::RoofS2 => Spec {
                name: "roof-s2",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.3667, 0.0], [2.79, 0.733, 2.79]),
                        solid([0.0, 1.1, 0.0], [1.78, 0.733, 1.78]),
                        solid([0.0, 1.8333, 0.0], [0.77, 0.733, 0.77]),
                    ]
                },
                fill: 0.16,
                strength: 0.6,
            },
            Self::RoofS3 => Spec {
                name: "roof-s3",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.5333, 0.0], [3.81, 1.066, 3.81]),
                        solid([0.0, 1.6, 0.0], [2.43, 1.066, 2.43]),
                        solid([0.0, 2.6667, 0.0], [1.05, 1.066, 1.05]),
                    ]
                },
                fill: 0.16,
                strength: 0.6,
            },
            Self::RoofBay => Spec {
                name: "roof-bay",
                class: Class::Roof,
                boxes: const {
                    &[
                        solid([0.0, 0.5, 0.0], [5.08, 1.0, 1.79]),
                        solid([0.0, 1.5, 0.0], [3.24, 1.0, 1.79]),
                        solid([0.0, 2.5, 0.0], [1.4, 1.0, 1.79]),
                    ]
                },
                fill: 0.22,
                strength: 0.6,
            },
            Self::Standard => Spec {
                name: "standard",
                class: Class::Timber,
                boxes: const {
                    &[
                        solid([0.0, 0.2, 0.0], [1.1, 0.4, 1.1]),
                        solid([0.0, 2.7, 0.0], [0.14, 4.6, 0.14]),
                    ]
                },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Bar => Spec {
                name: "bar",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [2.9, 0.22, 0.18])] },
                fill: 1.0,
                strength: 1.0,
            },
            Self::Portcullis => Spec {
                name: "portcullis",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [2.94, 2.36, 0.16])] },
                fill: 0.45,
                strength: 1.0,
            },
            Self::RamFrame => Spec {
                name: "ram-frame",
                class: Class::Timber,
                boxes: const {
                    &[
                        solid([-1.2, 0.35, 0.0], [0.3, 0.7, 5.4]),
                        solid([1.2, 0.35, 0.0], [0.3, 0.7, 5.4]),
                        solid([-1.2, 1.65, -2.25], [0.26, 1.9, 0.26]),
                        solid([-1.2, 1.65, 2.25], [0.26, 1.9, 0.26]),
                        solid([1.2, 1.65, -2.25], [0.26, 1.9, 0.26]),
                        solid([1.2, 1.65, 2.25], [0.26, 1.9, 0.26]),
                        solid([0.0, 2.75, 0.0], [3.0, 0.3, 5.6]),
                        solid([0.0, 3.1, 0.0], [1.9, 0.4, 5.6]),
                        solid([0.0, 3.5, 0.0], [0.8, 0.4, 5.6]),
                    ]
                },
                fill: 0.3,
                strength: 1.0,
            },
            Self::RamBeam => Spec {
                name: "ram-beam",
                class: Class::Timber,
                boxes: const { &[solid([0.0, 0.0, 0.0], [0.46, 0.46, 6.6])] },
                fill: 0.8,
                strength: 1.0,
            },
        }
    }
}
