//! Reads how far a wall is breached: the best stretch of it, wide enough for a storming party,
//! and how high the stones still stand in it.

use crate::field::{Field, Form, Role};
use crate::math::turned_extents;
use crate::structure::Passage;

/// A breach is this wide (metres)…
pub const WIDTH: f32 = 2.4;
/// …and its stones and rubble are no higher than this: men can climb over it.
pub const CLIMBABLE: f32 = 1.6;
/// The wall is read in columns this wide.
const COLUMN: f32 = 0.3;

/// The lowest [`WIDTH`]-wide stretch of a passage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breach {
    /// The middle of the stretch, along X from the passage's centre.
    pub along: f32,
    /// The highest stone in it, above the ground.
    pub height: f32,
}

impl Breach {
    #[must_use]
    pub fn is_open(self) -> bool {
        self.height <= CLIMBABLE
    }

    /// Reads `passage` on `field`.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn read(field: &Field, passage: &Passage) -> Self {
        let columns = (2.0 * passage.half_length / COLUMN) as usize;
        let mut heights = vec![0.0f32; columns];
        for (id, piece) in field.pieces() {
            let half = match (piece.role, piece.form) {
                (Role::Block | Role::Rubble, Form::Box(half)) => half,
                _ => continue,
            };
            let Some(pose) = field.pose(id) else { continue };
            let reach = turned_extents(half, pose.orientation);
            let at = pose.position - passage.centre;
            if at.2.abs() >= passage.half_depth + reach.2 {
                continue;
            }
            let top = at.1 + reach.1;
            // A joint's width of a neighbouring column does not count as standing in it.
            let from = (at.0 - reach.0 + passage.half_length + 0.05) / COLUMN;
            let to = (at.0 + reach.0 + passage.half_length - 0.05) / COLUMN;
            for (column, height) in heights.iter_mut().enumerate() {
                let start = column as f32;
                if start + 1.0 > from && start < to {
                    *height = height.max(top);
                }
            }
        }
        let wide = ((WIDTH / COLUMN).round() as usize).clamp(1, columns.max(1));
        let (at, height) = heights
            .windows(wide)
            .map(|stretch| stretch.iter().copied().fold(0.0, f32::max))
            .enumerate()
            .fold((0, f32::INFINITY), |best, (at, height)| {
                if height < best.1 { (at, height) } else { best }
            });
        Self {
            along: (at as f32 + wide as f32 / 2.0) * COLUMN - passage.half_length,
            height,
        }
    }
}
