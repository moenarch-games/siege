//! The pieces castles are built from: how large each is and what it is made of. The boxes are the
//! collision proxies of the kit's pieces of the same name, so what collides and what is drawn
//! come from one table.

mod table;

use crate::math::Vector;
pub use table::{Part, density};

/// A solid box of a part, in the part's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartBox {
    pub centre: Vector,
    /// Half extents.
    pub half: Vector,
}

/// What a part is made of, as far as the builder may choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// Any of the stones, by the castle.
    Stone,
    Timber,
    /// A roof's covering on its rafters, by the castle.
    Roof,
}

/// A part's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    /// The kit's name for it.
    pub name: &'static str,
    pub class: Class,
    /// Its solid boxes. One box is centred on the part's origin; several stand on it.
    pub boxes: &'static [PartBox],
    /// How much of the boxes is solid: a roof is mostly air.
    pub fill: f32,
    /// Its strength beside a plain block of the same stuff and volume.
    pub strength: f32,
}

impl Part {
    /// The half extents of a part that is one box.
    #[must_use]
    pub fn single(self) -> Option<Vector> {
        match self.spec().boxes {
            [only] => Some(only.half),
            _ => None,
        }
    }

    /// The solid volume in cubic metres.
    #[must_use]
    pub fn volume(self) -> f32 {
        let spec = self.spec();
        spec.fill * spec.boxes.iter().map(|b| volume(b.half)).sum::<f32>()
    }
}

/// The volume of a box of `half` extents.
#[must_use]
pub fn volume(half: Vector) -> f32 {
    8.0 * half.0 * half.1 * half.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_have_names_of_their_own_and_solid_boxes() {
        let mut names: Vec<_> = Part::ALL.iter().map(|part| part.spec().name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Part::ALL.len());
        for part in Part::ALL {
            assert!(part.volume() > 0.01, "{part:?}");
            for a in part.spec().boxes {
                assert!(a.half.min_component() > 0.05, "{part:?}");
                assert!(
                    part.single().is_some() || a.centre.1 - a.half.1 > -1e-4,
                    "{part:?} reaches under its foot"
                );
            }
            assert_eq!(
                part.single().is_some(),
                part.spec().boxes[0].centre == Vector::ZERO
            );
        }
    }
}
