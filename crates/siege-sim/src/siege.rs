//! A siege being played: the rules over a [`Field`], its [`Engine`]s and a [`Scenario`].

use crate::TICK;
use crate::breach::{Breach, Reading};
use crate::crew::{self, Besiegers, RAM_COVER, TOWER_COVER};
use crate::engine::ram::RamSpec;
use crate::engine::tower::TowerSpec;
use crate::engine::{Engine, EngineState, Loss, Ram, Shift, Tower, Trebuchet};
use crate::field::{Event, Field, PieceId, RAM_BEAM, Role};
use crate::garrison::works::{self, Mending};
use crate::garrison::{Garrison, GateSeen, Sight, TowerSeen};
use crate::gate::{Blow, Gateway};
use crate::hash::Hasher;
use crate::material::Material;
use crate::math::Vector;
use crate::missile::{Kind, Missiles, Struck};
use crate::moat::{self, Causeways};
use crate::mound::Mound;
use crate::parts::Part;
use crate::people::{People, Side};
use crate::scenario::{EngineSpec, Scenario};
use crate::scout::{Scout, WayIn};
use crate::skill::Skill;
use crate::storm::Storm;
use crate::stretch::{PARAPET_HEIGHT, Prospect};
use crate::structure::{Block, Frame, PassageKind, Place};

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
    /// lets its beam go, and while it swings heaves; a siege tower goes up to its wall and lets its
    /// bridge down.
    Act { engine: usize },
    /// Take an engine back from the walls.
    Withdraw { engine: usize },
}

/// How a siege was won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WonBy {
    /// A way in was open for longer than the garrison could hold it.
    Breach,
    /// The defenders' standard fell, and the tower that carried it.
    Standard,
    /// The garrison gave up.
    Surrender,
    /// A stretch of wall was held by those who came over it.
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won(WonBy),
    /// Every engine has spent what it has or lost its crew, and there is no way in.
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

/// The passage is read every so many ticks, and a breach must stay open for so many readings,
/// if nobody holds it for longer.
const READING: u64 = 15;
const READINGS_HELD: u32 = 4;
/// The standard counts as fallen when it leans past this: its up axis' height.
const STANDARD_UPRIGHT: f32 = 0.7;
/// Nor does it fly where it landed on its foot, this far below its place (metres).
const STANDARD_SINKS: f32 = 2.0;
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
    /// How high every passage was at first.
    whole: Vec<f32>,
    held: u32,
    outcome: Outcome,
    events: Vec<Event>,
    people: People,
    garrison: Garrison,
    besiegers: Besiegers,
    missiles: Missiles,
    storm: Storm,
    causeways: Causeways,
    scout: Scout,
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
                    return field.stand_fixed(block);
                }
                let id = field.stand(block);
                field.cramp(id, scenario.cramps);
                id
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
        let engines: Vec<Engine> = scenario
            .engines
            .iter()
            .map(|spec| match spec {
                EngineSpec::Trebuchet(spec) => Engine::Trebuchet(Trebuchet::new(
                    &mut field,
                    *spec,
                    scenario.skills[0],
                    station.foot,
                    station.towards,
                )),
                EngineSpec::Ram(spec) => {
                    let skill = scenario.skills[1];
                    Engine::Ram(Ram::new(
                        &mut field,
                        RamSpec {
                            skill,
                            ..spec.clone()
                        },
                    ))
                }
                EngineSpec::Tower(spec) => {
                    let skill = scenario.skills[2];
                    Engine::Tower(Tower::new(
                        &mut field,
                        TowerSpec {
                            skill,
                            ..spec.clone()
                        },
                    ))
                }
            })
            .collect();
        let breaches = Reading::of(&field, &structure.passages).breaches();
        let mut people = People::default();
        let garrison = Garrison::new(&mut people, structure, &blocks, scenario.garrison);
        let besiegers = Besiegers::new(&mut people, &engines, scenario.company, scenario.crews);
        let mut this = Self {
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
            whole: breaches.iter().map(|breach| breach.height).collect(),
            breaches,
            held: 0,
            outcome: Outcome::Playing,
            events: Vec::new(),
            people,
            garrison,
            besiegers,
            missiles: Missiles::default(),
            storm: Storm::default(),
            causeways: Causeways::default(),
            scout: Scout::default(),
        };
        this.scout = Scout::of(&this);
        this
    }

    /// What was told of the castle before anything was spent.
    #[must_use]
    pub fn scout(&self) -> &Scout {
        &self.scout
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

    /// The siege tower and its number, if the besiegers have one.
    #[must_use]
    pub fn tower(&self) -> Option<(usize, &Tower)> {
        let numbered = self.engines.iter().enumerate();
        numbered
            .filter_map(|(index, engine)| Some((index, engine.as_tower()?)))
            .next()
    }

    /// What happens over the wall.
    #[must_use]
    pub fn storm(&self) -> &Storm {
        &self.storm
    }

    /// How it would go with the siege tower as it is set, on the wall as it stands now.
    #[must_use]
    pub fn prospect(&self) -> Option<Prospect> {
        let (_, tower) = self.tower()?;
        let stretch = tower.stretch();
        let to = stretch.route.to;
        let back = crate::math::turn(-to.yaw);
        let place = |at: Vector| back.rotate(at - to.origin);
        // What stands under the bridge: battlements still in their places, or the bare walk.
        let blocks = self.scenario.structure.sections[stretch.section]
            .blocks
            .clone();
        let stands = |index: usize| {
            let block = &self.scenario.structure.blocks[index];
            let at = place(block.position);
            block.part == Part::Merlon
                && at.0.abs() < 1.6
                && (self.field.pose(self.blocks[index]))
                    .is_some_and(|pose| (pose.position - block.position).length() < 0.4)
        };
        let whole = blocks.into_iter().any(stands);
        let top = stretch.walk + if whole { PARAPET_HEIGHT } else { 0.0 };
        let mut posts = self.garrison.posts().nodes().iter();
        let walk = posts.any(|node| {
            node.section == Some(stretch.section) && !node.lost && place(node.at).0.abs() < 1.0
        });
        Some(tower.prospect(top, walk))
    }

    /// The ways across the water that are laid or begun.
    #[must_use]
    pub fn causeways(&self) -> &Causeways {
        &self.causeways
    }

    /// Where an engine that rolls is bound for: the foot of the gate or of a wall.
    fn bound_for(&self, engine: usize) -> Option<Frame> {
        match self.engines.get(engine)? {
            Engine::Trebuchet(_) => None,
            Engine::Ram(_) => self.gate.as_ref().map(|gate| gate.gate().frame),
            Engine::Tower(tower) => Some(tower.stretch().route.to),
        }
    }

    /// How much of the way across the water before an engine's goal is there, 0 to 1; none if there
    /// is no water before it.
    #[must_use]
    pub fn crossing(&self, engine: usize) -> Option<f32> {
        let to = self.bound_for(engine)?;
        self.is_wet(to.origin)
            .then(|| self.causeways.share(&self.field, to))
    }

    /// Seconds a full band of an engine needs for a whole way across: a tower's has to be firmer.
    fn laying(&self, engine: usize) -> f32 {
        let [_, ram, tower] = self.scenario.skills;
        match self.engines[engine] {
            // They bring planks.
            Engine::Ram(_) if ram == Skill::Veteran => moat::PLANKS,
            Engine::Tower(_) if tower == Skill::Veteran => moat::PLANKS,
            Engine::Tower(_) => moat::LAYING_FIRM,
            Engine::Trebuchet(_) | Engine::Ram(_) => moat::LAYING,
        }
    }

    /// Seconds a full band of an engine still needs to get across the water before its goal; none if
    /// there is none, or a way over it.
    #[must_use]
    pub fn to_cross(&self, engine: usize) -> Option<f32> {
        let share = self.crossing(engine).filter(|share| *share < 1.0)?;
        Some(self.laying(engine) * (1.0 - share))
    }

    /// Whether there is water before the wall or gate whose foot is at `foot`.
    #[must_use]
    pub fn is_wet(&self, foot: Vector) -> bool {
        let moat = self.scenario.structure.moat.as_ref();
        moat.is_some_and(|moat| moat.guards(foot))
    }

    /// Seconds of daylight left; none where the day does not end.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn daylight(&self) -> Option<f32> {
        let day = self.scenario.daylight?;
        Some((f32::from(day) - self.tick as f32 * TICK).max(0.0))
    }

    /// Whether an engine can be put to work: it is, or the camp can send enough people to it.
    #[must_use]
    pub fn can_be_worked(&self, engine: usize) -> bool {
        self.besiegers.can_man(&self.people, engine)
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
        let foot = self.scenario.structure.standard?;
        let fallen = self.field.pose(standard).is_none_or(|pose| {
            pose.orientation.rotate(Vector::Y).1 < STANDARD_UPRIGHT
                || pose.position.1 < foot.1 - STANDARD_SINKS
        });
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

    /// The way in by which it was won.
    #[must_use]
    pub fn won_through(&self) -> Option<WayIn> {
        let Outcome::Won(by) = self.outcome else {
            return None;
        };
        // A gate that stones have opened is the trebuchet's.
        let rammed = !self.blows.is_empty();
        let open = |kind: PassageKind| {
            let passages = &self.scenario.structure.passages;
            let mut open = self.breaches.iter().filter(|breach| breach.is_open());
            open.any(|breach| {
                (passages[breach.passage].kind == PassageKind::Gate) == (kind == PassageKind::Gate)
            })
        };
        Some(match by {
            WonBy::Wall => WayIn::Over,
            WonBy::Standard => WayIn::Wall,
            _ if open(PassageKind::Wall) => WayIn::Wall,
            _ if rammed => WayIn::Gate,
            WonBy::Surrender if self.storm.over().next().is_some() => WayIn::Over,
            _ => WayIn::Wall,
        })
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

    /// How high a passage was at first.
    #[must_use]
    pub fn whole(&self, passage: usize) -> f32 {
        self.whole.get(passage).copied().unwrap_or_default()
    }

    /// The lowest stretch of all passages, if there are any.
    #[must_use]
    pub fn breach(&self) -> Option<Breach> {
        let lower = |a: &&Breach, b: &&Breach| a.height.total_cmp(&b.height);
        self.breaches.iter().min_by(lower).copied()
    }

    /// Everybody, of both sides.
    #[must_use]
    pub fn people(&self) -> &People {
        &self.people
    }

    #[must_use]
    pub fn garrison(&self) -> &Garrison {
        &self.garrison
    }

    #[must_use]
    pub fn besiegers(&self) -> &Besiegers {
        &self.besiegers
    }

    /// Arrows and bolts.
    #[must_use]
    pub fn missiles(&self) -> &Missiles {
        &self.missiles
    }

    /// How long a way in has been open, and for how long it has to be (seconds).
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn hold(&self) -> (f32, f32) {
        let reading = READING as f32 * TICK;
        let least = READINGS_HELD as f32 * reading;
        let needed = self.garrison.holds(&self.people).max(least);
        ((self.held as f32 * reading).min(needed), needed)
    }

    /// Whether an engine has nothing left to do or nobody left to do it.
    #[must_use]
    pub fn is_out(&self, engine: usize) -> bool {
        let over = || self.storm.is_over(&self.people);
        self.besiegers.is_lost(&self.people, engine)
            && (self.engines[engine].as_tower().is_none() || over())
            || match &self.engines[engine] {
                Engine::Trebuchet(_) => self.stones() == 0,
                // An open gate leaves a ram nothing to do.
                Engine::Ram(ram) => ram.is_spent() || self.barrier().is_none(),
                Engine::Tower(tower) => tower.is_spent() && over(),
            }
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
        self.order(commands);
        self.work();
        self.tick += 1;
        self.events = self.field.drain_events();
        self.follow_shot();
        self.judge();
    }

    /// Takes commands while time stands still; the next tick begins with them.
    pub fn order(&mut self, commands: &[Command]) {
        for &command in commands {
            match command {
                Command::Adjust {
                    engine: number,
                    setting,
                    steps,
                } => {
                    if let Some(engine) = self.engines.get_mut(number) {
                        let before = engine.stand().0;
                        engine.adjust(&mut self.field, setting, steps);
                        if engine.stand().0 != before {
                            self.besiegers.follow(&mut self.people, engine, number);
                        }
                    }
                }
                Command::Haul { station } if self.outcome == Outcome::Playing => {
                    if let Some(to) = self.scenario.stations.get(station)
                        && self.engines[0].haul(&mut self.field, to.foot, to.towards)
                    {
                        self.station = station;
                        self.besiegers.follow(&mut self.people, &self.engines[0], 0);
                    }
                }
                Command::Act { engine } if self.outcome == Outcome::Playing => {
                    if !self.called(engine) {
                        continue;
                    }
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
                    if let Some(kind) = self.engines.get_mut(engine) {
                        kind.withdraw();
                        if matches!(kind, Engine::Trebuchet(_)) {
                            self.besiegers.stand_down(engine, true);
                        }
                    }
                }
                Command::Haul { .. } | Command::Act { .. } => {}
            }
        }
    }

    /// Whether an engine has its people for its next piece of work. One that has none calls them
    /// first, if the camp can send enough.
    fn called(&mut self, engine: usize) -> bool {
        let camped = self.engines.get(engine).map(Engine::state) == Some(EngineState::Camped);
        if self.besiegers.is_stood_down(engine) {
            if self.can_be_worked(engine) {
                self.besiegers.stand_down(engine, false);
            }
            return false;
        }
        if camped {
            return self.can_be_worked(engine);
        }
        self.besiegers.hands(&self.people, engine) > 0.0
            || self.engines[engine].as_tower().is_some()
    }

    /// How far before the gate's middle the next thing for the ram to strike is.
    fn barrier(&self) -> Option<f32> {
        let gate = self.gate.as_ref()?;
        if let Some((_, face)) = gate.barrier() {
            return Some(face);
        }
        let mut barricades = self.garrison.barricades().iter();
        let passages = &self.scenario.structure.passages;
        barricades
            .any(|barricade| passages[barricade.passage].kind == PassageKind::Gate)
            .then_some(works::DEEP)
    }

    /// The engines and the field move on by a tick, and the gate and the ram take what they got.
    fn work(&mut self) {
        let winding = self.engine().state() == EngineState::Winding;
        let barrier = self.barrier();
        let hands: Vec<f32> = (0..self.engines.len())
            .map(|engine| self.besiegers.hands(&self.people, engine))
            .collect();
        let water: Vec<Option<f32>> = (0..self.engines.len())
            .map(|engine| {
                let to = self.bound_for(engine)?;
                let moat = self.scenario.structure.moat.as_ref()?;
                let bars = moat.guards(to.origin) && !self.causeways.is_laid(to);
                bars.then_some(moat::FAR)
            })
            .collect();
        // The one that steps the field goes last: it takes the others' work with it.
        let mut stepped = false;
        for last in [false, true] {
            let shares = hands.iter().zip(&water);
            for (engine, (&hands, &water)) in self.engines.iter_mut().zip(shares) {
                if engine.steps_the_field() == last {
                    let shift = Shift {
                        reload: self.stones > 0,
                        barrier,
                        hands,
                        water,
                    };
                    engine.tick(&mut self.field, shift);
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
        for (engine, &hands) in hands.iter().enumerate() {
            if self.engines[engine].is_laying()
                && hands > 0.0
                && let Some(to) = self.bound_for(engine)
            {
                let pace = hands / self.laying(engine);
                self.causeways.lay(&mut self.field, to, pace, self.tick);
            }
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
        self.folk();
    }

    /// What the people of both sides do in a tick, and what is done to them.
    fn folk(&mut self) {
        let tick = self.tick;
        let spare = self.engines[0].loaded();
        self.people.meet(&mut self.field, spare, tick);
        for (at, impulse) in self.field.drain_blows() {
            self.people.shake(&mut self.field, at, impulse, tick);
            self.garrison.shake(&mut self.field, at, impulse);
        }
        self.break_barricades();
        let ram = self.ram().map(|(_, ram)| {
            let (at, _) = ram.stand();
            (at, ram.way().0, ram.state() != EngineState::Camped)
        });
        let stone = self.shots.last().filter(|shot| !shot.landed);
        let stone = stone.filter(|shot| spare != Some(shot.stone));
        let stone = stone.and_then(|shot| {
            Some((
                self.field.pose(shot.stone)?.position,
                self.field.velocity(shot.stone)?,
            ))
        });
        let gate = self.gate.as_ref().map(|gate| GateSeen {
            frame: gate.gate().frame,
            section: gate.gate().section,
            closed: gate.barrier().is_some(),
            worn: gate.worn(),
            props: gate.props(),
        });
        let over: Vec<Vector> = (self.storm.over())
            .map(|who| self.people.get(who))
            .filter(|person| person.is_able())
            .map(|person| person.at)
            .collect();
        let sight = Sight {
            tick,
            tower: self.tower_seen(),
            over: &over,
            engine: self.engines[0].stand().0,
            ram,
            stone,
            passages: &self.scenario.structure.passages,
            breaches: &self.breaches,
            whole: &self.whole,
            gate,
        };
        let yielded = self.garrison.has_yielded();
        let mended = self.garrison.tick(
            &mut self.field,
            &mut self.people,
            &mut self.missiles,
            &sight,
        );
        for work in mended {
            if work.what == Mending::Prop
                && let Some(gate) = &mut self.gate
            {
                gate.prop();
            }
            self.field.report(Event::Mended { at: work.at });
        }
        if !yielded && self.garrison.has_yielded() {
            let at = self
                .scenario
                .structure
                .gate
                .map_or(Vector::ZERO, |gate| gate.frame.origin);
            self.field.report(Event::Yielded { at });
        }
        let mound = self.scenario.structure.mound.as_ref();
        let ground = |at: Vector| mound.map_or(0.0, |mound: &Mound| mound.height_at(at.0, at.2));
        self.besiegers
            .tick(&mut self.people, &self.engines, ground, tick);
        self.man_the_tower(tick);
        let mound = self.scenario.structure.mound.as_ref();
        let ground = |at: Vector| mound.map_or(0.0, |mound: &Mound| mound.height_at(at.0, at.2));
        let mut covers = Vec::new();
        for engine in &self.engines {
            crew::covers(engine, &mut covers);
        }
        for (missile, what) in self.missiles.tick(&self.people, &covers, ground, tick) {
            match what {
                Struck::Person(who) => {
                    let garrison = self.people.get(who).side == Side::Garrison;
                    self.field.report(Event::Hurt {
                        at: missile.at,
                        garrison,
                    });
                    match missile.kind {
                        Kind::Arrow | Kind::Fire => self.people.wound(who, tick),
                        Kind::Bolt | Kind::Pot => self.people.fell(who, tick),
                    }
                }
                Struck::Cover(tag) if missile.kind == Kind::Bolt && tag < RAM_COVER => {
                    if let Engine::Trebuchet(engine) = &mut self.engines[0]
                        && engine.pierced(tag)
                    {
                        let at = missile.at;
                        let material = Material::Timber;
                        self.field.report(Event::Broke { at, material });
                    }
                }
                Struck::Cover(TOWER_COVER) => {
                    for engine in &mut self.engines {
                        if let Engine::Tower(tower) = engine {
                            tower.kindle(missile.kind.heat());
                            if missile.kind == Kind::Bolt {
                                tower.pierce(missile.at);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.people.tick(&mut self.field, tick);
    }

    /// Those who go over the siege tower's bridge, and what becomes of its people when it is lost.
    fn man_the_tower(&mut self, tick: u64) {
        let Some((number, tower)) = self.tower().map(|(number, tower)| (number, tower.clone()))
        else {
            return;
        };
        if let Some(how) = tower.loss()
            && tower.is_falling()
        {
            // Whoever is on its floors goes with it, whoever is under it is knocked down.
            let moves = self.field.tower_motion();
            let there: Vec<usize> = self.besiegers.with(number).collect();
            for who in there {
                let person = self.people.get(who);
                if person.body.is_some() || !person.is_able() {
                    continue;
                }
                let at = crate::math::undone(tower.pose().orientation)
                    .rotate(person.at - tower.pose().position);
                let within = at.0.abs() < 2.2 && at.2.abs() < 2.6;
                if at.1 > 0.8 {
                    let velocity = moves.map_or(Vector::ZERO, |(_, velocity, spin, centre)| {
                        velocity + spin.cross(person.at - centre)
                    });
                    self.people.throw(&mut self.field, who, velocity, tick);
                } else if within && how != Loss::Burnt && at.2 > -1.0 {
                    self.people.knock(who, tick);
                }
            }
        }
        // A storey that is staved in takes those on its floor along.
        for storey in 0..crate::engine::tower::STOREYS {
            if tower.is_staved(storey) && !tower.is_spent() {
                let floor = tower.floor(storey + 1);
                let there: Vec<usize> = self.besiegers.with(number).collect();
                for who in there {
                    let person = self.people.get(who);
                    let up = person.at.1 - tower.pose().position.1;
                    if person.is_able() && person.body.is_none() && (up - floor).abs() < 0.5 {
                        let out = tower.pose().orientation.rotate(Vector(0.0, 0.5, -3.0));
                        self.people.throw(&mut self.field, who, out, tick);
                    }
                }
            }
        }
        self.storm.tick(
            &mut self.field,
            &mut self.people,
            &self.garrison,
            &mut self.besiegers,
            (number, &tower),
            tick,
        );
    }

    /// The siege tower as it is seen from the walls: not before it leaves its camp.
    fn tower_seen(&self) -> Option<TowerSeen> {
        let (_, tower) = self.tower()?;
        if tower.is_spent() || tower.state() == EngineState::Camped {
            return None;
        }
        let ahead = tower.pose().orientation.rotate(Vector::Z);
        Some(TowerSeen {
            at: tower.pose().position,
            ahead: Vector(ahead.0, 0.0, ahead.2).unit(),
            velocity: self.field.velocity(crate::field::TOWER)?,
            height: tower.height(),
            bridged: matches!(tower.state(), EngineState::Throwing | EngineState::Bridged),
        })
    }

    /// Stones and the ram's beam go through what the garrison has put in their way.
    fn break_barricades(&mut self) {
        if self.garrison.barricades().is_empty() {
            return;
        }
        // What moves: its middle or its tip, how it moves, its reach and weight.
        let mut movers: Vec<(Option<PieceId>, Vector, Vector, f32, f32)> = self
            .field
            .movers
            .iter()
            .map(|m| (Some(m.id), m.at, m.velocity, m.reach, m.mass))
            .collect();
        if let (Some(pose), Some(velocity)) =
            (self.field.pose(RAM_BEAM), self.field.velocity(RAM_BEAM))
        {
            let half = Part::RamBeam.single().map_or(3.3, |half| half.2);
            let tip = pose.position + pose.orientation.rotate(Vector(0.0, 0.0, half));
            movers.push((None, tip, velocity, 0.1, self.field.weight(RAM_BEAM)));
        }
        let mut broken = Vec::new();
        self.garrison.barricades_mut().retain(|barricade| {
            let hit = movers.iter().find(|&&(_, at, velocity, reach, mass)| {
                let push = mass * velocity.length();
                barricade.meets(at - velocity * TICK, at, reach, push)
            });
            if let Some(&(id, _, velocity, ..)) = hit {
                broken.push((*barricade, id, velocity));
            }
            hit.is_none()
        });
        for (barricade, id, velocity) in broken {
            let at = barricade.pose.position;
            self.field
                .splinter(at, barricade.yaw, barricade.half(), velocity);
            if let Some(id) = id {
                self.field.send(id, velocity * 0.7);
            }
        }
    }

    /// What bars each passage now, with the garrison's timber in it. What has lost its footing
    /// comes down.
    fn read(&mut self) {
        let mut reading = Reading::of(&self.field, &self.scenario.structure.passages);
        let mut fallen = Vec::new();
        self.garrison.barricades_mut().retain(|barricade| {
            let under = reading.height(barricade.passage, barricade.along);
            let stands = barricade.foot < under + 0.6;
            if !stands {
                fallen.push(*barricade);
            }
            stands
        });
        for barricade in fallen {
            let at = barricade.pose.position;
            self.field
                .splinter(at, barricade.yaw, barricade.half(), Vector::ZERO);
        }
        for barricade in self.garrison.barricades() {
            let span = (barricade.foot, barricade.top);
            reading.bar(barricade.passage, barricade.along, works::WIDE, span);
        }
        self.breaches = reading.breaches();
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
        let passages = !self.scenario.structure.passages.is_empty();
        if self.tick.is_multiple_of(READING) && passages {
            // Nothing moved and nothing was built: nothing to read.
            let built = self
                .garrison
                .barricades()
                .iter()
                .any(|b| b.since + READING >= self.tick);
            if built || !self.field.at_rest() {
                self.read();
                self.read_carrier();
            }
            let open = self.breach().is_some_and(Breach::is_open);
            self.held = if open { self.held + 1 } else { 0 };
            let over = self.storm.on_the_wall(&self.people) > 0;
            self.garrison.press(open || over);
        }
        if self.outcome != Outcome::Playing {
            return;
        }
        let fallen = self.banner() == Some(Banner::Fallen);
        let spent = (0..self.engines.len()).all(|engine| self.is_out(engine));
        let (held, needed) = self.hold();
        let waited = self.tick - self.last_loosed;
        if held >= needed {
            self.outcome = Outcome::Won(WonBy::Breach);
        } else if self.tower().is_some() && {
            let (held, needed) = self.storm.hold(&self.garrison, &self.people);
            held >= needed
        } {
            self.outcome = Outcome::Won(WonBy::Wall);
        } else if fallen {
            self.outcome = Outcome::Won(WonBy::Standard);
        } else if self.garrison.has_yielded() {
            // Whom do they give up to? To those who stand on their wall, if there are any.
            let over = self.storm.on_the_wall(&self.people) >= crate::storm::HOLDERS;
            let by = if over { WonBy::Wall } else { WonBy::Surrender };
            self.outcome = Outcome::Won(by);
        } else if self.daylight() == Some(0.0)
            && self.held == 0
            && self.storm.hold(&self.garrison, &self.people).0 <= 0.0
        {
            // Those who hold a way in or a wall when it grows dark still have their moment.
            self.outcome = Outcome::Lost;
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
            matches!(piece.role, Role::Engine | Role::Person | Role::Tower)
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
            Outcome::Won(WonBy::Surrender) => 4,
            Outcome::Won(WonBy::Wall) => 5,
        });
        for engine in &self.engines {
            engine.hash_into(&mut hasher);
        }
        if let Some(gate) = &self.gate {
            gate.hash_into(&mut hasher);
        }
        self.field.hash_into(&mut hasher);
        self.people.hash_into(&mut hasher);
        self.garrison.hash_into(&mut hasher);
        self.besiegers.hash_into(&mut hasher);
        self.missiles.hash_into(&mut hasher);
        self.storm.hash_into(&mut hasher);
        self.causeways.hash_into(&mut hasher);
        hasher.finish()
    }
}
