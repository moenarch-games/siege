//! Has the gunner play whole campaigns, to see what the march asks of different players:
//! `cargo run --release -p siege-sim --example campaign -- FROM TO DIFFICULTY [PLAYER..]` plays the
//! marches of those seeds with every player, or with those named. Prints a line for each march (what
//! became of each castle, and people and stones after it) and adds them up. `dice` before the seeds throws
//! for the sieges by the scout's word instead of playing them, which takes no time and is only as good as
//! that word. `THREADS` is how many are played at once; `ASKED` (`wall` or `gate`) leaves out the marches whose seat
//! asks for another crew.
//!
//! `ahead FROM TO DIFFICULTY` only lists the castles, `asks FROM TO DIFFICULTY` how much each seat takes by
//! each way with a crew of each skill. `seat FROM TO DIFFICULTY PEOPLE:STONES..` has companies of those
//! sizes try the seats of those marches by each way in, or by the way `WAY` alone (`Wall`, `Gate`, `Over`,
//! or `Asked`: the one the seat asks for, or `Others`), with a crew of the skill `SKILL` (0 to 2) for it,
//! and adds up how the scout's word held; `castle` does so with the castles of those seeds.

use siege_sim::campaign::{Company, FEWEST, Gives, Halt, LEGS, Report, Stage};
use siege_sim::gunner::{Captain, Crew, Heeds, Plan, Practice, shot_at};
use siege_sim::{Campaign, Difficulty, Ease, Outcome, Scenario, Scout, Siege, Skill, WayIn};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How a player chooses between two castles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// By how the seat will look after it, and how likely it is to be taken: all from what the map says.
    Plans,
    /// By the look of them and by what they give, for the state the company is in.
    Weighs,
    /// Whatever looks easiest.
    Cheapest,
    /// Whatever looks hardest.
    Hardest,
    /// Wherever the map says there is work for the crew the seat asks for, whatever else it says.
    Works,
    /// The same, but at the first choice always the other one.
    Later,
    /// Where that work is, too, but only while that crew has something to learn and the way it goes in by does not look hard for
    /// this company, or if it has learned nothing before the last choice; else like [`Pick::Weighs`].
    Ready,
    /// Whatever looks easiest, but there never by the way that does.
    Askew,
    /// Without looking.
    First,
    /// By which teaches the crew best that is so many ways after the one the seat asks for: a player who has read
    /// the seat wrong.
    Trains(usize),
}

/// How it chooses a castle, and the plan it follows there: none is the way the map names for the sake of
/// the seat, and `Read` the way that looks easiest.
type Player = (&'static str, Pick, Option<Plan>);
const PLAYERS: [Player; 15] = [
    ("easy", Pick::Cheapest, Some(Plan::Read)),
    ("hard", Pick::Hardest, Some(Plan::Read)),
    ("askew", Pick::Askew, None),
    ("right", Pick::Ready, None),
    ("works", Pick::Works, None),
    ("later", Pick::Later, None),
    ("wrong1", Pick::Trains(1), None),
    ("wrong2", Pick::Trains(2), None),
    ("plans", Pick::Plans, None),
    ("scout", Pick::Weighs, Some(Plan::Read)),
    ("blind", Pick::First, Some(Plan::Read)),
    ("both", Pick::First, Some(Plan::Both)),
    ("ram", Pick::First, Some(Plan::Ram)),
    ("cover", Pick::First, Some(Plan::Cover)),
    ("wall", Pick::First, Some(Plan::Stones(1))),
];

/// What looks hard to a scout.
const HARD: f32 = 0.95;

fn takes(halt: &Halt) -> f32 {
    halt.scout.least().unwrap_or(9.0)
}

/// What a castle costs less what it gives, in the scout's measure.
fn worth(halt: &Halt, company: Company) -> f32 {
    let hurt = f32::from(company.hurt[0] + company.hurt[1]);
    let short = |have: u16, enough: f32| ((enough - f32::from(have)) / enough).clamp(0.1, 1.0);
    let gives = match halt.gives {
        Some(Gives::People(some)) => 0.10 * f32::from(some) * short(company.fit, 24.0),
        Some(Gives::Stones(some)) => 0.08 * f32::from(some) * short(company.stones, 10.0),
        Some(Gives::Abbey) => 0.03 * (3.0 + hurt),
        None => 0.0,
    };
    takes(halt) - gives
}

fn pick(campaign: &Campaign, how: Pick) -> usize {
    let ahead = campaign.ahead();
    let company = campaign.company();
    let by = |cost: &dyn Fn(&Halt) -> f32| {
        let numbered = ahead.iter().enumerate();
        let best = numbered.min_by(|a, b| cost(a.1).total_cmp(&cost(b.1)));
        best.map_or(0, |(index, _)| index)
    };
    match how {
        Pick::Plans => by(&|halt| halt.then.map_or(0.0, |then| -then.hopes)),
        Pick::Weighs => by(&|halt| worth(halt, company)),
        Pick::Cheapest | Pick::Askew => by(&takes),
        Pick::Hardest => by(&|halt| -takes(halt)),
        Pick::Works => works(campaign).unwrap_or(0),
        Pick::Later => match works(campaign) {
            Some(castle) if campaign.past().len() == 1 => 1 - castle,
            castle => castle.unwrap_or(0),
        },
        Pick::Ready => works(campaign)
            .filter(|&castle| is_ready(campaign, &ahead[castle]))
            .unwrap_or_else(|| pick(campaign, Pick::Weighs)),
        Pick::First => 0,
        Pick::Trains(off) => {
            let way = trains(campaign, off);
            by(&|halt| -halt.scout.chance(way))
        }
    }
}

/// The castle ahead with work for the crew the seat asks for.
fn works(campaign: &Campaign) -> Option<usize> {
    let ahead = campaign.ahead().iter();
    ahead
        .map(|halt| halt.suits)
        .position(|suits| suits == Some(true))
}

/// Whether only the seat comes after the castles ahead.
fn is_last_choice(campaign: &Campaign) -> bool {
    campaign.past().len() == LEGS - 2
}

/// Whether the crew the seat asks for has something to learn there and does not look too weak for it.
fn is_ready(campaign: &Campaign, halt: &Halt) -> bool {
    let way = trains(campaign, 0);
    let knows = campaign.company().skills()[way as usize];
    match knows {
        _ if campaign.knows_enough() => false,
        Skill::Green if is_last_choice(campaign) => true,
        _ => halt.scout.ease_of(way) != Some(Ease::Hard),
    }
}

fn said_of(way: WayIn) -> &'static str {
    match way {
        WayIn::Wall => "wall",
        WayIn::Gate => "gate",
        WayIn::Over => "over",
    }
}

/// The way in whose crew a player trains who takes the seat to ask for the one so many after it.
fn trains(campaign: &Campaign, off: usize) -> WayIn {
    let asked = campaign.asked().unwrap_or(WayIn::Wall);
    WayIn::ALL[(asked as usize + off) % 3]
}

/// Whether to raise the siege: the light goes, or many of the company are down and there is little to show
/// for it at the gate or in the garrison; and no way in is open. A gate that is worth taking costs nearly half
/// of those it asks for, so losses alone say nothing.
#[allow(clippy::cast_precision_loss)]
fn has_had_enough(siege: &Siege) -> bool {
    let gone = |(up, whole): (usize, usize)| 1.0 - up as f32 / whole.max(1) as f32;
    let lost = gone(siege.besiegers().strength(siege.people()));
    let gate = siege.gate().map_or(0.0, |gate| 1.0 - gate.holds());
    let won = gate.max(gone(siege.garrison().strength(siege.people())));
    let beaten = lost > 0.4 && won < 0.5 * lost || lost > 0.5 && won < 1.5 * lost;
    let open = siege.breach().is_some_and(|breach| breach.is_open());
    let dusk = siege.daylight().is_some_and(|left| left < 5.0);
    (beaten || dusk) && !open && siege.storm().on_the_wall(siege.people()) == 0
}

/// Sieges already played: the same castle with the same means by the same plan goes the same way.
type Known = Mutex<HashMap<String, (Report, Outcome, u64)>>;

fn besiege(
    (castle, scenario): (usize, Scenario),
    plan: Plan,
    (last, passes): (bool, bool),
    practice: &Practice,
    known: &Known,
) -> (Report, Outcome, u64) {
    if passes {
        let siege = Siege::new(scenario);
        return (Report::of(castle, &siege), siege.outcome(), 0);
    }
    let key = format!(
        "{:?} {:?} {} {} {:?} {:?} {:?} {} {plan:?}",
        scenario.seed,
        scenario.difficulty,
        scenario.company,
        scenario.stones,
        scenario.garrison,
        scenario.skills,
        scenario.crews,
        scenario.gate_toughness
    );
    if let Some(&(report, outcome, ticks)) = known.lock().expect("no panic").get(&key) {
        return (Report { castle, ..report }, outcome, ticks);
    }
    let mut siege = Siege::new(scenario);
    let mut lay = |siege: &Siege, mark| shot_at(siege, practice, Heeds::ALL, mark);
    // Whatever the plan, nobody leaves with an engine unused.
    let then = if plan == Plan::Ram {
        Plan::Stones(1)
    } else {
        Plan::Ram
    };
    'siege: for plan in [plan, then, Plan::Tower] {
        // But nobody rams what the scout says no ram breaks.
        let iron = siege.scout().gate.is_some_and(|gate| gate.outlasts_a_day());
        if !last && iron && matches!(plan, Plan::Ram) {
            continue;
        }
        let mut captain = Captain::new(plan, Crew::GOOD, Heeds::ALL);
        while let Some(commands) = captain.commands(&siege, &mut lay) {
            siege.tick(&commands);
            if !last && siege.ticks().is_multiple_of(60) && has_had_enough(&siege) {
                break 'siege;
            }
        }
    }
    let played = (Report::of(castle, &siege), siege.outcome(), siege.ticks());
    known.lock().expect("no panic").insert(key, played);
    played
}

/// A siege that is not played but thrown for, by how some eight hundred of the gunner's went: it takes no
/// time, so that what a choice is worth can be told over thousands of marches.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn thrown(
    (castle, scout, way): (usize, &Scout, WayIn),
    ram_alone: bool,
    company: Company,
    dice: &mut Dice,
) -> Report {
    let fit = f32::from(company.fit);
    let won = dice.unit() < scout.chance(way);
    let usual = f32::from(scout.costs(way).people);
    let (fell, early) = match (won, way) {
        (true, WayIn::Gate) => (usual * dice.about(0.9, 0.4), 0.76),
        (true, WayIn::Wall) => (fit * dice.about(0.05, 0.1), 0.64),
        (true, WayIn::Over) => (usual * dice.about(1.0, 0.5), 0.95),
        (false, _) => (fit * dice.about(0.48, 0.1), 0.55),
    };
    let thrown = dice.about(6.0, 1.5) as u16;
    let fell = (fell.max(0.0).round() as u16).min(company.fit);
    // Of the people at an engine about as many fall as of the others.
    let share = f32::from(fell) / fit.max(1.0);
    let of = |some: u16| (f32::from(some) * share).round() as u16;
    // The stones that go with a ram open a low wall before it opens the gate, and now and then another.
    let low = scout.takes(WayIn::Wall).is_some_and(|takes| takes < 1.0);
    let by_stones = way == WayIn::Gate && !ram_alone && dice.unit() < if low { 0.85 } else { 0.25 };
    let through = if by_stones { WayIn::Wall } else { way };
    let band = [6, 8, 16][through as usize].min(company.fit);
    Report {
        castle,
        taken: won,
        raised: !won,
        fell,
        stones: company.stones.saturating_sub(thrown),
        early: dice.unit() < early,
        broken: won && through == WayIn::Wall,
        through: won.then_some(through),
        learned: band - of(band),
        fell_of: company.crews.map(|crew| of(crew.fit)),
    }
}

/// Splitmix, for [`thrown`].
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Around `mean`, two in three within `spread`.
    fn about(&mut self, mean: f32, spread: f32) -> f32 {
        let sum: f32 = (0..12).map(|_| self.unit()).sum();
        mean + spread * (sum - 6.0)
    }
}

/// The way in there of a player who wants a crew to learn; none if it is for something else.
fn trained(campaign: &Campaign, halt: &Halt, how: Pick) -> Option<WayIn> {
    match how {
        Pick::Trains(off) => Some(trains(campaign, off)),
        Pick::Works | Pick::Later | Pick::Ready if halt.suits == Some(true) => {
            Some(trains(campaign, 0))
        }
        _ => None,
    }
}

/// The way a player goes in there, and the plan the gunner follows for it.
fn approach(campaign: &Campaign, halt: &Halt, how: Pick, plan: Option<Plan>) -> (WayIn, Plan) {
    let last = campaign.is_at_the_seat();
    let easiest = halt.scout.easiest().unwrap_or(WayIn::Gate);
    let way = match plan {
        _ if last => easiest,
        None if let Some(way) = trained(campaign, halt, how) => {
            let must = how == Pick::Ready && is_last_choice(campaign);
            if must || halt.scout.chance(way) > 0.5 {
                way
            } else {
                easiest
            }
        }
        None if how == Pick::Askew => {
            let others = WayIn::ALL.into_iter().filter(|&way| way != easiest);
            let takes = |way: &WayIn| halt.scout.takes(*way).unwrap_or(9.0);
            let next = others.min_by(|a, b| takes(a).total_cmp(&takes(b)));
            next.unwrap_or(easiest)
        }
        None if matches!(how, Pick::Works | Pick::Later | Pick::Ready) => easiest,
        None => halt.then.map_or(easiest, |then| then.way),
        _ => easiest,
    };
    // Who wants the ram's crew to learn keeps the stones off a low wall until the ram is lost: whoever
    // is in first has learned it.
    let low = halt.scout.takes(WayIn::Wall);
    let low = low.is_some_and(|takes| takes < 1.0);
    let spares = !last && low && way == WayIn::Gate && plan.is_none() && how != Pick::Askew;
    let way_plan = if spares { Plan::Ram } else { way.plan() };
    let reads = matches!(plan, None | Some(Plan::Read));
    (way, plan.filter(|_| !reads).unwrap_or(way_plan))
}

struct March {
    won: bool,
    taken: usize,
    /// The company at the seat, or none if it never came there.
    at_the_seat: Option<Company>,
    /// How much of its means the seat was said to take, on the first day and when it came there.
    said: [f32; 2],
    lost: u16,
}

/// A castle ahead as `LEG` lines tell it: its seed, what each way takes, and what it gives.
fn leg_of(halt: &Halt) -> String {
    let ways = WayIn::ALL.map(|way| format!("{:.2}", halt.scout.takes(way).unwrap_or(9.0)));
    let then = halt.then.map_or("-".to_owned(), |then| {
        format!("{}:{:.2}", said_of(then.way), then.hopes)
    });
    format!("{} {} {:?} {then}", halt.seed, ways.join(" "), halt.gives)
}

fn march(
    (seed, difficulty): (u32, Difficulty),
    (name, how, plan): Player,
    practice: Option<&Practice>,
    known: &Known,
) -> March {
    let mut dice = Dice(u64::from(seed) << 8 ^ name.len() as u64);
    let mut campaign = begun(seed, difficulty);
    let asked = campaign.asked().map_or("none", said_of);
    let who = name;
    let mut line = format!("MARCH;{};{seed};{name}, {asked}", difficulty.name());
    let mut at_the_seat = None;
    let first = campaign.seat().scout.least().unwrap_or(9.0);
    let mut said = [first; 2];
    while campaign.stage() == Stage::Marching {
        let last = campaign.is_at_the_seat();
        if last {
            at_the_seat = Some(campaign.company());
            said[1] = campaign.seat().scout.least().unwrap_or(9.0);
        }
        let castle = pick(&campaign, how);
        let halts = campaign.ahead().iter().map(leg_of).collect::<Vec<_>>();
        let halts = halts.join(";");
        let brought = campaign.company();
        let reads = matches!(plan, None | Some(Plan::Read));
        let halt = &campaign.ahead()[castle];
        let (way, plan) = approach(&campaign, halt, how, plan);
        let name = said_of(way);
        line += &format!("; {name} {:.2}", halt.scout.takes(way).unwrap_or(9.0));
        let scenario = campaign.scenario(castle).expect("it is ahead");
        // A company of a few waits for its hurt and lets a castle be; one who reads the castles does so
        // when both look hard.
        let company = campaign.company();
        let few = if reads {
            takes(halt) > HARD
        } else {
            company.fit < 13
        };
        let passes = !last && few && company.hurt[0] >= 4;
        let how = (last, passes);
        let (report, _, ticks) = match practice {
            Some(practice) => besiege((castle, scenario), plan, how, practice, known),
            None if passes => {
                let siege = Siege::new(scenario);
                (Report::of(castle, &siege), siege.outcome(), 0)
            }
            None => {
                let ram_alone = plan == Plan::Ram;
                let report = thrown((castle, &halt.scout, way), ram_alone, company, &mut dice);
                (report, Outcome::Playing, 60)
            }
        };
        println!(
            "LEG;{};{seed};{who};{};{asked};{castle};{name};{};{};{};{};{};{}+{}+{}:{};{:?};{halts}",
            difficulty.name(),
            campaign.past().len(),
            report.taken,
            report.raised,
            report.through.map_or("-", said_of),
            report.fell,
            report.stones,
            brought.fit,
            brought.hurt[0],
            brought.hurt[1],
            brought.stones,
            brought.skills().map(|skill| skill as u8),
        );
        campaign.choose(castle).expect("it is ahead");
        campaign.conclude(report).expect("it was besieged");
        let Company {
            fit, hurt, stones, ..
        } = campaign.company();
        let skills = campaign.company().skills();
        let skills: String = skills.map(|skill| skill.name()[..1].to_owned()).concat();
        let mark = match (report.taken, report.broken, report.raised) {
            (true, true, _) => "B",
            (true, ..) => "T",
            (_, _, true) => "r",
            _ => "L",
        };
        line += &format!(
            " {mark}{}s fell {} st -{}: {fit}+{}+{} st {stones} {skills}",
            ticks / 60,
            report.fell,
            company.stones - report.stones,
            hurt[0],
            hurt[1]
        );
    }
    let past = campaign.past().iter();
    let won = campaign.stage() == Stage::Won;
    println!("{line}; {}", if won { "WON" } else { "lost" });
    March {
        won,
        taken: past.clone().filter(|account| account.report.taken).count(),
        at_the_seat,
        said,
        lost: past.map(|a| a.report.fell - a.found).sum(),
    }
}

/// Plays a march in every order of castles: `W` for the one with work for the crew the seat asks for, taken by its
/// way, and `o` for the other, taken by the way that looks easiest. A `TREE` line for each tells the company before
/// every castle and what became of it: so what a choice is worth is read off marches that differ in it alone.
fn tree(campaign: &Campaign, path: &str, told: &str, practice: &Practice, known: &Known) {
    if campaign.stage() != Stage::Marching {
        let asked = campaign.asked().map_or("none", said_of);
        let won = u8::from(campaign.stage() == Stage::Won);
        let (seed, difficulty) = (campaign.seed(), campaign.difficulty().name());
        println!("TREE;{difficulty};{seed};{asked};{path};{won}{told}");
        return;
    }
    let last = campaign.is_at_the_seat();
    for (index, halt) in campaign.ahead().iter().enumerate() {
        let (how, plan) = match halt.suits {
            Some(true) => (Pick::Works, None),
            _ => (Pick::Cheapest, Some(Plan::Read)),
        };
        let (way, plan) = approach(campaign, halt, how, plan);
        let company = campaign.company();
        let passes = !last && takes(halt) > HARD && company.hurt[0] >= 4;
        let scenario = campaign.scenario(index).expect("it is ahead");
        let (report, ..) = besiege((index, scenario), plan, (last, passes), practice, known);
        let ways = WayIn::ALL.map(|way| format!("{:.2}", halt.scout.takes(way).unwrap_or(9.0)));
        let asked = campaign.asked().unwrap_or(WayIn::Wall) as usize;
        let told = format!(
            "{told};{} {} {} {} {} {} {} {} {} {}",
            company.fit,
            company.hurt[0] + company.hurt[1],
            company.stones,
            company.skills()[asked] as u8,
            ways.join(" "),
            said_of(way),
            report.through.map_or("-", said_of),
            report.fell,
            report.stones,
            format!("{:?}", halt.gives).replace(' ', ""),
        );
        let step = match halt.suits {
            Some(true) => "W",
            Some(false) if !campaign.past().is_empty() => "o",
            _ => "",
        };
        let mut next = campaign.clone();
        next.choose(index).expect("it is ahead");
        next.conclude(report).expect("it was besieged");
        tree(&next, &format!("{path}{step}"), &told, practice, known);
    }
}

/// [`tree`] for the marches from `from` to `to`.
fn trees(from: u32, to: u32, difficulty: Difficulty) {
    let (practice, known) = (Practice::new(), Known::default());
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                while let Ok(done) = u32::try_from(next.fetch_add(1, Ordering::Relaxed))
                    && from + done <= to
                {
                    tree(&begun(from + done, difficulty), "", "", &practice, &known);
                }
            });
        }
    });
}

/// The march of a seed, drawn once for all players.
fn begun(seed: u32, difficulty: Difficulty) -> Campaign {
    static BEGUN: Mutex<Option<HashMap<(u32, Difficulty), Campaign>>> = Mutex::new(None);
    let known = |begun: &mut Option<HashMap<_, Campaign>>| {
        begun
            .get_or_insert_default()
            .get(&(seed, difficulty))
            .cloned()
    };
    if let Some(campaign) = known(&mut BEGUN.lock().expect("no panic")) {
        return campaign;
    }
    let campaign = Campaign::new(seed, difficulty);
    let mut begun = BEGUN.lock().expect("no panic");
    let begun = begun.get_or_insert_default();
    begun.insert((seed, difficulty), campaign.clone());
    campaign
}

/// How much the seat takes of a whole company by each way, for crews of every skill.
fn asks(seed: u32, difficulty: Difficulty) {
    let campaign = Campaign::new(seed, difficulty);
    let ways = WayIn::ALL.map(|way| {
        let by = Skill::ALL.map(|skill| {
            let mut skills = siege_sim::Skills::default();
            skills[way as usize] = skill;
            let means = siege_sim::Means {
                people: 22,
                stones: 10,
                skills,
            };
            let takes = campaign.seat().scout.with(means).takes(way);
            format!("{:.2}", takes.unwrap_or(9.0))
        });
        let mark = if campaign.asked() == Some(way) {
            "*"
        } else {
            ""
        };
        format!("{way:?}{mark} {}", by.join(" "))
    });
    println!("{seed}: {} {:?}", ways.join(" | "), campaign.at_the_seat());
}

/// The castles of a march for one who takes the first of them all.
fn ahead(seed: u32, difficulty: Difficulty) {
    let clock = std::time::Instant::now();
    let mut campaign = Campaign::new(seed, difficulty);
    let drawn = clock.elapsed();
    let asked = campaign.asked();
    let tell = |halt: &Halt| {
        let way = |takes: Option<f32>| takes.map_or("-".to_owned(), |t| format!("{t:.2}"));
        // What the crew the seat asks for finds there once it has taken one castle and once it has taken two.
        let taught = |asked: WayIn| {
            let known = Skill::ALL.map(|skill| {
                let mut means = halt.scout.means;
                (means.people, means.stones) = (20, 10);
                means.skills[asked as usize] = skill;
                way(halt.scout.with(means).takes(asked))
            });
            known.join(" ")
        };
        let work = halt.suits.map_or(String::new(), |suits| {
            let mark = if suits { "WORK" } else { "other" };
            format!(
                " {mark} {:?} {}",
                halt.build,
                asked.map_or(String::new(), taught)
            )
        });
        format!(
            "{} {} wall {} gate {} over {} {:?}{work}",
            halt.seed,
            halt.name,
            way(halt.scout.wall.map(|way| way.takes)),
            way(halt.scout.gate.map(|way| way.takes)),
            way(halt.scout.over.map(|way| way.takes)),
            halt.gives
        )
    };
    println!(
        "{seed}: seat {} {asked:?} ({drawn:?})",
        tell(campaign.seat())
    );
    while campaign.stage() == Stage::Marching {
        let halts: Vec<_> = campaign.ahead().iter().map(tell).collect();
        println!("  {}", halts.join(" | "));
        campaign.choose(0).expect("there is one");
        let stones = campaign.company().stones;
        let report = Report {
            taken: true,
            stones,
            ..Report::default()
        };
        campaign.conclude(report).expect("it was besieged");
    }
}

/// One way into the seat of a march, gone by a company of so many people with so many stones.
struct Tried {
    way: WayIn,
    people: u16,
    takes: f32,
    won: bool,
    line: String,
}

/// Has the gunner besiege the seat of a march by one way.
fn try_the_seat(
    (seed, difficulty, seat): (u32, Difficulty, bool),
    (people, stones): (u16, u16),
    way: WayIn,
    practice: &Practice,
) -> Option<Tried> {
    let (mut scenario, asked) = if seat {
        let campaign = begun(seed, difficulty);
        (campaign.scenario_at_the_seat(), campaign.asked())
    } else {
        (Scenario::castle(seed, difficulty), None)
    };
    (scenario.company, scenario.stones) = (people, stones);
    if let Ok(only) = std::env::var("ASKED")
        && asked.map(said_of) != Some(&only)
    {
        return None;
    }
    // To try a stronger seat out.
    let more = |name| std::env::var(name).map_or(0.0, |v| v.parse::<f32>().expect("a number"));
    scenario.garrison.archers += more("BOWS") as u16;
    scenario.gate_toughness *= 1.0 + more("DOORS");
    scenario.garrison.rocks += more("ROCKS") as u16;
    scenario.garrison.spread *= 1.0 - more("AIM");
    scenario.garrison.rest *= 1.0 - more("AIM");
    let skill = std::env::var("SKILL").map_or(0, |v| v.parse().expect("0 to 2"));
    scenario.skills = Default::default();
    scenario.skills[way as usize] = Skill::ALL[skill];
    scenario.crews[way as usize] = if skill > 0 {
        [6, 8, 16][way as usize]
    } else {
        0
    };
    if let Ok(only) = std::env::var("WAY") {
        let asks = asked == Some(way);
        if !(only == format!("{way:?}") || only == "Asked" && asks || only == "Others" && !asks) {
            return None;
        }
    }
    let mut siege = Siege::new(scenario);
    let scout = *siege.scout();
    let (takes, plan, told) = match way {
        WayIn::Wall => {
            let way = scout.wall?;
            let told = format!(
                "{:?} {:.1} m x {:.1}, {:.1} stones",
                way.stone, way.height, way.depth, way.needs.stones
            );
            (way.takes, Plan::Stones(1), told)
        }
        WayIn::Gate => {
            let way = scout.gate?;
            let told = format!(
                "water {} grate {} {:.2} up, {} blows {} bows",
                way.water, way.portcullis, way.steepest, way.blows, way.bows
            );
            (way.takes, Plan::Both, told)
        }
        WayIn::Over => {
            let way = scout.over?;
            let told = format!(
                "water {} {:.2} up {:.1} m {} engines {:?}",
                way.water, way.steepest, way.height, way.engines, way.footing
            );
            (way.takes, Plan::Cover, told)
        }
    };
    let least = scout.easiest() == Some(way);
    let mut lay = |siege: &Siege, mark| shot_at(siege, practice, Heeds::ALL, mark);
    let mut captain = Captain::new(plan, Crew::GOOD, Heeds::ALL);
    let mut shots = String::new();
    let mut thrown = 0;
    while let Some(commands) = captain.commands(&siege, &mut lay) {
        siege.tick(&commands);
        if siege.ticks().is_multiple_of(300) && std::env::var("TRACE").is_ok() {
            let muster = siege.besiegers().muster(siege.people(), 1);
            let ram = siege
                .ram()
                .map(|(_, ram)| (ram.state(), ram.way(), ram.is_going_back()));
            println!(
                "{}s {ram:?} {muster:?} rest {:?} t{:?} archers {:?} stones {}",
                siege.ticks() / 60,
                siege.besiegers().resting(siege.people()),
                siege.besiegers().muster(siege.people(), 0),
                siege.garrison().strength(siege.people()),
                siege.stones()
            );
        }
        if siege.shots().len() != thrown {
            thrown = siege.shots().len();
            let low = siege.breach().map_or(0.0, |breach| breach.height);
            shots += &format!(" {}s:{low:.1}", siege.ticks() / 60);
        }
    }
    let low = siege.breach().map_or(0.0, |breach| breach.height);
    let (up, _) = siege.besiegers().strength(siege.people());
    let won = matches!(siege.outcome(), Outcome::Won(_));
    let dark = siege.daylight().is_some_and(|left| left <= 0.0);
    let end = match siege.outcome() {
        Outcome::Won(by) => format!("{by:?}"),
        _ if dark => "DUSK".to_owned(),
        _ => "SPENT".to_owned(),
    };
    let blows = siege.blows().iter().filter(|blow| blow.rammed).count();
    let line = format!(
        "SEAT;{};{seed};{people}p {stones}st;{way:?}{};{takes:.2};{end} {}s;{told};{up} up, {} st left, {blows} blows, low {low:.1}, bars {};{shots}",
        difficulty.name(),
        if least { "*" } else { "" },
        siege.ticks() / 60,
        siege.stones(),
        siege.garrison().barricades().len(),
    );
    Some(Tried {
        way,
        people,
        takes,
        won,
        line,
    })
}

/// How often the scout's word on the seats of the marches from `from` to `to` holds, for companies of
/// so many people and stones.
fn seats((from, to): (u32, u32), (difficulty, seat): (Difficulty, bool), companies: &[(u16, u16)]) {
    let practice = Practice::new();
    let jobs: Vec<_> = (from..=to)
        .flat_map(|seed| companies.iter().map(move |&company| (seed, company)))
        .flat_map(|(seed, company)| {
            [WayIn::Wall, WayIn::Gate, WayIn::Over].map(|way| (seed, company, way))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let tried: Mutex<Vec<Tried>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                while let Some(&(seed, company, way)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    if let Some(it) =
                        try_the_seat((seed, difficulty, seat), company, way, &practice)
                    {
                        println!("{}", it.line);
                        tried.lock().expect("no panic").push(it);
                    }
                }
            });
        }
    });
    let tried = tried.into_inner().expect("no panic");
    println!(
        "| {} {from}-{to} | people | inviting | fair | hard |",
        difficulty.name()
    );
    println!("|---|---|---|---|---|");
    for way in [WayIn::Wall, WayIn::Gate, WayIn::Over] {
        for &(people, _) in companies {
            let of = |least: f32, most: f32| {
                let some = tried
                    .iter()
                    .filter(|it| it.way == way && it.people == people);
                let some: Vec<_> = some
                    .filter(|it| (least..most).contains(&it.takes))
                    .collect();
                format!("{}/{}", some.iter().filter(|it| it.won).count(), some.len())
            };
            println!(
                "| {way:?} | {people} | {} | {} | {} |",
                of(0.0, 0.62),
                of(0.62, 0.95),
                of(0.95, f32::INFINITY)
            );
        }
    }
}

/// Has crews that have learned nothing take the ram alone to castles with a low wall and light doors, as the ram's crew
/// does that is to learn: how often the scout's word for it holds. `FEWER` archers are away.
fn lessons((from, to): (u32, u32), difficulty: Difficulty, companies: &[(u16, u16)]) {
    let practice = Practice::new();
    let number = |name| std::env::var(name).map_or(0.0, |v| v.parse::<f32>().expect("a number"));
    let fewer = number("FEWER") as u16;
    // Held like the seat instead, by so many archers more, against crews of this skill.
    let held = std::env::var("HELD").is_ok();
    let (more, aim, skill) = (
        number("BOWS") as u16,
        number("AIM"),
        number("SKILL") as usize,
    );
    let jobs: Vec<_> = (from..=to)
        .filter(|&seed| {
            !siege_sim::Castle::generate(seed, difficulty)
                .strong
                .against(if held { WayIn::Gate } else { WayIn::Wall })
        })
        .flat_map(|seed| companies.iter().map(move |&company| (seed, company)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                while let Some(&(seed, (people, stones))) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let mut scenario = Scenario::castle(seed, difficulty);
                    scenario.garrison.archers = scenario.garrison.archers + more - 2 - fewer;
                    scenario.garrison.guards -= 1;
                    scenario.garrison.spread *= 1.0 - aim;
                    scenario.garrison.rest *= 1.0 - aim;
                    if held {
                        scenario.cramps = 30.0;
                    } else {
                        scenario.gate_toughness *= 0.42;
                    }
                    scenario.skills[1] = Skill::ALL[skill];
                    scenario.crews[1] = if skill > 0 { 8 } else { 0 };
                    (scenario.company, scenario.stones) = (people, stones);
                    let mut siege = Siege::new(scenario);
                    let scout = *siege.scout();
                    let Some(gate) = scout.gate.filter(|gate| held || gate.takes < 1.4) else {
                        continue;
                    };
                    let mut lay = |siege: &Siege, mark| shot_at(siege, &practice, Heeds::ALL, mark);
                    let mut captain = Captain::new(if held { Plan::Both } else { Plan::Ram }, Crew::GOOD, Heeds::ALL);
                    let mut enough = None;
                    while let Some(commands) = captain.commands(&siege, &mut lay) {
                        siege.tick(&commands);
                        if enough.is_none() && siege.ticks().is_multiple_of(60) && has_had_enough(&siege) {
                            let (up, _) = siege.besiegers().strength(siege.people());
                            let holds = siege.gate().map_or(1.0, |gate| gate.holds());
                            enough = Some((siege.ticks() / 60, up, holds));
                        }
                    }
                    let (up, _) = siege.besiegers().strength(siege.people());
                    let through = siege.won_through().map_or("-", said_of);
                    let holds = siege.gate().map_or(1.0, |gate| gate.holds());
                    let (when, then, held) = enough.unwrap_or((0, 0, 0.0));
                    println!(
                        "LESSON;{};{seed};{people};{stones};{:.3};{};{};{};{};{:.3};{};{through};{up};{holds:.2};{};{when};{then};{held:.2}",
                        difficulty.name(),
                        gate.takes,
                        gate.bows,
                        gate.blows,
                        gate.water,
                        gate.portcullis,
                        gate.steepest,
                        siege.garrison().spec().archers,
                        siege.ticks() / 60,
                    );
                }
            });
        }
    });
}

/// How many are played at once: `THREADS`, or two.
fn threads() -> usize {
    let threads = std::env::var("THREADS").ok().and_then(|n| n.parse().ok());
    threads.unwrap_or(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let only_lists = args.first().is_some_and(|arg| arg == "ahead");
    let tries = args
        .first()
        .is_some_and(|arg| arg == "seat" || arg == "castle");
    let seat = args.first().is_some_and(|arg| arg == "seat");
    let dice = args.first().is_some_and(|arg| arg == "dice");
    let asks_only = args.first().is_some_and(|arg| arg == "asks");
    let all_ways = args.first().is_some_and(|arg| arg == "tree");
    let learns = args.first().is_some_and(|arg| arg == "lesson");
    let args = &args[usize::from(only_lists || tries || dice || asks_only || all_ways || learns)..];
    let number = |i: usize| args[i].parse::<u32>().expect("a seed");
    let (from, to) = (number(0), number(1));
    let difficulty = Difficulty::named(&args[2]).expect("easy, normal or hard");
    if asks_only {
        return (from..=to).for_each(|seed| asks(seed, difficulty));
    }
    if all_ways {
        return trees(from, to, difficulty);
    }
    if only_lists {
        return (from..=to).for_each(|seed| ahead(seed, difficulty));
    }
    if tries || learns {
        let company = |arg: &String| {
            let (people, stones) = arg.split_once(':').expect("PEOPLE:STONES");
            let number = |text: &str| text.parse().expect("a number");
            (number(people), number(stones))
        };
        let companies: Vec<_> = args[3..].iter().map(company).collect();
        if learns {
            return lessons((from, to), difficulty, &companies);
        }
        return seats((from, to), (difficulty, seat), &companies);
    }
    let named = &args[3..];
    let players: Vec<Player> = PLAYERS
        .into_iter()
        .filter(|player| named.is_empty() || named.iter().any(|name| name == player.0))
        .collect();
    let asked = std::env::var("ASKED").ok();
    let is_asked = |seed: &u32| {
        let asks = |asked: &String| begun(*seed, difficulty).asked().map(said_of) == Some(asked);
        asked.as_ref().is_none_or(asks)
    };
    let jobs: Vec<_> = (from..=to)
        .filter(is_asked)
        .flat_map(|seed| (0..players.len()).map(move |player| (seed, player)))
        .collect();
    let practice = (!dice).then(Practice::new);
    let known = Known::default();
    let next = AtomicUsize::new(0);
    let marches: Vec<Mutex<Vec<March>>> = players.iter().map(|_| Mutex::default()).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                while let Some(&(seed, player)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let done = march(
                        (seed, difficulty),
                        players[player],
                        practice.as_ref(),
                        &known,
                    );
                    marches[player].lock().expect("no panic").push(done);
                }
            });
        }
    });
    println!(
        "| {} {from}-{to} | won | castles taken | came to the seat | with people, stones | gone for good |",
        difficulty.name()
    );
    println!("|---|---|---|---|---|---|");
    let mut words = String::new();
    for ((name, ..), marches) in players.iter().zip(marches) {
        let marches = marches.into_inner().expect("no panic");
        for (when, day) in ["on the first day", "at its gates"].into_iter().enumerate() {
            let of = |least: f32, most: f32| {
                let some = marches.iter().filter(|m| m.at_the_seat.is_some());
                let some = some.filter(|m| (least..most).contains(&m.said[when]));
                let some: Vec<_> = some.collect();
                format!("{}/{}", some.iter().filter(|m| m.won).count(), some.len())
            };
            let (good, fair, bad) = (of(0.0, 0.62), of(0.62, HARD), of(HARD, f32::INFINITY));
            words += &format!("| {name} | {day} | {good} | {fair} | {bad} |\n");
        }
        let count = marches.len() as f32;
        let mean = |of: &dyn Fn(&March) -> f32| marches.iter().map(of).sum::<f32>() / count;
        let came: Vec<Company> = marches.iter().filter_map(|m| m.at_the_seat).collect();
        let of = |what: fn(&Company) -> u16| {
            came.iter().map(|c| f32::from(what(c))).sum::<f32>() / came.len().max(1) as f32
        };
        println!(
            "| {name} | {}/{count} | {:.1} | {} | {:.1}, {:.1} | {:.1} |",
            marches.iter().filter(|m| m.won).count(),
            mean(&|m| m.taken as f32),
            came.iter().filter(|c| c.fit >= FEWEST).count(),
            of(|c| c.fit),
            of(|c| c.stones),
            mean(&|m| f32::from(m.lost)),
        );
    }
    println!("\n| marches won where the seat looked | | inviting | fair | hard |");
    println!("|---|---|---|---|---|\n{words}");
}
