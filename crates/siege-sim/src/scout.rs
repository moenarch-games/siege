//! What can be told of a castle from outside before anything is spent: for each way in, what makes it
//! hard and about what it would take of what there is. It is worked out from the same numbers the rules
//! use. The panel shows it to the player, and [`crate::gunner::Plan::Read`] chooses by it, which is how
//! the checks tell whether it is worth reading.

use crate::campaign::{MOST_PEOPLE, MOST_STONES};
use crate::engine::EngineState;
use crate::gate::{BAR, LEAF, PORTCULLIS};
use crate::gunner::{Approach, Plan};
use crate::material::Material;
use crate::math::{Vector, turn};
use crate::siege::Siege;
use crate::skill::{Skill, Skills};
use crate::stretch::{Lands, PARAPET_HEIGHT, Stance};
use crate::structure::{PassageKind, UNIT};

/// How far an engine on a tower rakes a wall (metres).
pub const RAKES: f32 = 26.0;
/// What a blow of a good crew in step does to what it strikes (N·s).
const BLOW: f32 = 6_000.0;
/// Where a ram's crew is shot at for longest (metres before the gate).
const BEFORE_THE_GATE: f32 = 6.0;

// What follows was measured with the gunner on some hundred castles with different companies: what a way
// asks for is what it was taken with two times in three. See `examples/campaign.rs`, `castle` and `seat`.

/// The archers of an ordinary garrison, by how far off (degrees) and how often (seconds) they shoot.
const ORDINARY: f32 = 4.0 * 8.0;
/// People it takes for every such bow over the gate, and more where there is water before it; and the
/// fewest who bring a ram up under nobody's eyes, by the skill of its crew: a green one needs others to take
/// the places of those who fall. What closes the gate hardly matters beside them: the
/// blows it takes more are struck in the time that is left.
const FOR_A_BOW: f32 = 1.35;
const FOR_WATER: f32 = 7.0;
const FOR_A_RAM: [f32; 3] = [16.0, 9.0, 9.0];
/// The people a crew behind screens needs, and more for every such bow: with 18 bows over a seat's gate 15 people took
/// it 35 times of 38 and 12 people 12 times, with 30 it was 21 and 3, and 18 people took it 31 times.
const BEHIND_SCREENS: f32 = 11.5;
const FOR_A_BOW_AT_SCREENS: f32 = 0.165;
/// So many times as many without screens where no stone opens the gate's walls instead: such crews took 2 of 36
/// gates that would have looked fair without this.
pub(crate) const UNSCREENED: f32 = 1.5;
/// Those a siege tower needs against an ordinary garrison (archers, and men-at-arms twice), and more for
/// every one it is stronger by, for water, and for a hill: there it leans back, and those who come over its
/// bridge one by one find everybody waiting.
const FOR_A_TOWER: f32 = 15.0;
const AGAINST: f32 = 25.0;
const FOR_A_DEFENDER: f32 = 0.3;
/// With more men-at-arms than this they outnumber the party on the bridge, and every one counts for much.
const GUARDS: u16 = 9;
const FOR_ONE_MORE: f32 = 7.0;
const FEWEST_FOR_A_TOWER: f32 = 9.0;
const FOR_WATER_THERE: f32 = 8.0;
/// And for an engine on a tower that can turn on it: what is pushed slowly burns.
const FOR_AN_ENGINE: f32 = 3.0;
const FOR_A_SLOPE: f32 = 10.0;
/// A trebuchet's crew, with some to take the places of those who fall.
const FOR_A_TREBUCHET: f32 = 8.0;
/// The stones that clear the way for ram and tower: some, and more for an engine that turns on it.
const TO_CLEAR: f32 = 3.0;
const AT_AN_ENGINE: f32 = 1.0;
/// Of the people a gate asks for, so many fall before it, by the skill of the ram's crew.
const FALL_AT_THE_GATE: [f32; 3] = [0.3, 0.25, 0.25];
/// And so many under a tower that is pushed up a slope steeper than this (radians).
const ON_A_SLOPE: u16 = 7;
const STEEP: f32 = 0.2;
/// A gate that asks for more than this is not open before the day is half gone.
const UNTIL_LATE: f32 = 16.0;
/// With more blows than this the gate outlasts the day.
const IN_A_DAY: f32 = 28.0;
/// What is left of the stones a wall takes, for crews of every skill. Of green crews that brought about what ordinary ones ask
/// for (0.87 to 1.05 of it), 84 of 112 opened one, so that less than that is fair.
const OF_THE_STONES: [f32; 3] = [0.88, 0.8, 0.65];
/// The same of a wall that is cramped with iron, and of what bars it: light stones hardly crack it. Seasoned crews that
/// brought what 0.8 asks for opened 74 of 145 seats' walls, veteran ones that brought what is asked of them 44 of 69.
const OF_THE_STONES_AT_CRAMPS: [f32; 3] = [1.3, SEASONED_AT_CRAMPS, 0.62];
pub(crate) const SEASONED_AT_CRAMPS: f32 = 0.96;
/// Every stone a cramped wall takes beyond so many counts twice: seasoned crews opened 2 of 11 high ones that looked
/// just fair without that.
const HIGH_AT_CRAMPS: f32 = 10.0;
/// Stones for every timber the garrison has to bar a breach with, beside an ordinary one's.
const AT_A_BARRICADE: f32 = 0.75;
const ORDINARY_TIMBER: f32 = 4.0;
/// Masonry that is cramped more than this no stone cracks.
const NO_STONE: f32 = 20.0;
/// More than any company has.
const NO_WAY: f32 = 99.0;
/// Where what is asked for is all there is, a way looks just fair.
const FAIR: f32 = 0.95;

/// How a way in looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ease {
    Inviting,
    Fair,
    Hard,
}

impl Ease {
    /// From how much of the means it takes.
    pub(crate) fn of(share: f32) -> Self {
        if share < 0.62 {
            Self::Inviting
        } else if share <= FAIR {
            Self::Fair
        } else {
            Self::Hard
        }
    }
}

/// What there is to take a castle with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Means {
    pub people: u16,
    pub stones: u16,
    pub skills: Skills,
}

/// The people and the stones that make a way in fair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub people: f32,
    pub stones: f32,
}

impl Needs {
    /// How much of what there is that takes, by what is scarcer.
    fn of(self, means: Means) -> f32 {
        let people = self.people / f32::from(means.people.max(1));
        let stones = self.stones / f32::from(means.stones).max(0.1);
        FAIR * people.max(stones)
    }
}

/// Through a wall, with stones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThroughAWall {
    pub stone: Material,
    pub height: f32,
    /// How thick it is (metres).
    pub depth: f32,
    /// Its blocks are cramped with iron.
    pub cramped: bool,
    /// So many people and stones make it fair.
    pub needs: Needs,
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
    /// So many people and stones make it fair.
    pub needs: Needs,
    /// How much of the means it takes, 1 for all of them.
    pub takes: f32,
}

impl ThroughTheGate {
    /// It bears more blows than a day holds.
    #[must_use]
    pub fn outlasts_a_day(&self) -> bool {
        self.blows > IN_A_DAY
    }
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
    /// How the best tower for it would stand on the steepest ground before it.
    pub footing: Stance,
    /// So many people and stones make it fair.
    pub needs: Needs,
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

impl WayIn {
    pub const ALL: [Self; 3] = [Self::Wall, Self::Gate, Self::Over];

    /// The plan that goes there, with stones to help it.
    #[must_use]
    pub fn plan(self) -> Plan {
        match self {
            Self::Wall => Plan::Stones(1),
            Self::Gate => Plan::Both,
            Self::Over => Plan::Cover,
        }
    }
}

/// What a way in asks for before it looks fair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asks {
    pub people: u16,
    pub stones: u16,
}

/// What a way in usually costs those who take it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Costs {
    /// Besiegers who fall.
    pub people: u16,
    pub stones: u16,
    /// Whether half of the day is gone by then.
    pub late: bool,
}

/// See the module.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scout {
    pub wall: Option<ThroughAWall>,
    pub gate: Option<ThroughTheGate>,
    pub over: Option<OverAWall>,
    /// What the besiegers have, with how well the crews know their engines, by the way in.
    pub means: Means,
    /// The same ways for crews of every [`Skill`].
    known: [Ways; 3],
}

/// The three ways in as they are to crews of one skill.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ways {
    wall: Option<ThroughAWall>,
    gate: Option<ThroughTheGate>,
    over: Option<OverAWall>,
}

impl Scout {
    /// Rides around the castle.
    #[must_use]
    pub(crate) fn of(siege: &Siege) -> Self {
        let scout = Self {
            known: Skill::ALL.map(|skill| Ways {
                wall: wall(siege, skill),
                gate: gate(siege, skill),
                over: over(siege, skill),
            }),
            ..Self::default()
        };
        let scenario = siege.scenario();
        scout.with(Means {
            people: scenario.company,
            stones: scenario.stones,
            skills: scenario.skills,
        })
    }

    /// The same castle for other besiegers.
    #[must_use]
    pub fn with(mut self, means: Means) -> Self {
        let [stones, ram, tower] = means.skills.map(|skill| self.known[skill as usize]);
        (self.wall, self.gate, self.over) = (stones.wall, ram.gate, tower.over);
        self.means = means;
        if let Some(way) = &mut self.wall {
            way.takes = way.needs.of(means);
        }
        if let Some(way) = &mut self.gate {
            way.takes = way.needs.of(means);
        }
        if let Some(way) = &mut self.over {
            way.takes = way.needs.of(means);
        }
        self
    }

    /// How much of the means a way in takes, 1 for all of them; none if there is no such way.
    #[must_use]
    pub fn takes(&self, way: WayIn) -> Option<f32> {
        match way {
            WayIn::Wall => self.wall.map(|way| way.takes),
            WayIn::Gate => self.gate.map(|way| way.takes),
            WayIn::Over => self.over.map(|way| way.takes),
        }
    }

    /// How a way in looks; none if there is no such way.
    #[must_use]
    pub fn ease_of(&self, way: WayIn) -> Option<Ease> {
        self.takes(way).map(Ease::of)
    }

    /// The fewest people and stones with which a way in looks fair; none if there is no such way, or if
    /// no company could bring them, with a crew of `skill` at its engine.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn asks(&self, way: WayIn, skill: Skill) -> Option<Asks> {
        let known = &self.known[skill as usize];
        let Needs { people, stones } = match way {
            WayIn::Wall => known.wall?.needs,
            WayIn::Gate => known.gate?.needs,
            WayIn::Over => known.over?.needs,
        };
        let asks = Asks {
            people: people.ceil() as u16,
            stones: stones.ceil() as u16,
        };
        (asks.people <= MOST_PEOPLE && asks.stones <= MOST_STONES).then_some(asks)
    }

    /// The way in that takes the least, and how much of the means that is.
    fn best(&self) -> Option<(f32, WayIn)> {
        let ways = WayIn::ALL.map(|way| (self.takes(way), way));
        let ways = ways
            .into_iter()
            .filter_map(|(takes, way)| Some((takes?, way)));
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

    /// How the easiest way in looks.
    #[must_use]
    pub fn ease(&self) -> Option<Ease> {
        self.least().map(Ease::of)
    }

    /// What a way in usually costs those who take it.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn costs(&self, way: WayIn) -> Costs {
        let asked = self.gate.map_or(0.0, |way| way.needs.people);
        let (people, stones, late) = match way {
            WayIn::Wall => (0, 5, false),
            WayIn::Gate => {
                let people = (FALL_AT_THE_GATE[self.means.skills[way as usize] as usize] * asked)
                    .round() as u16;
                (people, 6, asked > UNTIL_LATE)
            }
            WayIn::Over => {
                let steepest = self.over.map_or(0.0, |way| way.steepest);
                (if steepest > STEEP { ON_A_SLOPE } else { 1 }, 5, false)
            }
        };
        Costs {
            people,
            stones,
            late,
        }
    }

    /// About how likely a way in is to be taken, as the gunner has taken castles on the way: nearly surely where
    /// it looks inviting, four times in five where it is just fair, and soon hardly ever beyond.
    #[must_use]
    pub fn chance(&self, way: WayIn) -> f32 {
        self.takes(way).map_or(0.0, |takes| likely(way, takes))
    }

    /// How likely it is by the easiest way.
    #[must_use]
    pub fn best_chance(&self) -> f32 {
        self.easiest().map_or(0.0, |way| self.chance(way))
    }

    /// The plan that goes the easiest way.
    #[must_use]
    pub fn plan(&self) -> Plan {
        self.easiest().map_or(Plan::Both, WayIn::plan)
    }
}

fn likely(way: WayIn, takes: f32) -> f32 {
    let most = match way {
        WayIn::Wall => 0.98,
        WayIn::Gate => 0.96,
        WayIn::Over => 0.9,
    };
    most / (1.0 + libm::expf(9.0 * (takes - 1.1)))
}

/// How likely a green crew is to get through a thick wall of a castle that nobody has built yet, whose courses end at
/// `top`, with so many timbers to bar it: as the scout says of the castle once it stands.
pub(crate) fn through_a_thick_wall(stone: Material, top: f32, timber: u16, means: Means) -> f32 {
    let whole = stones_for(stone, top + PARAPET_HEIGHT, 3.0 * UNIT);
    let needs = Needs {
        people: FOR_A_TREBUCHET,
        stones: whole * OF_THE_STONES[Skill::Green as usize] + barring(timber),
    };
    likely(WayIn::Wall, needs.of(means))
}

/// The stones that go into what so many timbers bar.
fn barring(timber: u16) -> f32 {
    AT_A_BARRICADE * (f32::from(timber) - ORDINARY_TIMBER).max(0.0)
}

fn wall(siege: &Siege, skill: Skill) -> Option<ThroughAWall> {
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
    let barred = barring(siege.garrison().spec().timber);
    let cramped = siege.scenario().cramps > 1.0;
    let whole = stones_for(stone, height, depth);
    let stones = if siege.scenario().cramps > NO_STONE {
        NO_WAY
    } else if cramped {
        (whole + (whole - HIGH_AT_CRAMPS).max(0.0) + barred)
            * OF_THE_STONES_AT_CRAMPS[skill as usize]
    } else {
        whole * OF_THE_STONES[skill as usize] + barred
    };
    Some(ThroughAWall {
        stone,
        height,
        depth,
        cramped,
        needs: Needs {
            people: FOR_A_TREBUCHET,
            stones,
        },
        takes: 0.0,
    })
}

/// The stones that open a wall two times in three, with the men-at-arms barring it again. A thick wall
/// takes them one layer after the other, and what falls from behind fills the gap.
fn stones_for(stone: Material, height: f32, depth: f32) -> f32 {
    let tough = stone.properties().toughness / Material::Limestone.properties().toughness;
    let layers = depth / (2.0 * UNIT);
    3.0 + 0.8 * height * libm::sqrtf(tough) * layers * layers
}

fn gate(siege: &Siege, skill: Skill) -> Option<ThroughTheGate> {
    let (_, ram) = siege.ram()?;
    let gate = siege.scenario().structure.gate.as_ref()?;
    let toughness = siege.scenario().gate_toughness;
    let portcullis = gate.portcullis.is_some();
    let harm = toughness * (BAR.max(LEAF) + if portcullis { PORTCULLIS } else { 0.0 });
    let blows = (harm / BLOW).ceil();
    let water = siege.is_wet(gate.frame.origin);
    let steepest = ram.steepest();
    // It is the bows over the gate that cost the crew, who shoot at nobody as well as at the ram.
    let at = gate.frame.origin + turn(gate.frame.yaw).rotate(Vector::Z * BEFORE_THE_GATE);
    let bows = siege.garrison().archers_on(siege.people(), at);
    #[allow(clippy::cast_precision_loss)]
    let bows_there = bows as f32 * aim(siege);
    let shot_at = match skill {
        Skill::Green => FOR_A_BOW * bows_there,
        _ => BEHIND_SCREENS + FOR_A_BOW_AT_SCREENS * bows_there,
    };
    let held_up = water && skill < Skill::Veteran;
    let people = shot_at + if held_up { FOR_WATER } else { 0.0 };
    let alone = skill == Skill::Green && siege.scenario().cramps > NO_STONE;
    let people = if alone { UNSCREENED * people } else { people };
    let people = if blows > IN_A_DAY { NO_WAY } else { people };
    Some(ThroughTheGate {
        water,
        portcullis,
        steepest,
        blows,
        bows,
        needs: Needs {
            people: people.max(FOR_A_RAM[skill as usize]),
            stones: TO_CLEAR,
        },
        takes: 0.0,
    })
}

/// What an archer of the garrison is worth beside an ordinary one.
fn aim(siege: &Siege) -> f32 {
    let spec = siege.garrison().spec();
    ORDINARY / (spec.spread * spec.rest).max(1.0)
}

/// The people a tower needs against this garrison on level ground.
fn against(siege: &Siege) -> f32 {
    let spec = siege.garrison().spec();
    let strength = f32::from(spec.archers) * aim(siege) + 2.0 * f32::from(spec.guards);
    let more = f32::from(spec.guards.saturating_sub(GUARDS));
    FOR_A_TOWER + FOR_A_DEFENDER * (strength - AGAINST) + FOR_ONE_MORE * more
}

/// How a tower would stand on its way to a stretch, with a bridge that lies well there and as much on it
/// as it needs: it tips where there is none that does.
fn footing(tower: &crate::Tower, stretch: usize) -> Stance {
    let top = tower.stretches()[stretch].walk + PARAPET_HEIGHT;
    let bridges = (0..9u8).map(|step| 3.6 + 0.6 * f32::from(step));
    let ways = bridges.flat_map(|bridge| {
        [8.0, 6.0].map(|party| Approach {
            stretch,
            bridge,
            party,
            hides: 2.0,
        })
    });
    let prospects = ways.map(|way| tower.tried(way).prospect(top, true));
    let stand = prospects.filter(|prospect| prospect.lands == Lands::Well);
    let stand = stand.map(|prospect| prospect.footing);
    stand
        .min_by_key(|stance| *stance as u8)
        .unwrap_or(Stance::Tips)
}

/// The engines on towers that can turn on whoever comes to a wall.
#[must_use]
pub fn raking(siege: &Siege, foot: Vector) -> usize {
    let throwers = siege.garrison().throwers().iter();
    throwers
        .filter(|thrower| !thrower.is_lost() && (thrower.at - foot).length() < RAKES)
        .count()
}

fn over(siege: &Siege, skill: Skill) -> Option<OverAWall> {
    let (_, tower) = siege.tower()?;
    if tower.state() != EngineState::Camped {
        return None;
    }
    let tower = &tower.known(skill);
    let against = against(siege).max(FEWEST_FOR_A_TOWER);
    let ways = tower
        .stretches()
        .iter()
        .enumerate()
        .map(|(index, stretch)| {
            let steepest = crate::Tower::steepest(stretch);
            let to = stretch.route.to.origin;
            let footing = footing(tower, index);
            let engines = raking(siege, to);
            let water = siege.is_wet(to);
            let slope = match footing {
                Stance::Tips => NO_WAY,
                // A push or a bolt tips it.
                Stance::TopHeavy => FOR_A_SLOPE,
                Stance::Steady if steepest > STEEP => FOR_A_SLOPE,
                Stance::Steady => 0.0,
            };
            let held_up = water && skill < Skill::Veteran;
            #[allow(clippy::cast_precision_loss)]
            let count = engines as f32;
            let fire = FOR_AN_ENGINE * count + if held_up { FOR_WATER_THERE } else { 0.0 };
            let needs = Needs {
                people: against + slope + fire,
                stones: TO_CLEAR + AT_AN_ENGINE * count,
            };
            let way = OverAWall {
                stretch: index,
                name: stretch.name,
                water,
                steepest,
                height: stretch.walk + PARAPET_HEIGHT,
                engines,
                footing,
                needs,
                takes: 0.0,
            };
            // Of equals the gentlest, away from the engines.
            (needs.people + needs.stones + 10.0 * steepest, way)
        });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, way)| way)
}
