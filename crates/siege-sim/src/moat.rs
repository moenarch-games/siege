//! Water before some sides of a castle on level ground. It lies flush with the field, so stones fall
//! into it and stay, and only what has wheels is stopped by it: a ram or a siege tower has to have a
//! causeway laid across, wide enough for itself, before it goes on. Its people do that with whatever
//! they can throw in, under the bows of the walls; masonry that lies there already does part of it.

use crate::TICK;
use crate::field::{Event, Field, PieceId, Role};
use crate::hash::Hasher;
use crate::material::Material;
use crate::math::{Vector, turn};
use crate::structure::Frame;

/// How far before the middle of the wall it begins, and ends (metres).
pub const NEAR: f32 = 2.8;
pub const FAR: f32 = 6.6;
/// How near its edge an engine is pushed, before its wheels (metres).
pub const MARGIN: f32 = 0.9;
/// Half the width of a causeway.
pub const LANE: f32 = 2.2;
/// Seconds it takes a full band to lay one that bears a ram, and one that bears a siege tower, and how
/// many kilograms of stone spare all of it.
pub const LAYING: f32 = 45.0;
pub const LAYING_FIRM: f32 = 120.0;
/// The same where planks are brought.
pub const PLANKS: f32 = 8.0;
pub const FULL: f32 = 16_000.0;

/// Which sides of a ward have water before them.
#[derive(Clone, Debug, PartialEq)]
pub struct Moat {
    /// The ward's corners, counter-clockwise from above, on the middle line of its walls.
    pub outline: Vec<Vector>,
    /// Whether there is water before the side that begins at each corner.
    pub sides: Vec<bool>,
}

impl Moat {
    /// How far out of the ward a place is, and the side it is before.
    fn before(&self, at: Vector) -> Option<(f32, usize)> {
        let count = self.outline.len();
        let sides = (0..count).map(|index| {
            let along = (self.outline[(index + 1) % count] - self.outline[index]).unit();
            let out = Vector(-along.2, 0.0, along.0);
            ((at - self.outline[index]).dot(out), index)
        });
        sides.max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// How far within the water a place is (metres), below 0 outside of it.
    #[must_use]
    pub fn within(&self, at: Vector) -> f32 {
        match self.before(at) {
            Some((out, side)) if self.sides[side] => (out - NEAR).min(FAR - out),
            _ => -1.0,
        }
    }

    /// Whether there is water before the wall or gate whose middle is at `at`.
    #[must_use]
    pub fn guards(&self, at: Vector) -> bool {
        self.before(at).is_some_and(|(_, side)| self.sides[side])
    }
}

/// A way across the water, laid or being laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Causeway {
    /// The foot of the wall or gate it leads to.
    pub to: Frame,
    /// How much of it is laid by hand, 0 to 1.
    pub laid: f32,
    pub done: bool,
}

/// What lies in the water where a causeway goes: its stones, and how much of it that is, 0 to 1.
fn stones(field: &Field, to: Frame) -> (Vec<PieceId>, f32) {
    let back = turn(-to.yaw);
    let mut mass = 0.0;
    let there = field.pieces().filter(|(id, piece)| {
        let loose = matches!(
            piece.role,
            Role::Rubble | Role::Boulder | Role::Dropped | Role::Block
        ) && !piece.is_fixed();
        let Some(pose) = field.pose(*id).filter(|_| loose) else {
            return false;
        };
        let at = back.rotate(pose.position - to.origin);
        let there = at.0.abs() < LANE && (NEAR..FAR).contains(&at.2) && at.1 < 1.4;
        if there && piece.material != Material::Timber {
            mass += field.weight(*id);
        }
        there
    });
    let there = there.map(|(id, _)| id).collect();
    (there, (mass / FULL).min(1.0))
}

/// Every causeway of a siege.
#[derive(Clone, Debug, Default)]
pub struct Causeways {
    all: Vec<Causeway>,
}

impl Causeways {
    #[must_use]
    pub fn all(&self) -> &[Causeway] {
        &self.all
    }

    fn find(&self, to: Frame) -> Option<usize> {
        let same = |one: &Causeway| (one.to.origin - to.origin).length() < 0.5;
        self.all.iter().position(same)
    }

    /// Whether an engine can roll across to `to`.
    #[must_use]
    pub fn is_laid(&self, to: Frame) -> bool {
        self.find(to).is_some_and(|index| self.all[index].done)
    }

    /// How much of the way across to `to` is there, by hand and by the stones in the water, 0 to 1.
    #[must_use]
    pub fn share(&self, field: &Field, to: Frame) -> f32 {
        match self.find(to).map(|index| self.all[index]) {
            Some(one) if one.done => 1.0,
            Some(one) => (one.laid + stones(field, to).1).min(1.0),
            None => stones(field, to).1,
        }
    }

    /// The people of an engine lay on for a tick, so much of a way a second. What lies in the water
    /// goes under when it is done.
    pub(crate) fn lay(&mut self, field: &mut Field, to: Frame, pace: f32, tick: u64) {
        let index = self.find(to).unwrap_or(self.all.len());
        if index == self.all.len() {
            self.all.push(Causeway {
                to,
                laid: 0.0,
                done: false,
            });
        }
        let one = &mut self.all[index];
        one.laid += pace * TICK;
        // What lies there is looked at now and then.
        if !tick.is_multiple_of(10) {
            return;
        }
        let (there, share) = stones(field, to);
        if one.laid + share >= 1.0 {
            one.done = true;
            for id in there {
                field.remove(id);
            }
            let at = to.at(Vector(0.0, 0.0, (NEAR + FAR) / 2.0));
            field.report(Event::Mended { at });
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for one in &self.all {
            hasher.real(one.laid);
            hasher.word(u64::from(one.done));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_lies_before_its_sides_and_nowhere_else() {
        let moat = Moat {
            outline: vec![
                Vector(-10.0, 0.0, 8.0),
                Vector(10.0, 0.0, 8.0),
                Vector(10.0, 0.0, -8.0),
                Vector(-10.0, 0.0, -8.0),
            ],
            sides: vec![true, false, true, false],
        };
        assert!(moat.within(Vector(0.0, 0.0, 8.0 + 4.5)) > 1.0);
        assert!(moat.within(Vector(0.0, 0.0, -12.0)) > 0.9);
        assert!(moat.within(Vector(14.5, 0.0, 0.0)) < 0.0, "a dry side");
        assert!(moat.within(Vector::ZERO) < 0.0, "the ward");
        assert!(moat.within(Vector(0.0, 0.0, 30.0)) < 0.0, "the field");
        assert!(moat.guards(Vector(3.0, 0.0, 8.0)));
        assert!(!moat.guards(Vector(10.0, 0.0, 1.0)));
    }
}
