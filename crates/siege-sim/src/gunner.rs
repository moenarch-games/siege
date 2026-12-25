//! A gunner that plays a siege by itself, as someone who knows the engine would: it looks where
//! a side is lowest and lays the next stone there. The checks use it to see that every castle
//! can be won with its stones.

use crate::engine::EngineState;
use crate::garrison::works::Mending;
use crate::math::{Vector, turn};
use crate::scenario::Scenario;
use crate::siege::{Command, Outcome, Siege};
use crate::structure::{Blueprint, PassageKind};

/// The settings of a shot: heading, counterweight, sling and release, in their units.
pub type Aim = [f32; 4];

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
                let aim = [0.0, weight, 6.0, f32::from(release)];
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
            .fold((f32::INFINITY, [0.0, 7.0, 6.0, 20.0]), |best, tried| {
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
    /// Puts up all mantlets, hangs hides on the ram and takes it back before its crew is spent.
    pub archers: bool,
    /// Brings down the engines on the towers first.
    pub throwers: bool,
    /// Shoots at what has been barred again, and gives nobody the time to do it.
    pub mending: bool,
}

impl Heeds {
    pub const ALL: Self = Self {
        archers: true,
        throwers: true,
        mending: true,
    };
    pub const NONE: Self = Self {
        archers: false,
        throwers: false,
        mending: false,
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
        return aim_at(siege, practice, work.at + Vector(0.0, 1.0, 0.0));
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
        _ => (
            breach.position(passages),
            (breach.height * 0.55 + over).max(1.0),
            passage.half_depth,
        ),
    };
    let mark = mark + turned.rotate(Vector(beside, 0.0, depth));
    aim_at(siege, practice, mark + Vector(0.0, height, 0.0))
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
        let commands = throw(siege, &mut loosed, false, &mut lay);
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
    lay: &mut impl FnMut(&Siege) -> Aim,
) -> Vec<Command> {
    let waited = siege.ticks() - *loosed;
    let still = siege.shots().is_empty() || waited > 300 && (hurried || siege.field().at_rest());
    if siege.engine().state() != EngineState::Ready || !still && waited <= 900 {
        return Vec::new();
    }
    *loosed = siege.ticks();
    let mut commands = turns(siege, lay(siege));
    commands.push(Command::Act { engine: 0 });
    commands
}

/// A crew that works the ram.
#[derive(Clone, Copy, Debug)]
pub struct Crew {
    /// How far it draws back (m), how heavy a trunk it hangs (t), where it strikes (m) and how far
    /// its hides hang down (m).
    pub ram: [f32; 4],
    /// How long before the strike it heaves (s); never if none.
    pub heave: Option<f32>,
}

impl Crew {
    /// Knows its work.
    pub const GOOD: Self = Self {
        ram: [1.0, 1.6, 0.0, 1.2],
        heave: Some(0.3),
    };
    /// Taps at the door.
    pub const POOR: Self = Self {
        ram: [0.3, 1.2, 0.6, 0.0],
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

/// How the gunner goes about a castle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Stones alone, from the station numbered so.
    Stones(usize),
    /// The ram alone.
    Ram,
    /// The ram at the gate while the stones fall on a wall, clear of it.
    Both,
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

/// Whether the ram should go back while it still can: more of its people are hurt than fit, and it
/// is not at the gate yet.
fn spares(siege: &Siege, engine: usize) -> bool {
    let muster = siege.besiegers().muster(siege.people(), engine);
    let far = siege.ram().map_or(0.0, |(_, ram)| ram.way().0);
    far > HALF_WAY && muster.wounded > muster.fit
}

/// Whether the ram had better wait in its camp: for wounds to be bound up, and as long as there are
/// stones to thin those on the walls with.
fn waits(siege: &Siege, engine: usize, stones_too: bool) -> bool {
    let muster = siege.besiegers().muster(siege.people(), engine);
    let garrison = siege.garrison();
    let threats = garrison.throwers().iter().any(|thrower| !thrower.is_lost());
    let gate = siege.scenario().structure.gate.map(|gate| gate.frame);
    let bows = gate.map_or(0, |gate| {
        let before = gate.origin + turn(gate.yaw).rotate(Vector::Z * HALF_WAY);
        garrison.archers_on(siege.people(), before)
    });
    let thick = threats || bows >= TOO_MANY;
    muster.wounded > 0 || stones_too && siege.stones() > FOR_THE_WALL && thick
}
const HALF_WAY: f32 = 14.0;
/// So many bows on the last stretch before the gate are worth waiting for.
const TOO_MANY: usize = 9;

/// Plays a siege by a plan, tick by tick.
#[derive(Clone, Debug)]
pub struct Captain {
    plan: Plan,
    crew: Crew,
    heeds: Heeds,
    /// When it last threw, and when it last had means left.
    loosed: u64,
    busy: u64,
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
            crew.ram[3] = 0.0;
        }
        Self {
            plan,
            crew,
            heeds,
            loosed: 0,
            busy: 0,
        }
    }

    /// What it does this tick; none once the siege is decided or the plan's means are spent.
    pub fn commands(
        &mut self,
        siege: &Siege,
        lay: &mut impl FnMut(&Siege) -> Aim,
    ) -> Option<Vec<Command>> {
        if siege.outcome() != Outcome::Playing {
            return None;
        }
        if siege.ticks() == 0 {
            return Some(self.set_up(siege));
        }
        let (plan, heeds) = (self.plan, self.heeds);
        let mut commands = Vec::new();
        if plan != Plan::Ram {
            commands.extend(throw(siege, &mut self.loosed, heeds.mending, lay));
        }
        let ram = siege.ram().filter(|_| !matches!(plan, Plan::Stones(_)));
        if let Some((engine, ram)) = ram {
            let camped = ram.state() == EngineState::Camped;
            let stones_too = plan == Plan::Both && !siege.is_out(0);
            let waits = || waits(siege, engine, stones_too);
            if heeds.archers && !camped && spares(siege, engine) {
                if !ram.is_going_back() {
                    commands.push(Command::Withdraw { engine });
                }
            } else if !(heeds.archers && camped && waits()) {
                commands.extend(self.crew.work(siege));
            }
        }
        let works = |engine| !siege.is_out(engine);
        if plan != Plan::Ram && works(0) || ram.is_some_and(|(engine, _)| works(engine)) {
            self.busy = siege.ticks();
        }
        let over = siege.ticks() > self.busy.max(self.loosed) + 1600 || siege.ticks() > LONGEST;
        (!over).then_some(commands)
    }

    /// The engine hauled to where the plan wants it, and what shelters its crew.
    fn set_up(&self, siege: &Siege) -> Vec<Command> {
        let station = match self.plan {
            Plan::Stones(station) => station,
            Plan::Ram => 0,
            Plan::Both => side(siege, self.heeds),
        };
        let mut commands = vec![Command::Adjust {
            engine: 0,
            setting: 5,
            steps: if self.heeds.archers { 4 } else { -4 },
        }];
        if station > 0 {
            commands.push(Command::Haul { station });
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
        if self.heeds.archers && self.plan != Plan::Ram && bows(0.0) >= MANY {
            commands.push(Command::Adjust {
                engine: 0,
                setting: 4,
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
    while let Some(commands) = captain.commands(siege, &mut lay) {
        siege.tick(&commands);
    }
}
