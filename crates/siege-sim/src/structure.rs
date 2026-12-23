//! Structures as data: a [`Blueprint`] lists the blocks to stack, the passage a breach must open
//! and the standard behind it. Builders such as [`Blueprint::curtain_wall`] fill one in; a castle
//! generator only has to produce another.

use crate::material::Material;
use crate::math::Vector;

/// Blocks are this much narrower than their place in the bond on each side, so neighbours in a
/// course do not start pressed together.
const JOINT: f32 = 0.004;

/// One block at rest. Its orientation is a quarter turn at most, so `half` already says which way
/// it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub material: Material,
    /// Half extents in metres.
    pub half: Vector,
    /// The centre.
    pub position: Vector,
}

/// The stretch of a wall a storming party would go through. It runs along X, centred on
/// `centre` (at ground level).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub centre: Vector,
    /// Half the length of wall that counts, along X.
    pub half_length: f32,
    /// Half the depth, along Z, in which stones in the way count.
    pub half_depth: f32,
}

/// Everything that stands on the field before the first shot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blueprint {
    pub blocks: Vec<Block>,
    pub passage: Option<Passage>,
    /// Where the defenders' standard stands (its foot).
    pub standard: Option<Vector>,
}

/// A straight wall in English bond: a course of paired stretchers, then a course of headers that
/// tie both faces together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub material: Material,
    /// The middle of its foot.
    pub centre: Vector,
    /// Length in blocks (a block is `2 · unit` long).
    pub blocks: u16,
    pub courses: u16,
    /// A block is `2 · unit × unit × unit`; the wall is `2 · unit` thick.
    pub unit: f32,
    /// Merlons on top, one block long with a block between them.
    pub merlons: bool,
}

/// A square hollow tower: rings one unit thick, the corners tied by turning every other course.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    pub material: Material,
    /// The middle of its foot.
    pub centre: Vector,
    /// Blocks per side and course; the side is `2 · blocks + 1` units.
    pub blocks: u16,
    pub courses: u16,
    pub unit: f32,
    pub merlons: bool,
}

impl Blueprint {
    /// The first castle front: a curtain wall between two towers, the standard behind it.
    #[must_use]
    pub fn curtain_wall() -> Self {
        let unit = 0.6;
        let wall = Wall {
            material: Material::Ashlar,
            centre: Vector::ZERO,
            blocks: 12,
            courses: 8,
            unit,
            merlons: true,
        };
        let mut blueprint = Self::default();
        blueprint.wall(&wall);
        let half_length = f32::from(wall.blocks) * unit;
        for side in [-1.0, 1.0] {
            let blocks = 3;
            let half_side = (2.0 * f32::from(blocks) + 1.0) * unit / 2.0;
            blueprint.tower(&Tower {
                material: Material::Granite,
                centre: Vector(side * (half_length + half_side + 0.05), 0.0, 0.0),
                blocks,
                courses: 11,
                unit,
                merlons: true,
            });
        }
        blueprint.passage = Some(Passage {
            centre: wall.centre,
            half_length,
            half_depth: unit,
        });
        blueprint.standard = Some(Vector(-3.6, 0.0, -6.0));
        blueprint
    }

    /// Stacks a wall along X.
    pub fn wall(&mut self, wall: &Wall) {
        let unit = wall.unit;
        let length = f32::from(wall.blocks) * 2.0 * unit;
        for course in 0..wall.courses {
            let y = (f32::from(course) + 0.5) * unit;
            if course % 2 == 0 {
                for block in 0..wall.blocks {
                    let x = (f32::from(block) * 2.0 + 1.0) * unit - length / 2.0;
                    for side in [-0.5, 0.5] {
                        self.block(wall.material, wall.centre + Vector(x, y, side * unit), {
                            Vector(unit, unit / 2.0, unit / 2.0)
                        });
                    }
                }
            } else {
                for block in 0..wall.blocks * 2 {
                    let x = (f32::from(block) + 0.5) * unit - length / 2.0;
                    self.block(wall.material, wall.centre + Vector(x, y, 0.0), {
                        Vector(unit / 2.0, unit / 2.0, unit)
                    });
                }
            }
        }
        if wall.merlons {
            let y = (f32::from(wall.courses) + 0.5) * unit;
            for block in (0..wall.blocks).step_by(2) {
                let x = (f32::from(block) * 2.0 + 2.0) * unit - length / 2.0;
                // On the outer face, leaving a walk behind them.
                let place = wall.centre + Vector(x, y, unit / 2.0);
                self.block(wall.material, place, Vector(unit, unit / 2.0, unit / 2.0));
            }
        }
    }

    /// Stacks a tower.
    pub fn tower(&mut self, tower: &Tower) {
        let unit = tower.unit;
        let side = (2.0 * f32::from(tower.blocks) + 1.0) * unit;
        let middle = (side - unit) / 2.0;
        for course in 0..tower.courses + u16::from(tower.merlons) {
            let y = (f32::from(course) + 0.5) * unit;
            // The pinwheel turns the other way on every other course, so joints never line up.
            let turn = if course % 2 == 0 { 1.0 } else { -1.0 };
            let step = if course == tower.courses { 2 } else { 1 };
            for block in (0..tower.blocks).step_by(step) {
                let along = turn * ((f32::from(block) * 2.0 + 1.0) * unit - side / 2.0);
                let half = unit / 2.0;
                for (offset, extents) in [
                    (Vector(along, y, middle), Vector(unit, half, half)),
                    (Vector(-along, y, -middle), Vector(unit, half, half)),
                    (Vector(middle, y, -along), Vector(half, half, unit)),
                    (Vector(-middle, y, along), Vector(half, half, unit)),
                ] {
                    self.block(tower.material, tower.centre + offset, extents);
                }
            }
        }
    }

    /// Adds one block that fills `half` extents around `position`, less the joints beside it.
    fn block(&mut self, material: Material, position: Vector, half: Vector) {
        self.blocks.push(Block {
            material,
            half: Vector(half.0 - JOINT, half.1, half.2 - JOINT),
            position,
        });
    }

    /// The pairs of blocks that overlap by more than `tolerance` metres on every axis: a
    /// blueprint that has any starts by pushing itself apart.
    #[must_use]
    pub fn overlaps(&self, tolerance: f32) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        for (i, a) in self.blocks.iter().enumerate() {
            for (j, b) in self.blocks.iter().enumerate().skip(i + 1) {
                let depth = a.half + b.half - (a.position - b.position).abs();
                if depth.min_component() > tolerance {
                    pairs.push((i, j));
                }
            }
        }
        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curtain_walls_blocks_do_not_overlap() {
        let blueprint = Blueprint::curtain_wall();
        assert_eq!(blueprint.overlaps(0.001), []);
        assert!(blueprint.blocks.len() > 300, "{}", blueprint.blocks.len());
        for block in &blueprint.blocks {
            assert!(block.position.1 - block.half.1 > -1e-4, "{block:?}");
        }
    }

    #[test]
    fn overlapping_blocks_are_found() {
        let mut blueprint = Blueprint::default();
        let half = Vector(0.5, 0.5, 0.5);
        blueprint.block(Material::Ashlar, Vector::ZERO, half);
        blueprint.block(Material::Ashlar, Vector(0.6, 0.1, 0.0), half);
        assert_eq!(blueprint.overlaps(0.001), [(0, 1)]);
    }
}
