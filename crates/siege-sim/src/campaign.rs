//! A campaign: a march of [`LEGS`] castles with one company. Whoever is lost stays lost, what is
//! thrown is gone, and what a castle leaves behind follows from how it was taken. Between two castles
//! the player chooses the next of two by what the scout tells and by what taking it gives; the last is
//! the lord's seat, known from the first day.
//!
//! The seed and the difficulty decide the castles and what they give, [`Report`]s decide the rest: a
//! campaign is its seed, its difficulty and what happened, which is all there is to keep of it.

use crate::castle::Difficulty;
use crate::hash::unit;
use crate::people::{Health, Side};
use crate::scenario::Scenario;
use crate::scout::Scout;
use crate::siege::{Banner, Outcome, Siege};
use crate::structure::PassageKind;

/// Raised whenever a kept campaign would come out as another one.
pub const RULES: u32 = 1;
/// Castles on a march, with the seat.
pub const LEGS: usize = 5;
/// The largest company: a crew for each of the three engines.
pub const MOST_PEOPLE: u16 = 30;
/// What its wagons carry.
pub const MOST_STONES: u16 = 12;
/// A company with fewer than this has no crew for a ram, and goes home.
pub const FEWEST: u16 = 3;

/// The stones the company goes on with beside its own: those gathered in the fields around a castle that
/// was not taken, those cut from one that stands, and from one that lies open.
const FROM_THE_FIELDS: u16 = 3;
const FROM_WHOLE: u16 = 5;
const FROM_BROKEN: u16 = 8;
/// What a village or a quarry gives: at the castle that looks easier, and at the other.
const PEOPLE: [u16; 2] = [3, 6];
const STONES: [u16; 2] = [3, 6];
/// Archers and men-at-arms the seat has beside its own, and gets from every castle left untaken.
const AT_THE_SEAT: (u16, u16) = (2, 1);
const FROM_BEHIND: (u16, u16) = (1, 1);
/// The seat is the hardest of so many castles, and the first castle the easiest of so many.
const SEATS: u64 = 6;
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

/// Those who march, and what they carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Company {
    pub fit: u16,
    /// The hurt: those who miss one more castle, and those who miss two.
    pub hurt: [u16; 2],
    pub stones: u16,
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
}

impl Report {
    /// Of a siege that is over, or that the besiegers give up as it stands.
    #[must_use]
    pub fn of(castle: usize, siege: &Siege) -> Self {
        let fell = siege.people().all().iter();
        let fell = fell.filter(|p| p.side == Side::Besiegers && p.health == Health::Down);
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
            fell: u16::try_from(fell.count()).unwrap_or(u16::MAX),
            stones: siege.stones(),
            early: siege.daylight() > half,
            broken: open || siege.banner() == Some(Banner::Fallen),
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

/// How much of ordinary means the easiest way into a castle takes.
fn hardness(scout: &Scout) -> f32 {
    scout.least().unwrap_or(f32::INFINITY)
}

/// The castle with the most of something among those drawn at `stream`.
fn most(
    seed: u32,
    (stream, some): (u64, u64),
    difficulty: Difficulty,
    of: impl Fn(&Scout) -> f32,
) -> (Siege, u32) {
    let castles = (0..some).map(|index| {
        let castle = drawn(seed, stream + index);
        (Siege::new(Scenario::castle(castle, difficulty)), castle)
    });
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

impl Campaign {
    /// The march of `seed` at `difficulty`, before its first castle.
    #[must_use]
    pub fn new(seed: u32, difficulty: Difficulty) -> Self {
        let (siege, castle) = most(seed, (100, SEATS), difficulty, hardness);
        let scenario = siege.scenario();
        let mut this = Self {
            seed,
            difficulty,
            stage: Stage::Marching,
            company: Company {
                fit: scenario.company,
                hurt: [0; 2],
                stones: scenario.stones,
            },
            past: Vec::new(),
            ahead: Vec::new(),
            seat: Halt {
                seed: castle,
                name: scenario.name.clone(),
                scout: *siege.scout(),
                gives: None,
            },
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

    /// Finds the castles ahead: an easy one to begin with, then two that are not weak in the same,
    /// then the seat.
    fn look_ahead(&mut self) {
        let leg = self.past.len();
        self.seat.scout = *Siege::new(self.at_the_gates(&self.seat, true)).scout();
        if self.is_at_the_seat() {
            self.ahead = vec![self.seat.clone()];
            return;
        }
        let stream = |index: u64| 1000 * (leg as u64 + 1) + index;
        let siege = |castle| Siege::new(Scenario::castle(castle, self.difficulty));
        let mut halts = Vec::new();
        if leg == 0 {
            let (siege, castle) = most(self.seed, (stream(0), FIRSTS), self.difficulty, |s| {
                -hardness(s)
            });
            halts.push((castle, siege));
        } else {
            let first = drawn(self.seed, stream(0));
            halts.push((first, siege(first)));
            let weak = |castle| crate::Castle::generate(castle, self.difficulty).strong;
            let other = (1..60).map(|index| drawn(self.seed, stream(index)));
            let mut other = other;
            let other = other.find(|&castle| weak(castle) != weak(first));
            let other = other.expect("one in three castles is weak in each");
            halts.push((other, siege(other)));
        }
        // What looks harder gives more, and never the same as the other.
        let harder = match &halts[..] {
            [(_, a), (_, b)] => usize::from(hardness(b.scout()) > hardness(a.scout())),
            _ => usize::MAX,
        };
        let draw = |index| unit(u64::from(self.seed) ^ 0x617e_5000, stream(index));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kinds = {
            let one = (draw(0) * 3.0) as usize;
            [one, (one + 1 + (draw(1) * 2.0) as usize) % 3]
        };
        let Company { fit, stones, .. } = self.company;
        self.ahead = halts
            .iter()
            .enumerate()
            .map(|(index, (castle, siege))| {
                let much = usize::from(index == harder);
                Halt {
                    seed: *castle,
                    name: siege.scenario().name.clone(),
                    scout: siege.scout().with(stones, fit),
                    gives: Some(match kinds[index] {
                        0 => Gives::People(PEOPLE[much]),
                        1 => Gives::Stones(STONES[much]),
                        _ => Gives::Abbey,
                    }),
                }
            })
            .collect();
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

    /// The last castle, as it looks to the company as it is and with the people it has by now.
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

    /// The archers and men-at-arms at the seat beside its own.
    #[must_use]
    pub fn at_the_seat(&self) -> (u16, u16) {
        let behind = self.left_behind();
        (
            AT_THE_SEAT.0 + FROM_BEHIND.0 * behind,
            AT_THE_SEAT.1 + FROM_BEHIND.1 * behind,
        )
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

    fn at_the_gates(&self, halt: &Halt, seat: bool) -> Scenario {
        let mut scenario = Scenario::castle(halt.seed, self.difficulty);
        scenario.company = self.company.fit;
        scenario.stones = self.company.stones;
        if seat {
            let (archers, guards) = self.at_the_seat();
            scenario.garrison.archers += archers;
            scenario.garrison.guards += guards;
        }
        scenario
    }

    /// Takes what a siege came to, and looks for the next castles; none if none is besieged.
    pub fn conclude(&mut self, report: Report) -> Option<()> {
        let Stage::Besieging(castle) = self.stage else {
            return None;
        };
        let halt = self.ahead.get(castle)?;
        let gives = halt.gives.filter(|_| report.taken);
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
        let company = &mut self.company;
        let [soon, later] = company.hurt;
        let back = if abbey { soon + later } else { soon };
        company.hurt = if abbey { [0; 2] } else { [later, 0] };
        company.fit = company.fit.saturating_sub(report.fell) + back;
        match (abbey, report.broken) {
            (true, _) => company.fit += found,
            // Under a roof they mend sooner than in tents.
            (_, whole) => company.hurt[usize::from(whole)] += found,
        }
        company.stones = report.stones + cut;
        match gives {
            Some(Gives::People(some)) => company.fit += some,
            Some(Gives::Stones(some)) => company.stones += some,
            _ => {}
        }
        // One to throw lies in every field.
        company.stones = company.stones.clamp(1, MOST_STONES);
        company.fit = company.fit.min(MOST_PEOPLE);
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
