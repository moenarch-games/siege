//! A gunner that plays a siege by itself, as someone who knows the engine would: it looks where
//! a side is lowest and lays the next stone there. The checks use it to see that every castle
//! can be won with its stones.

use crate::engine::EngineState;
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
            for release in 0..18u8 {
                let aim = [0.0, weight, 6.0, f32::from(release) * 2.0];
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

/// The next shot from the engine's station at what is lowest there.
#[must_use]
pub fn next_shot(siege: &Siege, practice: &Practice) -> Aim {
    let station = siege.scenario().stations[siege.station()];
    let passages = &siege.scenario().structure.passages;
    let passage = &passages[station.passage];
    let breach = siege.breaches()[station.passage];
    let (beside, over) = WALK[siege.shots().len() % WALK.len()];
    let turned = turn(passage.yaw);
    // The doors hang behind the arch. A wall is hit under the top of what still stands, so what
    // is above comes down with it.
    let (mark, height, depth) = match passage.kind {
        PassageKind::Gate if breach.height > 3.0 => {
            (passage.centre, 1.7 + over / 2.0, -passage.half_depth / 2.0)
        }
        _ => (
            breach.position(passages),
            (breach.height * 0.55 + over).max(1.0),
            passage.half_depth,
        ),
    };
    let off = mark + turned.rotate(Vector(beside, 0.0, depth)) - station.foot;
    let far = libm::hypotf(off.0, off.2);
    let ahead = crate::math::forward(station.towards);
    let right = crate::math::right(station.towards);
    let mut aim = practice.lay(far, passage.centre.1 + height);
    aim[0] = libm::atan2f(off.dot(right), off.dot(ahead)).to_degrees();
    aim
}

/// Plays `siege` with its trebuchet alone from where that stands, until it is decided or the last
/// stone has come to rest; `lay` gives each shot.
pub fn besiege(siege: &mut Siege, mut lay: impl FnMut(&Siege) -> Aim) {
    let mut loosed = 0;
    while siege.outcome() == Outcome::Playing {
        let commands = throw(siege, &mut loosed, &mut lay);
        if siege.stones() == 0 && siege.ticks() > loosed + 1600 {
            break;
        }
        siege.tick(&commands);
    }
}

/// The next shot's commands once the last stone is down and still, or after a while.
fn throw(siege: &Siege, loosed: &mut u64, lay: &mut impl FnMut(&Siege) -> Aim) -> Vec<Command> {
    let waited = siege.ticks() - *loosed;
    let still = siege.shots().is_empty() || waited > 300 && siege.field().at_rest();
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
    /// How far it draws back (m), how heavy a trunk it hangs (t) and where it strikes (m).
    pub ram: [f32; 3],
    /// How long before the strike it heaves (s); never if none.
    pub heave: Option<f32>,
}

impl Crew {
    /// Knows its work.
    pub const GOOD: Self = Self {
        ram: [1.0, 1.6, 0.0],
        heave: Some(0.3),
    };
    /// Taps at the door.
    pub const POOR: Self = Self {
        ram: [0.3, 1.2, 0.6],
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

/// Plays `siege` by `plan` until it is decided or the plan's means are spent.
pub fn carry_out(siege: &mut Siege, plan: Plan, crew: Crew, mut lay: impl FnMut(&Siege) -> Aim) {
    let station = match plan {
        Plan::Stones(station) => station,
        Plan::Ram => 0,
        Plan::Both => 1,
    };
    if station > 0 {
        siege.tick(&[Command::Haul { station }]);
    }
    let (mut loosed, mut busy) = (0, siege.ticks());
    while siege.outcome() == Outcome::Playing {
        let mut commands = Vec::new();
        if plan != Plan::Ram {
            commands.extend(throw(siege, &mut loosed, &mut lay));
        }
        if !matches!(plan, Plan::Stones(_)) {
            commands.extend(crew.work(siege));
        }
        let ram =
            !matches!(plan, Plan::Stones(_)) && siege.ram().is_some_and(|(_, ram)| !ram.is_spent());
        if ram || plan != Plan::Ram && siege.stones() > 0 {
            busy = siege.ticks();
        }
        if siege.ticks() > busy.max(loosed) + 1600 {
            break;
        }
        siege.tick(&commands);
    }
}
