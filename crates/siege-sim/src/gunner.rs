//! A gunner that plays a siege by itself, as someone who knows the engine would: it looks where
//! a side is lowest and lays the next stone there. The checks use it to see that every castle
//! can be won with its stones.

use crate::engine::EngineState;
use crate::garrison::works::Mending;
use crate::math::{Vector, turn};
use crate::scenario::Scenario;
use crate::siege::{Command, Outcome, Siege};
use crate::stretch::{Lands, Stance};
use crate::structure::{Blueprint, PassageKind};

/// The settings of a shot: heading, counterweight and release, in their units.
pub type Aim = [f32; 3];

/// The commands that turn `siege`'s engine to `aim`.
#[must_use]
pub fn turns(siege: &Siege, aim: Aim) -> Vec<Command> {
    aim.into_iter()
        .zip(siege.engine().settings())
        .enumerate()
        .map(|(setting, (value, known))| {
            #[allow(clippy::cast_possible_truncation)]
            let steps = ((value - known.value) / known.step).round() as i16;
            Command::Adjust {
                engine: 0,
                setting,
                steps,
            }
        })
        .collect()
}

/// Where stones of many settings fly, tried out on an empty field.
#[derive(Clone, Debug)]
pub struct Practice {
    /// Each shot's settings, and how far out and how high it was from tick to tick.
    flights: Vec<(Aim, Vec<(f32, f32)>)>,
}

impl Practice {
    /// Throws one stone for every setting of a coarse grid.
    #[must_use]
    pub fn new() -> Self {
        let empty = Scenario {
            structure: Blueprint::default(),
            ..Scenario::practice()
        };
        let mut flights = Vec::new();
        for weight in [6.0, 7.0, 8.0, 9.0, 10.0, 12.0] {
            for release in 0..36u8 {
                let aim = [0.0, weight, f32::from(release)];
                let mut siege = Siege::new(empty.clone());
                let commands = turns(&siege, aim);
                siege.tick(&commands);
                siege.tick(&[Command::Act { engine: 0 }]);
                while !siege.shots()[0].landed && siege.ticks() < 1200 {
                    siege.tick(&[]);
                }
                let foot = siege.engine().stand().0;
                let path = &siege.shots()[0].path;
                flights.push((aim, path.iter().map(|&at| (foot.2 - at.2, at.1)).collect()));
            }
        }
        Self { flights }
    }

    /// The settings whose stone passes nearest to `height` above the engine's foot, `far` out,
    /// rather on its way down than up, and of equals the flattest and hardest thrown.
    #[must_use]
    pub fn lay(&self, far: f32, height: f32) -> Aim {
        let miss = |(aim, path): &(Aim, Vec<(f32, f32)>)| {
            let pair = path.windows(2).find(|pair| pair[1].0 >= far)?;
            let share = (far - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-3);
            let passes = pair[0].1 + (pair[1].1 - pair[0].1) * share;
            let slope = (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0).max(1e-3);
            let awkward = if slope > 0.0 { 5.0 } else { -0.3 * slope };
            Some((passes - height).abs() + awkward - 0.04 * aim[1])
        };
        self.flights
            .iter()
            .filter_map(|flight| Some((miss(flight)?, flight.0)))
            .fold((f32::INFINITY, [0.0, 7.0, 20.0]), |best, tried| {
                if tried.0 < best.0 { tried } else { best }
            })
            .1
    }
}

impl Default for Practice {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the gunner walks its fire around its mark: along the wall and up, in metres.
const WALK: [(f32, f32); 4] = [(0.0, 0.0), (0.5, 0.3), (-0.5, -0.3), (0.0, 0.6)];

/// What of the garrison the gunner takes heed of. Leaving one out shows what it is worth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heeds {
    /// Stands back from many bows, hangs hides on the ram and takes it back before its crew is spent.
    pub archers: bool,
    /// Brings down the engines on the towers first.
    pub throwers: bool,
    /// Shoots at what has been barred again, and gives nobody the time to do it.
    pub mending: bool,
    /// Hangs wet hides on the siege tower.
    pub fire: bool,
    /// Pushes a siege tower no faster than a slope allows.
    pub slope: bool,
    /// Clears the stretch it is bound for before it lets the bridge down.
    pub stretch: bool,
}

impl Heeds {
    pub const ALL: Self = Self {
        archers: true,
        throwers: true,
        mending: true,
        fire: true,
        slope: true,
        stretch: true,
    };
    pub const NONE: Self = Self {
        archers: false,
        throwers: false,
        mending: false,
        fire: false,
        slope: false,
        stretch: false,
    };
}

/// So many stones at most are thrown at one engine on a tower, and so many kept for the wall.
const AT_A_THROWER: usize = 3;
const FOR_THE_WALL: u16 = 3;
/// How far to the side the engine can throw from where it stands (degrees).
const ASIDE: f32 = 19.5;

/// The next shot from the engine's station: at an engine on a tower that is in its way, or else
/// at what is lowest in the wall ahead.
#[must_use]
pub fn next_shot(siege: &Siege, practice: &Practice, heeds: Heeds) -> Aim {
    if heeds.throwers
        && siege.stones() > FOR_THE_WALL
        && let Some(aim) = at_a_thrower(siege, practice)
    {
        return aim;
    }
    aim_at(siege, practice, at_the_wall(siege, heeds))
}

/// What the next stone is for where the engine stands: whoever bars the way, what they have barred it
/// with, or the lowest stretch of what is ahead.
fn at_the_wall(siege: &Siege, heeds: Heeds) -> Vector {
    let station = siege.scenario().stations[siege.station()];
    let passages = &siege.scenario().structure.passages;
    let passage = &passages[station.passage];
    let breach = siege.breaches()[station.passage];
    let (beside, over) = WALK[siege.shots().len() % WALK.len()];
    let turned = turn(passage.yaw);
    // Whoever is barring the way is shot at over what is left of the wall…
    let mending = siege.garrison().works().iter().find(|work| {
        matches!(work.what, Mending::Barricade { passage, .. } if passage == station.passage)
    });
    if heeds.mending
        && let Some(work) = mending
    {
        return work.at + Vector(0.0, 1.0, 0.0);
    }
    // …and what they have barred, itself.
    let barred = siege.garrison().barricades().iter();
    let mut barred =
        barred.filter(|barricade| heeds.mending && barricade.passage == station.passage);
    // The doors hang behind the arch. A wall is hit under the top of what still stands, so what
    // is above comes down with it.
    let (mark, height, depth) = match (barred.next_back(), passage.kind) {
        (Some(barricade), _) => {
            let at = barricade.pose.position;
            // Rather through its foot than over it.
            let height = barricade.foot + 0.5 + over;
            (Vector(at.0, passage.centre.1, at.2), height, 0.0)
        }
        (_, PassageKind::Gate) if breach.height > 3.0 => {
            (passage.centre, 1.7 + over / 2.0, -passage.half_depth / 2.0)
        }
        _ => {
            // Into the middle of a wall that is whole, for its ends lean on the towers; then at what
            // still bars the gap, not through where nothing is left.
            let whole = breach.height > 0.97 * siege.whole(station.passage);
            let along = if whole { 0.0 } else { breach.bar };
            let mark = passage.centre + turned.rotate(Vector(along, 0.0, 0.0));
            (
                mark,
                (breach.height * 0.4 + over).max(1.0),
                passage.half_depth,
            )
        }
    };
    mark + turned.rotate(Vector(beside, 0.0, depth)) + Vector(0.0, height, 0.0)
}

/// The shot from where the engine stands that comes down on `mark`.
#[must_use]
pub fn aim_at(siege: &Siege, practice: &Practice, mark: Vector) -> Aim {
    let station = siege.scenario().stations[siege.station()];
    let foot = siege.engine().stand().0;
    let off = mark - foot;
    let far = libm::hypotf(off.0, off.2);
    let ahead = crate::math::forward(station.towards);
    let right = crate::math::right(station.towards);
    let mut aim = practice.lay(far, off.1);
    // Tried out with light stones: a heavier one takes as much more weight.
    if let crate::Engine::Trebuchet(trebuchet) = siege.engine() {
        aim[1] *= trebuchet.heavier();
    }
    aim[0] = libm::atan2f(off.dot(right), off.dot(ahead)).to_degrees();
    aim
}

/// At the nearest engine on a tower that can be reached from here.
fn at_a_thrower(siege: &Siege, practice: &Practice) -> Option<Aim> {
    let throwers = siege.garrison().throwers().iter();
    let tried = siege.shots().len();
    let aims = throwers
        .filter(|thrower| !thrower.is_lost())
        .map(|thrower| {
            let (beside, over) = WALK[tried % WALK.len()];
            let mark = thrower.at + Vector(beside, 0.5 + 0.5 * over, 0.0);
            (
                aim_at(siege, practice, mark),
                (thrower.at - siege.engine().stand().0).length(),
            )
        });
    let near = aims
        .filter(|(aim, _)| aim[0].abs() < ASIDE)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    near.filter(|_| tried < AT_A_THROWER * siege.garrison().throwers().len())
        .map(|(aim, _)| aim)
}

/// Plays `siege` with its trebuchet alone from where that stands, until it is decided or the last
/// stone has come to rest; `lay` gives each shot.
pub fn besiege(siege: &mut Siege, mut lay: impl FnMut(&Siege) -> Aim) {
    let mut loosed = 0;
    while siege.outcome() == Outcome::Playing {
        let commands = throw(siege, &mut loosed, false, None, &mut |siege, _| lay(siege));
        if siege.stones() == 0 && siege.ticks() > loosed + 1600 {
            break;
        }
        siege.tick(&commands);
    }
}

/// The next shot's commands once the last stone is down and still, or after a while; at once when
/// it is hurried.
fn throw(
    siege: &Siege,
    loosed: &mut u64,
    hurried: bool,
    mark: Option<Vector>,
    lay: &mut impl FnMut(&Siege, Option<Vector>) -> Aim,
) -> Vec<Command> {
    let waited = siege.ticks() - *loosed;
    let still = siege.shots().is_empty() || waited > 300 && (hurried || siege.field().at_rest());
    let manned = siege.besiegers().hands(siege.people(), 0) > 0.0;
    let ready = siege.engine().state() == EngineState::Ready && manned;
    if !ready || !still && waited <= 900 {
        return Vec::new();
    }
    *loosed = siege.ticks();
    let mut commands = turns(siege, lay(siege, mark));
    commands.push(Command::Act { engine: 0 });
    commands
}

/// A crew that works the ram.
#[derive(Clone, Copy, Debug)]
pub struct Crew {
    /// How far it draws back (m), how heavy a trunk it hangs (t) and how far its hides hang down (m).
    pub ram: [f32; 3],
    /// How long before the strike it heaves (s); never if none.
    pub heave: Option<f32>,
}

impl Crew {
    /// Knows its work.
    pub const GOOD: Self = Self {
        ram: [1.0, 1.6, 1.2],
        heave: Some(0.3),
    };
    /// Taps at the door.
    pub const POOR: Self = Self {
        ram: [0.3, 1.2, 0.0],
        heave: None,
    };

    /// What it does this tick: brings the ram up, strikes as soon as the beam is drawn, heaves.
    #[must_use]
    pub fn work(&self, siege: &Siege) -> Vec<Command> {
        let Some((engine, ram)) = siege.ram() else {
            return Vec::new();
        };
        let act = Command::Act { engine };
        match ram.state() {
            EngineState::Camped => {
                let settings = self.ram.into_iter().zip(ram.settings()).enumerate();
                settings
                    .map(|(setting, (value, known))| Command::Adjust {
                        engine,
                        setting,
                        #[allow(clippy::cast_possible_truncation)]
                        steps: ((value - known.value) / known.step).round() as i16,
                    })
                    .chain([act])
                    .collect()
            }
            EngineState::Ready => vec![act],
            EngineState::Throwing if !ram.has_heaved() => {
                let left = ram.until_strike(siege.field());
                let now = left.zip(self.heave).is_some_and(|(left, at)| left <= at);
                if now { vec![act] } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }
}

/// How a siege tower is set up: the stretch's number, and then
/// how high its bridge is, how many go over it and how many layers of hides it wears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    pub stretch: usize,
    pub bridge: f32,
    pub party: f32,
    pub hides: f32,
}

impl Approach {
    /// The commands that set the tower up so.
    #[must_use]
    pub fn commands(&self, siege: &Siege) -> Vec<Command> {
        let Some((engine, tower)) = siege.tower() else {
            return Vec::new();
        };
        #[allow(clippy::cast_precision_loss)]
        let stretch = self.stretch as f32 + 1.0;
        let values = [stretch, self.bridge, self.party, self.hides];
        let settings = values.into_iter().zip(tower.settings()).enumerate();
        settings
            .map(|(setting, (value, known))| Command::Adjust {
                engine,
                setting,
                #[allow(clippy::cast_possible_truncation)]
                steps: ((value - known.value) / known.step).round() as i16,
            })
            .collect()
    }
}

/// A garrison this large sets fire to two layers of hides.
const MANY_BOWS: usize = 25;

/// The best way for a siege tower, as far as it can be told before it goes: a stretch its bridge
/// reaches, up the gentlest slope and with the fewest who can turn on it. None if there is none.
#[must_use]
pub fn approach(siege: &Siege, heeds: Heeds) -> Option<Approach> {
    let (_, tower) = siege.tower()?;
    let stretches = tower.stretches().iter().enumerate();
    let mut ways: Vec<(f32, Approach)> = Vec::new();
    for (index, stretch) in stretches {
        // Tried out on a siege of its own: nobody sees it.
        let mut tried: Option<(f32, Approach)> = None;
        for step in 0..9u8 {
            let way = Approach {
                stretch: index,
                bridge: 3.6 + 0.6 * f32::from(step),
                party: 8.0,
                hides: if heeds.fire { 2.0 } else { 0.0 },
            };
            let prospect = tower
                .tried(way)
                .prospect(stretch.walk + crate::stretch::PARAPET_HEIGHT, true);
            // Who does not look at the slope finds out there.
            let bad = prospect.lands != Lands::Well || prospect.footing == Stance::Tips;
            if heeds.slope && bad {
                continue;
            }
            // Just over the battlements is best: over them whether they stand or not.
            let hinge = if heeds.slope {
                prospect.hinge
            } else {
                way.bridge
            };
            let over = hinge - prospect.top;
            let miss = (over - 0.35).abs();
            if tried.is_none_or(|(known, _)| miss < known) {
                tried = Some((miss, way));
            }
        }
        let Some((_, mut way)) = tried else {
            continue;
        };
        let top = stretch.walk + crate::stretch::PARAPET_HEIGHT;
        let prospect = tower.tried(way).prospect(top, true);
        let steady = |way: &Approach| {
            !heeds.slope || tower.tried(*way).prospect(top, true).footing == Stance::Steady
        };
        // Many bows send more fire than two layers keep off. Where the ground makes the tower
        // top-heavy, rather fewer people in its top than fewer hides.
        let many = siege.garrison().strength(siege.people()).1 >= MANY_BOWS;
        let layers: &[f32] = match (heeds.fire, many) {
            (false, _) => &[0.0],
            (true, false) => &[2.0],
            (true, true) => &[3.0, 2.0],
        };
        let found = layers
            .iter()
            .flat_map(|&hides| {
                [8.0, 6.0].map(|party| Approach {
                    party,
                    hides,
                    ..way
                })
            })
            .find(steady);
        let stands = found.is_some();
        way = found.unwrap_or(Approach { party: 6.0, ..way });
        let foot = stretch.route.to.origin;
        #[allow(clippy::cast_precision_loss)]
        let against = 3.0 * crate::scout::raking(siege, foot) as f32
            + if siege.is_wet(foot) { 3.0 } else { 0.0 }
            + if heeds.slope {
                4.0 * prospect.steepest + if stands { 0.0 } else { 2.0 }
            } else {
                0.0
            };
        ways.push((against, way));
    }
    ways.into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, way)| way)
}

/// How the gunner goes about a castle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Stones alone, from the station numbered so.
    Stones(usize),
    /// The ram alone.
    Ram,
    /// The ram at the gate while the stones fall on a wall, clear of it.
    Both,
    /// The siege tower alone.
    Tower,
    /// Stones on the stretch the tower is bound for, the ram to draw the garrison to the gate, and
    /// then the tower.
    All,
    /// [`Plan::All`] without its tower: stones at the garrison's people and engines, then at the
    /// wall, and the ram. What this wins, the tower is not needed for.
    Sweep,
    /// Stones and the tower, without the ram.
    Cover,
    /// The ram and the tower, without a stone.
    Press,
    /// Everything, one after the other: the stones, then the ram, then the tower.
    InTurn,
    /// Whatever the castle invites to by its [`crate::Scout`]: stones on a wall, stones and then the ram, or
    /// stones and the tower.
    Read,
}

/// Where stones serve a plan best that leaves the gate to the ram: at a side with an engine on a
/// tower in reach, if that is heeded.
fn side(siege: &Siege, heeds: Heeds) -> usize {
    let stations = &siege.scenario().stations;
    let sees = |station: &crate::Station| {
        siege.garrison().throwers().iter().any(|thrower| {
            let off = thrower.at - station.foot;
            let ahead = crate::math::forward(station.towards);
            let right = crate::math::right(station.towards);
            let aside = libm::atan2f(off.dot(right), off.dot(ahead));
            aside.abs().to_degrees() < ASIDE
        })
    };
    let sides = 1..stations.len();
    sides
        .clone()
        .find(|&index| heeds.throwers && sees(&stations[index]))
        .or(sides.clone().next())
        .unwrap_or(0)
}

/// Whether there are more stones than the wall takes, and half as many again: it takes what the scout says
/// only two times in three.
fn spares_stones(siege: &Siege) -> bool {
    let takes = siege.scout().wall.map_or(0.0, |way| way.needs.stones);
    f32::from(siege.stones()) > 1.5 * takes + 1.0
}

/// Whether the ram should go back while it still can: more of its people are hurt than fit, and it
/// is not at the gate yet.
fn spares(siege: &Siege, engine: usize) -> bool {
    let muster = siege.besiegers().muster(siege.people(), engine);
    let far = siege.ram().map_or(0.0, |(_, ram)| ram.way().0);
    far > HALF_WAY && muster.wounded > muster.fit
}

/// Whether those who brought the ram back have left it for the camp. Sent out again at once, the same wounded would go, while
/// others who are fit sit in camp.
fn is_relieved(siege: &Siege, engine: usize) -> bool {
    let muster = siege.besiegers().muster(siege.people(), engine);
    muster.fit + muster.wounded == 0
}

/// Whether the ram had better wait in its camp: for wounds to be bound up, and as long as there are
/// stones to thin those on the walls with. Not when the day is getting short.
fn waits(siege: &Siege, stones_too: bool) -> bool {
    if siege.daylight().is_some_and(|left| left < FOR_THE_RAM) {
        return false;
    }
    let (fit, hurt) = siege.besiegers().resting(siege.people());
    let garrison = siege.garrison();
    let threats = garrison.throwers().iter().any(|thrower| !thrower.is_lost());
    let gate = siege.scenario().structure.gate.map(|gate| gate.frame);
    let bows = gate.map_or(0, |gate| {
        let before = gate.origin + turn(gate.yaw).rotate(Vector::Z * HALF_WAY);
        garrison.archers_on(siege.people(), before)
    });
    let thick = threats || bows >= TOO_MANY;
    fit < 8 && hurt > 0 || stones_too && siege.stones() > FOR_THE_WALL && thick
}
/// What the way to the gate and the blows on it take of a day (seconds), with a crew relieved on the way. With 150 a
/// company with twelve stones threw them for so long that the ram came at dusk: 26 people took 31 of 38 seats, and
/// 37 with 190 or 230.
const FOR_THE_RAM: f32 = 210.0;
const HALF_WAY: f32 = 14.0;
/// So many bows on the last stretch before the gate are worth waiting for.
const TOO_MANY: usize = 9;

/// The next shot at a place somebody has chosen, or else where [`next_shot`] would throw.
#[must_use]
pub fn shot_at(siege: &Siege, practice: &Practice, heeds: Heeds, mark: Option<Vector>) -> Aim {
    match mark {
        Some(mark) => aim_at(siege, practice, mark),
        None => next_shot(siege, practice, heeds),
    }
}

/// How far beside the bridge a stone may fall once the tower is near (metres).
const BESIDE: f32 = 3.4;

/// Those of the garrison on the stretch the tower is set for, as far along it from the bridge.
fn on_the_stretch(siege: &Siege) -> Vec<(Vector, f32)> {
    let Some((_, tower)) = siege.tower() else {
        return Vec::new();
    };
    let stretch = tower.stretch();
    let to = stretch.route.to;
    let soldiers = siege.garrison().soldiers().iter();
    soldiers
        .map(|soldier| &siege.people().all()[soldier.who])
        .filter(|person| person.is_able())
        .filter_map(|person| {
            let off = turn(-to.yaw).rotate(person.at - to.origin);
            let there = off.0.abs() < stretch.half_length
                && (off.1 - stretch.walk).abs() < 0.8
                && off.2.abs() < 1.2;
            there.then_some((person.at, off.0))
        })
        .collect()
}

/// Plays a siege by a plan, tick by tick.
#[derive(Clone, Debug)]
pub struct Captain {
    plan: Plan,
    crew: Crew,
    heeds: Heeds,
    /// When it last threw, and when it last had means left.
    loosed: u64,
    busy: u64,
    /// How the tower goes, and whether it has been sent.
    approach: Option<Approach>,
    sent: bool,
    /// The plan has been set up.
    begun: bool,
}

/// So many bows are worth standing back from.
const MANY: usize = 4;
/// The gunner gives up after so many ticks.
const LONGEST: u64 = 60 * 60 * 15;

impl Captain {
    #[must_use]
    pub fn new(plan: Plan, crew: Crew, heeds: Heeds) -> Self {
        let mut crew = crew;
        if !heeds.archers {
            crew.ram[2] = 0.0;
        }
        Self {
            plan,
            crew,
            heeds,
            loosed: 0,
            busy: 0,
            approach: None,
            sent: false,
            begun: false,
        }
    }

    /// What it does this tick; none once the siege is decided or the plan's means are spent.
    pub fn commands(
        &mut self,
        siege: &Siege,
        lay: &mut impl FnMut(&Siege, Option<Vector>) -> Aim,
    ) -> Option<Vec<Command>> {
        if siege.outcome() != Outcome::Playing {
            return None;
        }
        if !std::mem::replace(&mut self.begun, true) {
            if self.plan == Plan::Read {
                self.plan = siege.scout().plan();
            }
            if matches!(
                self.plan,
                Plan::Tower | Plan::All | Plan::Sweep | Plan::Cover | Plan::Press | Plan::InTurn
            ) {
                self.approach = self.approach.or_else(|| approach(siege, self.heeds));
            }
            return Some(self.set_up(siege));
        }
        let (plan, heeds) = (self.plan, self.heeds);
        if plan == Plan::InTurn {
            return self.in_turn(siege, lay);
        }
        let mut commands = Vec::new();
        // As long as the tower can still do it, the stones serve it.
        let tower = siege.tower().filter(|_| self.approach.is_some());
        let tower = tower.filter(|&(engine, _)| !siege.is_out(engine));
        if matches!(plan, Plan::Stones(_) | Plan::Both)
            || matches!(plan, Plan::All | Plan::Cover) && tower.is_none()
        {
            // Whoever goes through a wall has stones for that, and hardly any for the engines on the
            // towers, which do little to a crew behind its mantlets.
            let wall = matches!(plan, Plan::Stones(station) if station > 0);
            let mark = (wall && !spares_stones(siege)).then(|| at_the_wall(siege, heeds));
            commands.extend(throw(siege, &mut self.loosed, heeds.mending, mark, lay));
        } else if matches!(plan, Plan::All | Plan::Sweep | Plan::Cover) {
            let mark = self.mark(siege);
            if mark.is_some() || plan == Plan::Sweep {
                commands.extend(throw(siege, &mut self.loosed, true, mark, lay));
            }
        }
        let tower = tower.filter(|_| plan != Plan::Sweep);
        if let Some((engine, tower)) = tower {
            commands.extend(self.lead(siege, engine, tower));
        }
        let ram = siege.ram().filter(|_| {
            // It goes when the tower is well on its way, to keep the garrison at the gate.
            let near = |tower: &crate::Tower| tower.way().0 < 30.0;
            matches!(plan, Plan::Ram | Plan::Both | Plan::Sweep)
                || matches!(plan, Plan::All | Plan::Press)
                    && tower.is_none_or(|(_, tower)| self.sent && near(tower))
        });
        if let Some((engine, ram)) = ram {
            let camped = ram.state() == EngineState::Camped;
            let stones_too = matches!(plan, Plan::Both | Plan::Sweep) && !siege.is_out(0);
            let storms = matches!(plan, Plan::All | Plan::Press) && tower.is_some();
            let waits = || waits(siege, stones_too);
            if heeds.archers && !camped && spares(siege, engine) {
                if !ram.is_going_back() {
                    commands.push(Command::Withdraw { engine });
                }
            } else if storms
                || !(heeds.archers && camped && (!is_relieved(siege, engine) || waits()))
            {
                // The stones have done what they can for the tower: their people go to the ram.
                if storms && camped && !siege.can_be_worked(engine) {
                    commands.push(Command::Withdraw { engine: 0 });
                }
                commands.extend(self.crew.work(siege));
            }
        }
        let works = |engine| !siege.is_out(engine);
        let throws = !matches!(plan, Plan::Ram | Plan::Tower | Plan::Press) && works(0);
        if throws || ram.is_some_and(|(engine, _)| works(engine)) || tower.is_some() {
            self.busy = siege.ticks();
        }
        let over = siege.ticks() > self.busy.max(self.loosed) + 1600 || siege.ticks() > LONGEST;
        (!over).then_some(commands)
    }

    /// One engine after the other: each has all the people until it can do no more.
    fn in_turn(
        &mut self,
        siege: &Siege,
        lay: &mut impl FnMut(&Siege, Option<Vector>) -> Aim,
    ) -> Option<Vec<Command>> {
        if siege.ticks() > LONGEST {
            return None;
        }
        if !siege.is_out(0) {
            return Some(throw(
                siege,
                &mut self.loosed,
                self.heeds.mending,
                None,
                lay,
            ));
        }
        if let Some((engine, _)) = siege.ram().filter(|&(engine, _)| !siege.is_out(engine)) {
            if self.heeds.archers && spares(siege, engine) {
                return Some(vec![Command::Withdraw { engine }]);
            }
            let hurt = siege.besiegers().resting(siege.people()).1 > 0;
            let camped = siege.engines()[engine].state() == EngineState::Camped;
            if camped && (hurt || !is_relieved(siege, engine)) {
                return Some(Vec::new());
            }
            return Some(self.crew.work(siege));
        }
        let (engine, tower) = siege.tower().filter(|&(engine, _)| !siege.is_out(engine))?;
        Some(self.lead(siege, engine, tower).into_iter().collect())
    }

    /// The place of the trebuchet that looks at the stretch the tower is meant for.
    fn before_the_stretch(&self, siege: &Siege) -> usize {
        let Some((approach, (_, tower))) = self.approach.zip(siege.tower()) else {
            return side(siege, self.heeds);
        };
        let passage = tower.stretches()[approach.stretch].passage;
        let stations = siege.scenario().stations.iter();
        let mut numbered = stations.enumerate();
        numbered
            .find(|(_, station)| station.passage == passage)
            .map_or(0, |(index, _)| index)
    }

    /// Where the next stone helps the tower: an engine that can turn on it, or somebody on its
    /// stretch, over the battlements so that the walk stays whole.
    fn mark(&self, siege: &Siege) -> Option<Vector> {
        let (_, tower) = siege.tower()?;
        let station = siege.scenario().stations[siege.station()];
        let foot = siege.engine().stand().0;
        let sees = |at: Vector| {
            let off = at - foot;
            let ahead = crate::math::forward(station.towards);
            let right = crate::math::right(station.towards);
            let aside = libm::atan2f(off.dot(right), off.dot(ahead));
            aside.abs().to_degrees() < ASIDE
        };
        let throwers = siege.garrison().throwers();
        let tried = siege.shots().len() < AT_A_THROWER * throwers.len();
        let (beside, over) = WALK[siege.shots().len() % WALK.len()];
        let mut threats = throwers.iter().filter(|t| !t.is_lost() && sees(t.at));
        if self.heeds.throwers
            && tried
            && let Some(thrower) = threats.next()
        {
            return Some(thrower.at + Vector(beside, 0.5 + 0.5 * over, 0.0));
        }
        if !self.heeds.stretch {
            return None;
        }
        let near = self.sent && tower.way().0 < 30.0;
        let there = on_the_stretch(siege).into_iter();
        there
            .filter(|&(at, aside)| sees(at) && (!near || aside.abs() > BESIDE))
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(at, _)| at + Vector(0.0, 1.2, 0.0))
    }

    /// Sends the tower once no engine can turn on it any more, and lets its bridge down when it is
    /// there: the stones clear its stretch while it rolls.
    fn lead(&mut self, siege: &Siege, engine: usize, tower: &crate::Tower) -> Option<Command> {
        let helps = matches!(self.plan, Plan::All | Plan::Cover) && !siege.is_out(0);
        match tower.state() {
            EngineState::Camped => {
                let waits = helps && siege.stones() > FOR_THE_WALL;
                let settled = siege.engine().loaded().is_some();
                let ready = !waits || self.mark_is_no_engine(siege) && settled;
                self.sent |= ready;
                ready.then_some(Command::Act { engine })
            }
            EngineState::Ready => Some(Command::Act { engine }),
            _ => None,
        }
    }

    /// Whether no engine is left that the stones could still silence.
    fn mark_is_no_engine(&self, siege: &Siege) -> bool {
        let throwers = siege.garrison().throwers();
        !self.heeds.throwers
            || throwers
                .iter()
                .all(crate::garrison::thrower::Thrower::is_lost)
            || siege.shots().len() >= AT_A_THROWER * throwers.len()
    }

    /// The engine hauled to where the plan wants it, and out of most bows' reach.
    fn set_up(&self, siege: &Siege) -> Vec<Command> {
        let station = match self.plan {
            Plan::Stones(station) => station,
            Plan::Ram | Plan::Tower | Plan::Press | Plan::Read => 0,
            Plan::Both | Plan::InTurn => side(siege, self.heeds),
            Plan::All | Plan::Sweep | Plan::Cover => self.before_the_stretch(siege),
        };
        let mut commands = Vec::new();
        if let Some(approach) = self.approach.filter(|_| self.plan != Plan::Sweep) {
            commands.extend(approach.commands(siege));
        }
        if station > 0 {
            commands.push(Command::Haul { station });
        }
        // Whoever throws nothing leaves its people to the others.
        if matches!(self.plan, Plan::Ram | Plan::Tower | Plan::Press) {
            commands.push(Command::Withdraw { engine: 0 });
        }
        // Out of the reach of most bows, where there are many.
        let (foot, heading) = (
            siege.scenario().stations[station].foot,
            siege.scenario().stations[station].towards,
        );
        let bows = |back: f32| {
            let at = foot - crate::math::forward(heading) * back;
            siege.garrison().archers_on(siege.people(), at)
        };
        if self.heeds.archers
            && !matches!(self.plan, Plan::Ram | Plan::Tower | Plan::Press)
            && bows(0.0) >= MANY
        {
            commands.push(Command::Adjust {
                engine: 0,
                setting: 3,
                steps: 2,
            });
        }
        commands
    }
}

/// Plays `siege` by `plan` until it is decided or the plan's means are spent.
pub fn carry_out(
    siege: &mut Siege,
    plan: Plan,
    crew: Crew,
    heeds: Heeds,
    mut lay: impl FnMut(&Siege) -> Aim,
) {
    let mut captain = Captain::new(plan, crew, heeds);
    while let Some(commands) = captain.commands(siege, &mut |siege, _| lay(siege)) {
        siege.tick(&commands);
    }
}
