//! The besiegers' people: one company, and the engines draw on it. Whoever is at no engine rests in
//! camp out of reach, where wounds are bound up; an engine that is put to work calls its band from
//! there, and one that is stood down gives it back. So every engine at work is hands another does
//! without. What an engine can do follows from the hands at it: those who are hurt work slower, who
//! falls is replaced by whoever rests, and a band that is too small runs from its engine.

use crate::TICK_HZ;
use crate::engine::tower::{BAND, PUSHERS};
use crate::engine::{Engine, EngineState};
use crate::field::Pose;
use crate::hash::Hasher;
use crate::math::{Vector, facing};
use crate::missile::Cover;
use crate::people::{Doing, Health, People, RUN, Side, Trade, WALK};

/// A mantlet's half extents, and how many bolts it takes.
pub const MANTLET: Vector = Vector(1.15, 0.95, 0.07);
/// The tags of covers: mantlets by their number, the ram's roof and hides, a siege tower.
pub(crate) const RAM_COVER: usize = 100;
pub(crate) const TOWER_COVER: usize = 200;
/// Out of reach until a wound is bound up.
const BINDING: u16 = 14 * TICK_HZ;
/// Up and down a tower's ladders (m/s).
const CLIMB: f32 = 1.3;

/// Those at one engine.
#[derive(Clone, Debug)]
pub struct Band {
    /// The number of its engine.
    pub engine: usize,
    /// Its places, taken or not.
    members: Vec<Option<Member>>,
    /// How few still can work it.
    least: usize,
    /// How many of the first go over a tower's bridge before the others.
    party: usize,
    /// The trebuchet's band is stood down by the player; the others come and go with their engine.
    stood_down: bool,
    /// Too few are left: they have run.
    pub driven_off: bool,
}

#[derive(Clone, Copy, Debug)]
struct Member {
    who: usize,
    at_work: bool,
    /// Over the wall: [`crate::storm`] leads them.
    over: bool,
}

/// One who rests in camp, and how long they have been looked after (ticks).
#[derive(Clone, Copy, Debug)]
struct Resting {
    who: usize,
    bound: u16,
}

/// How a band is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Muster {
    pub fit: usize,
    pub wounded: usize,
    /// How many it began with, and how many it takes to work the engine.
    pub whole: usize,
    pub least: usize,
}

/// See the module.
#[derive(Clone, Debug, Default)]
pub struct Besiegers {
    bands: Vec<Band>,
    camp: Vec<Resting>,
}

/// How many work an engine, and how few still can.
fn sizes(engine: &Engine) -> (usize, usize) {
    match engine {
        Engine::Trebuchet(_) => (6, 2),
        Engine::Ram(_) => (8, 3),
        Engine::Tower(_) => (BAND, 4),
    }
}

/// Where each of the band stands at its engine, which way they look and what they do there.
fn places(engine: &Engine) -> Vec<(Vector, f32, Doing)> {
    let (foot, heading) = engine.stand();
    let state = engine.state();
    match engine {
        Engine::Trebuchet(_) => {
            // The engine throws towards its own −Z.
            let turned = facing(heading);
            let ahead = std::f32::consts::PI - heading;
            let (wind, load) = match state {
                EngineState::Winding => (Doing::Wind, Doing::Watch),
                EngineState::Moving => (Doing::Push, Doing::Push),
                EngineState::Throwing => (Doing::Watch, Doing::Watch),
                _ => (Doing::Watch, Doing::Work),
            };
            let quarter = std::f32::consts::FRAC_PI_2;
            [
                (2.15, 3.1, quarter, wind),
                (-2.15, 3.1, -quarter, wind),
                (2.15, 4.2, quarter, wind),
                (-2.15, 4.2, -quarter, wind),
                (2.6, -0.6, quarter, load),
                (-2.9, -0.4, 0.0, Doing::Watch),
            ]
            .map(|(x, z, turned_by, doing)| {
                (
                    foot + turned.rotate(Vector(x, 0.0, z)),
                    ahead + turned_by,
                    doing,
                )
            })
            .to_vec()
        }
        Engine::Ram(ram) => {
            let pose = ram.frame_pose();
            let ahead = std::f32::consts::PI - heading;
            let doing = match state {
                EngineState::Rolling if ram.is_laying() => Doing::Work,
                EngineState::Rolling => Doing::Push,
                EngineState::Winding | EngineState::Throwing | EngineState::Ready => Doing::Heave,
                _ => Doing::Watch,
            };
            let mut places = Vec::new();
            for along in [2.0, 0.7, -0.7, -2.0] {
                for side in [-0.72, 0.72] {
                    let at = pose.position + pose.orientation.rotate(Vector(side, 0.0, along));
                    places.push((at, ahead, doing));
                }
            }
            places
        }
        Engine::Tower(tower) => {
            let ahead = std::f32::consts::PI - heading;
            let doing = match state {
                EngineState::Rolling if tower.is_clearing() || tower.is_laying() => Doing::Work,
                EngineState::Rolling => Doing::Push,
                EngineState::Winding => Doing::Heave,
                _ if tower.fire() > 0.0 => Doing::Work,
                _ => Doing::Watch,
            };
            let places = tower.places().into_iter().enumerate();
            places
                .map(|(index, at)| {
                    let doing = if index < tower.party() {
                        Doing::Watch
                    } else {
                        doing
                    };
                    (tower.at(at), ahead, doing)
                })
                .collect()
        }
    }
}

/// How many of an engine's people are there to fight and not to work it.
fn party(engine: &Engine) -> usize {
    engine.as_tower().map_or(0, crate::Tower::party)
}

fn trade(index: usize, party: usize) -> Trade {
    if index < party {
        Trade::Stormer
    } else {
        Trade::Crew
    }
}

/// Where a band gathers out of reach.
fn camp(engine: &Engine) -> Vector {
    match engine {
        Engine::Trebuchet(_) => {
            let (foot, heading) = engine.stand();
            foot + facing(heading).rotate(Vector(7.0, 0.0, 24.0))
        }
        Engine::Ram(ram) => ram.camp(),
        Engine::Tower(tower) => tower.camp(),
    }
}

/// Where in a waiting band each of them stands.
#[allow(clippy::cast_precision_loss)]
fn gathered(index: usize) -> Vector {
    Vector(index as f32 * 0.9 - 3.0, 0.0, (index % 3) as f32)
}

/// The mantlets before a trebuchet, by their numbers.
#[must_use]
pub fn mantlets(engine: &Engine) -> Vec<Pose> {
    let Engine::Trebuchet(engine) = engine else {
        return Vec::new();
    };
    let turned = facing(engine.heading());
    [(2.3, 1.75), (-2.3, 1.75), (2.7, -1.9), (-2.9, -1.7)]
        .into_iter()
        .take(engine.mantlets())
        .map(|(x, z)| Pose {
            position: engine.foot() + turned.rotate(Vector(x, MANTLET.1, z)),
            orientation: turned,
        })
        .collect()
}

/// What shelters the band of `engine`.
pub(crate) fn covers(engine: &Engine, covers: &mut Vec<Cover>) {
    for (tag, pose) in mantlets(engine).into_iter().enumerate() {
        covers.push(Cover {
            pose,
            half: MANTLET,
            tag,
        });
    }
    if let Engine::Ram(ram) = engine {
        ram.shelter(|pose, half| {
            covers.push(Cover {
                pose,
                half,
                tag: RAM_COVER,
            });
        });
    }
    if let Engine::Tower(tower) = engine {
        tower.shelter(|pose, half| {
            covers.push(Cover {
                pose,
                half,
                tag: TOWER_COVER,
            });
        });
    }
}

/// Whether an engine wants its people: not while it waits in camp, nor when it is done.
fn wants(engine: &Engine) -> bool {
    !matches!(
        engine.state(),
        EngineState::Camped | EngineState::Empty | EngineState::Wrecked
    )
}

/// In which order those who know so many engines are called to one of them.
fn at_hand(knows: u8, engine: usize) -> u8 {
    match knows {
        _ if knows & 1 << engine != 0 => 0,
        0 => 1,
        _ => 2,
    }
}

impl Band {
    fn is_able(member: &Member, people: &People) -> bool {
        people.get(member.who).health != Health::Down
    }

    /// Those of it who are still up, but for those who have gone over a wall.
    fn able(&self, people: &People) -> usize {
        let members = self.members.iter().flatten();
        members
            .filter(|m| !m.over && Self::is_able(m, people))
            .count()
    }
}

impl Besiegers {
    /// `company` people, of whom so many know each engine: as many as work it at the first engine that
    /// wants them, the others in camp.
    pub(crate) fn new(
        people: &mut People,
        engines: &[Engine],
        company: u16,
        crews: [u16; 3],
    ) -> Self {
        let mut left = usize::from(company);
        // Nobody knows two engines as long as there are enough of them.
        let mut knows = vec![0u8; left];
        let known = (0..crews.len()).flat_map(|engine| (0..crews[engine]).map(move |_| engine));
        for (index, engine) in known.enumerate().take(knows.len() * crews.len()) {
            let who = index % knows.len();
            knows[who] |= 1 << engine;
        }
        let mut bands = Vec::new();
        for (number, engine) in engines.iter().enumerate() {
            let (whole, least) = sizes(engine);
            let mut members = vec![None; whole];
            if wants(engine) {
                for (slot, (at, facing, doing)) in members.iter_mut().zip(places(engine)).take(left)
                {
                    let who = people.add(Side::Besiegers, Trade::Crew, at, facing);
                    people.get_mut(who).worked = 1 << number;
                    people.begin(who, doing, 0);
                    *slot = Some(Member {
                        who,
                        at_work: true,
                        over: false,
                    });
                }
                left -= left.min(whole);
                knows.sort_by_key(|&knows| at_hand(knows, number));
            }
            bands.push(Band {
                engine: number,
                members,
                least,
                party: party(engine),
                stood_down: false,
                driven_off: false,
            });
        }
        let waiting = engines.iter().find(|engine| !wants(engine));
        let at = waiting.or(engines.first()).map_or(Vector::ZERO, camp);
        let camp = (0..left)
            .map(|index| Resting {
                who: people.add(Side::Besiegers, Trade::Crew, at + gathered(index), 0.0),
                bound: 0,
            })
            .collect();
        let ours = (0..people.all().len())
            .filter(|&who| people.get(who).side == Side::Besiegers)
            .collect::<Vec<_>>();
        for (who, knows) in ours.into_iter().zip(knows) {
            people.get_mut(who).knows = knows;
        }
        Self { bands, camp }
    }

    /// The engine somebody works at, unless they rest in camp.
    #[must_use]
    pub fn engine_of(&self, who: usize) -> Option<usize> {
        let band = self.bands.iter().find(|band| {
            let mut members = band.members.iter().flatten();
            members.any(|member| member.who == who)
        });
        band.map(|band| band.engine)
    }

    #[must_use]
    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// Those who rest in camp: how many are fit to be called, and how many have wounds to be bound
    /// up first.
    #[must_use]
    pub fn resting(&self, people: &People) -> (usize, usize) {
        let fit = self.fit(people);
        (fit, self.camp.len() - fit)
    }

    fn fit(&self, people: &People) -> usize {
        let camp = self.camp.iter();
        camp.filter(|one| people.get(one.who).health == Health::Fit)
            .count()
    }

    /// How many of the company are still up, wherever they are, and how many there were.
    #[must_use]
    pub fn strength(&self, people: &People) -> (usize, usize) {
        let ours = people.all().iter().filter(|p| p.side == Side::Besiegers);
        let up = ours.clone().filter(|p| p.health != Health::Down).count();
        (up, ours.count())
    }

    #[must_use]
    pub fn muster(&self, people: &People, engine: usize) -> Muster {
        let mut muster = Muster::default();
        let Some(band) = self.bands.get(engine) else {
            return muster;
        };
        (muster.whole, muster.least) = (band.members.len(), band.least);
        for member in band.members.iter().flatten() {
            match people.get(member.who).health {
                Health::Fit => muster.fit += 1,
                Health::Wounded => muster.wounded += 1,
                Health::Down => {}
            }
        }
        muster
    }

    /// Whether the camp could send enough people to `engine` now.
    #[must_use]
    pub fn can_man(&self, people: &People, engine: usize) -> bool {
        self.bands
            .get(engine)
            .is_some_and(|band| band.able(people) + self.fit(people) >= band.least)
    }

    /// Whether an engine will never have enough people again, even if every other one is left alone.
    #[must_use]
    pub fn is_lost(&self, people: &People, engine: usize) -> bool {
        let Some(band) = self.bands.get(engine) else {
            return true;
        };
        let able: usize = self.bands.iter().map(|band| band.able(people)).sum();
        able + self.camp.len() < band.least
    }

    /// Whether the player has sent the band of `engine` to rest.
    #[must_use]
    pub fn is_stood_down(&self, engine: usize) -> bool {
        self.bands.get(engine).is_some_and(|band| band.stood_down)
    }

    pub(crate) fn stand_down(&mut self, engine: usize, down: bool) {
        if let Some(band) = self.bands.get_mut(engine) {
            band.stood_down = down;
        }
    }

    /// The share of its hands an engine has at work, 0 to 1; a tower with a small party has more
    /// to push it.
    #[must_use]
    pub fn hands(&self, people: &People, engine: usize) -> f32 {
        let Some(band) = self.bands.get(engine).filter(|band| !band.driven_off) else {
            return 0.0;
        };
        let at_work = band.members.iter().skip(band.party).flatten();
        let at_work = at_work.filter(|member| member.at_work);
        let hands: f32 = at_work.map(|member| people.get(member.who).hands()).sum();
        #[allow(clippy::cast_precision_loss)]
        let whole = if band.party > 0 {
            PUSHERS
        } else {
            band.members.len() as f32
        };
        hands / whole
    }

    /// The engine has gone somewhere else, and its band with it.
    pub(crate) fn follow(&mut self, people: &mut People, engine: &Engine, number: usize) {
        let band = &mut self.bands[number];
        band.party = party(engine);
        for (member, (at, facing, _)) in band.members.iter().zip(places(engine)) {
            let Some(member) = member else {
                continue;
            };
            let person = people.get_mut(member.who);
            if member.at_work && person.is_able() {
                (person.at, person.facing) = (at, facing);
            }
        }
    }

    /// The next of the band of `engine` to go over the bridge, whose foot is at `from`: from now on
    /// somebody else leads them.
    pub(crate) fn send_over(
        &mut self,
        people: &People,
        engine: usize,
        from: Vector,
    ) -> Option<usize> {
        let members = self.bands.get_mut(engine)?.members.iter_mut().flatten();
        let next = members
            .filter(|m| !m.over && m.at_work && people.get(m.who).is_able())
            .find(|m| (people.get(m.who).at - from).length() < 1.9)?;
        next.over = true;
        Some(next.who)
    }

    /// Everybody of `engine` who is still with it.
    pub(crate) fn with(&self, engine: usize) -> impl Iterator<Item = usize> {
        let members = self.bands[engine].members.iter().flatten();
        members.filter(|m| !m.over && m.at_work).map(|m| m.who)
    }

    /// Fills the empty places of a band from the camp, a tower's pushers before its party.
    fn call(&mut self, people: &mut People, number: usize, at: Vector) {
        let band = &mut self.bands[number];
        let count = band.members.len();
        let order = (band.party..count).chain(0..band.party);
        for (rank, index) in order.enumerate() {
            let taken = band.members[index]
                .as_ref()
                .is_some_and(|member| Band::is_able(member, people));
            if taken {
                continue;
            }
            // Those who know the engine first, and those who know another last.
            let camp = self.camp.iter().enumerate();
            let fit = camp.filter(|(_, one)| people.get(one.who).health == Health::Fit);
            let next = fit.min_by_key(|(_, one)| at_hand(people.get(one.who).knows, number));
            let Some((next, _)) = next else {
                return;
            };
            let who = self.camp.remove(next).who;
            // All camps are out of sight of the walls: which one they come from is not seen.
            let person = people.get_mut(who);
            (person.at, person.trade) = (at + gathered(rank), trade(index, band.party));
            person.worked |= 1 << number;
            band.members[index] = Some(Member {
                who,
                at_work: false,
                over: false,
            });
        }
    }

    /// Those in camp rest, and have their wounds bound up.
    fn rest(&mut self, people: &mut People, tick: u64) {
        for one in &mut self.camp {
            people.begin(one.who, Doing::Watch, tick);
            let person = people.get_mut(one.who);
            if person.health == Health::Wounded {
                one.bound += 1;
                if one.bound >= BINDING {
                    (person.health, one.bound) = (Health::Fit, 0);
                }
            }
        }
    }

    pub(crate) fn tick(
        &mut self,
        people: &mut People,
        engines: &[Engine],
        ground: impl Fn(Vector) -> f32,
        tick: u64,
    ) {
        self.rest(people, tick);
        for (number, engine) in engines.iter().enumerate() {
            let camp = camp(engine);
            let camp = Vector(camp.0, ground(camp), camp.2);
            let wanted = wants(engine) && !self.bands[number].stood_down;
            let band = &self.bands[number];
            // Who has run comes back only with some more.
            let least = band.least + usize::from(band.driven_off);
            let enough = band.able(people) + self.fit(people) >= least;
            if wanted && enough {
                self.call(people, number, camp);
            }
            let band = &mut self.bands[number];
            band.driven_off = wanted && !enough;
            let sheltered = !wanted || band.driven_off;
            let places = places(engine);
            // Once its bridge is down whoever is left moves up to it.
            let moves_up = engine.state() == EngineState::Bridged;
            let mut rank = 0;
            for (index, slot) in band.members.iter_mut().enumerate() {
                let Some(member) = slot else {
                    continue;
                };
                if member.over {
                    continue;
                }
                let (place, facing, doing) = places[if moves_up { rank } else { index }];
                rank += usize::from(people.get(member.who).is_able());
                if !people.get(member.who).is_able() {
                    member.at_work = false;
                    continue;
                }
                let to = if sheltered {
                    camp + gathered(index)
                } else {
                    place
                };
                if come(
                    people,
                    member,
                    (to, facing, doing),
                    engine,
                    sheltered,
                    &ground,
                    tick,
                ) {
                    self.camp.push(Resting {
                        who: member.who,
                        bound: 0,
                    });
                    *slot = None;
                }
            }
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for one in &self.camp {
            hasher.word(one.who as u64 | u64::from(one.bound) << 32);
        }
        for band in &self.bands {
            hasher.word(u64::from(band.driven_off) | u64::from(band.stood_down) << 1);
            for member in &band.members {
                hasher.word(member.map_or(u64::MAX, |member| {
                    member.who as u64
                        | u64::from(member.at_work) << 60
                        | u64::from(member.over) << 61
                }));
            }
        }
    }
}

/// Has one of a band go to a place and do something there, or back to the camp if they are
/// `sheltered`; whether they have come to that.
fn come(
    people: &mut People,
    member: &mut Member,
    (to, facing, doing): (Vector, f32, Doing),
    engine: &Engine,
    sheltered: bool,
    ground: &impl Fn(Vector) -> f32,
    tick: u64,
) -> bool {
    let who = member.who;
    let at = people.get(who).at;
    let far = libm::hypotf(at.0 - to.0, at.2 - to.2);
    let up = to.1 - at.1;
    // On a tower's ladders and floors, or down them again before anything else.
    let inside = engine.as_tower().is_some_and(|tower| tower.holds(at));
    let above = inside && at.1 - ground(at) > 0.4;
    let leaves = above && sheltered;
    let climbs = leaves || !sheltered && (above || far <= 0.6 && up.abs() > 0.5);
    let to = if leaves {
        Vector(at.0, ground(at), at.2)
    } else {
        to
    };
    let pace = if climbs {
        CLIMB
    } else if sheltered || !member.at_work {
        RUN
    } else {
        // With their engine, however it is moved.
        2.0 * RUN
    };
    let level = far > 0.6 && !climbs;
    let to = Vector(to.0, if level { ground(to) } else { to.1 }, to.2);
    if people.step(who, to, pace) && !leaves {
        member.at_work = !sheltered;
        let doing = if sheltered {
            Doing::Watch
        } else {
            people.get_mut(who).facing = facing;
            doing
        };
        people.begin(who, doing, tick);
        return sheltered;
    }
    if climbs {
        // One who only moves up along a floor stays at hand.
        let level = up.abs() < 0.5 && !leaves;
        let doing = if level { Doing::Walk } else { Doing::Climb };
        people.get_mut(who).facing = facing;
        people.begin(who, doing, tick);
        member.at_work &= level;
    } else if far > 0.6 {
        let at = people.get(who).at;
        people.get_mut(who).at.1 = ground(at);
        let doing = if pace > WALK { Doing::Run } else { Doing::Walk };
        people.begin(who, doing, tick);
        member.at_work &= far < 1.5;
    }
    false
}
