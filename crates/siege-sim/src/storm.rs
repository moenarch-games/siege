//! Over the wall: what happens once a siege tower's bridge is down. The party goes over it one
//! after the other, onto whatever walk is left, and meets whoever is there. Nobody commands them:
//! what the player decides is where the bridge comes down, when, with how many, and who is still
//! up there by then.
//!
//! Two who meet press each other. Whoever is pressed by two gives way twice as fast, whoever is
//! hurt or stands on a bridge presses less, and one who has given way is hurt, and out of the fight
//! the second time. There are no dice in it: numbers and footing decide, and the wall itself, which
//! throws everybody whose walk goes.

use std::collections::BTreeMap;

use crate::TICK;
use crate::crew::Besiegers;
use crate::engine::Tower;
use crate::engine::tower::{FALLS, RISES};
use crate::field::{BRIDGE, Event, Field};
use crate::garrison::Garrison;
use crate::hash::{Hasher, unit};
use crate::math::{Vector, turn};
use crate::people::{Doing, People, Person, Side, Trade};
use crate::stretch::{Lands, PARAPET, Stretch};
use crate::structure::Frame;

/// So many have to stand on a stretch to hold it.
pub const HOLDERS: usize = 3;
/// The least time a stretch has to be held, even when nobody is left to take it back (seconds).
const LEAST: f32 = 2.0;
/// How far two reach who fight (metres).
pub const REACH: f32 = 1.5;
/// Seconds one fit fighter needs to break another's guard, and how fast it is up again (1/s).
const BREAKS: f32 = 5.0;
const RECOVERS: f32 = 0.08;
/// The guard of whoever goes over in mail: it bears one blow more.
const IN_MAIL: f32 = 2.0;
/// What a press is worth on the end of a bridge, and just after the jump down from it.
const ON_THE_BRIDGE: f32 = 0.75;
/// Ticks between two on the bridge, how far from its middle they run, and how fast (m/s).
const APART: u64 = 24;
const LANE: f32 = 0.55;
const PACE: f32 = 2.6;
/// Ticks until a bridge that has come down lies still.
const SWINGS: u16 = 90;
const ON_THE_WALL: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// So far along the bridge (metres).
    Bridge(f32),
    Wall,
}

#[derive(Clone, Copy, Debug)]
struct Stormer {
    who: usize,
    at: At,
    /// Which side of the bridge they take, -1 or 1: two run over it abreast.
    lane: f32,
}

/// See the module.
#[derive(Clone, Debug, Default)]
pub struct Storm {
    over: Vec<Stormer>,
    /// What is left of everybody's guard who has fought, 1 to 0.
    guard: BTreeMap<usize, f32>,
    sent: u64,
    /// How long the stretch has been held (seconds).
    held: f32,
    /// How the bridge lies, once it is down, and the ticks since then.
    lands: Option<Lands>,
    down: u16,
}

/// The bridge from its hinge to its end, on top.
fn planks(field: &Field, half: Vector) -> Option<(Vector, Vector)> {
    let pose = field.pose(BRIDGE)?;
    // Upright it looks at the wall with its underside.
    let top = pose.orientation.rotate(Vector::Y) * half.1;
    let along = pose.orientation.rotate(Vector::Z) * half.2;
    Some((pose.position - along + top, pose.position + along + top))
}

/// A point in the stretch's frame: along it, over its walk, and out from its middle.
fn local(stretch: &Stretch, at: Vector) -> Vector {
    let Frame { origin, yaw } = stretch.route.to;
    let off = turn(-yaw).rotate(at - origin);
    Vector(off.0, off.1 - stretch.walk, off.2)
}

fn on_the_field(stretch: &Stretch, local: Vector) -> Vector {
    let up = Vector(0.0, stretch.walk, 0.0);
    stretch.route.to.at(local + up)
}

/// What a trade is worth hand to hand.
fn skill(person: &Person, who: usize) -> f32 {
    let trade = match person.trade {
        Trade::Stormer => 1.1,
        Trade::Guard => 1.0,
        Trade::Crew => 0.7,
        Trade::Archer | Trade::Gunner => 0.5,
    };
    // Some are better at it than others.
    trade * person.hands() * (0.85 + 0.3 * unit(who as u64, 0xf1))
}

impl Storm {
    /// Who has gone over, or is on the bridge.
    pub fn over(&self) -> impl Iterator<Item = usize> {
        self.over.iter().map(|one| one.who)
    }

    /// How many hold on to the wall.
    #[must_use]
    pub fn on_the_wall(&self, people: &People) -> usize {
        let there = self.over.iter().filter(|one| one.at == At::Wall);
        there.filter(|one| people.get(one.who).is_able()).count()
    }

    /// How long the stretch has been held, and for how long it has to be (seconds).
    #[must_use]
    pub fn hold(&self, garrison: &Garrison, people: &People) -> (f32, f32) {
        let needed = garrison.holds(people).max(LEAST);
        (self.held.min(needed), needed)
    }

    /// How the bridge lies; none until it is down.
    #[must_use]
    pub fn lands(&self) -> Option<Lands> {
        self.lands
    }

    /// Whether nobody is over there any more.
    #[must_use]
    pub fn is_over(&self, people: &People) -> bool {
        self.over
            .iter()
            .all(|one| people.get(one.who).health == crate::Health::Down)
    }

    /// Reads whether one can run over the bridge as it lies.
    fn read(field: &Field, garrison: &Garrison, tower: &Tower) -> Option<Lands> {
        let stretch = tower.stretch();
        let (hinge, tip) = planks(field, tower.plank())?;
        if field.velocity(BRIDGE).is_some_and(|v| v.length() > 0.6) {
            return None;
        }
        let rise = (tip - hinge).unit().1;
        let end = local(stretch, tip);
        let walk = nearest(garrison, stretch, end);
        Some(if walk.is_none_or(|(_, far)| far > 1.3) {
            Lands::NoWalk
        } else if rise > RISES {
            Lands::TooLow
        } else if end.2 > PARAPET[1] + 0.1 || end.1 < -0.35 {
            if rise < -FALLS {
                Lands::TooHigh
            } else {
                Lands::Short
            }
        } else if rise < -FALLS {
            Lands::TooHigh
        } else {
            Lands::Well
        })
    }

    /// Everything on the bridge and on the stretch it leads to in a tick.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn tick(
        &mut self,
        field: &mut Field,
        people: &mut People,
        garrison: &Garrison,
        besiegers: &mut Besiegers,
        (number, tower): (usize, &Tower),
        tick: u64,
    ) {
        let stretch = tower.stretch();
        let down = tower.state() == crate::EngineState::Bridged;
        self.down = if down { self.down.saturating_add(1) } else { 0 };
        if !down && self.over.is_empty() {
            self.lands = None;
            return;
        }
        if down && (self.lands.is_none() || tick.is_multiple_of(10)) {
            // One that lies badly may still be swinging.
            if let Some(lands) = Self::read(field, garrison, tower)
                && (lands == Lands::Well || self.down > SWINGS)
            {
                self.lands = Some(lands);
            }
        } else if !down {
            self.lands = None;
        }
        let bridge = planks(field, tower.plank()).filter(|_| down);
        let passable = self.lands == Some(Lands::Well);
        if let Some((hinge, _)) = bridge
            && passable
            && tick >= self.sent + APART
            && let Some(who) = besiegers.send_over(people, number, hinge - Vector(0.0, 0.1, 0.0))
        {
            self.sent = tick;
            self.over.push(Stormer {
                who,
                at: At::Bridge(0.0),
                lane: if self.over.len().is_multiple_of(2) {
                    -LANE
                } else {
                    LANE
                },
            });
        }
        self.cross(
            field,
            people,
            (garrison, stretch),
            bridge.filter(|_| passable),
            tick,
        );
        self.spread(field, people, garrison, stretch, tick);
        self.fight(field, people, garrison, tower, tick);
        let foes = foes(people, garrison, stretch).count();
        if self.on_the_wall(people) >= HOLDERS && foes == 0 {
            self.held += TICK;
        } else {
            self.held = 0.0;
        }
    }

    /// Those on the bridge run on, each behind the one before, and jump down on the walk.
    fn cross(
        &mut self,
        field: &mut Field,
        people: &mut People,
        (garrison, stretch): (&Garrison, &Stretch),
        bridge: Option<(Vector, Vector)>,
        tick: u64,
    ) {
        let mut before = [f32::INFINITY; 2];
        for index in 0..self.over.len() {
            let Stormer { who, at, lane } = self.over[index];
            let before = &mut before[usize::from(lane > 0.0)];
            let At::Bridge(along) = at else {
                continue;
            };
            if !people.get(who).is_able() {
                continue;
            }
            let Some((hinge, tip)) = bridge else {
                // It is gone from under them.
                let velocity = field.velocity(BRIDGE).unwrap_or(Vector::ZERO);
                people.throw(field, who, velocity * 0.6, tick);
                continue;
            };
            let aside = turn(stretch.route.to.yaw).rotate(Vector::X) * lane;
            let (hinge, tip) = (hinge + aside, tip + aside);
            let way = tip - hinge;
            let long = way.length();
            let steep = 1.0 - 0.7 * (way.1 / long).abs();
            // Over the battlements: there they get off.
            let (from, to) = (local(stretch, hinge).2, local(stretch, tip).2);
            let off = ((from + 0.15) / (from - to).max(0.01)).min(1.0) * long;
            let mut next = along + PACE * steep * people.get(who).hands().max(0.6) * TICK;
            next = next.min(*before - 0.8).max(along);
            let end = hinge + way * (off / long);
            let landing = local(stretch, end);
            let blocked = foes(people, garrison, stretch)
                .any(|(_, at)| libm::hypotf(at.0 - landing.0, at.2 - landing.2) < 1.0);
            if blocked {
                next = next.min((off - 0.5).max(along));
            }
            *before = next;
            let person = people.get_mut(who);
            person.facing = stretch.route.to.yaw + std::f32::consts::PI;
            if next >= off {
                person.at = on_the_field(stretch, Vector(landing.0, 0.0, -0.15));
                self.over[index].at = At::Wall;
            } else {
                person.at = hinge + way * (next / long);
                self.over[index].at = At::Bridge(next);
                if person.doing != Doing::Fight {
                    people.begin(who, Doing::Cross, tick);
                }
            }
        }
    }

    /// Those on the wall go for the nearest of the garrison there, or spread out to hold it.
    fn spread(
        &self,
        field: &mut Field,
        people: &mut People,
        garrison: &Garrison,
        stretch: &Stretch,
        tick: u64,
    ) {
        let there: Vec<usize> = (self.over.iter())
            .filter(|one| one.at == At::Wall)
            .map(|one| one.who)
            .collect();
        let middle = there
            .iter()
            .map(|&who| local(stretch, people.get(who).at).0)
            .fold(0.0, |sum, x| sum + x);
        #[allow(clippy::cast_precision_loss)]
        let middle = middle / there.len().max(1) as f32;
        for (index, &who) in there.iter().enumerate() {
            let person = people.get(who);
            if person.body.is_some() || person.doing == Doing::Lie {
                continue;
            }
            let at = local(stretch, person.at);
            // What they stand on.
            if nearest(garrison, stretch, at).is_none_or(|(_, far)| far > 1.0) {
                let out = turn(stretch.route.to.yaw).rotate(Vector::Z) * 0.4;
                people.throw(field, who, out, tick);
                continue;
            }
            if !person.is_able() {
                continue;
            }
            let foe = foes(people, garrison, stretch)
                .map(|(_, foe)| foe)
                .min_by(|a, b| (a.0 - at.0).abs().total_cmp(&(b.0 - at.0).abs()));
            #[allow(clippy::cast_precision_loss)]
            let lane = if index % 2 == 0 { -0.02 } else { -0.42 };
            let to = match foe {
                Some(foe) => {
                    let side = if at.0 >= foe.0 { 1.0 } else { -1.0 };
                    #[allow(clippy::cast_precision_loss)]
                    let behind = 0.35 * (index % 3) as f32;
                    foe.0 + side * (0.9 + behind)
                }
                None => {
                    #[allow(clippy::cast_precision_loss)]
                    let place = index as f32 - (there.len() - 1) as f32 / 2.0;
                    middle * 0.5 + place * 1.1
                }
            };
            let room = stretch.half_length - 0.5;
            let to = Vector(to.clamp(-room, room), 0.0, lane);
            // Nobody walks out over a gap.
            let ahead = at + (to - at) * (0.6 / (to - at).length().max(0.6));
            if nearest(garrison, stretch, ahead).is_none_or(|(_, far)| far > 0.95) {
                people.begin(who, Doing::Watch, tick);
                continue;
            }
            if people.step(who, on_the_field(stretch, to), ON_THE_WALL) {
                if foe.is_none() {
                    // They look inwards, over the ward.
                    people.get_mut(who).facing = stretch.route.to.yaw + std::f32::consts::PI;
                    people.begin(who, Doing::Watch, tick);
                }
            } else if people.get(who).doing != Doing::Fight {
                people.begin(who, Doing::Run, tick);
            }
        }
    }

    /// Everybody presses the nearest foe in reach.
    fn fight(
        &mut self,
        field: &mut Field,
        people: &mut People,
        garrison: &Garrison,
        tower: &Tower,
        tick: u64,
    ) {
        let stretch = tower.stretch();
        let ours: Vec<(usize, Vector, bool)> = (self.over.iter())
            .filter(|one| people.get(one.who).is_able())
            .map(|one| {
                let at = local(stretch, people.get(one.who).at);
                (one.who, at, one.at != At::Wall)
            })
            .collect();
        let theirs: Vec<(usize, Vector, bool)> = foes(people, garrison, stretch)
            .map(|(who, at)| (who, at, false))
            .collect();
        let mut pressed: BTreeMap<usize, f32> = BTreeMap::new();
        for (these, those) in [(&ours, &theirs), (&theirs, &ours)] {
            for &(who, at, bridge) in these {
                let far =
                    |foe: &(usize, Vector, bool)| libm::hypotf(foe.1.0 - at.0, foe.1.2 - at.2);
                let near = (those.iter()).min_by(|a, b| far(a).total_cmp(&far(b)));
                let Some(foe) = near.filter(|foe| far(foe) < REACH) else {
                    if people.get(who).doing == Doing::Fight {
                        people.begin(who, Doing::Watch, tick);
                    }
                    continue;
                };
                let footing = if bridge { ON_THE_BRIDGE } else { 1.0 };
                let press = skill(people.get(who), who) * footing * TICK / BREAKS;
                *pressed.entry(foe.0).or_default() += press;
                let towards = people.get(foe.0).at - people.get(who).at;
                people.get_mut(who).facing = libm::atan2f(towards.0, towards.2);
                people.begin(who, Doing::Fight, tick);
            }
        }
        for (&who, guard) in &mut self.guard {
            if !pressed.contains_key(&who) {
                *guard = (*guard + RECOVERS * TICK).min(guard.max(1.0));
            }
        }
        for (who, press) in pressed {
            let mail = tower.has_mail() && people.get(who).side == Side::Besiegers;
            let fresh = if mail { IN_MAIL } else { 1.0 };
            let guard = self.guard.entry(who).or_insert(fresh);
            *guard -= press;
            if *guard > 0.0 {
                continue;
            }
            *guard = 0.7;
            people.wound(who, tick);
            let at = people.get(who).at;
            let garrison = people.get(who).side == Side::Garrison;
            field.report(Event::Hurt { at, garrison });
            let on_the_bridge = ours.iter().any(|one| one.0 == who && one.2);
            if on_the_bridge && people.get(who).health == crate::Health::Down {
                // Off the side of it.
                let aside = turn(stretch.route.to.yaw).rotate(Vector::X);
                let side = if who % 2 == 0 { 1.6 } else { -1.6 };
                people.throw(field, who, aside * side, tick);
            }
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(self.sent);
        hasher.real(self.held);
        hasher.word(u64::from(self.down));
        for one in &self.over {
            hasher.word(one.who as u64);
            hasher.real(match one.at {
                At::Bridge(along) => along,
                At::Wall => -1.0,
            });
        }
        for (&who, &guard) in &self.guard {
            hasher.word(who as u64);
            hasher.real(guard);
        }
    }
}

/// The post of the stretch's walk that still stands nearest to a place on it, and how far along
/// the wall that is.
fn nearest(garrison: &Garrison, stretch: &Stretch, at: Vector) -> Option<(usize, f32)> {
    let posts = garrison.posts();
    posts
        .stands()
        .filter(|&post| {
            let node = posts.nodes()[post];
            node.section == Some(stretch.section) && !node.lost
        })
        .map(|post| {
            let far = (local(stretch, posts.nodes()[post].at).0 - at.0).abs();
            (post, far)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Those of the garrison on the stretch who can still fight, and where.
fn foes<'a>(
    people: &'a People,
    garrison: &'a Garrison,
    stretch: &'a Stretch,
) -> impl Iterator<Item = (usize, Vector)> + 'a {
    let soldiers = garrison.soldiers().iter();
    soldiers.filter_map(move |soldier| {
        let person = people.get(soldier.who);
        let at = local(stretch, person.at);
        let there = person.is_able()
            && at.0.abs() < stretch.half_length + 0.3
            && at.1.abs() < 0.8
            && at.2.abs() < 1.2;
        there.then_some((soldier.who, at))
    })
}
