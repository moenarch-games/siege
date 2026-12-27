//! The way an engine comes up to a castle: straight at something, from out in the field, and what
//! lies in it.

use crate::field::{Field, PieceId, Pose, Role};
use crate::math::{Vector, undone};
use crate::mound::Mound;
use crate::parts::Part;
use crate::structure::Frame;

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// What it leads to: the middle of a gate's sill or of a wall's foot, its outer side towards +Z.
    pub to: Frame,
    /// How far out the engine is made ready (metres from there).
    pub camp: f32,
    /// What it has to climb.
    pub mound: Option<Mound>,
}

/// Ticks it takes to clear one piece out of the way, and more for every tonne of it.
const CLEARING_TICKS: u16 = 40;
const CLEARING_TONNE: f32 = 60.0;

impl Route {
    /// The ground `far` before the end and `aside` to the right of it, as seen from the castle.
    #[must_use]
    pub fn ground(&self, aside: f32, far: f32) -> Vector {
        let at = self.to.at(Vector(aside, 0.0, far));
        Vector(at.0, self.height(at), at.2)
    }

    /// The ground's height under a point.
    #[must_use]
    pub fn height(&self, at: Vector) -> f32 {
        let mound = self.mound.as_ref();
        mound.map_or(0.0, |mound| mound.height_at(at.0, at.2))
    }

    /// How two wheels `axles` before and behind the middle stand on it: the middle between them,
    /// and how far the engine's front is raised (radians).
    #[must_use]
    pub fn rest(&self, aside: f32, far: f32, axles: f32) -> (Vector, f32) {
        let front = self.ground(aside, far - axles);
        let rear = self.ground(aside, far + axles);
        let climb = libm::atan2f(front.1 - rear.1, 2.0 * axles);
        ((front + rear) * 0.5, climb)
    }

    /// The steepest of the way from the camp to `near`, for wheels `axles` before and behind the
    /// middle (radians).
    #[must_use]
    pub fn steepest(&self, aside: f32, near: f32, axles: f32) -> f32 {
        let mut steepest = 0.0f32;
        let mut far = near;
        while far < self.camp {
            steepest = steepest.max(self.rest(aside, far, axles).1);
            far += 0.5;
        }
        steepest
    }

    /// Drags the piece `id` off beside an engine that is `far` out, the `count`th so far; the
    /// ticks that takes.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn clear(&self, field: &mut Field, id: PieceId, far: f32, count: u16) -> u16 {
        let mass = field.weight(id);
        let side = if count.is_multiple_of(2) { 1.0 } else { -1.0 };
        let row = f32::from(count % 7);
        let ground = self.ground(side * (4.0 + 0.2 * row), far + 1.0 + 1.1 * row);
        field.carry(id, ground + Vector(0.0, 0.7, 0.0));
        CLEARING_TICKS + (CLEARING_TONNE * (mass / 1000.0).min(4.0)) as u16
    }
}

/// Something loose that lies before the wheels of an engine at `frame`, half as wide and as long
/// as `half` says.
pub(super) fn in_the_way(
    field: &Field,
    frame: Pose,
    half: (f32, f32),
    back: bool,
) -> Option<PieceId> {
    let to_local = undone(frame.orientation);
    field
        .pieces()
        .filter(|(_, piece)| {
            matches!(
                piece.role,
                Role::Rubble | Role::Boulder | Role::Dropped | Role::Block | Role::Wreck
            ) && !piece.is_fixed()
                && piece.part != Some(Part::Door)
        })
        .map(|(id, _)| id)
        .find(|&id| {
            field.pose(id).is_some_and(|pose| {
                let at = to_local.rotate(pose.position - frame.position);
                let ahead = if back { -at.2 } else { at.2 };
                at.0.abs() < half.0 && at.1 < 2.0 && (half.1 - 0.6..half.1 + 0.7).contains(&ahead)
            })
        })
}
