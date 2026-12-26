//! What the garrison mends: a timber propped behind the gate, a barricade in a gap. Both take
//! somebody's time at the place, and timber, of which there is only so much. A barricade is
//! timbers leaned together: it bars the way, and a stone or a ram goes through it.

use crate::field::Pose;
use crate::math::{Vector, turn, undone};

/// What one of the garrison is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Holding a post.
    Post,
    /// Dropping stones over the gate.
    Rocks,
    /// Holding a stretch of wall against those who come over it from a siege tower.
    Defend,
    /// Working the engine numbered so.
    Serve(usize),
    /// At the work numbered so.
    Mend(u32),
    /// Done with one thing and not yet sent to the next.
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mending {
    /// A timber against the doors.
    Prop,
    /// Timbers across a gap in a passage: `along` it, from `foot` to `top` over its foot.
    Barricade {
        passage: usize,
        along: f32,
        foot: f32,
        top: f32,
    },
}

/// Hands' seconds a prop and a barricade take.
const PROPPING: f32 = 15.0;
const BARRICADING: f32 = 20.0;

/// Something being mended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Work {
    pub number: u32,
    pub what: Mending,
    /// The middle of the place on the ground, and the yaw that looks at it from the ward.
    pub at: Vector,
    pub yaw: f32,
    pub done: f32,
    pub need: f32,
    /// Where the barricade will stand.
    place: Vector,
}

/// A barricade's half extents across the way and along it (metres).
pub const WIDE: f32 = 1.6;
pub const DEEP: f32 = 0.22;
/// What flies through it needs this much behind it (N·s).
const HOLDS: f32 = 1200.0;

impl Work {
    #[must_use]
    pub(crate) fn new(what: Mending, frame: (Vector, f32), half_depth: f32) -> Self {
        let (centre, yaw) = frame;
        let (along, back, need) = match what {
            Mending::Prop => (0.0, half_depth + 1.0, PROPPING),
            Mending::Barricade { along, .. } => (along, half_depth + 0.9, BARRICADING),
        };
        let to = |z: f32| centre + turn(yaw).rotate(Vector(along, 0.0, z));
        Self {
            number: 0,
            what,
            at: to(-back),
            yaw,
            done: 0.0,
            need,
            place: to(0.0),
        }
    }

    /// The middle of the passage's foot where a barricade will stand.
    #[must_use]
    pub fn place(&self) -> Vector {
        self.place
    }

    /// Where one of those who work on it stands.
    #[must_use]
    pub(crate) fn spot(&self, who: usize) -> Vector {
        #[allow(clippy::cast_precision_loss)]
        let aside = (who % 3) as f32 - 1.0;
        self.at + turn(self.yaw).rotate(Vector(aside * 0.85, 0.0, 0.0))
    }

    /// What it leaves standing.
    pub(crate) fn barricade(&self, tick: u64) -> Option<Barricade> {
        let Mending::Barricade {
            passage,
            along,
            foot,
            top,
        } = self.what
        else {
            return None;
        };
        Some(Barricade {
            number: self.number,
            passage,
            along,
            foot,
            top,
            pose: Pose {
                position: self.place + Vector(0.0, f32::midpoint(foot, top), 0.0),
                orientation: turn(self.yaw),
            },
            yaw: self.yaw,
            since: tick,
        })
    }
}

/// See the module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barricade {
    pub number: u32,
    pub passage: usize,
    pub along: f32,
    /// From and to which height over the passage's foot.
    pub foot: f32,
    pub top: f32,
    pub pose: Pose,
    pub yaw: f32,
    /// The tick it was finished in.
    pub since: u64,
}

impl Barricade {
    #[must_use]
    pub fn half(&self) -> Vector {
        Vector(WIDE, (self.top - self.foot) / 2.0, DEEP)
    }

    /// Whether something of `reach` with so much behind it (N·s) goes through it on its way.
    #[must_use]
    pub(crate) fn meets(&self, from: Vector, to: Vector, reach: f32, push: f32) -> bool {
        if push < HOLDS {
            return false;
        }
        let back = undone(self.pose.orientation);
        let [a, b] = [from, to].map(|at| back.rotate(at - self.pose.position));
        let half = self.half();
        let crosses = a.2.min(b.2) < half.2 + reach && a.2.max(b.2) > -half.2 - reach;
        let at = (a + b) * 0.5;
        crosses && at.0.abs() < half.0 + reach && at.1.abs() < half.1 + reach
    }
}
