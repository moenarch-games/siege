//! What can be told of a castle from outside before anything is spent: for each way in, what makes it
//! hard and about what it would take of what there is. It is worked out from the same numbers the rules
//! use. The panel shows it to the player, and [`crate::gunner::Plan::Read`] chooses by it, which is how
//! the checks tell whether it is worth reading.

use crate::engine::EngineState;
use crate::gate::{BAR, LEAF, PORTCULLIS};
use crate::gunner::Plan;
use crate::material::Material;
use crate::math::{Vector, turn};
use crate::moat::LAYING;
use crate::siege::Siege;
use crate::stretch::{PARAPET_HEIGHT, Stretch};
use crate::structure::{PassageKind, UNIT};

/// How far an engine on a tower rakes a wall (metres).
pub const RAKES: f32 = 26.0;
/// What a blow of a good crew in step does to what it strikes (N·s).
const BLOW: f32 = 6_000.0;
/// Where a ram's crew is shot at for longest (metres before the gate).
const BEFORE_THE_GATE: f32 = 6.0;
/// What a bow over the gate counts for (seconds of work). The people it hits are most of what a gate
/// costs: four to six of twenty even at weak doors, as many as going over a wall that looks fair.
const BOW: f32 = 6.0;
/// Stones it takes more for every timber beyond an ordinary garrison's, which bars the breach again.
const BARRED: f32 = 0.75;
/// So many people are enough for each engine, with some to take the places of those who fall.
const ENOUGH_TO_THROW: u16 = 8;
const ENOUGH_TO_RAM: u16 = 18;
const ENOUGH_FOR_A_TOWER: u16 = 18;

/// How a way in looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ease {
    Inviting,
    Fair,
    Hard,
}

impl Ease {
    /// From how much of the means it takes.
    fn of(share: f32) -> Self {
        if share < 0.62 {
            Self::Inviting
        } else if share < 0.95 {
            Self::Fair
        } else {
            Self::Hard
        }
    }
}

/// Through a wall, with stones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThroughAWall {
    pub stone: Material,
    pub height: f32,
    /// How thick it is (metres).
    pub depth: f32,
    /// About how many good stones a breach takes.
    pub stones: f32,
    /// How much of the means it takes, 1 for all of them.
    pub takes: f32,
}

/// Through the gate, with the ram.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThroughTheGate {
    pub water: bool,
    pub portcullis: bool,
    /// The steepest of the way up (radians).
    pub steepest: f32,
    /// About how many good blows it takes.
    pub blows: f32,
    /// How many archers reach whoever works there.
    pub bows: usize,
    /// How much of the means it takes with all the hands an engine can use.
    pub manned: f32,
    /// How much of the means it takes, 1 for all of them.
    pub takes: f32,
}

/// Over a wall, with the siege tower: the stretch that looks best for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverAWall {
    /// Its number among the tower's stretches, and which way it looks.
    pub stretch: usize,
    pub name: &'static str,
    pub water: bool,
    pub steepest: f32,
    /// How high the bridge has to be (metres).
    pub height: f32,
    /// How many engines on towers rake it.
    pub engines: usize,
    /// How much of the means it takes with all the hands an engine can use.
    pub manned: f32,
    /// How much of the means it takes, 1 for all of them.
    pub takes: f32,
}

macro_rules! eased {
    ($($way:ty),+) => {$(
        impl $way {
            #[must_use]
            pub fn ease(&self) -> Ease {
                Ease::of(self.takes)
            }
        }
    )+};
}
eased!(ThroughAWall, ThroughTheGate, OverAWall);

/// One of the ways in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WayIn {
    Wall,
    Gate,
    Over,
}

/// See the module.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scout {
    pub wall: Option<ThroughAWall>,
    pub gate: Option<ThroughTheGate>,
    pub over: Option<OverAWall>,
}

impl Scout {
    /// Rides around the castle.
    #[must_use]
    pub(crate) fn of(siege: &Siege) -> Self {
        let scout = Self {
            wall: wall(siege),
            gate: gate(siege),
            over: over(siege),
        };
        scout.with(siege.scenario().stones, siege.scenario().company)
    }

    /// The same castle for besiegers with so many stones and people.
    #[must_use]
    pub fn with(mut self, stones: u16, people: u16) -> Self {
        // A crew too small works slower, and those it loses are not replaced.
        let short = |enough: u16| f32::from(enough.max(people)) / f32::from(people.max(1));
        if let Some(way) = &mut self.wall {
            way.takes = way.stones / f32::from(stones).max(0.1) * short(ENOUGH_TO_THROW);
        }
        if let Some(way) = &mut self.gate {
            // Under the walls it counts twice: longer in reach of the bows, with fewer to spare.
            way.takes = way.manned * short(ENOUGH_TO_RAM) * short(ENOUGH_TO_RAM);
        }
        if let Some(way) = &mut self.over {
            way.takes = way.manned * short(ENOUGH_FOR_A_TOWER) * short(ENOUGH_FOR_A_TOWER);
        }
        self
    }

    /// The way in that takes the least, and how much of the means that is.
    fn best(&self) -> Option<(f32, WayIn)> {
        let ways = [
            self.wall.map(|way| (way.takes, WayIn::Wall)),
            self.gate.map(|way| (way.takes, WayIn::Gate)),
            self.over.map(|way| (way.takes, WayIn::Over)),
        ];
        let ways = ways.into_iter().flatten();
        ways.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The way in that takes the least.
    #[must_use]
    pub fn easiest(&self) -> Option<WayIn> {
        self.best().map(|(_, way)| way)
    }

    /// How much of the means the easiest way in takes.
    #[must_use]
    pub fn least(&self) -> Option<f32> {
        self.best().map(|(takes, _)| takes)
    }

    /// The plan that goes there, with stones to help it.
    #[must_use]
    pub fn plan(&self) -> Plan {
        match self.easiest() {
            Some(WayIn::Wall) => Plan::Stones(1),
            Some(WayIn::Gate) | None => Plan::Both,
            Some(WayIn::Over) => Plan::Cover,
        }
    }
}

fn wall(siege: &Siege) -> Option<ThroughAWall> {
    let structure = &siege.scenario().structure;
    let passages = structure.passages.iter().zip(siege.breaches());
    let (passage, breach) = passages
        .filter(|(passage, _)| passage.kind == PassageKind::Wall)
        .min_by(|a, b| a.1.height.total_cmp(&b.1.height))?;
    let near = |block: &&crate::Block| {
        let off = block.position - passage.centre;
        off.0.abs() + off.2.abs() < 3.0
    };
    let stone = structure.blocks.iter().find(near)?.material;
    let height = breach.height;
    let depth = 2.0 * passage.half_depth;
    let timber = siege.garrison().timber();
    let stones = stones_for(stone, height, depth) + BARRED * f32::from(timber.saturating_sub(4));
    Some(ThroughAWall {
        stone,
        height,
        depth,
        stones,
        takes: 0.0,
    })
}

/// About how many good stones open a wall.
fn stones_for(stone: Material, height: f32, depth: f32) -> f32 {
    let tough = stone.properties().toughness / Material::Limestone.properties().toughness;
    1.5 + 0.8 * height * tough * depth / (2.0 * UNIT)
}

fn gate(siege: &Siege) -> Option<ThroughTheGate> {
    let (_, ram) = siege.ram()?;
    let gate = siege.scenario().structure.gate.as_ref()?;
    let toughness = siege.scenario().gate_toughness;
    let portcullis = gate.portcullis.is_some();
    let harm = toughness * (BAR.max(LEAF) + if portcullis { PORTCULLIS } else { 0.0 });
    let blows = (harm / BLOW).ceil();
    let water = siege.is_wet(gate.frame.origin);
    let steepest = ram.steepest();
    // A blow every six seconds, the water, and what a way up costs a crew; and what the bows over the
    // gate cost it, who shoot at nobody as well as at the ram.
    let at = gate.frame.origin + turn(gate.frame.yaw).rotate(Vector::Z * BEFORE_THE_GATE);
    let bows = siege.garrison().archers_on(siege.people(), at);
    #[allow(clippy::cast_precision_loss)]
    let shot_at = BOW * bows as f32;
    let seconds = 6.0 * blows + if water { LAYING } else { 0.0 } + 90.0 * steepest + shot_at;
    Some(ThroughTheGate {
        water,
        portcullis,
        steepest,
        blows,
        bows,
        manned: seconds / 110.0,
        takes: 0.0,
    })
}

/// How much is against a stretch, 0 to about 1: water, a way up, engines that rake it.
fn against(siege: &Siege, stretch: &Stretch, steepest: f32) -> f32 {
    let to = stretch.route.to.origin;
    let water = if siege.is_wet(to) { 0.5 } else { 0.0 };
    #[allow(clippy::cast_precision_loss)]
    let engines = 0.35 * raking(siege, to) as f32;
    water + engines + steepest
}

/// The engines on towers that can turn on whoever comes to a wall.
#[must_use]
pub fn raking(siege: &Siege, foot: Vector) -> usize {
    let throwers = siege.garrison().throwers().iter();
    throwers
        .filter(|thrower| !thrower.is_lost() && (thrower.at - foot).length() < RAKES)
        .count()
}

fn over(siege: &Siege) -> Option<OverAWall> {
    let (_, tower) = siege.tower()?;
    if tower.state() != EngineState::Camped {
        return None;
    }
    let ways = tower
        .stretches()
        .iter()
        .enumerate()
        .map(|(index, stretch)| {
            let steepest = crate::Tower::steepest(stretch);
            let to = stretch.route.to.origin;
            let share = 0.4 + against(siege, stretch, steepest);
            let way = OverAWall {
                stretch: index,
                name: stretch.name,
                water: siege.is_wet(to),
                steepest,
                height: stretch.walk + PARAPET_HEIGHT,
                engines: raking(siege, to),
                manned: share,
                takes: 0.0,
            };
            (share, way)
        });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, way)| way)
}
