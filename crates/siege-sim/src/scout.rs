//! What can be told of a castle from outside before anything is spent: for each way in, what makes it
//! hard and about what it would take of what there is. It is worked out from the same numbers the rules
//! use. The panel shows it to the player, and [`crate::gunner::Plan::Read`] chooses by it, which is how
//! the checks tell whether it is worth reading.
//!
//! There are two measures of a way in, and they are not the same. What it [takes](Scout::takes) of the means is what
//! castles are drawn and held by: another measure there would be other castles. How likely it is to
//! [fall](Scout::chance) was read off sieges the gunner played, and is what the scout's [words](Ease) and the advice on
//! the map go by.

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
/// What is asked for is this much of what there is when nothing is left over. Castles are drawn by it: one that should
/// be too much for somebody takes more.
pub(crate) const ALL_THERE_IS: f32 = 0.95;

/// How a way in looks: each word stands for how often such a way falls to who goes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ease {
    Inviting,
    Fair,
    Doubtful,
    Hard,
    Hopeless,
}

impl Ease {
    pub const ALL: [Self; 5] = [
        Self::Inviting,
        Self::Fair,
        Self::Doubtful,
        Self::Hard,
        Self::Hopeless,
    ];

    /// The least of the chances that are called so. Every word goes up to the one before it.
    #[must_use]
    pub const fn from(self) -> f32 {
        match self {
            Self::Inviting => 0.9,
            Self::Fair => 0.7,
            Self::Doubtful => 0.4,
            Self::Hard => 0.1,
            Self::Hopeless => 0.0,
        }
    }

    #[must_use]
    pub fn of(chance: f32) -> Self {
        let word = Self::ALL.into_iter().find(|word| chance >= word.from());
        word.unwrap_or(Self::Hopeless)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Inviting => "inviting",
            Self::Fair => "fair",
            Self::Doubtful => "doubtful",
            Self::Hard => "hard",
            Self::Hopeless => "hopeless",
        }
    }

    /// Whether whoever goes there mostly gets in: what the scout says a company is fit for.
    #[must_use]
    pub fn is_good(self) -> bool {
        self <= Self::Fair
    }
}

/// How likely a way of one kind is to fall, by how much it takes of what counts there: as often as not where that is
/// `even`, and the `steeper` the sooner it is nearly sure on one side and hopeless on the other.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Odds {
    even: f32,
    steeper: f32,
    /// However much it takes.
    at_least: f32,
}

/// A siege can go wrong anywhere.
const MOST: f32 = 0.98;

impl Odds {
    const fn new(even: f32, steeper: f32) -> Self {
        Self {
            even,
            steeper,
            at_least: 0.0,
        }
    }

    /// Where the people are given with whom it falls as often as not.
    const fn about_even(steeper: f32) -> Self {
        Self::new(ALL_THERE_IS, steeper)
    }

    fn of(self, counts: Needs, means: Means) -> f32 {
        let more = MOST - self.at_least;
        self.at_least + more / (1.0 + libm::powf(counts.of(means) / self.even, self.steeper))
    }

    /// What has to be there for a way of which this counts to look just fair.
    fn fair(self, counts: Needs) -> Needs {
        // A little more than the least that is called so, for what is lost in reckoning.
        let chance = Ease::Fair.from() + 1e-3;
        let more = (MOST - self.at_least) / (chance - self.at_least);
        let takes = self.even * libm::powf(more - 1.0, 1.0 / self.steeper);
        Needs {
            people: counts.people * ALL_THERE_IS / takes,
            stones: counts.stones * ALL_THERE_IS / takes,
        }
    }
}

// The odds, fitted to some 22000 sieges: 470 marches of every difficulty, in which every castle ahead was tried by every
// way in (`words` in `examples/campaign.rs`), and 750 castles for themselves (`castle`), whose garrisons are stronger. Of a
// way in counts whether the castle fell by it, and not at all if it did by another one first. What a crew has learned is in
// what a way takes; what differs is the kind of way.

/// A thin wall comes down to far fewer stones than it seems to ask for.
const THIN: Odds = Odds::new(2.3, 2.5);
/// To green crews and to those that have learned, here and at the next two.
const THICK: [Odds; 2] = [Odds::new(1.0, 4.5), Odds::new(1.1, 3.5)];
const CRAMPED: [Odds; 2] = [Odds::new(0.95, 3.0), Odds::new(1.1, 4.0)];
/// A thick one whose garrison has less timber than an ordinary one to bar a breach with.
const HARDLY_BARRED: Odds = Odds::new(1.2, 3.0);
const A_GATE: [Odds; 2] = [Odds::about_even(4.1), Odds::new(1.9, 5.0)];
/// With more bows than this over it they decide it.
const MANY_BOWS: usize = 12;
const WATCHED: Odds = Odds::new(1.0, 5.5);
/// No ram breaks a gate that is bound with iron, but before one that stands at it under the stones many a garrison gives up.
const IRONBOUND: Odds = Odds::about_even(3.2);
const LEVEL: Odds = Odds::about_even(4.6);
/// Over water the tower stands long under the bows: either there are the people for that, or hardly one in six gets over.
const OVER_WATER: Odds = Odds {
    at_least: 0.15,
    ..Odds::new(0.9, 15.0)
};
/// Up a slope it leans back, and a longer bridge helps.
const UP_A_SLOPE: [Odds; 3] = [
    Odds::new(0.6, 5.0),
    Odds::about_even(3.5),
    Odds::new(0.95, 6.0),
];
/// No crew gets in here, whatever it has.
const NEVER: Odds = Odds::new(0.01, 9.0);

/// The people with whom as many of these ways fell as not, beside an ordinary garrison of twelve archers and five
/// men-at-arms. A green ram's crew before a gate without grate or water, and more people for what there is of it:
const EVEN_AT_A_GATE: f32 = 9.1;
const FOR_AN_ARCHER: f32 = 0.93;
const FOR_A_GRATE: f32 = 4.5;
const FOR_WATER_BEFORE_IT: f32 = 2.5;
/// With a ram before a gate bound with iron: fewer for a crew that has learned, and for every engine on the towers after the
/// first, for the garrison loses heart with them.
const EVEN_AT_IRON: f32 = 21.9;
const LESS_IF_LEARNED: f32 = 8.5;
const LESS_FOR_AN_ENGINE: f32 = 8.2;
const FOR_A_GUARD_AT_IRON: f32 = 4.4;
const FOR_WATER_AT_IRON: f32 = 8.5;
/// Where the wall is thin the stones are in first if all goes well.
const WHERE_THE_WALL_IS_THIN: f32 = 4.7;
/// With a tower on level ground, and with one whose crew has learned up a slope.
const EVEN_ON_LEVEL_GROUND: f32 = 11.5;
const FOR_AN_ARCHER_THERE: f32 = 0.74;
const FOR_A_GUARD_THERE: f32 = 1.6;
const EVEN_UP_A_SLOPE: f32 = 21.3;
const FOR_A_GUARD_UP_A_SLOPE: f32 = 2.0;
const FOR_AN_ENGINE_UP_A_SLOPE: f32 = 5.6;
/// Nobody takes a castle with fewer.
const FEWEST_TO_BE_EVEN: f32 = 3.0;

/// So many people, whatever there is of stones.
fn people(count: f32) -> Needs {
    Needs {
        people: count.max(FEWEST_TO_BE_EVEN),
        stones: 0.0,
    }
}

/// How many more archers and men-at-arms the garrison has than an ordinary one.
fn beyond_ordinary(siege: &Siege) -> (f32, f32) {
    let spec = siege.garrison().spec();
    (f32::from(spec.archers) - 12.0, f32::from(spec.guards) - 5.0)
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
        ALL_THERE_IS * people.max(stones)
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
    /// How likely it is to fall.
    pub chance: f32,
    /// What the odds go by.
    counts: Needs,
    odds: Odds,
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
    /// How likely it is to fall.
    pub chance: f32,
    /// What the odds go by.
    counts: Needs,
    odds: Odds,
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
    /// How likely it is to fall.
    pub chance: f32,
    /// What the odds go by.
    counts: Needs,
    odds: Odds,
}

macro_rules! eased {
    ($($way:ty),+) => {$(
        impl $way {
            #[must_use]
            pub fn ease(&self) -> Ease {
                Ease::of(self.chance)
            }

            /// The people and the stones with which it looks just fair.
            #[must_use]
            pub fn fair(&self) -> Needs {
                self.odds.fair(self.counts)
            }

            fn to(&mut self, means: Means) {
                self.takes = self.needs.of(means);
                self.chance = self.odds.of(self.counts, means);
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
            way.to(means);
        }
        if let Some(way) = &mut self.gate {
            way.to(means);
        }
        if let Some(way) = &mut self.over {
            way.to(means);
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
        self.takes(way).map(|_| Ease::of(self.chance(way)))
    }

    /// The fewest people and stones with which a way in looks fair; none if there is no such way, or if
    /// no company could bring them, with a crew of `skill` at its engine.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn asks(&self, way: WayIn, skill: Skill) -> Option<Asks> {
        let known = &self.known[skill as usize];
        let Needs { people, stones } = match way {
            WayIn::Wall => known.wall?.fair(),
            WayIn::Gate => known.gate?.fair(),
            WayIn::Over => known.over?.fair(),
        };
        let asks = Asks {
            people: people.ceil() as u16,
            stones: stones.ceil() as u16,
        };
        (asks.people <= MOST_PEOPLE && asks.stones <= MOST_STONES).then_some(asks)
    }

    /// The way in that is the likeliest to fall.
    #[must_use]
    pub fn easiest(&self) -> Option<WayIn> {
        let ways = WayIn::ALL.into_iter();
        let ways = ways.filter(|&way| self.takes(way).is_some());
        // The first of equals.
        ways.reduce(|a, b| {
            if self.chance(b) > self.chance(a) {
                b
            } else {
                a
            }
        })
    }

    /// How that looks.
    #[must_use]
    pub fn ease(&self) -> Option<Ease> {
        self.easiest().and_then(|way| self.ease_of(way))
    }

    /// The way in that takes the least, which a castle is drawn by.
    pub(crate) fn takes_least(&self) -> Option<WayIn> {
        self.best().map(|(_, way)| way)
    }

    /// The way in that takes the least, and how much of the means that is.
    fn best(&self) -> Option<(f32, WayIn)> {
        let ways = WayIn::ALL.map(|way| (self.takes(way), way));
        let ways = ways
            .into_iter()
            .filter_map(|(takes, way)| Some((takes?, way)));
        ways.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// How much of the means the way in takes that takes the least.
    #[must_use]
    pub fn least(&self) -> Option<f32> {
        self.best().map(|(takes, _)| takes)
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

    /// How likely a way in is to fall to who goes there; 0 if there is no such way.
    #[must_use]
    pub fn chance(&self, way: WayIn) -> f32 {
        match way {
            WayIn::Wall => self.wall.map_or(0.0, |way| way.chance),
            WayIn::Gate => self.gate.map_or(0.0, |way| way.chance),
            WayIn::Over => self.over.map_or(0.0, |way| way.chance),
        }
    }

    /// How likely it is by the easiest way.
    #[must_use]
    pub fn best_chance(&self) -> f32 {
        self.easiest().map_or(0.0, |way| self.chance(way))
    }

    /// How well a castle is open to a way in, from 0 to nearly 1, as it is drawn by: a first reading of the chance, kept
    /// because another would lay out other marches.
    pub(crate) fn open_to(&self, way: WayIn) -> f32 {
        self.takes(way).map_or(0.0, |takes| openness(way, takes))
    }

    /// The same of the way in that takes the least.
    pub(crate) fn open(&self) -> f32 {
        self.takes_least().map_or(0.0, |way| self.open_to(way))
    }

    /// The plan that goes the easiest way.
    #[must_use]
    pub fn plan(&self) -> Plan {
        self.easiest().map_or(Plan::Both, WayIn::plan)
    }
}

fn openness(way: WayIn, takes: f32) -> f32 {
    let most = match way {
        WayIn::Wall => 0.98,
        WayIn::Gate => 0.96,
        WayIn::Over => 0.9,
    };
    most / (1.0 + libm::expf(9.0 * (takes - 1.1)))
}

/// How well a thick wall of a castle that nobody has built yet is [open](Scout::open_to) to a green crew, whose courses
/// end at `top`, with so many timbers to bar it: as it is once the castle stands.
pub(crate) fn through_a_thick_wall(stone: Material, top: f32, timber: u16, means: Means) -> f32 {
    let whole = stones_for(stone, top + PARAPET_HEIGHT, 3.0 * UNIT);
    let needs = Needs {
        people: FOR_A_TREBUCHET,
        stones: whole * OF_THE_STONES[Skill::Green as usize] + barring(timber),
    };
    openness(WayIn::Wall, needs.of(means))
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
    let timber = siege.garrison().spec().timber;
    let barred = barring(timber);
    let barred_little = f32::from(timber) < ORDINARY_TIMBER;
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
    let needs = Needs {
        people: FOR_A_TREBUCHET,
        stones,
    };
    Some(ThroughAWall {
        stone,
        height,
        depth,
        cramped,
        needs,
        counts: needs,
        takes: 0.0,
        chance: 0.0,
        odds: if stones >= NO_WAY {
            NEVER
        } else if cramped {
            CRAMPED[learned(skill)]
        } else if depth <= THIN_TO {
            THIN
        } else if barred_little {
            HARDLY_BARRED
        } else {
            THICK[learned(skill)]
        },
    })
}

/// A wall that is thicker than this is a thick one (metres).
const THIN_TO: f32 = 1.5;

/// Which of two odds hold for a crew.
fn learned(skill: Skill) -> usize {
    usize::from(skill > Skill::Green)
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
    let people = people.max(FOR_A_RAM[skill as usize]);
    let (counts, odds) = if blows > IN_A_DAY {
        (before_iron(siege, skill, water), IRONBOUND)
    } else if bows > MANY_BOWS {
        (self::people(people), WATCHED)
    } else if skill == Skill::Green {
        let (archers, _) = beyond_ordinary(siege);
        let grate = if portcullis { FOR_A_GRATE } else { 0.0 };
        let water = if water { FOR_WATER_BEFORE_IT } else { 0.0 };
        let even = EVEN_AT_A_GATE + FOR_AN_ARCHER * archers + grate + water;
        (self::people(even), A_GATE[0])
    } else {
        (self::people(people), A_GATE[1])
    };
    Some(ThroughTheGate {
        water,
        portcullis,
        steepest,
        blows,
        bows,
        needs: Needs {
            people: if blows > IN_A_DAY { NO_WAY } else { people },
            stones: TO_CLEAR,
        },
        takes: 0.0,
        chance: 0.0,
        counts,
        odds,
    })
}

/// The people with whom a gate that no ram breaks falls as often as not.
fn before_iron(siege: &Siege, skill: Skill, water: bool) -> Needs {
    let passages = &siege.scenario().structure.passages;
    let mut walls = passages.iter().filter(|it| it.kind == PassageKind::Wall);
    let (_, guards) = beyond_ordinary(siege);
    let engines = siege.garrison().spec().throwers.saturating_sub(1);
    let when = |it: bool, more: f32| if it { more } else { 0.0 };
    let even = EVEN_AT_IRON + FOR_A_GUARD_AT_IRON * guards
        - LESS_FOR_AN_ENGINE * f32::from(engines)
        - when(skill > Skill::Green, LESS_IF_LEARNED)
        + when(water, FOR_WATER_AT_IRON)
        + when(
            walls.any(|it| 2.0 * it.half_depth <= THIN_TO),
            WHERE_THE_WALL_IS_THIN,
        );
    people(even)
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
            let (archers, guards) = beyond_ordinary(siege);
            let (counts, odds) = if footing == Stance::Tips {
                (needs, NEVER)
            } else if slope > 0.0 && skill == Skill::Seasoned {
                let even = EVEN_UP_A_SLOPE
                    + FOR_A_GUARD_UP_A_SLOPE * guards
                    + FOR_AN_ENGINE_UP_A_SLOPE * count;
                (people(even), UP_A_SLOPE[1])
            } else if slope > 0.0 {
                (people(needs.people), UP_A_SLOPE[skill as usize])
            } else if held_up {
                (people(needs.people), OVER_WATER)
            } else {
                let even = EVEN_ON_LEVEL_GROUND
                    + FOR_AN_ARCHER_THERE * archers
                    + FOR_A_GUARD_THERE * guards;
                (people(even), LEVEL)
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
                chance: 0.0,
                counts,
                odds,
            };
            // Of equals the gentlest, away from the engines.
            (needs.people + needs.stones + 10.0 * steepest, way)
        });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, way)| way)
}
