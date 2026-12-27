//! People on the field, of both sides. Nobody costs a physics body while they stand, walk or
//! work: a person is a place, and what they stand on is looked at only when it moves
//! ([`crate::posts`]). One who loses the ground under them, or is thrown by a stone, becomes a
//! body and falls like anything else, until they lie.

use crate::TICK;
use crate::field::{Field, PieceId};
use crate::hash::Hasher;
use crate::math::{Vector, turn};

/// How tall a person is, and how tall when ducking (metres).
pub const TALL: f32 = 1.75;
pub const DUCKED: f32 = 0.95;
/// Half a person's width.
pub const WIDE: f32 = 0.28;
/// Metres a second.
pub const WALK: f32 = 1.5;
pub const RUN: f32 = 3.0;
/// At most so many people fall as bodies at once; others lie down where they would land.
const MOST_FALLING: usize = 24;
/// A fall of so many metres is walked away from, hurt.
const SHORT_FALL: f32 = 1.6;
/// Ticks one who was knocked down stays down, and the longest anyone falls.
const REELING: u64 = 300;
const LONGEST_FALL: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Garrison,
    Besiegers,
}

/// What a person is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trade {
    Archer,
    /// A man-at-arms: drops stones over the gate, mends and closes breaches.
    Guard,
    /// Works the engine on a tower.
    Gunner,
    /// Works a siege engine.
    Crew,
    /// Goes over the bridge of a siege tower first.
    Stormer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Health {
    Fit,
    /// Works at half the pace.
    Wounded,
    /// Out of the fight.
    Down,
}

/// What a person is doing, for the rules and for whoever draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Doing {
    Watch,
    Walk,
    Run,
    /// Going somewhere with a timber or a stone.
    Carry,
    /// A bow drawn.
    Draw,
    /// Just let go: of an arrow, or a stone over the wall.
    Loose,
    Duck,
    /// Hands at work: propping, closing a breach, loading.
    Work,
    /// At a windlass.
    Wind,
    /// Leaning into the ram.
    Push,
    /// Swinging the ram's beam.
    Heave,
    /// On the ladders of a siege tower.
    Climb,
    /// Over its bridge.
    Cross,
    /// Hand to hand.
    Fight,
    /// Knocked down, and getting up again.
    Reel,
    Fall,
    Lie,
    /// Given up.
    Yield,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Person {
    pub side: Side,
    pub trade: Trade,
    pub health: Health,
    /// Where their feet are.
    pub at: Vector,
    /// The yaw that turns +Z to where they look.
    pub facing: f32,
    pub doing: Doing,
    /// The tick they began it in.
    pub since: u64,
    /// The body they fall as.
    pub body: Option<PieceId>,
    /// The engines they knew in the morning and those they have worked, a bit for each by its number.
    pub knows: u8,
    pub worked: u8,
    /// How high they stood when they began to fall.
    from: f32,
}

impl Person {
    /// Whether they are up and can do something.
    #[must_use]
    pub fn is_able(&self) -> bool {
        self.health != Health::Down
            && !matches!(self.doing, Doing::Fall | Doing::Reel | Doing::Yield)
    }

    /// What their hands are worth beside a fit pair.
    #[must_use]
    pub fn hands(&self) -> f32 {
        match self.health {
            _ if !self.is_able() => 0.0,
            Health::Fit => 1.0,
            _ => 0.5,
        }
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        if matches!(self.doing, Doing::Duck | Doing::Reel) {
            DUCKED
        } else {
            TALL
        }
    }
}

/// Everybody on the field, by number; nobody is ever taken off the list.
#[derive(Clone, Debug, Default)]
pub struct People {
    all: Vec<Person>,
}

impl People {
    pub(crate) fn add(&mut self, side: Side, trade: Trade, at: Vector, facing: f32) -> usize {
        self.all.push(Person {
            side,
            trade,
            health: Health::Fit,
            at,
            facing,
            doing: Doing::Watch,
            since: 0,
            body: None,
            knows: 0,
            worked: 0,
            from: at.1,
        });
        self.all.len() - 1
    }

    #[must_use]
    pub fn all(&self) -> &[Person] {
        &self.all
    }

    pub(crate) fn get(&self, who: usize) -> &Person {
        &self.all[who]
    }

    pub(crate) fn get_mut(&mut self, who: usize) -> &mut Person {
        &mut self.all[who]
    }

    /// Has a person begin something, if they are not at it.
    pub(crate) fn begin(&mut self, who: usize, doing: Doing, tick: u64) {
        let person = &mut self.all[who];
        if person.doing != doing {
            (person.doing, person.since) = (doing, tick);
        }
    }

    /// Moves a person towards `to` at `pace` metres a second; whether they are there.
    pub(crate) fn step(&mut self, who: usize, to: Vector, pace: f32) -> bool {
        let person = &mut self.all[who];
        let off = to - person.at;
        let far = off.length();
        let by = pace
            * TICK
            * if person.health == Health::Wounded {
                0.6
            } else {
                1.0
            };
        if far <= by {
            person.at = to;
            return true;
        }
        person.at += off * (by / far);
        if off.0.abs() + off.2.abs() > 0.05 {
            person.facing = libm::atan2f(off.0, off.2);
        }
        false
    }

    /// An arrow or a splinter struck: one fit is wounded, one wounded is out.
    pub(crate) fn wound(&mut self, who: usize, tick: u64) {
        let person = &mut self.all[who];
        match person.health {
            Health::Fit => person.health = Health::Wounded,
            _ => self.fell(who, tick),
        }
    }

    /// Out of the fight where they stand.
    pub(crate) fn fell(&mut self, who: usize, tick: u64) {
        let person = &mut self.all[who];
        person.health = Health::Down;
        if person.body.is_none() {
            (person.doing, person.since) = (Doing::Lie, tick);
        }
    }

    /// Knocked off their feet, hurt, but still up there.
    pub(crate) fn knock(&mut self, who: usize, tick: u64) {
        self.wound(who, tick);
        if self.all[who].health != Health::Down {
            (self.all[who].doing, self.all[who].since) = (Doing::Reel, tick);
        }
    }

    /// Off their feet and through the air at `velocity`.
    pub(crate) fn throw(&mut self, field: &mut Field, who: usize, velocity: Vector, tick: u64) {
        let falling = self.all.iter().filter(|p| p.body.is_some()).count();
        let person = &mut self.all[who];
        if person.body.is_some() {
            return;
        }
        person.from = person.at.1;
        if person.health == Health::Down && person.doing == Doing::Lie && velocity.length() < 0.1 {
            // One who lies goes down with what they lie on.
            person.from += SHORT_FALL;
        }
        if falling >= MOST_FALLING {
            person.health = Health::Down;
            (person.doing, person.since) = (Doing::Lie, tick);
            return;
        }
        let middle = person.at + Vector(0.0, TALL / 2.0, 0.0);
        person.body = Some(field.person(middle, turn(person.facing), velocity));
        (person.doing, person.since) = (Doing::Fall, tick);
    }

    /// Follows those who fall until they lie, and has those who were knocked down get up.
    pub(crate) fn tick(&mut self, field: &mut Field, tick: u64) {
        for person in &mut self.all {
            if person.doing == Doing::Reel && tick > person.since + REELING {
                (person.doing, person.since) = (Doing::Watch, tick);
            }
            let Some(body) = person.body else {
                continue;
            };
            let pose = field.pose(body);
            let speed = field.velocity(body).map_or(0.0, Vector::length);
            let fallen = tick - person.since;
            if let Some(pose) = pose {
                // They lie along the way their head points.
                let up = pose.orientation.rotate(Vector::Y);
                if up.0.abs() + up.2.abs() > 0.1 {
                    person.facing = libm::atan2f(up.0, up.2);
                }
                person.at = pose.position - Vector(0.0, 0.16, 0.0);
            }
            if pose.is_some() && (fallen < 20 || speed > 0.4) && fallen < LONGEST_FALL {
                continue;
            }
            field.remove(body);
            person.body = None;
            person.since = tick;
            if person.from - person.at.1 > SHORT_FALL || person.health != Health::Fit {
                person.health = Health::Down;
                person.doing = Doing::Lie;
            } else {
                person.health = Health::Wounded;
                person.doing = Doing::Reel;
            }
        }
    }

    /// What flies through people throws them: stones, and what breaks off the castle.
    pub(crate) fn meet(&mut self, field: &mut Field, spare: Option<PieceId>, tick: u64) {
        /// What it takes to throw somebody, and to hurt them (N·s).
        const THROWS: f32 = 260.0;
        const HURTS: f32 = 50.0;
        let movers = std::mem::take(&mut field.movers);
        for mover in &movers {
            if Some(mover.id) == spare {
                continue;
            }
            let from = mover.at - mover.velocity * TICK;
            for who in 0..self.all.len() {
                let person = &self.all[who];
                if person.body.is_some() || person.doing == Doing::Lie {
                    continue;
                }
                let near = near_line(from, mover.at, person.at, person.height());
                if near > WIDE + mover.reach {
                    continue;
                }
                let push = mover.mass * mover.velocity.length();
                if push > THROWS {
                    // They take on what they can of its way.
                    let share = (mover.mass / (mover.mass + 80.0)).min(0.6);
                    let thrown = mover.velocity * share + Vector(0.0, 1.5, 0.0);
                    self.throw(field, who, thrown, tick);
                    self.all[who].health = Health::Down;
                } else if push > HURTS && self.all[who].doing != Doing::Reel {
                    self.knock(who, tick);
                }
            }
        }
        field.movers = movers;
    }

    /// The blow of a stone goes through the masonry into whoever stands on it.
    pub(crate) fn shake(&mut self, field: &mut Field, at: Vector, impulse: f32, tick: u64) {
        /// How far it reaches (metres), and what throws and what knocks down (N·s).
        const REACH: f32 = 3.6;
        const THROWS: f32 = 1400.0;
        const KNOCKS: f32 = 450.0;
        for who in 0..self.all.len() {
            let person = &self.all[who];
            if person.body.is_some() || matches!(person.doing, Doing::Lie | Doing::Reel) {
                continue;
            }
            let off = person.at - at;
            let far = off.length();
            // Whoever crouches holds on to something.
            let held = if person.doing == Doing::Duck {
                0.6
            } else {
                1.0
            };
            let felt = impulse * (1.0 - far / REACH) * held;
            if felt > THROWS {
                let away = Vector(off.0, 0.0, off.2).unit();
                let thrown = away * (1.5 + felt / 1500.0).min(5.0) + Vector(0.0, 2.2, 0.0);
                self.throw(field, who, thrown, tick);
            } else if felt > KNOCKS {
                self.knock(who, tick);
            }
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for person in &self.all {
            for real in [person.at.0, person.at.1, person.at.2, person.facing] {
                hasher.real(real);
            }
            hasher.word(person.health as u64 | (person.doing as u64) << 8 | person.since << 16);
        }
    }
}

/// How near the line from `a` to `b` comes to a person who stands at `foot`, `tall`.
pub(crate) fn near_line(a: Vector, b: Vector, foot: Vector, tall: f32) -> f32 {
    let along = b - a;
    let off = foot - a;
    let level = along.0 * along.0 + along.2 * along.2;
    // Nearest from above, then how far the person's height is from there.
    let share = if level > 1e-8 {
        ((off.0 * along.0 + off.2 * along.2) / level).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let at = a + along * share;
    let up = at.1 - at.1.clamp(foot.1, foot.1 + tall);
    Vector(at.0 - foot.0, up, at.2 - foot.2).length()
}

/// Something heavy on the move, as the last step left it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mover {
    pub id: PieceId,
    pub at: Vector,
    pub velocity: Vector,
    pub mass: f32,
    /// How far from its middle it reaches, about.
    pub reach: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_passes_a_person_as_near_as_it_does() {
        let foot = Vector(0.0, 2.0, 0.0);
        let near = |a, b| near_line(a, b, foot, TALL);
        let level = near(Vector(-3.0, 3.0, 0.5), Vector(3.0, 3.0, 0.5));
        assert!((level - 0.5).abs() < 1e-5, "{level}");
        let over = near(Vector(-3.0, 4.75, 0.0), Vector(3.0, 4.75, 0.0));
        assert!((over - 1.0).abs() < 1e-5, "{over}");
        let short = near(Vector(-3.0, 3.0, 0.0), Vector(-1.0, 3.0, 0.0));
        assert!((short - 1.0).abs() < 1e-5, "{short}");
    }

    #[test]
    fn a_second_wound_puts_out_of_the_fight() {
        let mut people = People::default();
        let who = people.add(Side::Garrison, Trade::Archer, Vector::ZERO, 0.0);
        people.wound(who, 1);
        assert!((people.get(who).hands() - 0.5).abs() < 1e-6);
        people.wound(who, 2);
        assert_eq!(people.get(who).health, Health::Down);
        assert!(!people.get(who).is_able());
    }
}
