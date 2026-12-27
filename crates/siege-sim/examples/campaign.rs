//! Has the gunner play whole campaigns, to see what the march asks of different players:
//! `cargo run --release -p siege-sim --example campaign -- FROM TO DIFFICULTY [PLAYER..]` plays the
//! marches of those seeds with every player, or with those named. Prints a line for each march (what
//! became of each castle, and people and stones after it) and adds them up. `ahead FROM TO DIFFICULTY`
//! only lists the castles. `THREADS` is how many marches are played at once.

use siege_sim::campaign::{Company, FEWEST, Gives, Halt, Report, Stage};
use siege_sim::gunner::{Captain, Crew, Heeds, Plan, Practice, shot_at};
use siege_sim::{Campaign, Difficulty, Outcome, Scenario, Siege, WayIn};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How a player chooses between two castles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// By the look of them and by what they give, for the state the company is in.
    Weighs,
    /// Whatever looks easiest.
    Cheapest,
    /// Whatever looks hardest.
    Hardest,
    /// Without looking.
    First,
}

type Player = (&'static str, Pick, Plan);
const PLAYERS: [Player; 8] = [
    ("scout", Pick::Weighs, Plan::Read),
    ("cheapest", Pick::Cheapest, Plan::Read),
    ("hardest", Pick::Hardest, Plan::Read),
    ("blind", Pick::First, Plan::Read),
    ("both", Pick::First, Plan::Both),
    ("ram", Pick::First, Plan::Ram),
    ("cover", Pick::First, Plan::Cover),
    ("wall", Pick::First, Plan::Stones(1)),
];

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
        Pick::Weighs => by(&|halt| worth(halt, company)),
        Pick::Cheapest => by(&takes),
        Pick::Hardest => by(&|halt| -takes(halt)),
        Pick::First => 0,
    }
}

/// Whether to raise the siege: two in five of the company are down, or the light goes, and no way in is
/// open.
fn has_had_enough(siege: &Siege) -> bool {
    let (up, whole) = siege.besiegers().strength(siege.people());
    let open = siege.breach().is_some_and(|breach| breach.is_open());
    let dusk = siege.daylight().is_some_and(|left| left < 5.0);
    (5 * up < 3 * whole || dusk) && !open && siege.storm().on_the_wall(siege.people()) == 0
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
        "{:?} {:?} {} {} {:?} {plan:?}",
        scenario.seed, scenario.difficulty, scenario.company, scenario.stones, scenario.garrison
    );
    if let Some(&(report, outcome, ticks)) = known.lock().expect("no panic").get(&key) {
        return (Report { castle, ..report }, outcome, ticks);
    }
    let mut siege = Siege::new(scenario);
    let mut lay = |siege: &Siege, mark| shot_at(siege, practice, Heeds::ALL, mark);
    // Whatever the plan, nobody leaves with an engine unused.
    'siege: for plan in [plan, Plan::Ram, Plan::Tower] {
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

struct March {
    won: bool,
    taken: usize,
    /// The company at the seat, or none if it never came there.
    at_the_seat: Option<Company>,
    lost: u16,
}

fn march(
    (seed, difficulty): (u32, Difficulty),
    (name, how, plan): Player,
    practice: &Practice,
    known: &Known,
) -> March {
    let mut campaign = Campaign::new(seed, difficulty);
    let mut line = format!("MARCH;{};{seed};{name}", difficulty.name());
    let mut at_the_seat = None;
    while campaign.stage() == Stage::Marching {
        let last = campaign.is_at_the_seat();
        if last {
            at_the_seat = Some(campaign.company());
        }
        let castle = pick(&campaign, how);
        let halt = &campaign.ahead()[castle];
        let way = match halt.scout.easiest() {
            Some(WayIn::Wall) => "wall",
            Some(WayIn::Gate) => "gate",
            _ => "over",
        };
        let advice = halt.scout.plan();
        let reads = plan == Plan::Read;
        let plan = if reads { advice } else { plan };
        line += &format!("; {way} {:.2}", takes(halt));
        let scenario = campaign.scenario(castle).expect("it is ahead");
        // Whatever the player, a company of a few waits for its hurt and lets a castle be; one who reads
        // the castles does so when both look hard.
        let company = campaign.company();
        let few = company.fit < 13 || (reads && takes(halt) >= 0.95);
        let passes = !last && few && company.hurt[0] >= 4;
        let how = (last, passes);
        let (report, _, ticks) = besiege((castle, scenario), plan, how, practice, known);
        campaign.choose(castle).expect("it is ahead");
        campaign.conclude(report).expect("it was besieged");
        let Company { fit, hurt, stones } = campaign.company();
        let mark = match (report.taken, report.broken, report.raised) {
            (true, true, _) => "B",
            (true, ..) => "T",
            (_, _, true) => "r",
            _ => "L",
        };
        line += &format!(
            " {mark}{}s fell {}: {fit}+{}+{} st {stones}",
            ticks / 60,
            report.fell,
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
        lost: past.map(|a| a.report.fell - a.found).sum(),
    }
}

/// The castles of a march for one who takes the first of them all.
fn ahead(seed: u32, difficulty: Difficulty) {
    let tell = |halt: &Halt| {
        let way = |takes: Option<f32>| takes.map_or("-".to_owned(), |t| format!("{t:.2}"));
        format!(
            "{} {} wall {} gate {} over {} {:?}",
            halt.seed,
            halt.name,
            way(halt.scout.wall.map(|way| way.takes)),
            way(halt.scout.gate.map(|way| way.takes)),
            way(halt.scout.over.map(|way| way.takes)),
            halt.gives
        )
    };
    let clock = std::time::Instant::now();
    let mut campaign = Campaign::new(seed, difficulty);
    println!(
        "{seed}: seat {} ({:?})",
        tell(campaign.seat()),
        clock.elapsed()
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let only_lists = args.first().is_some_and(|arg| arg == "ahead");
    let args = &args[usize::from(only_lists)..];
    let number = |i: usize| args[i].parse::<u32>().expect("a seed");
    let (from, to) = (number(0), number(1));
    let difficulty = Difficulty::named(&args[2]).expect("easy, normal or hard");
    if only_lists {
        return (from..=to).for_each(|seed| ahead(seed, difficulty));
    }
    let asked = &args[3..];
    let players: Vec<Player> = PLAYERS
        .into_iter()
        .filter(|player| asked.is_empty() || asked.iter().any(|name| name == player.0))
        .collect();
    let jobs: Vec<_> = (from..=to)
        .flat_map(|seed| (0..players.len()).map(move |player| (seed, player)))
        .collect();
    let practice = Practice::new();
    let known = Known::default();
    let next = AtomicUsize::new(0);
    let marches: Vec<Mutex<Vec<March>>> = players.iter().map(|_| Mutex::default()).collect();
    let threads = std::env::var("THREADS").ok().and_then(|n| n.parse().ok());
    std::thread::scope(|scope| {
        for _ in 0..threads.unwrap_or(2) {
            scope.spawn(|| {
                while let Some(&(seed, player)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let done = march((seed, difficulty), players[player], &practice, &known);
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
    for ((name, ..), marches) in players.iter().zip(marches) {
        let marches = marches.into_inner().expect("no panic");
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
}
