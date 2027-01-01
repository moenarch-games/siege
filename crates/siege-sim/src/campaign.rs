//! A campaign: a march of [`LEGS`] castles with one company. Whoever is lost stays lost, what is
//! thrown is gone, and what a castle leaves behind follows from how it was taken. Between two castles
//! the player chooses the next of two by what the scout tells and by what taking it gives; the last is
//! the lord's seat, known from the first day.
//!
//! The seed and the difficulty decide the castles and what they give, [`Report`]s decide the rest: a
//! campaign is its seed, its difficulty and what happened, which is all there is to keep of it.

use crate::castle::{Castle, Difficulty};
use crate::hash::unit;
use crate::people::{Health, Side};
use crate::scenario::Scenario;
use crate::scout::{Ease, Means, Scout, UNSCREENED, WayIn};
use crate::siege::{Banner, Outcome, Siege};
use crate::skill::{Crew, ENOUGH, Skill, Skills};
use crate::structure::PassageKind;

/// Raised whenever a kept campaign would come out as another one.
pub const RULES: u32 = 7;
/// Castles on a march, with the seat.
pub const LEGS: usize = 5;
/// The largest company: a crew for each of the three engines.
pub const MOST_PEOPLE: u16 = 30;
/// What its wagons carry.
pub const MOST_STONES: u16 = 12;
/// A company with fewer than this has no crew for a ram, and goes home.
pub const FEWEST: u16 = 3;

/// The stones the company goes on with beside its own: those gathered in the fields around a castle that
/// was not taken, those cut from one that stands, and from one that lies open. With more from the last, a trebuchet's
/// crew threw what it liked and still came everywhere with a full wagon; with six from one that stands, companies that
/// had taken a gate came with six to walls that ask for eight.
const FROM_THE_FIELDS: u16 = 1;
const FROM_WHOLE: u16 = 8;
const FROM_BROKEN: u16 = 6;
/// What a village or a quarry gives: at the castle that looks easier, and at the other.
const PEOPLE: [u16; 2] = [3, 6];
const STONES: [u16; 2] = [3, 6];
/// The first castle is the best of so many for what it is there for, and two between which there is a choice
/// are the best pair of so many of each kind.
const FIRST_OF: usize = 9;
const PAIRS: usize = 9;
/// The people and stones that marches have between their castles: mostly, after a lost siege, and at best.
const USUAL: [(u16, u16); 3] = [(20, 10), (14, 6), (24, 12)];
/// What the seat has beside its own on Easy, where its lord has prepared for nothing.
const UNPREPARED: More = More {
    archers: 2,
    guards: 1,
    timber: 0,
    ironbound: false,
    marksmen: false,
};
/// The ways in the seat may be open to. Not over a wall: a storm there is won or lost by how long stones have
/// worked on the wall before it, and hardly by who pushes the tower.
const ASKED: [WayIn; 2] = [WayIn::Wall, WayIn::Gate];
/// And elsewhere, by that way: its lord has prepared against the others, with an ironbound gate against the
/// ram, or timber to bar breaches with against stones. A gate has as many bows over it as it takes to look hard
/// to a crew that has learned nothing; a wall is [cramped](CRAMPS) for that.
const PREPARED: [&[More]; 2] = {
    const fn at_the_gate(archers: u16) -> More {
        More {
            archers,
            guards: 3,
            timber: 9,
            ironbound: false,
            marksmen: false,
        }
    }
    [
        &[More {
            archers: 5,
            guards: 3,
            timber: 0,
            ironbound: true,
            marksmen: false,
        }],
        &[
            at_the_gate(15),
            at_the_gate(18),
            at_the_gate(21),
            at_the_gate(25),
        ],
    ]
};
/// Over the gate on Normal, where archers shoot worse than on Hard, stand marksmen: without them 45 of 47 such seats
/// fell to a seasoned crew of 18 as well as of 25, and it was all one whom a march had cost. How far off and how often
/// they shoot is this much less.
const MARKSMEN: [More; 2] = {
    const fn marksmen(archers: u16) -> More {
        More {
            archers,
            guards: 3,
            timber: 9,
            ironbound: false,
            marksmen: true,
        }
    }
    [marksmen(21), marksmen(25)]
};
const BETTER: f32 = 0.75;
/// The archers and men-at-arms its lord has called from every castle on the way, where he has prepared: so
/// that a siege there goes by how it is led more than by luck, and it is the seat that asks for something.
const CALLED: (u16, u16) = (2, 1);
/// The archers that get to it from every castle left untaken. With two of them, who already knew the ram could go to
/// the castle that is too much, leave it at once, and win as often as who had taken the other one.
pub const FROM_BEHIND: u16 = 4;
/// How much of its own a strong gate bears with lighter doors: as much as a weak one.
const LIGHT: f32 = 0.42;
/// How many archers more its lord has called away, by difficulty: so that a lesson hangs on who goes there and not on
/// luck. Of green crews of 20 that took the ram alone to a dry gate, on Normal 53 of 71 got in with all these archers
/// and 36 of 42 with three fewer, on Hard 39 of 42 with eight fewer. With five fewer on Normal 52 of 54 did, and
/// planners won more than nine marches of ten. Over water it was 10 of 33, and eleven of the twenty fell.
const FEWER_BOWS: [u16; 3] = [0, 3, 8];
/// The same at the first castle of a march to a seat that asks for the trebuchet's crew. On Normal the ram took 39
/// of 63 of them with all their archers, and nobody chose to go there.
const FEWER_AT_FIRST: [u16; 3] = [0, 3, 5];
/// How many archers more a castle has over a gate that is [held](Build::Watched) like the seat's; and what one with
/// walls held so takes of an ordinary company whose crew has taken one castle, in what is [beside](BESIDE_FAIR) fair for
/// it: by the draw from fair to a little more. A crew that has learned nothing is beaten at either.
const WATCH: u16 = 22;
const HELD_TAKES: [f32; 2] = [0.72, 1.0];
const HELD_OF: usize = 15;
/// On so many marches it is the first choice that has such a castle, by the crew the seat asks for. Who always goes to
/// the other castle first and then where the work is runs into it only when it comes second, and on Normal that habit
/// won 82 of 125 marches for the trebuchet's crew against 101 of a plan.
const HELD_FIRST: [f32; 2] = [0.4, 0.5];
/// How much harder a blow has to be to crack the walls of such a castle, by difficulty. On Normal a green crew
/// opened 9 of 12 as they are, and with this 1, a seasoned one 6 and a veteran one 7; on Hard they are of granite,
/// and it was 4, 6 and 7 without.
const HELD_CRAMPS: [f32; 3] = [1.0, 5.0, 1.0];
/// What a gate bears that is bound with iron: more blows than a day holds.
const IRON: f32 = 8.0;
/// How much harder a blow has to be to crack a seat's masonry, whose blocks are cramped with iron, by the way in
/// it is open to. Through a low wall stones of 300 kg opened 8 such seats of 24, stones of 450 kg 17 and
/// stones of 600 kg 23. Around a gate no stone cracks it, or a trebuchet would open what is the ram's.
const CRAMPS: [f32; 2] = [8.0, 30.0];
/// The seat is drawn from so many castles, or twice as many where it has to ask for a crew, and the first
/// castle is the gentlest of so many.
const SEATS: u64 = 8;
/// How many work each engine, by the way in it is for.
const BANDS: [u16; 3] = [6, 8, 16];
const FIRSTS: u64 = 3;

/// What taking a castle gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    /// So many join the company.
    People(u16),
    /// So many stones, ready cut.
    Stones(u16),
    /// An abbey: whoever falls here is nursed and none of them is lost, and all the hurt are well.
    Abbey,
}

/// What the seat has beside what is its own as a castle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct More {
    pub archers: u16,
    pub guards: u16,
    /// To bar breaches with.
    pub timber: u16,
    /// Its gate is bound with iron.
    pub ironbound: bool,
    /// Its archers are better shots than others.
    pub marksmen: bool,
}

/// Those who march, and what they carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Company {
    pub fit: u16,
    /// The hurt: those who miss one more castle, and those who miss two.
    pub hurt: [u16; 2],
    pub stones: u16,
    /// Those of them who know an engine, by the way in it is for.
    pub crews: [Crew; 3],
}

/// What of a company's change after a siege is not in its [`Report`]: as in an [`Account`].
struct Aftermath {
    found: u16,
    back: u16,
    cut: u16,
}

impl Company {
    /// How well each engine is worked: a crew of which too few are left or fit works like any other.
    #[must_use]
    pub fn skills(&self) -> Skills {
        let mut skills = Skills::default();
        for ((skill, crew), enough) in skills.iter_mut().zip(self.crews).zip(ENOUGH) {
            if crew.fit >= enough {
                *skill = crew.skill;
            }
        }
        skills
    }

    /// What the scout judges a castle by.
    #[must_use]
    pub fn means(&self) -> Means {
        Means {
            people: self.fit,
            stones: self.stones,
            skills: self.skills(),
        }
    }

    /// The crews after a siege in which `found` of all who fell live, and who mends in a castle that is
    /// `broken` or an abbey.
    fn crews_after(&mut self, report: Report, found: u16, abbey: bool) {
        for (way, crew) in self.crews.iter_mut().enumerate() {
            let fell = report.fell_of[way].min(crew.fit);
            let live = (fell * found + report.fell / 2) / report.fell.max(1);
            let [soon, later] = crew.hurt;
            crew.fit = crew.fit - fell + if abbey { soon + later + live } else { soon };
            crew.hurt = if abbey { [0; 2] } else { [later, 0] };
            if !abbey {
                crew.hurt[usize::from(report.broken)] += live;
            }
            if let Some(won) = report.through
                && WayIn::ALL[way] == won
            {
                // Who was new to it has learned it from the others.
                crew.fit = crew.fit.max(report.learned).min(self.fit);
                crew.skill = crew.skill.next();
            }
            if crew.fit + crew.hurt[0] + crew.hurt[1] < ENOUGH[way] {
                *crew = Crew::default();
            }
        }
    }

    /// The company that goes on after a siege, with what taking the castle gives.
    fn after(mut self, report: Report, gives: Option<Gives>) -> (Self, Aftermath) {
        let abbey = gives == Some(Gives::Abbey);
        // Whoever takes the castle or leaves in good order looks for those who fell, for as long as
        // there is light. Whoever is beaten leaves them all.
        let found = match (report.taken || report.raised, abbey, report.early) {
            (false, ..) => 0,
            (_, true, _) => report.fell,
            (_, _, true) => (2 * report.fell).div_ceil(3),
            _ => report.fell / 3,
        };
        let cut = match (report.taken, report.broken) {
            (false, _) => FROM_THE_FIELDS,
            (_, false) => FROM_WHOLE,
            (_, true) => FROM_BROKEN,
        };
        let [soon, later] = self.hurt;
        let back = if abbey { soon + later } else { soon };
        self.hurt = if abbey { [0; 2] } else { [later, 0] };
        self.fit = self.fit.saturating_sub(report.fell) + back;
        match (abbey, report.broken) {
            (true, _) => self.fit += found,
            // Under a roof they mend sooner than in tents.
            (_, whole) => self.hurt[usize::from(whole)] += found,
        }
        self.crews_after(report, found, abbey);
        self.stones = report.stones + cut;
        match gives {
            Some(Gives::People(some)) => self.fit += some,
            Some(Gives::Stones(some)) => self.stones += some,
            _ => {}
        }
        // One to throw lies in every field.
        self.stones = self.stones.clamp(1, MOST_STONES);
        self.fit = self.fit.min(MOST_PEOPLE);
        (self, Aftermath { found, back, cut })
    }
}

/// How a castle on the way is held, beside what it has as a castle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Build {
    #[default]
    Own,
    /// With lighter doors, for the ram's crew to learn on, and so many archers fewer.
    Light(u16),
    /// With a gate bound with iron: no ram breaks it.
    Ironbound,
    /// Held like a seat that asks for the ram: with so many archers more, who watch the gate, and walls no stone
    /// cracks.
    Watched(u16),
    /// Held like one that asks for the trebuchet: its gate bound with iron, its walls cramped.
    Cramped,
}

/// A castle ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Halt {
    pub seed: u32,
    pub name: String,
    /// What the scout tells of it, for the company as it is.
    pub scout: Scout,
    /// None at the seat: there is nothing after it.
    pub gives: Option<Gives>,
    /// Whether the crew the seat asks for has work here that it can do; none if it asks for none, and at the
    /// seat.
    pub suits: Option<bool>,
    pub build: Build,
    /// What going on from here looks like if it is taken the way that serves the seat best, for what that
    /// usually costs; none at the seat.
    pub then: Option<Prospect>,
}

/// The company at the end of the road, as far as it can be told before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prospect {
    /// The way in it comes from: likely to be taken, and leaving the company fit for the seat. It may be
    /// another one than the easiest.
    pub way: WayIn,
    /// The people that come to the seat, with the hurt who are well by then, if nobody else is lost, what
    /// their crews have learned, and the stones there are now.
    pub means: Means,
    /// How the seat looks to them.
    pub seat: Scout,
    /// About how likely the seat is to fall in the end to whoever goes there now, with what it means if the
    /// castle holds.
    pub hopes: f32,
}

impl Company {
    /// The company once so many castles more are behind it and the hurt are well, if nobody else is lost.
    #[must_use]
    pub fn after_castles(mut self, castles: usize) -> Self {
        for _ in 0..castles {
            let [soon, later] = self.hurt;
            self.fit = (self.fit + soon).min(MOST_PEOPLE);
            self.hurt = [later, 0];
            for crew in &mut self.crews {
                let [soon, later] = crew.hurt;
                crew.fit += soon;
                crew.hurt = [later, 0];
            }
        }
        self
    }
}

/// What of a siege matters afterwards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Which of the castles ahead it was.
    pub castle: usize,
    pub taken: bool,
    /// The siege was raised while it was still going on: the besiegers left in good order.
    pub raised: bool,
    /// Besiegers who are out of the fight.
    pub fell: u16,
    pub stones: u16,
    /// More than half of the day was left.
    pub early: bool,
    /// A wall lies open or the banner's tower is down.
    pub broken: bool,
    /// The way in it was taken by.
    pub through: Option<WayIn>,
    /// Those who worked the engine for it and are up.
    pub learned: u16,
    /// Of those who knew an engine, how many are out of the fight.
    pub fell_of: [u16; 3],
}

impl Report {
    /// Of a siege that is over, or that the besiegers give up as it stands.
    #[must_use]
    pub fn of(castle: usize, siege: &Siege) -> Self {
        let ours = siege.people().all().iter();
        let ours = ours.filter(|p| p.side == Side::Besiegers);
        let fell = ours.clone().filter(|p| p.health == Health::Down);
        let through = siege.won_through();
        let count = |some: usize| u16::try_from(some).unwrap_or(u16::MAX);
        let learned = through.map_or(0, |way| {
            let up = ours.filter(|p| p.health != Health::Down);
            up.filter(|p| p.worked & 1 << way as u8 != 0).count()
        });
        let fell_of = [0, 1, 2].map(|engine| {
            let knew = fell.clone().filter(|p| p.knows & 1 << engine != 0);
            count(knew.count())
        });
        let passages = &siege.scenario().structure.passages;
        let open = siege
            .breaches()
            .iter()
            .any(|breach| breach.is_open() && passages[breach.passage].kind != PassageKind::Gate);
        let half = siege.scenario().daylight.map(|day| f32::from(day) / 2.0);
        Self {
            castle,
            taken: matches!(siege.outcome(), Outcome::Won(_)),
            raised: siege.outcome() == Outcome::Playing,
            fell: count(fell.count()),
            stones: siege.stones(),
            early: siege.daylight() > half,
            broken: open || siege.banner() == Some(Banner::Fallen),
            through,
            learned: count(learned),
            fell_of,
        }
    }
}

/// What a castle came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub report: Report,
    /// Of those who fell, how many live; the others are dead or taken.
    pub found: u16,
    /// Those hurt before who are back.
    pub back: u16,
    /// Stones cut from what was left of it, or gathered in its fields.
    pub cut: u16,
    pub gives: Option<Gives>,
}

/// Where a campaign stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The next castle is to be chosen, or gone on to.
    Marching,
    Besieging(usize),
    /// The seat is taken.
    Won,
    /// The seat holds, or the company is gone.
    Lost,
}

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Campaign {
    seed: u32,
    difficulty: Difficulty,
    stage: Stage,
    company: Company,
    past: Vec<Account>,
    ahead: Vec<Halt>,
    seat: Halt,
    /// How that would look with the archers of one more castle left untaken.
    seat_if_left: Scout,
    /// What it has beside its own, and the crew it asks for by that.
    more: More,
    asked: Option<WayIn>,
    /// The way that looks easiest into the first castle, whose crew most have by the second.
    first: Option<WayIn>,
}

/// Draws the seed of a castle of a campaign.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn drawn(seed: u32, stream: u64) -> u32 {
    (unit(u64::from(seed) ^ 0xca3b_a190_0000_0000, stream) * 1_000_000.0) as u32
}

/// The people and stones of a company that has lost little on the way: the seat has to look fair to it.
const WHOLE: (u16, u16) = (22, 11);
/// And those of one that has gained much: without the crew the seat asks for it has to look hard to them too.
const MANY: (u16, u16) = (27, 12);

/// How much more than what is fair a seat, or a castle held like it, may take of a company whose crew has taken one
/// castle, by the way in: a wall is for a veteran crew, and a seasoned one opens it only with nearly all the stones that
/// the wagons carry.
const BESIDE_FAIR: [f32; 2] = [1.2, 1.0];

/// How much of ordinary means the easiest way into a castle takes.
fn hardness(scout: &Scout) -> f32 {
    scout.least().unwrap_or(f32::INFINITY)
}

/// How well a castle does for the first one, where there is no choice: likely to fall, and for few lives.
fn gentleness(scout: &Scout) -> f32 {
    let by = |way| scout.chance(way) - 0.03 * f32::from(scout.costs(way).people);
    WayIn::ALL.into_iter().map(by).fold(f32::MIN, f32::max)
}

/// What a way into a seat takes of such a company, if its crew has this skill.
fn asked_of(seat: &Scout, (people, stones): (u16, u16), skill: Skill, way: WayIn) -> f32 {
    let mut skills = Skills::default();
    skills[way as usize] = skill;
    let means = Means {
        people,
        stones,
        skills,
    };
    seat.with(means).takes(way).unwrap_or(f32::INFINITY)
}

fn is_hard(takes: f32) -> bool {
    Ease::of(takes) == Ease::Hard
}

/// How many of the other ways into a seat are hard even to a crew that has learned all there is.
fn shut(seat: &Scout, asks: WayIn) -> usize {
    let others = WayIn::ALL.into_iter().filter(|&way| way != asks);
    let shut = others.filter(|&way| is_hard(asked_of(seat, WHOLE, Skill::Veteran, way)));
    shut.count()
}

/// Of so many castles still to come, how many teach a crew what is wanted of them, if there are the stones or the
/// people for it by the way in that it goes; with fewer it is soon none.
const TEACHES: f32 = 0.8;
/// What is left of the scout's odds for a crew that has learned nothing where it is held like the seat: of 58 that the
/// map sent to such walls on Hard, 15 opened them, and who waited for a weaker one won more often.
const TOO_SOON: f32 = 0.5;
const TO_LEARN: [f32; 3] = [8.0, 16.0, 16.0];
/// What is left of a company's people and stones that is beaten, by the way in it tried: as in 2600 sieges of the
/// gunner. A ram that is beaten back has had stones thrown for it, too.
const LEFT: [(f32, f32); 3] = [(0.7, 0.4), (0.7, 0.4), (0.55, 0.45)];
/// How often a crew of every skill opened a seat's wall that looked so to it, beside a veteran one: of those that ask a
/// seasoned crew for a little more than it has, 30 of 57 fell.
const AT_CRAMPS: [f32; 3] = [0.5, 0.9, 1.0];

/// About how many stones more a company has after every castle on the way, by what it throws there and what it gets.
const GAINED: u16 = 3;

/// How likely the seat is to fall in the end to a company it looks so to, with what its crews may still learn
/// at the castles before it, of which some are held like the seat: there a crew that has learned nothing learns
/// nothing. Where it asks for a crew only that one counts: another way that looks just hard has mostly failed there.
fn hopes(seat: &Scout, asked: Option<WayIn>, to_come: &[bool]) -> f32 {
    let Some((&held, to_come)) = to_come.split_first() else {
        return match asked {
            None => seat.best_chance(),
            Some(WayIn::Wall) => {
                let knows = seat.means.skills[WayIn::Wall as usize];
                AT_CRAMPS[knows as usize] * seat.chance(WayIn::Wall)
            }
            Some(way) => seat.chance(way),
        };
    };
    let mut later = seat.means;
    later.stones = (later.stones + GAINED).min(MOST_STONES);
    let waits = hopes(&seat.with(later), asked, to_come);
    let ways = WayIn::ALL.map(|way| {
        let have = match way {
            WayIn::Wall => seat.means.stones,
            WayIn::Gate | WayIn::Over => seat.means.people,
        };
        let have = (f32::from(have) / TO_LEARN[way as usize]).min(1.0);
        let mut means = later;
        let skill = &mut means.skills[way as usize];
        let too_much = held && asked == Some(way) && *skill == Skill::Green;
        let teaches = if too_much { 0.0 } else { TEACHES * have * have };
        *skill = skill.next();
        teaches * hopes(&seat.with(means), asked, to_come) + (1.0 - teaches) * waits
    });
    ways.into_iter().fold(waits, f32::max)
}

/// Whether a castle is weak against those who go in this way.
fn is_weak(castle: u32, difficulty: Difficulty, way: WayIn) -> bool {
    !Castle::strong_in(castle, difficulty).against(way)
}

/// The castle with the most of something among those drawn at `stream`.
fn most(
    seed: u32,
    (stream, some): (u64, u64),
    scenario: impl Fn(u32) -> Scenario,
    of: impl Fn(&Scout) -> f32,
) -> (Siege, u32) {
    let some = (0..some).map(|index| drawn(seed, stream + index));
    best(
        some.map(|castle| (Siege::new(scenario(castle)), castle)),
        of,
    )
}

/// The castle with the most of something among these.
fn best(castles: impl Iterator<Item = (Siege, u32)>, of: impl Fn(&Scout) -> f32) -> (Siege, u32) {
    castles
        .reduce(|a, b| {
            if of(b.0.scout()) > of(a.0.scout()) {
                b
            } else {
                a
            }
        })
        .expect("some are drawn")
}

/// The castle of `seed` on the way to a seat that asks for a crew, or for none, held so.
fn on_the_way(seed: u32, difficulty: Difficulty, asks: bool, build: Build) -> Scenario {
    let mut scenario = Scenario::castle(seed, difficulty);
    if asks {
        let (archers, guards) = CALLED;
        scenario.garrison.archers -= archers;
        scenario.garrison.guards -= guards;
    }
    match build {
        Build::Own => {}
        Build::Light(fewer) => {
            scenario.gate_toughness *= LIGHT;
            scenario.garrison.archers -= fewer;
        }
        Build::Ironbound => scenario.gate_toughness = IRON,
        Build::Cramped => {
            scenario.gate_toughness = IRON;
            scenario.cramps = HELD_CRAMPS[difficulty as usize];
        }
        Build::Watched(more) => {
            scenario.garrison.archers += more;
            scenario.cramps = CRAMPS[WayIn::Gate as usize];
        }
    }
    scenario
}

/// How good a choice there is between a castle that suits the crew the seat asks for, which goes in this way,
/// and one that does not. The first has to be likely to fall to that crew, and the other unlikely even to the best
/// company. The first has to look `harder` than the other or easier, as this march has it, to all `companies` that
/// may come there without that crew: so whoever always takes the easier castle, or always the harder, mostly comes to
/// the seat without it.
fn choice(
    (suits, other): (&Scout, &Scout),
    way: WayIn,
    harder: bool,
    companies: &[Means; USUAL.len()],
) -> f32 {
    let looks = |scout: &Scout, means| scout.with(means).least().unwrap_or(2.0).min(2.0);
    let apart = companies.map(|means| {
        let more = looks(suits, means) - looks(other, means);
        (if harder { more } else { -more }).clamp(-0.1, 0.1)
    });
    let too_hard = (looks(other, companies[0]) - 0.95).max(0.0);
    let work = suits.with(companies[0]).chance(way) - other.with(companies[2]).chance(way);
    work + 2.0 * apart.into_iter().sum::<f32>() - too_hard
}

/// How well a pair does where the castle with work for the seat's crew is held like the seat: it should take
/// `target` of an ordinary company whose crew has taken one castle, and be open by no other way, so that who goes
/// there too soon is beaten; and the other should be likely to fall.
fn held_choice(
    (suits, other): (&Scout, &Scout),
    way: WayIn,
    target: f32,
    companies: &[Means; USUAL.len()],
) -> f32 {
    let takes = asked_of(suits, USUAL[0], Skill::Seasoned, way) / BESIDE_FAIR[way as usize];
    let off = (takes - target).abs();
    let aside = WayIn::ALL.into_iter().filter(|&aside| aside != way);
    let aside = aside.map(|way| suits.with(companies[2]).chance(way));
    other.with(companies[0]).best_chance() - 3.0 * off - 2.0 * aside.fold(0.0, f32::max)
}

/// The castle of `seed` as the seat.
fn seat(seed: u32, difficulty: Difficulty, asked: Option<WayIn>, more: More) -> Scenario {
    let mut scenario = asked.map_or_else(
        || Scenario::castle(seed, difficulty),
        |way| Scenario::before(Castle::seat(seed, difficulty, way)),
    );
    scenario.garrison.archers += more.archers;
    scenario.garrison.guards += more.guards;
    scenario.garrison.timber += more.timber;
    if more.ironbound {
        scenario.gate_toughness = IRON;
    }
    if more.marksmen {
        scenario.garrison.spread *= BETTER;
        scenario.garrison.rest *= BETTER;
    }
    if let Some(way) = asked {
        scenario.cramps = CRAMPS[way as usize];
    }
    scenario
}

/// The first of the castles drawn, with the fewest beside its own, that does for a seat that asks for this
/// crew: hard to a company that has learned nothing and to one whose other crews have learned all there is, and
/// fair to one that has seasoned this crew. If none does, the one that comes nearest.
fn prepared(seed: u32, difficulty: Difficulty, way: WayIn) -> (Siege, u32, More) {
    #[allow(clippy::type_complexity)]
    let mut best: Option<((bool, usize, f32), (Siege, u32, More))> = None;
    let prepares = match (way, difficulty) {
        (WayIn::Gate, Difficulty::Normal) => &MARKSMEN,
        _ => PREPARED[way as usize],
    };
    for castle in (0..2 * SEATS).map(|index| drawn(seed, 100 + index)) {
        for &more in prepares {
            let siege = Siege::new(seat(castle, difficulty, Some(way), more));
            let scout = *siege.scout();
            let shut = shut(&scout, way);
            let is_fair =
                !is_hard(asked_of(&scout, WHOLE, Skill::Seasoned, way) / BESIDE_FAIR[way as usize]);
            let green = asked_of(&scout, MANY, Skill::Green, way);
            // A gate has to look hard for its bows alone.
            let green = match way {
                WayIn::Gate => green / UNSCREENED,
                _ => green,
            };
            // Rather one that asks for too little than one that nobody takes.
            let fits = (is_fair, shut, if is_fair { green } else { -green });
            if best.as_ref().is_none_or(|(known, _)| fits > *known) {
                best = Some((fits, (siege, castle, more)));
            }
            if shut == 2 && is_fair && is_hard(green) {
                return best.expect("this one at least").1;
            }
            if shut < 2 || !is_fair {
                break;
            }
        }
    }
    best.expect("some are drawn").1
}

impl Campaign {
    /// The march of `seed` at `difficulty`, before its first castle.
    #[must_use]
    pub fn new(seed: u32, difficulty: Difficulty) -> Self {
        // The crew the seat asks for is what the march is about.
        let way = ASKED[drawn(seed, 99) as usize % ASKED.len()];
        let asked = (difficulty != Difficulty::Easy).then_some(way);
        let (siege, castle, more) = asked.map_or_else(
            || {
                // The hardest that a whole company can still take fairly.
                let fit = |scout: &Scout| match hardness(scout) {
                    takes if Ease::of(takes) == Ease::Hard => -takes,
                    takes => takes,
                };
                let seats = |castle| seat(castle, difficulty, None, UNPREPARED);
                let (siege, castle) = most(seed, (100, SEATS), seats, fit);
                (siege, castle, UNPREPARED)
            },
            |way| prepared(seed, difficulty, way),
        );
        let scenario = siege.scenario();
        let mut this = Self {
            seed,
            difficulty,
            stage: Stage::Marching,
            company: Company {
                fit: scenario.company,
                hurt: [0; 2],
                stones: scenario.stones,
                crews: [Crew::default(); 3],
            },
            past: Vec::new(),
            ahead: Vec::new(),
            seat: Halt {
                seed: castle,
                name: scenario.name.clone(),
                scout: *siege.scout(),
                gives: None,
                suits: None,
                build: Build::Own,
                then: None,
            },
            seat_if_left: *siege.scout(),
            more,
            asked,
            first: None,
        };
        this.look_ahead();
        this
    }

    /// The march of `seed` at `difficulty` after what `reports` tell; none if it cannot have come to
    /// that.
    #[must_use]
    pub fn after(seed: u32, difficulty: Difficulty, reports: &[Report]) -> Option<Self> {
        let mut this = Self::new(seed, difficulty);
        for report in reports {
            let brought = this.company;
            if report.fell > brought.fit || report.stones > brought.stones {
                return None;
            }
            this.choose(report.castle)?;
            this.conclude(*report)?;
        }
        Some(this)
    }

    /// What this march is like, by the number of what is asked.
    fn draw(&self, index: u64) -> f32 {
        unit(u64::from(self.seed) ^ 0x7a4d_0000, index)
    }

    /// Whether the castle with work for the crew the seat asks for is held like the seat, of the two at the end of
    /// so many castles: whether it is one for this company hangs on what its crew knows, and on its people and
    /// stones. For the trebuchet's crew it is one before the first or the second choice. The ram's needs one lesson
    /// and hardly a second: so there the lighter gates and the held ones take turns, and nobody who looks goes to the
    /// seat without that lesson.
    fn is_held(&self, leg: usize) -> bool {
        let Some(asked) = self.asked else {
            return false;
        };
        let first = self.draw(1) < HELD_FIRST[asked as usize];
        match asked {
            WayIn::Gate => (1..LEGS - 1).contains(&leg) && (leg % 2 == 1) == first,
            _ => leg == if first { 1 } else { 2 },
        }
    }

    /// Whether a castle with work for that crew that is not held so comes after the ones ahead.
    #[must_use]
    pub fn has_light_work_later(&self) -> bool {
        let later = self.past.len() + 1..LEGS - 1;
        self.asked.is_some() && later.into_iter().any(|leg| !self.is_held(leg))
    }

    /// Whether the crew the seat asks for knows all that helps it there: one step more would not make the seat ask for
    /// fewer people or stones.
    #[must_use]
    pub fn knows_enough(&self) -> bool {
        let Some(way) = self.asked else {
            return false;
        };
        let skill = self.company.skills()[way as usize];
        let asks = |skill| self.seat.scout.asks(way, skill);
        skill == Skill::Veteran || asks(skill).is_some() && asks(skill) == asks(skill.next())
    }

    /// Finds the castles ahead: an easy one to begin with, then two that are not weak in the same,
    /// then the seat.
    fn look_ahead(&mut self) {
        let leg = self.past.len();
        let there = self.at_the_gates(&self.seat, true);
        self.seat.scout = Siege::new(there).scout().with(self.for_the_seat());
        if self.is_at_the_seat() {
            self.ahead = vec![self.seat.clone()];
            return;
        }
        let mut if_left = self.at_the_gates(&self.seat, true);
        if_left.garrison.archers += FROM_BEHIND;
        self.seat_if_left = *Siege::new(if_left).scout();
        let stream = move |index: u64| 1000 * (leg as u64 + 1) + index;
        let plain = |castle| on_the_way(castle, self.difficulty, false, Build::Own);
        let siege = |castle| Siege::new(plain(castle));
        let mut halts = Vec::new();
        // Which of them suits the crew the seat asks for.
        let mut suited = None;
        let draw = |index| self.draw(index);
        let held = self.is_held(leg);
        // Else it looks the harder of the pair or the easier, by turns: so neither who always goes where it is easy nor
        // who always goes where it is hard gets there every time. A low wall that looks easy teaches
        // the trebuchet's crew without anybody meaning to, and there it looks the harder both times: who always goes
        // where it is hard is beaten where it is held.
        let harder = self.asked == Some(WayIn::Wall) || (draw(0) < 0.5) == (leg < 3);
        // No ram gets into a castle that does not suit its crew. Where the seat asks for the trebuchet's, the
        // ram's has mostly learned at the first castle and finds every plain gate easy: there an ironbound one
        // makes the harder castle of the two.
        let level = self.difficulty as usize;
        let build = |suits: bool| match self.asked {
            Some(WayIn::Gate) if suits => Build::Light(FEWER_BOWS[level]),
            Some(WayIn::Gate) => Build::Ironbound,
            // The first castle teaches the ram's crew then.
            Some(_) if leg == 0 => Build::Light(FEWER_AT_FIRST[level]),
            Some(_) if !held && suits == harder => Build::Ironbound,
            _ => Build::Own,
        };
        if let Some(way) = self.asked {
            let (seed, difficulty) = (self.seed, self.difficulty);
            let drawn = |from: u64| (from..from + 90).map(move |index| drawn(seed, stream(index)));
            let scout_at = |castle, build| Siege::new(on_the_way(castle, difficulty, true, build));
            let scouted = |suits: bool| {
                let build = build(suits);
                move |castle| (scout_at(castle, build), castle, build)
            };
            // What suits either crew has a low wall. For the trebuchet's that is the way in; the ram's has to go
            // through the gate beside it, though the wall looks easier to whoever comes from the first castle.
            let suits = |castle: &u32| is_weak(*castle, difficulty, WayIn::Wall);
            let other =
                |from: u64| drawn(from).filter(move |castle| way == WayIn::Gate || !suits(castle));
            if leg == 0 {
                // One that is for another crew than the seat asks for, the ram's or the trebuchet's: whoever
                // goes on by what it taught has the wrong crew in the end.
                let teaches = ASKED.into_iter().find(|&other| other != way);
                let elsewhere = other(200).map(scouted(false));
                let elsewhere = elsewhere.filter(|(there, ..)| there.scout().easiest() == teaches);
                let elsewhere = elsewhere.map(|(there, castle, _)| (there, castle));
                let (there, castle) = best(elsewhere.take(FIRST_OF), gentleness);
                self.first = there.scout().easiest();
                halts.push((castle, there, build(false)));
            } else {
                let mut skills = Skills::default();
                if let Some(first) = self.first {
                    skills[first as usize] = Skill::Seasoned;
                }
                let companies = USUAL.map(|(people, stones)| Means {
                    people,
                    stones,
                    skills,
                });
                // No work for that crew is what it mostly does not open with all that the wagons carry.
                let all = Means {
                    people: MOST_PEOPLE,
                    stones: MOST_STONES,
                    ..Means::default()
                };
                // Walls are looked at in the plan first, since building a castle takes long.
                let may_be = |castle: &u32| {
                    way == WayIn::Gate || Castle::through_its_walls(*castle, difficulty, all) < 0.5
                };
                let none = |it: &(Siege, u32, Build)| it.0.scout().with(all).chance(way) < 0.5;
                // One in ten is such a castle on Normal, so now and then there is none among the first.
                let mut others = (0..8).map(|turn| {
                    let there = other(200 + 90 * turn).filter(may_be);
                    let there = there.map(scouted(false)).filter(none);
                    there.take(PAIRS).collect::<Vec<_>>()
                });
                let others = others.find(|others| !others.is_empty());
                let mut others = others.expect("some are drawn");
                let mut suiting: Vec<_> = if held {
                    // With thick walls on a hill or behind water: with its gate bound with iron only a trebuchet
                    // gets in, with many bows over it only a ram.
                    let gates = |castle: &u32| is_weak(*castle, difficulty, WayIn::Gate);
                    let there = drawn(100).filter(gates).take(HELD_OF);
                    let there = there.map(|castle| {
                        let build = match way {
                            WayIn::Gate => Build::Watched(WATCH),
                            _ => Build::Cramped,
                        };
                        (scout_at(castle, build), castle, build)
                    });
                    there.collect()
                } else {
                    let there = drawn(100).filter(suits).map(scouted(true));
                    // A green crew that has to fill a ditch first loses half of its people there.
                    let dry = |it: &(Siege, u32, Build)| {
                        way != WayIn::Gate || it.0.scout().gate.is_some_and(|gate| !gate.water)
                    };
                    let there = there.filter(dry);
                    there.take(PAIRS).collect()
                };
                let [least, most] = HELD_TAKES;
                let target = least + (most - least) * draw(2);
                let pairs = (0..suiting.len()).flat_map(|a| (0..others.len()).map(move |b| (a, b)));
                let worth = |&(a, b): &(usize, usize)| {
                    let pair = (suiting[a].0.scout(), others[b].0.scout());
                    if held {
                        held_choice(pair, way, target, &companies)
                    } else {
                        choice(pair, way, harder, &companies)
                    }
                };
                let (a, b) = pairs
                    .max_by(|a, b| worth(a).total_cmp(&worth(b)))
                    .expect("some are drawn");
                for (there, castle, build) in [others.swap_remove(b), suiting.swap_remove(a)] {
                    halts.push((castle, there, build));
                }
                suited = Some(1);
                if unit(u64::from(self.seed) ^ 0x51de_0000, stream(0)) < 0.5 {
                    halts.swap(0, 1);
                    suited = Some(0);
                }
            }
        } else if leg == 0 {
            let (siege, castle) = most(self.seed, (stream(0), FIRSTS), plain, gentleness);
            halts.push((castle, siege, Build::Own));
        } else {
            let first = drawn(self.seed, stream(0));
            halts.push((first, siege(first), Build::Own));
            let weak = |castle| Castle::strong_in(castle, self.difficulty);
            let other = (1..60).map(|index| drawn(self.seed, stream(index)));
            let mut other = other;
            let other = other.find(|&castle| weak(castle) != weak(first));
            let other = other.expect("one in three castles is weak in each");
            halts.push((other, siege(other), Build::Own));
        }
        // What teaches less for the seat gives more, or what looks harder where it asks for no crew, and
        // never the same as the other.
        let gives_more = match (&halts[..], suited) {
            ([_, _], Some(suited)) => 1 - suited,
            ([a, b], None) => usize::from(hardness(b.1.scout()) > hardness(a.1.scout())),
            _ => usize::MAX,
        };
        let draw = |index| unit(u64::from(self.seed) ^ 0x617e_5000, stream(index));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kinds = {
            let one = (draw(0) * 3.0) as usize;
            [one, (one + 1 + (draw(1) * 2.0) as usize) % 3]
        };
        let means = self.company.means();
        self.ahead = halts
            .iter()
            .enumerate()
            .map(|(index, (castle, siege, build))| {
                let much = usize::from(index == gives_more);
                let gives = match kinds[index] {
                    0 => Gives::People(PEOPLE[much]),
                    1 => Gives::Stones(STONES[much]),
                    _ => Gives::Abbey,
                };
                let scout = siege.scout().with(means);
                Halt {
                    seed: *castle,
                    name: siege.scenario().name.clone(),
                    scout,
                    gives: Some(gives),
                    suits: self.asked.map(|_| suited == Some(index)),
                    build: *build,
                    then: Some(self.prospect(&scout, gives)),
                }
            })
            .collect();
    }

    /// What the march comes to if a castle is taken that looks so and gives this, by the way in that
    /// leaves the best hopes.
    fn prospect(&self, scout: &Scout, gives: Gives) -> Prospect {
        let best = |a: &Prospect, b: &Prospect| a.hopes.total_cmp(&b.hopes);
        let open = WayIn::ALL
            .into_iter()
            .filter(|&way| scout.chance(way) >= 0.5);
        let open = open.map(|way| self.after_way(scout, way, gives));
        // Nobody is sent to be beaten: where no way in is likely, the likeliest is named.
        open.max_by(best).unwrap_or_else(|| {
            let easiest = scout.easiest().unwrap_or(WayIn::Gate);
            self.after_way(scout, easiest, gives)
        })
    }

    /// What it comes to by one way in.
    fn after_way(&self, scout: &Scout, way: WayIn, gives: Gives) -> Prospect {
        let costs = scout.costs(way);
        let Company { fit, stones, .. } = self.company;
        let engine = way as usize;
        let band = BANDS[engine].min(fit);
        let fell = costs.people.min(fit);
        let mut fell_of = [0; 3];
        // Those who know the engine are called to it first.
        fell_of[engine] = (fell * self.company.crews[engine].fit).div_ceil(band.max(1));
        let report = Report {
            castle: 0,
            taken: true,
            raised: false,
            fell,
            stones: stones.saturating_sub(costs.stones),
            early: !costs.late,
            broken: way == WayIn::Wall,
            through: Some(way),
            // Others from the camp take the places of those who fall, and learn it, too.
            learned: band.min(fit - fell),
            fell_of,
        };
        let at_the_seat = |seat: &Scout, report, gives| {
            let (company, _) = self.company.after(report, gives);
            let company = company.after_castles(LEGS - 2 - self.past.len());
            let means = company.means();
            (means, seat.with(means))
        };
        let of = |some: u16, left: f32| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let left = (f32::from(some) * left).round() as u16;
            left
        };
        let (up, rest) = LEFT[engine];
        let held = Report {
            taken: false,
            raised: true,
            fell: fit - of(fit, up),
            stones: of(stones, rest),
            early: false,
            broken: false,
            through: None,
            fell_of: self.company.crews.map(|crew| crew.fit - of(crew.fit, up)),
            ..report
        };
        let (_, beaten) = at_the_seat(&self.seat_if_left, held, None);
        let (means, seat) = at_the_seat(&self.seat.scout, report, Some(gives));
        let green = self.company.skills()[engine] == Skill::Green;
        let too_soon = green && self.asked == Some(way) && self.is_held(self.past.len());
        let chance = scout.chance(way) * if too_soon { TOO_SOON } else { 1.0 };
        let to_come: Vec<bool> = (self.past.len() + 1..LEGS - 1)
            .map(|leg| self.is_held(leg))
            .collect();
        Prospect {
            way,
            means,
            seat,
            hopes: chance * hopes(&seat, self.asked, &to_come)
                + (1.0 - chance) * hopes(&beaten, self.asked, &to_come),
        }
    }

    #[must_use]
    pub fn seed(&self) -> u32 {
        self.seed
    }

    #[must_use]
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    #[must_use]
    pub fn company(&self) -> Company {
        self.company
    }

    /// What has been, oldest first.
    #[must_use]
    pub fn past(&self) -> &[Account] {
        &self.past
    }

    /// The castles to choose between, or the only one there is.
    #[must_use]
    pub fn ahead(&self) -> &[Halt] {
        &self.ahead
    }

    /// What comes to the seat if nobody else is lost: the fit, and the hurt who are well by then.
    #[must_use]
    pub fn for_the_seat(&self) -> Means {
        let between = (LEGS - 1).saturating_sub(self.past.len());
        self.company.after_castles(between).means()
    }

    /// The last castle, as it looks to [`Self::for_the_seat`] and with the people it has by now.
    #[must_use]
    pub fn seat(&self) -> &Halt {
        &self.seat
    }

    /// Castles that were not taken: their people are at the seat now.
    #[must_use]
    pub fn left_behind(&self) -> u16 {
        let untaken = self.past.iter().filter(|account| !account.report.taken);
        u16::try_from(untaken.count()).unwrap_or(u16::MAX)
    }

    /// What the seat has beside its own.
    #[must_use]
    pub fn at_the_seat(&self) -> More {
        let behind = self.left_behind();
        More {
            archers: self.more.archers + FROM_BEHIND * behind,
            ..self.more
        }
    }

    /// The engine whose crew the seat asks for, by its way in; none if it asks for none.
    #[must_use]
    pub fn asked(&self) -> Option<WayIn> {
        self.asked
    }

    /// Whether the next castle is the last.
    #[must_use]
    pub fn is_at_the_seat(&self) -> bool {
        self.past.len() + 1 >= LEGS
    }

    /// Goes to one of the castles ahead; none if there is no such choice now.
    pub fn choose(&mut self, castle: usize) -> Option<()> {
        (self.stage == Stage::Marching && castle < self.ahead.len())
            .then(|| self.stage = Stage::Besieging(castle))
    }

    /// The siege of one of the castles ahead, with what the company has.
    #[must_use]
    pub fn scenario(&self, castle: usize) -> Option<Scenario> {
        let halt = self.ahead.get(castle)?;
        Some(self.at_the_gates(halt, self.is_at_the_seat()))
    }

    /// The seat with what stands there now, before anybody's company.
    #[must_use]
    pub fn scenario_at_the_seat(&self) -> Scenario {
        seat(
            self.seat.seed,
            self.difficulty,
            self.asked,
            self.at_the_seat(),
        )
    }

    fn at_the_gates(&self, halt: &Halt, is_seat: bool) -> Scenario {
        let mut scenario = if is_seat {
            self.scenario_at_the_seat()
        } else {
            let asks = self.asked.is_some();
            on_the_way(halt.seed, self.difficulty, asks, halt.build)
        };
        scenario.company = self.company.fit;
        scenario.stones = self.company.stones;
        scenario.skills = self.company.skills();
        scenario.crews = self.company.crews.map(|crew| crew.fit);
        scenario
    }

    /// Takes what a siege came to, and looks for the next castles; none if none is besieged.
    pub fn conclude(&mut self, report: Report) -> Option<()> {
        let Stage::Besieging(castle) = self.stage else {
            return None;
        };
        let halt = self.ahead.get(castle)?;
        let gives = halt.gives.filter(|_| report.taken);
        let (company, aftermath) = self.company.after(report, gives);
        self.company = company;
        let Aftermath { found, back, cut } = aftermath;
        self.past.push(Account {
            name: halt.name.clone(),
            report,
            found,
            back,
            cut,
            gives,
        });
        self.stage = if self.past.len() == LEGS {
            self.ahead.clear();
            if report.taken {
                Stage::Won
            } else {
                Stage::Lost
            }
        } else if self.company.fit < FEWEST {
            self.ahead.clear();
            Stage::Lost
        } else {
            Stage::Marching
        };
        if self.stage == Stage::Marching {
            self.look_ahead();
        }
        Some(())
    }
}
