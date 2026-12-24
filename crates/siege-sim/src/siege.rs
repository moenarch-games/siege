//! A siege being played: the rules over a [`Field`], an [`Engine`] and a [`Scenario`].

use physics_engine::approximate::Motor;

use crate::breach::Breach;
use crate::engine::{Engine, EngineState, Trebuchet};
use crate::field::{Event, Field, PieceId, Role};
use crate::hash::Hasher;
use crate::material::Material;
use crate::math::Vector;
use crate::parts::Part;
use crate::scenario::{EngineSpec, Scenario};
use crate::structure::{Block, Blueprint};

/// What a player asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Turn the engine's setting `setting` by `steps`.
    Adjust { setting: usize, steps: i16 },
    /// Haul the loaded engine to a station of the scenario.
    Haul { station: usize },
    /// Let the engine go.
    Loose,
}

/// How a siege was won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WonBy {
    /// The wall has a gap to storm through.
    Breach,
    /// The defenders' standard fell.
    Standard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won(WonBy),
    /// The stones are spent and the wall stands.
    Lost,
}

/// A stone's flight, for the trace that helps the next aim.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub stone: PieceId,
    /// Where it was, tick by tick, from leaving the sling to its first hard blow.
    pub path: Vec<Vector>,
    /// It has come down.
    pub landed: bool,
    /// The tick it was loosed in, or once it has landed the tick it landed in.
    pub since: u64,
    /// Blocks broken since it was loosed.
    pub broken: u32,
}

/// The passage is read every so many ticks, and a breach must stay open for so many readings.
const READING: u64 = 15;
const READINGS_HELD: u32 = 4;
/// The standard counts as fallen when it leans past this: its up axis' height.
const STANDARD_UPRIGHT: f32 = 0.7;
/// Ticks after the last stone was loosed before the siege can be lost, and at the latest is.
const LAST_LOOK: u64 = 300;
const LAST_WAIT: u64 = 1500;

/// How far a door leaf opens (radians), and the torque (N·m) at which its bar gives way.
const OPEN: f32 = 1.8;
const BAR: f32 = 30_000.0;

/// See the module.
#[derive(Clone, Debug)]
pub struct Siege {
    scenario: Scenario,
    field: Field,
    engine: Engine,
    station: usize,
    standard: Option<PieceId>,
    tick: u64,
    /// Stones still to load, not counting the one in the engine.
    stones: u16,
    shots: Vec<Shot>,
    last_loosed: u64,
    breaches: Vec<Breach>,
    held: u32,
    outcome: Outcome,
    events: Vec<Event>,
}

impl Siege {
    /// Sets `scenario` up.
    #[must_use]
    pub fn new(scenario: Scenario) -> Self {
        let mut field = Field::new();
        let structure = &scenario.structure;
        if let Some(mound) = &structure.mound {
            field.raise(mound);
        }
        let blocks: Vec<PieceId> = structure.blocks.iter().map(|b| field.stand(b)).collect();
        let standard = structure.standard.map(|foot| {
            field.stand(&Block {
                part: Part::Standard,
                material: Material::Timber,
                position: foot,
                yaw: 0.0,
            })
        });
        if let Some(gate) = &structure.gate {
            for (leaf, post) in gate.leaves {
                hang(
                    &mut field,
                    structure,
                    (leaf, blocks[leaf]),
                    (post, blocks[post]),
                );
            }
        }
        // It has stood for centuries: nothing has to settle first.
        for &id in blocks.iter().chain(&standard) {
            field.hold(id);
        }
        let station = scenario.stations.first().copied().unwrap_or_default();
        let engine = match scenario.engine {
            EngineSpec::Trebuchet(spec) => Engine::Trebuchet(Trebuchet::new(
                &mut field,
                spec,
                station.foot,
                station.towards,
            )),
        };
        let breaches = Breach::read(&field, &structure.passages);
        Self {
            stones: scenario.stones.saturating_sub(1),
            scenario,
            field,
            engine,
            station: 0,
            standard,
            tick: 0,
            shots: Vec::new(),
            last_loosed: 0,
            breaches,
            held: 0,
            outcome: Outcome::Playing,
            events: Vec::new(),
        }
    }

    #[must_use]
    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    #[must_use]
    pub fn field(&self) -> &Field {
        &self.field
    }

    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    #[must_use]
    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Ticks played.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.tick
    }

    /// Stones left, with the one in the engine.
    #[must_use]
    pub fn stones(&self) -> u16 {
        self.stones + u16::from(self.engine.loaded().is_some())
    }

    /// The shots so far, oldest first.
    #[must_use]
    pub fn shots(&self) -> &[Shot] {
        &self.shots
    }

    /// Which of the scenario's stations the engine stands at.
    #[must_use]
    pub fn station(&self) -> usize {
        self.station
    }

    /// How far each passage is breached.
    #[must_use]
    pub fn breaches(&self) -> &[Breach] {
        &self.breaches
    }

    /// The lowest stretch of all passages, if there are any.
    #[must_use]
    pub fn breach(&self) -> Option<Breach> {
        let lower = |a: &&Breach, b: &&Breach| a.height.total_cmp(&b.height);
        self.breaches.iter().min_by(lower).copied()
    }

    /// What happened in the last tick.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Wakes everything that stands, to see whether it still does on its own.
    pub fn wake(&mut self) {
        self.field.wake();
    }

    /// Plays one tick with the player's commands.
    pub fn tick(&mut self, commands: &[Command]) {
        for &command in commands {
            match command {
                Command::Adjust { setting, steps } => {
                    self.engine.adjust(&mut self.field, setting, steps);
                }
                Command::Haul { station } if self.outcome == Outcome::Playing => {
                    if let Some(to) = self.scenario.stations.get(station)
                        && self.engine.haul(&mut self.field, to.foot, to.towards)
                    {
                        self.station = station;
                    }
                }
                Command::Haul { .. } => {}
                Command::Loose if self.outcome == Outcome::Playing => {
                    if let Some(stone) = self.engine.loose(&mut self.field) {
                        self.last_loosed = self.tick;
                        self.shots.push(Shot {
                            stone,
                            path: Vec::new(),
                            landed: false,
                            since: self.tick,
                            broken: 0,
                        });
                    }
                }
                Command::Loose => {}
            }
        }
        let winding = self.engine.state() == EngineState::Winding;
        self.engine.tick(&mut self.field, self.stones > 0);
        if winding && self.engine.state() == EngineState::Ready {
            self.stones -= 1;
        }
        self.tick += 1;
        self.events = self.field.drain_events();
        self.follow_shot();
        self.judge();
    }

    fn follow_shot(&mut self) {
        let Some(shot) = self.shots.last_mut() else {
            return;
        };
        for event in &self.events {
            if matches!(event, Event::Broke { .. }) {
                shot.broken += 1;
            }
        }
        if shot.landed || self.engine.loaded() == Some(shot.stone) {
            return;
        }
        let Some(position) = self.field.pose(shot.stone).map(|pose| pose.position) else {
            return;
        };
        shot.path.push(position);
        shot.landed = self.events.iter().any(|event| match event {
            Event::Struck { at, .. } => (*at - position).length() < 1.5,
            _ => false,
        });
        if shot.landed {
            shot.since = self.tick;
        }
    }

    fn judge(&mut self) {
        let passages = &self.scenario.structure.passages;
        if self.tick.is_multiple_of(READING) && !passages.is_empty() {
            // Nothing moved: nothing to read.
            if !self.field.at_rest() {
                self.breaches = Breach::read(&self.field, passages);
            }
            let open = self.breach().is_some_and(Breach::is_open);
            self.held = if open { self.held + 1 } else { 0 };
        }
        if self.outcome != Outcome::Playing {
            return;
        }
        let fallen = self
            .standard
            .and_then(|id| self.field.pose(id))
            .is_some_and(|pose| pose.orientation.rotate(Vector::Y).1 < STANDARD_UPRIGHT);
        let spent = self.stones() == 0;
        let waited = self.tick - self.last_loosed;
        if self.held >= READINGS_HELD {
            self.outcome = Outcome::Won(WonBy::Breach);
        } else if fallen {
            self.outcome = Outcome::Won(WonBy::Standard);
        } else if spent
            && self.held == 0
            && waited > LAST_LOOK
            && (self.settled() || waited > LAST_WAIT)
        {
            self.outcome = Outcome::Lost;
        }
    }

    /// Whether the wall and the stones have stopped moving.
    fn settled(&self) -> bool {
        self.field.pieces().all(|(id, piece)| {
            piece.role == Role::Engine
                || self
                    .field
                    .velocity(id)
                    .is_none_or(|velocity| velocity.length() < 0.2)
        })
    }

    /// A hash of everything that decides what happens next. Two sieges given the same commands
    /// have the same hash after every tick, on the same build.
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut hasher = Hasher::new();
        hasher.word(self.tick);
        hasher.word(u64::from(self.stones));
        hasher.word(self.station as u64);
        hasher.word(u64::from(self.held));
        hasher.word(match self.outcome {
            Outcome::Playing => 0,
            Outcome::Won(WonBy::Breach) => 1,
            Outcome::Won(WonBy::Standard) => 2,
            Outcome::Lost => 3,
        });
        self.engine.hash_into(&mut hasher);
        self.field.hash_into(&mut hasher);
        hasher.finish()
    }
}

/// Hangs a door leaf on the pier block beside it, barred from the inside. Each is given by its
/// index in the structure and its piece.
fn hang(
    field: &mut Field,
    structure: &Blueprint,
    (leaf, leaf_id): (usize, PieceId),
    (post, post_id): (usize, PieceId),
) {
    let (leaf, post) = (&structure.blocks[leaf], &structure.blocks[post]);
    let half = leaf.part.single().unwrap_or(Vector::ZERO);
    let back = crate::math::turn(-leaf.yaw);
    // The edge towards the pier, in the leaf's frame; the leaf opens inwards.
    let to_post = back.rotate(post.position - leaf.position);
    let edge = Vector(half.0.copysign(to_post.0), to_post.1, 0.0);
    let inwards = to_post.0.signum();
    let hinge = field.hinge(
        Vector::Y,
        (post_id, edge - to_post),
        (leaf_id, edge),
        Some(if inwards > 0.0 {
            [-OPEN, 0.0]
        } else {
            [0.0, OPEN]
        }),
    );
    field.drive_hinge(
        hinge,
        Motor::Position {
            angle: 0.0,
            max_rate: 1.0,
            max_torque: BAR,
        },
    );
}
