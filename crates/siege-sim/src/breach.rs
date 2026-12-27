//! Reads how far a castle is breached: the best stretch of each passage, wide enough for a
//! storming party, and how high the stones they must climb still stand in it. Stones with room
//! to walk under them are no obstacle, so an open gate or a hole knocked through a wall counts.

use crate::field::{Field, Role};
use crate::material::Material;
use crate::math::{Vector, turn, turned_extents};
use crate::structure::Passage;

/// A breach is this wide (metres)…
pub const WIDTH: f32 = 2.4;
/// …and its stones and rubble are no higher than this: men can climb over it…
pub const CLIMBABLE: f32 = 1.9;
/// …with this much room over them.
pub const HEADROOM: f32 = 1.7;
/// The wall is read in columns this wide.
const COLUMN: f32 = 0.3;
/// What stands no further than this into a column does not bar it: a block that a blow has moved by
/// a hand's breadth does not close the gap beside it.
const ASIDE: f32 = 0.12;

/// The lowest [`WIDTH`]-wide stretch of a passage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breach {
    /// The passage it is in: an index into the blueprint's.
    pub passage: usize,
    /// The middle of the stretch, from the passage's centre along the wall.
    pub along: f32,
    /// The top of what bars the way there, above the wall's foot.
    pub height: f32,
    /// Where in the stretch that stands, along the wall from the passage's centre: in the middle of it
    /// where all of it is as high.
    pub bar: f32,
}

impl Breach {
    #[must_use]
    pub fn is_open(self) -> bool {
        self.height <= CLIMBABLE
    }
}

/// What stands in every passage, column by column.
#[derive(Clone, Debug)]
pub struct Reading {
    /// From and to which height, in each column of each passage.
    spans: Vec<Vec<Vec<(f32, f32)>>>,
    half_lengths: Vec<f32>,
}

impl Reading {
    /// Reads every passage on `field`.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn of(field: &Field, passages: &[Passage]) -> Self {
        let turns: Vec<_> = passages.iter().map(|p| turn(-p.yaw)).collect();
        let mut spans: Vec<Vec<Vec<(f32, f32)>>> = passages
            .iter()
            .map(|p| vec![Vec::new(); (2.0 * p.half_length / COLUMN).round().max(1.0) as usize])
            .collect();
        for (id, piece) in field.pieces() {
            // Splintered timber is dragged aside by the party that comes through.
            let bars = match piece.role {
                Role::Block => true,
                Role::Rubble => piece.material != Material::Timber,
                _ => false,
            };
            if !bars {
                continue;
            }
            for (pose, half) in field.boxes(id) {
                let extent = half.length();
                for ((passage, &back), columns) in passages.iter().zip(&turns).zip(&mut spans) {
                    let off = pose.position - passage.centre;
                    let near = passage.half_length + passage.half_depth + extent;
                    if off.0.abs() > near || off.2.abs() > near {
                        continue;
                    }
                    let at = back.rotate(off);
                    let reach = turned_extents(half, crate::math::compose(back, pose.orientation));
                    if at.2.abs() >= passage.half_depth + reach.2 {
                        continue;
                    }
                    let from = (at.0 - reach.0 + passage.half_length + ASIDE) / COLUMN;
                    let to = (at.0 + reach.0 + passage.half_length - ASIDE) / COLUMN;
                    for (column, spans) in columns.iter_mut().enumerate() {
                        let start = column as f32;
                        if start + 1.0 > from && start < to {
                            spans.push((at.1 - reach.1, at.1 + reach.1));
                        }
                    }
                }
            }
        }
        Self {
            spans,
            half_lengths: passages.iter().map(|p| p.half_length).collect(),
        }
    }

    /// The columns of a passage that a stretch of `half` width around `along` is in.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn columns(&self, passage: usize, along: f32, half: f32) -> std::ops::Range<usize> {
        let count = self.spans[passage].len();
        let at = |x: f32| ((x + self.half_lengths[passage]) / COLUMN).round().max(0.0) as usize;
        at(along - half).min(count)..at(along + half).min(count)
    }

    /// How high one climbs in a [`WIDTH`]-wide stretch around `along`.
    #[must_use]
    pub fn height(&self, passage: usize, along: f32) -> f32 {
        let columns = self.columns(passage, along, WIDTH / 2.0);
        let heights = self.spans[passage][columns].iter();
        heights
            .map(|spans| climb(&mut spans.clone()))
            .fold(0.0, f32::max)
    }

    /// Puts something across a passage, from and to a height.
    pub fn bar(&mut self, passage: usize, along: f32, half: f32, span: (f32, f32)) {
        let columns = self.columns(passage, along, half);
        for spans in &mut self.spans[passage][columns] {
            spans.push(span);
        }
    }

    /// The lowest stretch of each passage.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn breaches(mut self) -> Vec<Breach> {
        self.spans
            .iter_mut()
            .zip(&self.half_lengths)
            .enumerate()
            .map(|(index, (columns, half_length))| {
                let heights: Vec<f32> = columns.iter_mut().map(climb).collect();
                let wide = ((WIDTH / COLUMN).round() as usize).clamp(1, heights.len());
                let (at, height) = heights
                    .windows(wide)
                    .map(|stretch| stretch.iter().copied().fold(0.0, f32::max))
                    .enumerate()
                    .fold((0, f32::INFINITY), |best, (at, height)| {
                        if height < best.1 { (at, height) } else { best }
                    });
                let place = |column: f32| column * COLUMN - half_length;
                let bars = (at..at + wide).filter(|&column| heights[column] > height - 0.1);
                let (count, sum) = bars.fold((0.0, 0.0), |(count, sum), at| {
                    (count + 1.0, sum + at as f32)
                });
                Breach {
                    passage: index,
                    along: place(at as f32 + wide as f32 / 2.0),
                    height,
                    bar: place(sum / count + 0.5),
                }
            })
            .collect()
    }
}

impl Breach {
    /// The middle of the stretch on the field, at the wall's foot.
    #[must_use]
    pub fn position(self, passages: &[Passage]) -> Vector {
        let passage = &passages[self.passage];
        passage.centre + turn(passage.yaw).rotate(Vector(self.along, 0.0, 0.0))
    }
}

/// How high one climbs through a column of stones: over whatever leaves no room to pass under.
fn climb(spans: &mut Vec<(f32, f32)>) -> f32 {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut top = 0.0f32;
    for &(from, to) in &*spans {
        if from < top + HEADROOM {
            top = top.max(to);
        }
    }
    top
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hangs_high_enough_is_walked_under() {
        assert_eq!(climb(&mut vec![]), 0.0);
        assert_eq!(climb(&mut vec![(2.4, 4.0), (0.0, 0.5)]), 0.5);
        assert_eq!(climb(&mut vec![(1.6, 4.0), (0.0, 0.5)]), 4.0);
    }
}
