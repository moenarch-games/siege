//! A siege being played: the rules over a [`Field`], its [`Engine`]s and a [`Scenario`].

use crate::breach::Breach;
use crate::engine::{Engine, EngineState, Ram, Trebuchet};
use crate::field::{Event, Field, PieceId, Role};
use crate::gate::{Blow, Gateway};
use crate::hash::Hasher;
use crate::material::Material;
use crate::math::Vector;
use crate::parts::Part;
use crate::scenario::{EngineSpec, Scenario};
use crate::structure::{Block, Place};

/// What a player asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Turn setting `setting` of the engine numbered `engine` by `steps`.
    Adjust {
        engine: usize,
        setting: usize,
        steps: i16,
    },
    /// Haul the loaded trebuchet to a station of the scenario.
    Haul { station: usize },
    /// Have an engine do its next piece of work: a trebuchet throws; a ram rolls up to the gate,
    /// lets its beam go, and while it swings heaves.
    Act { engine: usize },
    /// Take an engine back from the walls.
    Withdraw { engine: usize },
}

/// How a siege was won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WonBy {
    /// The wall has a gap to storm through.
    Breach,
    /// The defenders' standard fell, and the tower that carried it.
    Standard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won(WonBy),
    /// The stones are spent, the ram can do no more, and the walls stand.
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
/// Ticks after the last stone or blow before the siege can be lost, and at the latest is.
const LAST_LOOK: u64 = 300;
const LAST_WAIT: u64 = 1500;

/// A tower has come down when no more than this share of its upper half's blocks are within so
/// many metres of their places.
const TOWER_DOWN: f32 = 0.5;
const IN_PLACE: f32 = 0.45;
/// What a ram's blow of [`SHAKING`] (N·s) does to the battlements over the gate: how fast they
/// lurch outwards (m/s). A few such blows walk a merlon over the edge.
const SHAKING: f32 = 8_000.0;
const LURCH: f32 = 0.78;

/// How the defenders' standard stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banner {
    Flying,
    /// It lies, but the tower that carried it stands: it does not count.
    Down,
    /// Its tower came down, but it still stands on what is left.
    Exposed,
    Fallen,
}

/// The tower the standard stands on.
#[derive(Clone, Debug)]
struct Carrier {
    /// Its upper half's blocks and where they stood.
    blocks: Vec<(PieceId, Vector)>,
    down: bool,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Siege {
    scenario: Scenario,
    field: Field,
    engines: Vec<Engine>,
    station: usize,
    gate: Option<Gateway>,
    /// The merlons over the gate.
    over_gate: Vec<PieceId>,
    /// The blocks in the order they were stacked in.
    blocks: Vec<PieceId>,
    blows: Vec<Blow>,
    standard: Option<PieceId>,
    carrier: Option<Carrier>,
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
        // What closes the gate is held by the piers, the sill and the arch, and never moves alone.
        let gate = structure.gate.as_ref();
        let closes = |index: usize| {
            gate.is_some_and(|gate| {
                gate.leaves.iter().any(|&(leaf, _)| leaf == index)
                    || gate.bar == index
                    || gate.portcullis == Some(index)
            })
        };
        let blocks: Vec<PieceId> = structure
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| {
                if closes(index) {
                    field.stand_fixed(block)
                } else {
                    field.stand(block)
                }
            })
            .collect();
        let standard = structure.standard.map(|foot| {
            field.stand(&Block {
                part: Part::Standard,
                material: Material::Timber,
                position: foot,
                yaw: 0.0,
                place: Place::default(),
            })
        });
        let over_gate = gate.map_or_else(Vec::new, |gate| {
            structure.sections[gate.section]
                .blocks
                .clone()
                .filter(|&index| structure.blocks[index].part == Part::Merlon)
                .map(|index| blocks[index])
                .collect()
        });
        let gate = gate
            .map(|gate| Gateway::new(&field, structure, gate, &blocks, scenario.gate_toughness));
        let carrier = structure.carrier.map(|section| {
            let range = structure.sections[section].blocks.clone();
            let heights = structure.blocks[range.clone()].iter().map(|b| b.position.1);
            let (low, high) = heights.fold((f32::INFINITY, 0.0f32), |(low, high), y| {
                (low.min(y), high.max(y))
            });
            let upper = range.filter(|&index| {
                let block = &structure.blocks[index];
                block.part != Part::Merlon && block.position.1 > f32::midpoint(low, high)
            });
            Carrier {
                blocks: upper
                    .map(|index| (blocks[index], structure.blocks[index].position))
                    .collect(),
                down: false,
            }
        });
        // It has stood for centuries: nothing has to settle first.
        for &id in blocks.iter().chain(&standard) {
            if field.piece(id).is_some_and(|piece| !piece.is_fixed()) {
                field.hold(id);
            }
        }
        let station = scenario.stations.first().copied().unwrap_or_default();
        let engines = scenario
            .engines
            .iter()
            .map(|spec| match spec {
                EngineSpec::Trebuchet(spec) => Engine::Trebuchet(Trebuchet::new(
                    &mut field,
                    *spec,
                    station.foot,
                    station.towards,
                )),
                EngineSpec::Ram(spec) => Engine::Ram(Ram::new(&mut field, spec.clone())),
            })
            .collect();
        let breaches = Breach::read(&field, &structure.passages);
        Self {
            stones: scenario.stones.saturating_sub(1),
            scenario,
            field,
            engines,
            station: 0,
            gate,
            over_gate,
            blocks,
            blows: Vec::new(),
            standard,
            carrier,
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

    /// The engine that throws stones: the scenario's first.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engines[0]
    }

    /// Every engine, in the scenario's order: a [`Command`]'s `engine` is an index into it.
    #[must_use]
    pub fn engines(&self) -> &[Engine] {
        &self.engines
    }

    /// The ram and its number, if the besiegers have one.
    #[must_use]
    pub fn ram(&self) -> Option<(usize, &Ram)> {
        let numbered = self.engines.iter().enumerate();
        numbered
            .filter_map(|(index, engine)| Some((index, engine.as_ram()?)))
            .next()
    }

    /// What closes the gate, if there is one.
    #[must_use]
    pub fn gate(&self) -> Option<&Gateway> {
        self.gate.as_ref()
    }

    /// Every blow on the gate so far, oldest first.
    #[must_use]
    pub fn blows(&self) -> &[Blow] {
        &self.blows
    }

    /// The pieces the structure's blocks began as, in its order.
    #[must_use]
    pub fn blocks(&self) -> &[PieceId] {
        &self.blocks
    }

    /// How the defenders' standard stands; none if they have none.
    #[must_use]
    pub fn banner(&self) -> Option<Banner> {
        let standard = self.standard?;
        let fallen = self
            .field
            .pose(standard)
            .is_none_or(|pose| pose.orientation.rotate(Vector::Y).1 < STANDARD_UPRIGHT);
        let down = self.carrier.as_ref().is_none_or(|carrier| carrier.down);
        Some(match (fallen, down) {
            (false, false) => Banner::Flying,
            (true, false) => Banner::Down,
            (false, true) if self.carrier.is_none() => Banner::Flying,
            (false, true) => Banner::Exposed,
            (true, true) => Banner::Fallen,
        })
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
        self.stones + u16::from(self.engine().loaded().is_some())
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

    /// Throws a piece outwards off what it stands on, for tests of what its fall means.
    pub fn knock_down(&mut self, id: PieceId) {
        if let Some(pose) = self.field.pose(id) {
            let out = Vector(pose.position.0, 0.0, pose.position.2).unit();
            self.field.send(id, out * 9.0 + Vector(0.0, 3.0, 0.0));
        }
    }

    /// Plays one tick with the player's commands.
    pub fn tick(&mut self, commands: &[Command]) {
        for &command in commands {
            match command {
                Command::Adjust {
                    engine,
                    setting,
                    steps,
                } => {
                    if let Some(engine) = self.engines.get_mut(engine) {
                        engine.adjust(&mut self.field, setting, steps);
                    }
                }
                Command::Haul { station } if self.outcome == Outcome::Playing => {
                    if let Some(to) = self.scenario.stations.get(station)
                        && self.engines[0].haul(&mut self.field, to.foot, to.towards)
                    {
                        self.station = station;
                    }
                }
                Command::Act { engine } if self.outcome == Outcome::Playing => {
                    let engine = self.engines.get_mut(engine);
                    if let Some(stone) = engine.and_then(|engine| engine.act(&mut self.field)) {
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
                Command::Withdraw { engine } => {
                    if let Some(engine) = self.engines.get_mut(engine) {
                        engine.withdraw();
                    }
                }
                Command::Haul { .. } | Command::Act { .. } => {}
            }
        }
        self.work();
        self.tick += 1;
        self.events = self.field.drain_events();
        self.follow_shot();
        self.judge();
    }

    /// The engines and the field move on by a tick, and the gate and the ram take what they got.
    fn work(&mut self) {
        let winding = self.engine().state() == EngineState::Winding;
        let barrier = self.gate.as_ref().and_then(Gateway::barrier);
        let barrier = barrier.map(|(_, face)| face);
        // The one that steps the field goes last: it takes the others' work with it.
        let mut stepped = false;
        for last in [false, true] {
            for engine in &mut self.engines {
                if engine.steps_the_field() == last {
                    engine.tick(&mut self.field, self.stones > 0, barrier);
                    stepped |= last;
                }
            }
        }
        if !stepped {
            self.field.step(crate::TICK);
        }
        if winding && self.engine().state() == EngineState::Ready {
            self.stones -= 1;
        }
        let hits = self.field.drain_hits();
        for engine in &mut self.engines {
            engine.after(&mut self.field, &hits);
        }
        let blow = self
            .gate
            .as_mut()
            .and_then(|gate| gate.tick(&mut self.field, &hits));
        if let Some(blow) = blow {
            self.blows.push(blow);
            if blow.rammed {
                self.last_loosed = self.tick;
                self.shake(blow.impulse);
            }
        }
    }

    /// A ram's blow goes through the piers into the wall: what stands loose on it lurches out.
    fn shake(&mut self, impulse: f32) {
        let Some(gate) = &self.gate else {
            return;
        };
        let out = crate::math::turn(gate.gate().frame.yaw).rotate(Vector::Z);
        let blows = self.blows.len() as u64;
        for &id in &self.over_gate {
            let uneven = 0.7 + 0.6 * crate::hash::unit(u64::from(id.0), blows);
            let speed = LURCH * impulse / SHAKING * uneven;
            if let Some(velocity) = self.field.velocity(id)
                && velocity.length() < 1.0
            {
                self.field
                    .send(id, velocity + out * speed + Vector(0.0, 0.3 * speed, 0.0));
            }
        }
    }

    /// Whether the tower under the standard has come down.
    fn read_carrier(&mut self) {
        let Some(carrier) = &mut self.carrier else {
            return;
        };
        if carrier.down {
            return;
        }
        let stands = |&&(id, was): &&(PieceId, Vector)| {
            let pose = self.field.pose(id);
            pose.is_some_and(|pose| (pose.position - was).length() < IN_PLACE)
        };
        let standing = carrier.blocks.iter().filter(stands).count();
        #[allow(clippy::cast_precision_loss)]
        let share = standing as f32 / carrier.blocks.len().max(1) as f32;
        carrier.down = share <= TOWER_DOWN;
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
        if shot.landed || self.engines[0].loaded() == Some(shot.stone) {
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
                self.read_carrier();
            }
            let open = self.breach().is_some_and(Breach::is_open);
            self.held = if open { self.held + 1 } else { 0 };
        }
        if self.outcome != Outcome::Playing {
            return;
        }
        let fallen = self.banner() == Some(Banner::Fallen);
        let spent = self.stones() == 0
            && (self.engines.iter().skip(1)).all(|engine| {
                // An open gate leaves a ram nothing to do.
                engine.is_spent() || self.gate.as_ref().and_then(Gateway::barrier).is_none()
            });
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
        for engine in &self.engines {
            engine.hash_into(&mut hasher);
        }
        if let Some(gate) = &self.gate {
            gate.hash_into(&mut hasher);
        }
        self.field.hash_into(&mut hasher);
        hasher.finish()
    }
}
