//! The besiegers' people: a band at every engine and a reserve behind them. What an engine can do
//! follows from the hands at it. Those who are hurt work slower, those who fall are replaced from
//! the reserve while there is one, and a band that is too small runs from its engine.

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
/// Seconds between two of the reserve, and out of reach until a wound is bound up.
const NEXT: u64 = 4;
const BINDING: u16 = 14 * TICK_HZ;
/// Up and down a tower's ladders (m/s).
const CLIMB: f32 = 1.3;

/// See the module.
#[derive(Clone, Debug)]
pub struct Band {
    /// The number of its engine.
    pub engine: usize,
    members: Vec<Member>,
    /// How many of the first go over a tower's bridge before the others.
    party: usize,
    /// Too few are left: they have run.
    pub driven_off: bool,
    /// Where they wait.
    camp: Vector,
}

#[derive(Clone, Copy, Debug)]
struct Member {
    who: usize,
    at_work: bool,
    /// Ticks they have been looked after.
    bound: u16,
    /// Over the wall: [`crate::storm`] leads them.
    over: bool,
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
    reserves: u16,
    sent: u64,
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
                EngineState::Rolling if tower.is_clearing() => Doing::Work,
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

impl Besiegers {
    pub(crate) fn new(people: &mut People, engines: &[Engine], reserves: u16) -> Self {
        let bands = engines
            .iter()
            .enumerate()
            .map(|(engine, kind)| Band {
                engine,
                members: places(kind)
                    .into_iter()
                    .enumerate()
                    .map(|(index, (at, facing, doing))| {
                        let waits = kind.state() == EngineState::Camped;
                        let (at, doing) = if waits {
                            (camp(kind) + gathered(index), Doing::Watch)
                        } else {
                            (at, doing)
                        };
                        let trade = trade(index, party(kind));
                        let who = people.add(Side::Besiegers, trade, at, facing);
                        people.begin(who, doing, 0);
                        Member {
                            who,
                            at_work: !waits,
                            bound: 0,
                            over: false,
                        }
                    })
                    .collect(),
                party: party(kind),
                driven_off: false,
                camp: camp(kind),
            })
            .collect();
        Self {
            bands,
            reserves,
            sent: 0,
        }
    }

    #[must_use]
    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// Those who wait behind to take the place of the fallen.
    #[must_use]
    pub fn reserves(&self) -> u16 {
        self.reserves
    }

    #[must_use]
    pub fn muster(&self, people: &People, engine: usize) -> Muster {
        let mut muster = Muster::default();
        let Some(band) = self.bands.get(engine) else {
            return muster;
        };
        (muster.whole, muster.least) = match band.members.len() {
            BAND => (BAND, 4),
            8 => (8, 3),
            _ => (6, 2),
        };
        for member in &band.members {
            match people.get(member.who).health {
                Health::Fit => muster.fit += 1,
                Health::Wounded => muster.wounded += 1,
                Health::Down => {}
            }
        }
        muster
    }

    /// Whether an engine will never have enough people again.
    #[must_use]
    pub fn is_lost(&self, people: &People, engine: usize) -> bool {
        let muster = self.muster(people, engine);
        muster.fit + muster.wounded + usize::from(self.reserves) < muster.least
    }

    /// The share of its hands an engine has at work, 0 to 1; a tower with a small party has more
    /// to push it.
    #[must_use]
    pub fn hands(&self, people: &People, engine: usize) -> f32 {
        let Some(band) = self.bands.get(engine).filter(|band| !band.driven_off) else {
            return 0.0;
        };
        let at_work = band.members.iter().skip(band.party);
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
        for (index, member) in band.members.iter().enumerate() {
            people.get_mut(member.who).trade = trade(index, band.party);
        }
        for (member, (at, facing, _)) in self.bands[number].members.iter().zip(places(engine)) {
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
        let members = self.bands.get_mut(engine)?.members.iter_mut();
        let next = members
            .filter(|m| !m.over && m.at_work && people.get(m.who).is_able())
            .find(|m| (people.get(m.who).at - from).length() < 1.9)?;
        next.over = true;
        Some(next.who)
    }

    /// Everybody of `engine` who is still with it.
    pub(crate) fn with(&self, engine: usize) -> impl Iterator<Item = usize> {
        let members = self.bands[engine].members.iter();
        members.filter(|m| !m.over && m.at_work).map(|m| m.who)
    }

    pub(crate) fn tick(
        &mut self,
        people: &mut People,
        engines: &[Engine],
        ground: impl Fn(Vector) -> f32,
        tick: u64,
    ) {
        for (band, engine) in self.bands.iter_mut().zip(engines) {
            let (_, least) = sizes(engine);
            let camp = camp(engine);
            let able = |band: &Band, people: &People| {
                let members = band.members.iter();
                members
                    .filter(|m| people.get(m.who).health != Health::Down)
                    .count()
            };
            let left = able(band, people);
            if left < least {
                band.driven_off = true;
            }
            // One of the reserve comes up for one who fell.
            if self.reserves > 0
                && !engine.is_spent()
                && tick >= self.sent + NEXT * u64::from(TICK_HZ)
                && let Some(gone) = band
                    .members
                    .iter_mut()
                    .enumerate()
                    .find(|(_, m)| people.get(m.who).health == Health::Down)
            {
                let (index, gone) = gone;
                self.reserves -= 1;
                self.sent = tick;
                let at = Vector(camp.0, ground(camp), camp.2);
                *gone = Member {
                    who: people.add(Side::Besiegers, trade(index, band.party), at, 0.0),
                    at_work: false,
                    bound: 0,
                    over: false,
                };
            }
            if band.driven_off && able(band, people) > least {
                band.driven_off = false;
            }
            // A tower's people have always waited where it is chosen to go from: nobody on the walls
            // is to see them change places because the player has thought better of it.
            if engine.as_tower().is_some() && engine.state() == EngineState::Camped {
                let old = std::mem::replace(&mut band.camp, camp);
                if (camp - old).length() > 0.1 {
                    for (index, member) in band.members.iter().enumerate() {
                        let person = people.get_mut(member.who);
                        if person.is_able() && (person.at - old - gathered(index)).length() < 6.0 {
                            let to = camp + gathered(index);
                            person.at = Vector(to.0, ground(to), to.2);
                        }
                    }
                }
            }
            // The ram's people come up to it only when it is to go.
            let waits = engine.state() == EngineState::Camped;
            let wrecked = engine.as_tower().is_some_and(crate::Tower::is_spent);
            let sheltered = waits || band.driven_off || wrecked;
            let places = places(engine);
            // Once its bridge is down whoever is left moves up to it.
            let moves_up = engine.state() == EngineState::Bridged;
            let mut rank = 0;
            for (index, member) in band.members.iter_mut().enumerate() {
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
                let far = people.get(member.who).at - to;
                let far = libm::hypotf(far.0, far.2);
                let at = people.get(member.who).at;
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
                if people.step(member.who, to, pace) && !leaves {
                    member.at_work = !sheltered;
                    let doing = if sheltered {
                        Doing::Watch
                    } else {
                        people.get_mut(member.who).facing = facing;
                        doing
                    };
                    people.begin(member.who, doing, tick);
                } else if climbs {
                    // One who only moves up along a floor stays at hand.
                    let level = up.abs() < 0.5 && !leaves;
                    let doing = if level { Doing::Walk } else { Doing::Climb };
                    people.get_mut(member.who).facing = facing;
                    people.begin(member.who, doing, tick);
                    member.at_work &= level;
                } else if far > 0.6 {
                    let at = people.get(member.who).at;
                    people.get_mut(member.who).at.1 = ground(at);
                    let doing = if pace > WALK { Doing::Run } else { Doing::Walk };
                    people.begin(member.who, doing, tick);
                    member.at_work &= far < 1.5;
                }
                let person = people.get_mut(member.who);
                if person.health == Health::Wounded && sheltered && far < 1.0 {
                    member.bound += 1;
                    if member.bound >= BINDING {
                        (person.health, member.bound) = (Health::Fit, 0);
                    }
                } else {
                    member.bound = 0;
                }
            }
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(u64::from(self.reserves));
        for band in &self.bands {
            hasher.word(u64::from(band.driven_off));
            for member in &band.members {
                hasher.word(
                    member.who as u64
                        | u64::from(member.bound) << 32
                        | u64::from(member.at_work) << 60
                        | u64::from(member.over) << 61,
                );
            }
        }
    }
}
