//! Arrows and bolts: points that fly under gravity, too many and too light for physics bodies.
//! What stops them is geometry: covers (mantlets, a ram's roof, a tower's boards), people and the
//! ground. Nothing decides whether one hits but where it flies and who stands there.

use std::collections::VecDeque;

use crate::TICK;
use crate::field::Pose;
use crate::hash::Hasher;
use crate::math::{Vector, turned_extents, undone};
use crate::people::{DUCKED, People, Side, WIDE, near_line};

const GRAVITY: f32 = 9.81;
/// So many spent ones are remembered, to be drawn where they stuck.
const REMEMBERED: usize = 240;
/// An arrow that flies longer is gone (ticks).
const LONGEST: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Arrow,
    /// From the engine on a tower: it goes through people and breaks what it hits.
    Bolt,
    /// An arrow with burning tow behind its head.
    Fire,
    /// A pot of burning pitch, thrown by hand.
    Pot,
}

impl Kind {
    /// Whether it sets timber alight, and how much of it (a tower burns down at 1).
    #[must_use]
    pub const fn heat(self) -> f32 {
        match self {
            Self::Arrow | Self::Bolt => 0.0,
            Self::Fire => 0.055,
            Self::Pot => 0.16,
        }
    }

    /// How fast it leaves (m/s).
    #[must_use]
    pub const fn speed(self) -> f32 {
        match self {
            Self::Arrow => 42.0,
            Self::Bolt => 58.0,
            // The tow is heavy.
            Self::Fire => 38.0,
            Self::Pot => 11.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missile {
    pub kind: Kind,
    pub from: Side,
    pub at: Vector,
    pub velocity: Vector,
    /// The tick it was let go in, or came down in.
    pub since: u64,
}

/// A solid box that stops arrows.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub pose: Pose,
    pub half: Vector,
    /// Whose it is, for a bolt that breaks it: a number its owner gives.
    pub tag: usize,
}

/// What a missile came to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Struck {
    Person(usize),
    /// A cover, by its tag.
    Cover(usize),
    Ground,
}

/// See the module.
#[derive(Clone, Debug, Default)]
pub struct Missiles {
    flying: Vec<Missile>,
    spent: VecDeque<Missile>,
}

impl Missiles {
    pub(crate) fn add(&mut self, missile: Missile) {
        self.flying.push(missile);
    }

    #[must_use]
    pub fn flying(&self) -> &[Missile] {
        &self.flying
    }

    /// Those that stuck in something, oldest first.
    pub fn spent(&self) -> impl Iterator<Item = &Missile> {
        self.spent.iter()
    }

    /// Moves all on by a tick; what they struck, with where and how fast they were.
    pub(crate) fn tick(
        &mut self,
        people: &People,
        covers: &[Cover],
        ground: impl Fn(Vector) -> f32,
        tick: u64,
    ) -> Vec<(Missile, Struck)> {
        let mut struck = Vec::new();
        self.flying.retain_mut(|missile| {
            let from = missile.at;
            missile.at += missile.velocity * TICK;
            missile.velocity += Vector(0.0, -GRAVITY * TICK, 0.0);
            let to = missile.at;
            // The nearest of what is in its way this tick.
            let cover = covers
                .iter()
                .filter_map(|cover| Some((enters(from, to, cover)?, cover.tag)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let reach = cover.map_or(1.0, |(share, _)| share);
            let end = from + (to - from) * reach;
            let mut met = None;
            for (who, person) in people.all().iter().enumerate() {
                if person.side == missile.from || person.body.is_some() || !person.is_able() {
                    continue;
                }
                let level = (person.at.0 - to.0).abs() + (person.at.2 - to.2).abs();
                if level > 3.0 {
                    continue;
                }
                let near = near_line(from, end, person.at, person.height().max(DUCKED));
                if near < WIDE {
                    let far = (person.at - from).length();
                    if met.is_none_or(|(_, known)| far < known) {
                        met = Some((who, far));
                    }
                }
            }
            let what = match (met, cover) {
                (Some((who, _)), _) => Struck::Person(who),
                (None, Some((_, tag))) => Struck::Cover(tag),
                _ if to.1 <= ground(to) => Struck::Ground,
                _ => return tick < missile.since + LONGEST,
            };
            let mut there = *missile;
            (there.at, there.since) = (end, tick);
            struck.push((there, what));
            let goes_on = missile.kind == Kind::Bolt && matches!(what, Struck::Person(_));
            if goes_on {
                missile.velocity = missile.velocity * 0.75;
            }
            goes_on
        });
        for (missile, what) in &struck {
            if !matches!(what, Struck::Person(_)) {
                self.spent.push_back(*missile);
            }
        }
        while self.spent.len() > REMEMBERED {
            self.spent.pop_front();
        }
        struck
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(self.flying.len() as u64);
        for missile in &self.flying {
            for Vector(x, y, z) in [missile.at, missile.velocity] {
                hasher.real(x);
                hasher.real(y);
                hasher.real(z);
            }
        }
    }
}

/// The way to throw something at `speed` from `from` so that it comes down on `to` by the
/// flatter of its two paths; none if it is out of reach.
#[must_use]
pub fn lay(from: Vector, to: Vector, speed: f32) -> Option<Vector> {
    let off = to - from;
    let far = libm::hypotf(off.0, off.2);
    if far < 0.5 {
        return Some(Vector(0.0, -speed, 0.0));
    }
    let square = speed * speed;
    let under = square * square - GRAVITY * (GRAVITY * far * far + 2.0 * off.1 * square);
    if under < 0.0 {
        return None;
    }
    let slope = (square - under.sqrt()) / (GRAVITY * far);
    let level = speed / (1.0 + slope * slope).sqrt();
    Some(Vector(
        off.0 / far * level,
        slope * level,
        off.2 / far * level,
    ))
}

/// Where on the way from `a` to `b` (0 to 1) it enters a cover.
fn enters(a: Vector, b: Vector, cover: &Cover) -> Option<f32> {
    let middle = (a + b) * 0.5 - cover.pose.position;
    let extent = turned_extents(cover.half, cover.pose.orientation);
    let room = extent + (b - a).abs() * 0.5;
    if middle.0.abs() > room.0 || middle.1.abs() > room.1 || middle.2.abs() > room.2 {
        return None;
    }
    let back = undone(cover.pose.orientation);
    let [a, b] = [a, b].map(|at| back.rotate(at - cover.pose.position));
    let way = b - a;
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for axis in 0..3 {
        let (at, along, half) = (a.at(axis), way.at(axis), cover.half.at(axis));
        if along.abs() < 1e-9 {
            if at.abs() > half {
                return None;
            }
            continue;
        }
        let (one, other) = ((-half - at) / along, (half - at) / along);
        enter = enter.max(one.min(other));
        leave = leave.min(one.max(other));
    }
    (enter <= leave).then_some(enter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Quaternion;
    use crate::people::Trade;

    fn shoot(people: &People, covers: &[Cover], to: Vector) -> (Vector, Struck) {
        let from = Vector(0.0, 8.0, 0.0);
        let mut missiles = Missiles::default();
        missiles.add(Missile {
            kind: Kind::Arrow,
            from: Side::Garrison,
            at: from,
            velocity: lay(from, to, Kind::Arrow.speed()).expect("in reach"),
            since: 0,
        });
        for tick in 0..600 {
            let struck = missiles.tick(people, covers, |_| 0.0, tick);
            if let Some((missile, what)) = struck.first() {
                return (missile.at, *what);
            }
        }
        panic!("it never comes down");
    }

    #[test]
    fn an_arrow_comes_down_where_it_was_laid_unless_something_is_in_its_way() {
        let mut people = People::default();
        let far = Vector(40.0, 0.0, 30.0);
        let (at, what) = shoot(&people, &[], far);
        assert_eq!(what, Struck::Ground);
        assert!((at - far).length() < 1.5, "{at:?}");
        people.add(Side::Besiegers, Trade::Crew, far, 0.0);
        assert_eq!(shoot(&people, &[], far).1, Struck::Person(0));
        let cover = Cover {
            pose: Pose {
                position: Vector(39.0, 0.9, 29.25),
                orientation: Quaternion::IDENTITY,
            },
            half: Vector(1.0, 0.9, 1.0),
            tag: 7,
        };
        assert_eq!(shoot(&people, &[cover], far).1, Struck::Cover(7));
        assert_eq!(lay(Vector::ZERO, Vector(900.0, 0.0, 0.0), 42.0), None);
    }
}
