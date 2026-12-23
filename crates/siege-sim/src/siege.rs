//! A siege being played: the rules over a [`Field`], an [`Engine`] and a [`Scenario`].

use crate::breach::Breach;
use crate::engine::{Engine, EngineState, Trebuchet};
use crate::field::{Event, Field, PieceId, Role};
use crate::hash::Hasher;
use crate::math::Vector;
use crate::scenario::{EngineSpec, Scenario};

/// What a player asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Turn the engine's setting `setting` by `steps`.
    Adjust { setting: usize, steps: i16 },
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

/// See the module.
#[derive(Clone, Debug)]
pub struct Siege {
    scenario: Scenario,
    field: Field,
    engine: Engine,
    standard: Option<PieceId>,
    tick: u64,
    /// Stones still to load, not counting the one in the engine.
    stones: u16,
    shots: Vec<Shot>,
    last_loosed: u64,
    breach: Option<Breach>,
    held: u32,
    outcome: Outcome,
    events: Vec<Event>,
}

impl Siege {
    /// Sets `scenario` up.
    #[must_use]
    pub fn new(scenario: Scenario) -> Self {
        let mut field = Field::new();
        for block in &scenario.structure.blocks {
            field.stand(block);
        }
        let standard = scenario
            .structure
            .standard
            .map(|foot| field.plant_standard(foot));
        let engine = match scenario.engine {
            EngineSpec::Trebuchet(spec) => Engine::Trebuchet(Trebuchet::new(
                &mut field,
                spec,
                scenario.engine_foot,
                scenario.towards,
            )),
        };
        let breach = scenario
            .structure
            .passage
            .map(|passage| Breach::read(&field, &passage));
        Self {
            stones: scenario.stones.saturating_sub(1),
            scenario,
            field,
            engine,
            standard,
            tick: 0,
            shots: Vec::new(),
            last_loosed: 0,
            breach,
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

    /// How far the wall is breached, if the scenario has a passage to open.
    #[must_use]
    pub fn breach(&self) -> Option<Breach> {
        self.breach
    }

    /// What happened in the last tick.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Plays one tick with the player's commands.
    pub fn tick(&mut self, commands: &[Command]) {
        for &command in commands {
            match command {
                Command::Adjust { setting, steps } => {
                    self.engine.adjust(&mut self.field, setting, steps);
                }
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
        if self.tick.is_multiple_of(READING)
            && let Some(passage) = self.scenario.structure.passage
        {
            let breach = Breach::read(&self.field, &passage);
            self.held = if breach.is_open() { self.held + 1 } else { 0 };
            self.breach = Some(breach);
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
