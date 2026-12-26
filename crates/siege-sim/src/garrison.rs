//! The people who hold the castle: archers, men-at-arms and the crews of the engines on its
//! towers. They stand on the [`Posts`] of the walls, and they do what [`Order`]s say. Who gives the
//! orders is another matter: here it is [`mind`], which knows only what can be seen from the walls
//! ([`Sight`]). Somebody else could, like a player who defends.
//!
//! What they do to the besiegers goes through the field: arrows and bolts fly ([`Missiles`]), stones
//! dropped over the gate are bodies. What happens to them comes from it: they fall with the wall
//! under them, and what a stone hits or shakes it throws.

pub mod mind;
pub mod thrower;
pub mod works;

use std::collections::VecDeque;

use crate::breach::Breach;
use crate::castle::Difficulty;
use crate::field::{Event, Field, PieceId};
use crate::hash::{Hasher, unit};
use crate::math::{Vector, turn};
use crate::missile::{Kind, Missile, Missiles, lay};
use crate::people::{Doing, Health, People, Person, RUN, Side, Trade, WALK};
use crate::posts::{Kind as Place, Posts};
use crate::structure::{Blueprint, Footing, Frame, Passage};
use crate::{TICK, TICK_HZ};
use mind::Order;
use thrower::{Shot, Thrower};
use works::{Barricade, Task, Work};

/// Who and what a castle is held with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GarrisonSpec {
    pub archers: u16,
    pub guards: u16,
    /// Engines on its towers, each with three to work it.
    pub throwers: u16,
    /// How far an archer shoots (metres).
    pub reach: f32,
    /// How far off an arrow may go (degrees), and how long an archer takes for one (seconds).
    pub spread: f32,
    pub rest: f32,
    /// Timber to mend with: one for a prop behind the gate, one for a barricade.
    pub timber: u16,
    /// How fast they mend, beside an ordinary garrison.
    pub mending: f32,
    /// Stones to drop on whoever is at the gate.
    pub rocks: u16,
    /// Fire to set a siege tower alight with: one for an arrow, three for a pot of pitch.
    pub pitch: u16,
    /// How long they hold an open way in while they have men-at-arms (seconds).
    pub hold: f32,
    /// They give up when their spirit falls to this ([`Garrison::spirit`]) and somebody can get in.
    pub breaks: f32,
}

impl GarrisonSpec {
    /// Nobody.
    pub const NONE: Self = Self {
        archers: 0,
        guards: 0,
        throwers: 0,
        reach: 0.0,
        spread: 0.0,
        rest: 1.0,
        timber: 0,
        mending: 1.0,
        rocks: 0,
        pitch: 0,
        hold: 0.0,
        breaks: 0.0,
    };

    /// The garrison of a castle with so many places to stand.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub fn of(difficulty: Difficulty, stands: usize) -> Self {
        let size = (stands as f32 / 75.0).clamp(0.8, 1.05);
        let some = |count: f32| (count * size).round() as u16;
        match difficulty {
            Difficulty::Easy => Self {
                archers: some(8.0),
                guards: some(4.0),
                throwers: 0,
                reach: 64.0,
                spread: 5.0,
                rest: 9.0,
                timber: 2,
                mending: 0.7,
                rocks: 6,
                pitch: 10,
                hold: 5.0,
                breaks: 0.52,
            },
            Difficulty::Normal => Self {
                archers: some(13.0),
                guards: some(6.0),
                throwers: 1,
                reach: 72.0,
                spread: 4.0,
                rest: 8.0,
                timber: 4,
                mending: 1.0,
                rocks: 14,
                pitch: 26,
                hold: 8.0,
                breaks: 0.46,
            },
            Difficulty::Hard => Self {
                archers: some(16.0),
                guards: some(8.0),
                throwers: 2,
                reach: 76.0,
                spread: 3.4,
                rest: 7.0,
                timber: 6,
                mending: 1.25,
                rocks: 22,
                pitch: 40,
                hold: 9.0,
                breaks: 0.42,
            },
        }
    }

    #[must_use]
    pub fn is_none(&self) -> bool {
        self.archers + self.guards + self.throwers == 0
    }
}

/// What can be seen from the walls: all that the garrison acts on.
#[derive(Clone, Copy, Debug)]
pub struct Sight<'a> {
    pub tick: u64,
    /// Where the trebuchet stands.
    pub engine: Vector,
    /// Where the ram is, how far from the gate, and whether it has left its camp.
    pub ram: Option<(Vector, f32, bool)>,
    pub tower: Option<TowerSeen>,
    /// Besiegers on the wall or at the end of a bridge to it.
    pub over: &'a [Vector],
    /// A stone in the air: where it is and how it flies.
    pub stone: Option<(Vector, Vector)>,
    pub passages: &'a [Passage],
    pub breaches: &'a [Breach],
    /// How high each passage was whole.
    pub whole: &'a [f32],
    pub gate: Option<GateSeen>,
}

/// A siege tower that has left its camp. Where it is bound for is not said: that shows in where it
/// stands and which way it looks.
#[derive(Clone, Copy, Debug)]
pub struct TowerSeen {
    /// The middle of its foot, and the way it looks (level, of length 1).
    pub at: Vector,
    pub ahead: Vector,
    /// How fast it comes.
    pub velocity: Vector,
    pub height: f32,
    /// Its bridge is coming down or lies on the wall.
    pub bridged: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct GateSeen {
    pub frame: Frame,
    /// The blueprint's section over it.
    pub section: usize,
    pub closed: bool,
    /// How worn its doors are, 0 to 1, and how many timbers prop them.
    pub worn: f32,
    pub props: u8,
}

/// One of the garrison.
#[derive(Clone, Debug)]
pub struct Soldier {
    pub who: usize,
    pub trade: Trade,
    /// The node they hold or go to.
    pub post: usize,
    /// The node they were at last, and those still to come.
    last: usize,
    way: VecDeque<usize>,
    pub task: Task,
    /// Ticks until the next arrow or stone.
    ready: u16,
    /// Ticks until they look out again.
    ducks: u16,
    shots: u32,
}

impl Soldier {
    fn is_there(&self) -> bool {
        self.way.is_empty()
    }
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Garrison {
    spec: GarrisonSpec,
    posts: Posts,
    soldiers: Vec<Soldier>,
    throwers: Vec<Thrower>,
    works: Vec<Work>,
    barricades: Vec<Barricade>,
    /// The numbers barricades and works are told apart by.
    built: u32,
    timber: u16,
    rocks: u16,
    pitch: u16,
    dropped: VecDeque<PieceId>,
    gate_open: bool,
    /// Somebody could get in: a gap or the gate is open, or strangers are on a wall.
    pressed: bool,
    yielded: bool,
}

/// How often they look around and decide (ticks).
const DECIDING: u64 = 30;
/// Stones that lie before the gate at once.
const MOST_DROPPED: usize = 12;
/// What a stone they drop weighs (kg), how long it is in the air and how long the next one
/// takes (seconds).
const ROCK: f32 = 75.0;
const ROCK_FALLS: f32 = 0.75;
const NEXT_ROCK: f32 = 6.0;
/// What a lost engine and an open gate take from their spirit.
const ENGINE_LOST: f32 = 0.12;
const GATE_LOST: f32 = 0.15;
/// The spirit at which they give up even behind whole walls.
const FORLORN: f32 = 0.15;

impl Garrison {
    pub(crate) fn new(
        people: &mut People,
        structure: &Blueprint,
        blocks: &[PieceId],
        spec: GarrisonSpec,
    ) -> Self {
        let posts = Posts::new(structure, blocks);
        let mut garrison = Self {
            spec,
            posts,
            soldiers: Vec::new(),
            throwers: Vec::new(),
            works: Vec::new(),
            barricades: Vec::new(),
            built: 0,
            timber: spec.timber,
            rocks: spec.rocks,
            pitch: spec.pitch,
            dropped: VecDeque::new(),
            gate_open: false,
            pressed: false,
            yielded: false,
        };
        if spec.is_none() {
            return garrison;
        }
        for site in thrower::sites(structure, usize::from(spec.throwers)) {
            let number = garrison.throwers.len();
            let stands = garrison.posts.stands();
            let nodes = garrison.posts.nodes();
            let around = stands.filter(|&i| nodes[i].section == Some(site.section));
            let around: Vec<usize> = around.collect();
            let every = (around.len() / 3).max(1);
            for &post in around.iter().step_by(every).take(3) {
                garrison.muster(people, Trade::Gunner, post, Task::Serve(number));
            }
            garrison.throwers.push(site);
        }
        // Men-at-arms near the gate, archers all around.
        let gate = structure.gate.map_or(Vector::Z * 20.0, |g| g.frame.origin);
        let mut free = garrison.free_posts();
        free.sort_by(|&a, &b| {
            let far = |i: usize| (garrison.posts.nodes()[i].at - gate).length();
            far(a).total_cmp(&far(b))
        });
        let walks = free.iter().copied().filter(|&i| {
            let node = garrison.posts.nodes()[i];
            node.kind == Place::Post(Footing::Walk)
        });
        let guards: Vec<usize> = walks.take(usize::from(spec.guards)).collect();
        for post in guards {
            garrison.muster(people, Trade::Guard, post, Task::Post);
        }
        let free = garrison.free_posts();
        let archers = usize::from(spec.archers).min(free.len());
        for index in 0..archers {
            let post = free[index * free.len() / archers.max(1)];
            garrison.muster(people, Trade::Archer, post, Task::Post);
        }
        garrison
    }

    fn muster(&mut self, people: &mut People, trade: Trade, post: usize, task: Task) {
        let node = self.posts.nodes()[post];
        let who = people.add(Side::Garrison, trade, node.at, node.yaw);
        // Nobody begins on the same beat.
        let ready = 60.0 * self.spec.rest * unit(who as u64, 77);
        self.soldiers.push(Soldier {
            who,
            trade,
            post,
            last: post,
            way: VecDeque::new(),
            task,
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            ready: ready as u16,
            ducks: 0,
            shots: 0,
        });
    }

    /// The posts nobody holds, that still stand.
    fn free_posts(&self) -> Vec<usize> {
        let served = |section| self.throwers.iter().any(|t| Some(t.section) == section);
        self.posts
            .stands()
            .filter(|&post| {
                let node = self.posts.nodes()[post];
                !node.lost
                    && !served(node.section)
                    && self.soldiers.iter().all(|soldier| soldier.post != post)
            })
            .collect()
    }

    #[must_use]
    pub fn spec(&self) -> &GarrisonSpec {
        &self.spec
    }

    #[must_use]
    pub fn posts(&self) -> &Posts {
        &self.posts
    }

    #[must_use]
    pub fn soldiers(&self) -> &[Soldier] {
        &self.soldiers
    }

    /// The engines on the towers.
    #[must_use]
    pub fn throwers(&self) -> &[Thrower] {
        &self.throwers
    }

    /// What is being mended.
    #[must_use]
    pub fn works(&self) -> &[Work] {
        &self.works
    }

    #[must_use]
    pub fn barricades(&self) -> &[Barricade] {
        &self.barricades
    }

    /// Timbers left to mend with.
    #[must_use]
    pub fn timber(&self) -> u16 {
        self.timber
    }

    /// Stones left to drop.
    #[must_use]
    pub fn rocks(&self) -> u16 {
        self.rocks
    }

    /// Fire left to throw at a siege tower.
    #[must_use]
    pub fn pitch(&self) -> u16 {
        self.pitch
    }

    /// Whether they have given up.
    #[must_use]
    pub fn has_yielded(&self) -> bool {
        self.yielded
    }

    /// How many are still in the fight, and how many there were.
    #[must_use]
    pub fn strength(&self, people: &People) -> (usize, usize) {
        let up = self.soldiers.iter();
        let up = up.filter(|s| people.get(s.who).health != Health::Down);
        (up.count(), self.soldiers.len())
    }

    /// How much fight is left in them, 1 to 0: the share of them still up, less for every engine
    /// lost and for an open gate.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn spirit(&self, people: &People) -> f32 {
        let (up, whole) = self.strength(people);
        let lost = self.throwers.iter().filter(|t| t.is_lost()).count();
        let gate = if self.gate_open { GATE_LOST } else { 0.0 };
        (up as f32 / whole.max(1) as f32 - ENGINE_LOST * lost as f32 - gate).max(0.0)
    }

    /// The spirit at which they give up as things are: behind whole walls they hold out until hardly
    /// anybody is left.
    #[must_use]
    pub fn breaks(&self) -> f32 {
        if self.pressed || self.gate_open {
            self.spec.breaks
        } else {
            self.spec.breaks.min(FORLORN)
        }
    }

    pub(crate) fn press(&mut self, pressed: bool) {
        self.pressed = pressed;
    }

    /// How long an open way in has to stay open (seconds): they hold it while there are
    /// men-at-arms to.
    #[must_use]
    pub fn holds(&self, people: &People) -> f32 {
        let mut guards = self.soldiers.iter().filter(|s| s.trade == Trade::Guard);
        if guards.any(|s| people.get(s.who).is_able()) {
            self.spec.hold
        } else {
            0.0
        }
    }

    /// The archers who could shoot at `at` from where they stand.
    #[must_use]
    pub fn archers_on(&self, people: &People, at: Vector) -> usize {
        let archers = self.soldiers.iter().filter(|s| s.trade == Trade::Archer);
        archers
            .filter(|s| {
                let person = people.get(s.who);
                person.is_able() && self.bears(s, person.at, at)
            })
            .count()
    }

    /// Whether one at `from` can shoot at `at`: near enough, and not back across the wall.
    fn bears(&self, soldier: &Soldier, from: Vector, at: Vector) -> bool {
        let off = at - from;
        let far = libm::hypotf(off.0, off.2);
        let node = self.posts.nodes()[soldier.last];
        let out = turn(node.yaw).rotate(Vector::Z);
        let walk = node.kind == Place::Post(Footing::Walk);
        far < self.spec.reach && (!walk || off.dot(out) > 0.15 * far)
    }

    /// Everything the garrison does in a tick.
    pub(crate) fn tick(
        &mut self,
        field: &mut Field,
        people: &mut People,
        missiles: &mut Missiles,
        sight: &Sight,
    ) -> Vec<Work> {
        self.posts.tick(field);
        self.gate_open = sight.gate.is_some_and(|gate| !gate.closed);
        if self.yielded || self.spec.is_none() {
            self.footing(field, people, sight.tick);
            return Vec::new();
        }
        if sight.tick.is_multiple_of(DECIDING) {
            for order in mind::decide(self, people, sight) {
                self.obey(people, order);
            }
        }
        self.footing(field, people, sight.tick);
        if sight.tick.is_multiple_of(6) {
            self.look_out(people, sight);
        }
        self.go(people, sight);
        self.shoot(field, people, missiles, sight);
        self.drop_rocks(field, people, sight);
        self.throw_pots(people, missiles, sight);
        self.drop_pointless(sight);
        let done = self.mend(people, sight.tick);
        for thrower in &mut self.throwers {
            let served = self.soldiers.iter().filter(|s| {
                matches!(s.task, Task::Serve(number) if number == thrower.number) && s.is_there()
            });
            let hands = served.map(|s| people.get(s.who).hands()).sum::<f32>() / 3.0;
            let shot = thrower.tick(people, missiles, hands, sight);
            if let Some(Shot::Stone(from, velocity)) = shot {
                let stone = field.dropped(thrower::STONE, from, velocity);
                self.dropped.push_back(stone);
                if self.dropped.len() > MOST_DROPPED
                    && let Some(oldest) = self.dropped.pop_front()
                {
                    field.remove(oldest);
                }
            }
            if shot.is_some() {
                field.report(Event::Shot {
                    at: thrower.at,
                    bolt: true,
                });
            }
        }
        if self.spirit(people) <= self.breaks() {
            self.yielded = true;
            for soldier in &self.soldiers {
                if people.get(soldier.who).is_able() {
                    people.begin(soldier.who, Doing::Yield, sight.tick);
                }
            }
        }
        done
    }

    /// Whoever has lost what they stand on falls, and so do the engines.
    fn footing(&mut self, field: &mut Field, people: &mut People, tick: u64) {
        for soldier in &self.soldiers {
            let person = people.get(soldier.who);
            if person.body.is_some() {
                continue;
            }
            let last = self.posts.nodes()[soldier.last];
            if last.lost && last.kind != Place::Yard && person.at.1 > last_ground(&self.posts) + 0.5
            {
                let out = turn(last.yaw).rotate(Vector::Z) * 0.4;
                people.throw(field, soldier.who, out, tick);
            }
        }
        for thrower in &mut self.throwers {
            let nodes = self.posts.nodes();
            let mut around = nodes.iter().filter(|n| n.section == Some(thrower.section));
            if around.any(|node| node.lost) {
                thrower.fall(field, Vector::ZERO);
            }
        }
        for thrower in &mut self.throwers {
            thrower.meet(field);
        }
    }

    /// A blow on the masonry at `at`: the engines feel it too.
    pub(crate) fn shake(&mut self, field: &mut Field, at: Vector, impulse: f32) {
        for thrower in &mut self.throwers {
            thrower.shake(field, at, impulse);
        }
    }

    /// Ducks whoever a stone in the air may hit.
    fn look_out(&mut self, people: &mut People, sight: &Sight) {
        /// How near its way is too near (metres), and how long they stay down (ticks).
        const NEAR: f32 = 5.0;
        const DOWN: u16 = 60;
        let Some((mut at, mut velocity)) = sight.stone else {
            return;
        };
        let mut path = Vec::new();
        for _ in 0..40 {
            at += velocity * 0.1;
            velocity += Vector(0.0, -0.981, 0.0);
            path.push(at);
        }
        for soldier in &mut self.soldiers {
            let person = people.get(soldier.who);
            if !person.is_able() {
                continue;
            }
            let seen = path.iter().any(|&at| (at - person.at).length() < NEAR);
            if seen {
                soldier.ducks = DOWN;
            }
        }
    }

    /// Walks everybody on, and has those who are there do what they are there for.
    fn go(&mut self, people: &mut People, sight: &Sight) {
        let tick = sight.tick;
        let holders: Vec<(usize, Vector)> = (self.soldiers.iter())
            .filter(|one| one.task == Task::Defend && people.get(one.who).is_able())
            .map(|one| (one.who, people.get(one.who).at))
            .collect();
        for soldier in &mut self.soldiers {
            if !people.get(soldier.who).is_able() {
                continue;
            }
            soldier.ducks = soldier.ducks.saturating_sub(1);
            let Some(&next) = soldier.way.front() else {
                if soldier.task == Task::Defend
                    && meet(&self.posts, people, soldier, sight, &holders)
                {
                    continue;
                }
                let working = match soldier.task {
                    Task::Mend(number) => {
                        let work = self.works.iter().find(|work| work.number == number);
                        if let Some(work) = work {
                            let to = work.spot(soldier.who);
                            if !people.step(soldier.who, to, RUN) {
                                people.begin(soldier.who, Doing::Carry, tick);
                                continue;
                            }
                            people.get_mut(soldier.who).facing = work.yaw;
                        }
                        work.is_some()
                    }
                    _ => false,
                };
                let (doing, since) = {
                    let person = people.get(soldier.who);
                    (person.doing, person.since)
                };
                let busy = matches!(doing, Doing::Draw | Doing::Fight)
                    || doing == Doing::Loose && tick < since + 30;
                if soldier.ducks > 0 && !working {
                    people.begin(soldier.who, Doing::Duck, tick);
                } else if working {
                    people.begin(soldier.who, Doing::Work, tick);
                } else if !busy {
                    if let Task::Serve(number) = soldier.task {
                        let loading = self.throwers.get(number).is_some_and(Thrower::is_loading);
                        let doing = if loading { Doing::Wind } else { Doing::Watch };
                        people.begin(soldier.who, doing, tick);
                    } else {
                        people.begin(soldier.who, Doing::Watch, tick);
                    }
                }
                continue;
            };
            let node = self.posts.nodes()[next];
            if node.lost {
                // The way is cut: they stop where they are until they are sent elsewhere.
                soldier.way.clear();
                soldier.post = soldier.last;
                soldier.task = Task::Post;
                continue;
            }
            let hurried = soldier.task != Task::Post;
            let pace = if hurried { RUN } else { WALK * 1.4 };
            if people.step(soldier.who, node.at, pace) {
                soldier.last = next;
                soldier.way.pop_front();
                if soldier.way.is_empty() && soldier.task == Task::Post {
                    people.get_mut(soldier.who).facing = node.yaw;
                }
                continue;
            }
            let doing = match soldier.task {
                Task::Mend(_) => Doing::Carry,
                _ if hurried => Doing::Run,
                _ => Doing::Walk,
            };
            people.begin(soldier.who, doing, tick);
        }
    }

    /// The archers who see somebody in reach shoot at them.
    fn shoot(
        &mut self,
        field: &mut Field,
        people: &mut People,
        missiles: &mut Missiles,
        sight: &Sight,
    ) {
        /// Ticks a bow is drawn before it is let go.
        const DRAWN: u16 = 70;
        for index in 0..self.soldiers.len() {
            let soldier = &self.soldiers[index];
            let person = people.get(soldier.who);
            let up = soldier.trade == Trade::Archer
                && soldier.is_there()
                && person.is_able()
                && soldier.ducks == 0;
            if !up {
                if person.doing == Doing::Draw {
                    people.begin(self.soldiers[index].who, Doing::Watch, sight.tick);
                }
                continue;
            }
            if soldier.ready > DRAWN {
                self.soldiers[index].ready -= 1;
                continue;
            }
            let seed = soldier.who as u64;
            let from = person.at + Vector(0.0, 1.45, 0.0);
            let burns = self.kindles(person.at, soldier, sight);
            let target = burns.or_else(|| self.target(people, soldier, sight));
            let kind = if burns.is_some() {
                Kind::Fire
            } else {
                Kind::Arrow
            };
            let who = soldier.who;
            let Some((at, speed)) = target else {
                people.begin(who, Doing::Watch, sight.tick);
                continue;
            };
            let off = at - from;
            people.get_mut(who).facing = libm::atan2f(off.0, off.2);
            people.begin(who, Doing::Draw, sight.tick);
            let soldier = &mut self.soldiers[index];
            soldier.ready = soldier.ready.saturating_sub(1);
            if soldier.ready > 0 {
                continue;
            }
            soldier.shots += 1;
            let stream = u64::from(soldier.shots) * 8;
            let slow = if people.get(who).health == Health::Wounded {
                1.7
            } else {
                1.0
            };
            let rest = self.spec.rest * slow * (0.8 + 0.4 * unit(seed, stream));
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                self.soldiers[index].ready = (rest * f32::from(TICK_HZ)) as u16;
            }
            // Led by how far they walk while it flies.
            let at = at + speed * (off.length() / kind.speed());
            let Some(way) = lay(from, at, kind.speed()) else {
                continue;
            };
            let velocity = astray(way, self.spec.spread, seed, stream);
            if kind == Kind::Fire {
                self.pitch -= 1;
            }
            missiles.add(Missile {
                kind,
                from: Side::Garrison,
                at: from,
                velocity,
                since: sight.tick,
            });
            people.begin(who, Doing::Loose, sight.tick);
            field.report(Event::Shot {
                at: from,
                bolt: false,
            });
        }
    }

    /// Every other arrow at a siege tower that is near burns: where it goes, and how fast that
    /// moves.
    fn kindles(&self, from: Vector, soldier: &Soldier, sight: &Sight) -> Option<(Vector, Vector)> {
        /// From so near on (metres).
        const NEAR: f32 = 30.0;
        let tower = sight.tower?;
        let far = (tower.at - from).length();
        let turn = soldier.shots.is_multiple_of(2);
        (self.pitch > 0 && turn && far < NEAR && self.bears(soldier, from, tower.at)).then(|| {
            let middle = tower.at + Vector(0.0, 0.55 * tower.height, 0.0);
            (middle, tower.velocity)
        })
    }

    /// Whom an archer shoots at, and how fast they walk: the ram's crew before the trebuchet's,
    /// the near before the far, and not all at the same one.
    fn target(
        &self,
        people: &People,
        soldier: &Soldier,
        sight: &Sight,
    ) -> Option<(Vector, Vector)> {
        let from = people.get(soldier.who).at;
        let ram = sight.ram.filter(|&(_, _, coming)| coming);
        let at_ram = |person: &Person| {
            ram.is_some_and(|(at, ..)| (person.at - at).length() < 4.5)
                || (sight.tower).is_some_and(|tower| (person.at - tower.at).length() < 5.5)
        };
        let besiegers = people.all().iter().enumerate();
        let (_, person) = besiegers
            .filter(|(_, person)| person.side == Side::Besiegers && person.health != Health::Down)
            .filter(|(_, person)| self.bears(soldier, from, person.at))
            .map(|(who, person)| {
                let far = (person.at - from).length();
                let spread = 12.0
                    * unit(
                        soldier.who as u64 ^ (who as u64) << 20,
                        soldier.shots.into(),
                    );
                let wanted = if at_ram(person) { 30.0 } else { 0.0 };
                (far + spread - wanted, person)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let speed = if matches!(person.doing, Doing::Push) && at_ram(person) {
            turn(person.facing).rotate(Vector::Z)
        } else {
            Vector::ZERO
        };
        Some((person.at + Vector(0.0, 1.0, 0.0), speed))
    }

    /// Men-at-arms over the gate let stones go on the ram under them.
    fn drop_rocks(&mut self, field: &mut Field, people: &mut People, sight: &Sight) {
        let Some((ram, ..)) = sight.ram else {
            return;
        };
        for soldier in &mut self.soldiers {
            let person = people.get(soldier.who);
            if soldier.task != Task::Rocks || !soldier.is_there() || !person.is_able() {
                continue;
            }
            soldier.ready = soldier.ready.saturating_sub(1);
            let off = ram - person.at;
            let near = libm::hypotf(off.0, off.2) < 5.5;
            if !near || soldier.ready > 0 || soldier.ducks > 0 || self.rocks == 0 {
                continue;
            }
            self.rocks -= 1;
            soldier.shots += 1;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                soldier.ready = (NEXT_ROCK / person.hands().max(0.3) * f32::from(TICK_HZ)) as u16;
            }
            let seed = soldier.who as u64;
            let stream = u64::from(soldier.shots) * 8;
            let aside = Vector(
                unit(seed, stream + 1) - 0.5,
                0.0,
                unit(seed, stream + 2) - 0.5,
            );
            let out = turn(self.posts.nodes()[soldier.last].yaw).rotate(Vector::Z);
            let from = person.at + Vector(0.0, 2.1, 0.0) + out * 0.3;
            let to = ram + Vector(0.0, 3.6, 0.0) + aside * 2.0 - out * 1.0;
            let fall = Vector(0.0, 0.5 * 9.81 * ROCK_FALLS, 0.0);
            let velocity = (to - from) * (1.0 / ROCK_FALLS) + fall;
            self.dropped.push_back(field.dropped(ROCK, from, velocity));
            people.begin(soldier.who, Doing::Loose, sight.tick);
            if self.dropped.len() > MOST_DROPPED
                && let Some(oldest) = self.dropped.pop_front()
            {
                field.remove(oldest);
            }
        }
    }

    /// Those who hold a stretch throw burning pitch at a tower that has come up to it.
    fn throw_pots(&mut self, people: &mut People, missiles: &mut Missiles, sight: &Sight) {
        /// What a pot takes, how near it has to be (metres) and how long the next one takes (ticks).
        const POT: u16 = 3;
        const NEAR: f32 = 8.5;
        const NEXT: u16 = 480;
        let Some(tower) = sight.tower else {
            return;
        };
        for soldier in &mut self.soldiers {
            let person = people.get(soldier.who);
            let up = soldier.task == Task::Defend && soldier.is_there() && person.is_able();
            if !up || person.doing == Doing::Fight {
                continue;
            }
            soldier.ready = soldier.ready.saturating_sub(1);
            let from = person.at + Vector(0.0, 1.9, 0.0);
            let to = tower.at + tower.ahead * 1.6 + Vector(0.0, 0.7 * tower.height, 0.0);
            let near = libm::hypotf(to.0 - from.0, to.2 - from.2) < NEAR;
            if !near || soldier.ready > 0 || soldier.ducks > 0 || self.pitch < POT {
                continue;
            }
            self.pitch -= POT;
            soldier.ready = NEXT;
            if let Some(velocity) = lay(from, to, Kind::Pot.speed()) {
                missiles.add(Missile {
                    kind: Kind::Pot,
                    from: Side::Garrison,
                    at: from,
                    velocity,
                    since: sight.tick,
                });
                people.begin(soldier.who, Doing::Loose, sight.tick);
            }
        }
    }

    /// Carries out an order, if it can be.
    fn obey(&mut self, people: &People, order: Order) {
        match order {
            Order::Man {
                soldier,
                post,
                task,
            } => {
                if let Some(way) = self.way(soldier, post) {
                    let one = &mut self.soldiers[soldier];
                    (one.way, one.post, one.task) = (way, post, task);
                }
            }
            Order::Begin(mut work) => {
                if self.timber > 0 {
                    self.timber -= 1;
                    self.built += 1;
                    work.number = self.built;
                    self.works.push(work);
                }
            }
            Order::Join { soldier, spot } => {
                let Some(work) = self.works.last().map(|work| work.number) else {
                    return;
                };
                let one = &self.soldiers[soldier];
                if !people.get(one.who).is_able() {
                    return;
                }
                if let Some(yard) = self.posts.yard(spot)
                    && let Some(way) = self.way(soldier, yard)
                {
                    let one = &mut self.soldiers[soldier];
                    (one.way, one.post, one.task) = (way, yard, Task::Mend(work));
                }
            }
        }
    }

    /// The way of one from where they are.
    fn way(&self, soldier: usize, to: usize) -> Option<VecDeque<usize>> {
        let one = &self.soldiers[soldier];
        self.posts.way(one.last, to).map(VecDeque::from)
    }

    /// Those who mend get on with it; what is finished.
    fn mend(&mut self, people: &People, tick: u64) -> Vec<Work> {
        for work in &mut self.works {
            let hands: f32 = self
                .soldiers
                .iter()
                .filter(|s| s.task == Task::Mend(work.number))
                .map(|s| people.get(s.who))
                .filter(|person| person.doing == Doing::Work)
                .map(Person::hands)
                .sum();
            work.done += hands * self.spec.mending * TICK;
        }
        let (over, going): (Vec<Work>, Vec<Work>) = std::mem::take(&mut self.works)
            .into_iter()
            .partition(|work| work.done >= work.need);
        self.works = going;
        self.barricades
            .extend(over.iter().filter_map(|work| work.barricade(tick)));
        // Whoever has nothing left to mend goes back to a post when the next orders come.
        for soldier in &mut self.soldiers {
            if let Task::Mend(number) = soldier.task
                && self.works.iter().all(|work| work.number != number)
            {
                soldier.task = Task::Idle;
            }
        }
        over
    }

    /// Work that has become pointless is dropped, its timber saved.
    fn drop_pointless(&mut self, sight: &Sight) {
        let closed = sight.gate.is_some_and(|gate| gate.closed);
        let before = self.works.len();
        self.works
            .retain(|work| work.what != works::Mending::Prop || closed);
        #[allow(clippy::cast_possible_truncation)]
        let saved = (before - self.works.len()) as u16;
        self.timber += saved;
    }

    pub(crate) fn barricades_mut(&mut self) -> &mut Vec<Barricade> {
        &mut self.barricades
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(
            u64::from(self.timber) | u64::from(self.rocks) << 16 | u64::from(self.pitch) << 32,
        );
        hasher.word(
            u64::from(self.yielded)
                | u64::from(self.pressed) << 1
                | (self.barricades.len() as u64) << 8,
        );
        for soldier in &self.soldiers {
            hasher.word(soldier.post as u64 | (soldier.last as u64) << 32);
            hasher.word(u64::from(soldier.ready) | u64::from(soldier.ducks) << 16);
        }
        for thrower in &self.throwers {
            thrower.hash_into(hasher);
        }
        for work in &self.works {
            hasher.real(work.done);
        }
    }
}

/// One who holds a stretch goes for whoever has come over onto it; whether somebody has.
fn meet(
    posts: &Posts,
    people: &mut People,
    soldier: &mut Soldier,
    sight: &Sight,
    holders: &[(usize, Vector)],
) -> bool {
    /// How far along the wall they go for somebody, how near, and how far behind one another they
    /// stand (metres).
    const FAR: f32 = 14.0;
    const NEAR: f32 = 0.95;
    const BEHIND: f32 = 0.42;
    let person = people.get(soldier.who);
    let at = person.at;
    let far = |foe: &Vector| libm::hypotf(foe.0 - at.0, foe.2 - at.2);
    let foes = sight.over.iter().filter(|foe| (foe.1 - at.1).abs() < 1.6);
    let Some(foe) = foes.min_by(|a, b| far(a).total_cmp(&far(b))) else {
        return false;
    };
    let near = far(foe);
    if near > FAR {
        return false;
    }
    // Along the wall, behind one another where it is narrow.
    let node = posts.nodes()[soldier.last];
    let along = turn(node.yaw).rotate(Vector::X);
    let off = (*foe - at).dot(along);
    let mine = (off.abs(), soldier.who);
    let before = holders.iter().filter(|&&(who, other)| {
        let theirs = (*foe - other).dot(along);
        theirs * off > 0.0 && (theirs.abs(), who) < mine && (other.1 - at.1).abs() < 1.6
    });
    #[allow(clippy::cast_precision_loss)]
    let behind = NEAR + BEHIND * before.count() as f32;
    if off.abs() > behind {
        let to = at + along * (off - off.signum() * behind);
        let ahead = at + along * (off.signum() * 0.6);
        // Not over a gap.
        let stands = posts.stands().filter(|&post| {
            let other = posts.nodes()[post];
            other.section == node.section && !other.lost
        });
        let next = stands.min_by(|&a, &b| {
            let far = |post: usize| (posts.nodes()[post].at - ahead).length();
            far(a).total_cmp(&far(b))
        });
        if let Some(next) = next
            && (posts.nodes()[next].at - ahead).dot(along).abs() < 0.95
        {
            soldier.last = next;
            soldier.post = next;
            people.step(soldier.who, to, RUN * 0.6);
            if people.get(soldier.who).doing != Doing::Fight {
                people.begin(soldier.who, Doing::Run, sight.tick);
            }
        }
    } else if people.get(soldier.who).doing != Doing::Fight {
        people.begin(soldier.who, Doing::Watch, sight.tick);
    }
    true
}

/// The height of the ward's ground.
fn last_ground(posts: &Posts) -> f32 {
    let mut nodes = posts.nodes().iter();
    let yard = nodes.find(|node| node.kind == Place::Yard);
    yard.map_or(0.0, |node| node.at.1)
}

/// `way` off by up to `spread` degrees either way.
pub(crate) fn astray(way: Vector, spread: f32, seed: u64, stream: u64) -> Vector {
    let off = |at: u64| (unit(seed, stream + at) + unit(seed, stream + at + 1) - 1.0) * spread;
    let speed = way.length();
    let level = Vector(way.0, 0.0, way.2).unit();
    let side = Vector(level.2, 0.0, -level.0);
    let up = side.cross(way).unit();
    let up = if up.1 < 0.0 { up * -1.0 } else { up };
    let turned = way + side * (speed * off(3).to_radians()) + up * (speed * off(5).to_radians());
    turned.unit() * speed
}
