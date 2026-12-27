//! Generates many castles and checks what players rely on:
//! `cargo run --release --example castles -- stand FROM TO` wakes each and lets it stand for ten
//! seconds; `win FROM TO [DIFFICULTY]` has the gunner besiege each with its own stones and people,
//! by one plan after the other; `watch SEED SIDE` tells every stone of one siege with what it cost to
//! simulate; `waste FROM TO [DIFFICULTY]` throws them over the castle while the ram taps at the door;
//! `table FROM TO DIFFICULTY [WAY..]` tells what the scouts say of each castle and how every way goes, and adds
//! up which are won; `aims FROM TO [DIFFICULTY]` counts the stones a wall takes, by how high they are
//! aimed, which is what the scouts' estimate rests on. Difficulties are easy, normal and hard. `SET=0.3=5,1.0=1.2` forces settings, as
//! ENGINE.SETTING=VALUE; `THREADS` is how many sieges are played at once.

use siege_sim::gunner::{
    Captain, Crew, Heeds, Plan, Practice, carry_out, next_shot, shot_at, turns,
};
use siege_sim::{
    Castle, Command, Difficulty, EngineState, GarrisonSpec, Health, Outcome, PassageKind, Role,
    Scenario, Side, Siege, Vector, WonBy,
};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

/// Time spent on a thread; wall time where a platform does not count it.
struct Clock {
    #[cfg(unix)]
    start: cpu_time::ThreadTime,
    #[cfg(not(unix))]
    start: std::time::Instant,
}

impl Clock {
    fn start() -> Self {
        Self {
            #[cfg(unix)]
            start: cpu_time::ThreadTime::now(),
            #[cfg(not(unix))]
            start: std::time::Instant::now(),
        }
    }

    fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }
}

/// How many sieges to play at once: `THREADS`, or three.
fn threads() -> usize {
    let asked = std::env::var("THREADS").ok();
    asked.and_then(|n| n.parse().ok()).unwrap_or(3)
}

/// The settings `SET` forces: engine, setting and value.
fn forced() -> Vec<(usize, usize, f32)> {
    let asked = std::env::var("SET").unwrap_or_default();
    let parse = |s: &str| {
        let (at, value) = s.split_once('=')?;
        let (engine, setting) = at.split_once('.')?;
        Some((
            engine.parse().ok()?,
            setting.parse().ok()?,
            value.parse().ok()?,
        ))
    };
    let parts = asked.split(',').filter(|s| !s.is_empty());
    parts
        .map(|s| parse(s).expect("SET is ENGINE.SETTING=VALUE,.."))
        .collect()
}

fn describe(castle: &Castle) -> String {
    let structure = &castle.structure;
    let largest = structure.sections.iter().map(|s| s.blocks.len()).max();
    format!(
        "{:6} {:16} {:>9}/{:<9} {} corners {:4} blocks, section {:3}, mound {:.1}, {} stones",
        castle.seed,
        castle.name,
        castle.style.walls.name(),
        castle.style.towers.name(),
        castle.stations.len(),
        structure.blocks.len(),
        largest.unwrap_or(0),
        structure.mound.as_ref().map_or(0.0, |m| m.height),
        castle.stones
    )
}

/// How far the worst block of a castle left alone moves, how many are awake at the end, and the
/// tick everything slept in.
fn stand(seed: u32, difficulty: Difficulty) -> (String, bool) {
    let castle = Castle::generate(seed, difficulty);
    let overlaps = castle.structure.overlaps(0.002).len();
    let mut siege = Siege::new(Scenario::castle(seed, difficulty));
    let places = |siege: &Siege| -> Vec<_> {
        let field = siege.field();
        field
            .pieces()
            .filter(|(_, p)| !matches!(p.role, Role::Engine | Role::Boulder | Role::Tower))
            .map(|(id, p)| (id, p.part, field.pose(id).expect("listed").position))
            .collect()
    };
    let before = places(&siege);
    siege.wake();
    let mut slept = None;
    for tick in 0..1200 {
        siege.tick(&[]);
        if siege.field().at_rest() {
            slept = Some(tick);
            break;
        }
    }
    let after = places(&siege);
    if std::env::var_os("AWAKE").is_some() {
        for (id, piece) in siege.field().pieces() {
            if !siege.field().asleep(id) {
                println!(
                    "  awake {id:?} {:?} {:?} {:?} {:?}",
                    piece.role,
                    piece.part,
                    siege.field().pose(id),
                    siege.field().velocity(id)
                );
            }
        }
    }
    let worst = before
        .iter()
        .zip(&after)
        .map(|(a, b)| ((a.2 - b.2).length(), a.1, a.2))
        .fold(
            (0.0, None, Vector::ZERO),
            |w, m| if m.0 > w.0 { m } else { w },
        );
    let good = overlaps == 0 && slept.is_some() && worst.0 < 0.06 && before.len() == after.len();
    let line = format!(
        "{} {}: overlaps {overlaps}, slept at {slept:?}, {} awake, worst {:.3} m {:?} at {:.1?}",
        if good { "ok  " } else { "FAIL" },
        describe(&castle),
        siege.field().awake(),
        worst.0,
        worst.1,
        worst.2
    );
    (line, good)
}

/// What a siege came to.
#[derive(Clone, Debug)]
struct Result {
    outcome: Outcome,
    /// What the way in leads through, if one is open.
    through: Option<&'static str>,
    seconds: u64,
    stones: usize,
    left: u16,
    blows: usize,
    /// Of the besiegers and of the garrison, how many are out of the fight, and how many there
    /// were of the garrison.
    lost: usize,
    fallen: usize,
    held: usize,
    throwers: usize,
    mended: u16,
    shots: u32,
    mean: f64,
    worst: f64,
}

fn play(scenario: Scenario, plan: Plan, crew: Crew, heeds: Heeds, practice: &Practice) -> Result {
    let timber = scenario.garrison.timber;
    let mut siege = Siege::new(scenario);
    let forced = forced();
    let mut crew = crew;
    for &(engine, setting, value) in &forced {
        if engine == 1 {
            crew.ram[setting] = value;
        }
    }
    let mut captain = Captain::new(plan, crew, heeds);
    let (mut spent, mut worst) = (0.0f64, 0.0f64);
    let mut lay = |siege: &Siege, mark| shot_at(siege, practice, heeds, mark);
    while let Some(mut commands) = captain.commands(&siege, &mut lay) {
        if siege.ticks() == 0 {
            for &(engine, setting, value) in forced.iter().filter(|f| f.0 != 1) {
                let known = siege.engines()[engine].settings()[setting];
                let steps = ((value - known.min) / known.step).round() as i16;
                for steps in [-200, steps] {
                    commands.push(Command::Adjust {
                        engine,
                        setting,
                        steps,
                    });
                }
            }
        }
        let clock = Clock::start();
        siege.tick(&commands);
        let took = clock.elapsed().as_secs_f64() * 1000.0;
        spent += took;
        worst = worst.max(took);
    }
    let people = siege.people().all().iter();
    let lost = people
        .filter(|p| p.side == Side::Besiegers && p.health == Health::Down)
        .count();
    let (up, held) = siege.garrison().strength(siege.people());
    let open = siege.breach().filter(|breach| breach.is_open());
    Result {
        outcome: siege.outcome(),
        // A garrison that gives up does so because of what is open.
        through: match open {
            _ if siege.storm().on_the_wall(siege.people()) > 0 => Some("over"),
            Some(breach) => {
                let gate = PassageKind::Gate;
                let through = siege.scenario().structure.passages[breach.passage].kind;
                Some(if through == gate { "gate" } else { "wall" })
            }
            None => {
                let gate = siege.gate().filter(|gate| gate.barrier().is_none());
                gate.map(|_| "gate")
            }
        },
        seconds: siege.ticks() / 60,
        stones: siege.shots().len(),
        left: siege.stones(),
        blows: siege.blows().iter().filter(|blow| blow.rammed).count(),
        lost,
        fallen: held - up,
        held,
        throwers: siege
            .garrison()
            .throwers()
            .iter()
            .filter(|t| t.is_lost())
            .count(),
        mended: timber - siege.garrison().timber(),
        shots: siege.garrison().throwers().iter().map(|t| t.shots).sum(),
        mean: spent / siege.ticks() as f64,
        worst,
    }
}

const PLANS: [(&str, Plan); 6] = [
    ("wall", Plan::Stones(1)),
    ("ram", Plan::Ram),
    ("both", Plan::Both),
    ("tower", Plan::Tower),
    ("cover", Plan::Cover),
    ("all", Plan::All),
];

/// Which plans win with the castle's own stones and crew, and what they use.
fn win(seed: u32, difficulty: Difficulty, practice: &Practice) -> (String, bool) {
    let castle = Castle::generate(seed, difficulty);
    let mut line = describe(&castle);
    let mut good = false;
    for (name, plan) in PLANS {
        let scenario = Scenario::castle(seed, difficulty);
        let r = play(scenario, plan, Crew::GOOD, Heeds::ALL, practice);
        let how = match r.outcome {
            Outcome::Won(by) => {
                good = true;
                format!("{by:?}")
            }
            Outcome::Lost => "loses".to_owned(),
            Outcome::Playing => "fails".to_owned(),
        };
        line += &format!(
            " | {name} {how} {} stones {} blows {} s, lost {} of ours {}/{} of theirs {} engines, mended {}, {} bolts, tick {:.2}/{:.1} ms",
            r.stones,
            r.blows,
            r.seconds,
            r.lost,
            r.fallen,
            r.held,
            r.throwers,
            r.mended,
            r.shots,
            r.mean,
            r.worst
        );
    }
    (
        format!("{} {line}", if good { "ok  " } else { "FAIL" }),
        good,
    )
}

/// How a siege can be gone about, for [`table`]: the gunner's plan, what it heeds, and what is taken
/// from the garrison.
type Way = (&'static str, Plan, Heeds, fn(&mut GarrisonSpec));
const WAYS: [Way; 24] = [
    ("read", Plan::Read, Heeds::ALL, |_| {}),
    ("inturn", Plan::InTurn, Heeds::ALL, |_| {}),
    ("cover", Plan::Cover, Heeds::ALL, |_| {}),
    ("press", Plan::Press, Heeds::ALL, |_| {}),
    ("gate", Plan::Stones(0), Heeds::ALL, |_| {}),
    ("both", Plan::Both, Heeds::ALL, |_| {}),
    ("wall", Plan::Stones(1), Heeds::ALL, |_| {}),
    ("ram", Plan::Ram, Heeds::ALL, |_| {}),
    ("tower", Plan::Tower, Heeds::ALL, |_| {}),
    ("all", Plan::All, Heeds::ALL, |_| {}),
    ("sweep", Plan::Sweep, Heeds::ALL, |_| {}),
    (
        "storm ignores fire",
        Plan::All,
        Heeds {
            fire: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "storm ignores engines",
        Plan::All,
        Heeds {
            throwers: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "storm ignores defenders",
        Plan::All,
        Heeds {
            stretch: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "storm ignores slope",
        Plan::All,
        Heeds {
            slope: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "ignores archers",
        Plan::Both,
        Heeds {
            archers: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "ignores engines",
        Plan::Both,
        Heeds {
            throwers: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    (
        "ignores mending",
        Plan::Both,
        Heeds {
            mending: false,
            ..Heeds::ALL
        },
        |_| {},
    ),
    ("ignores all", Plan::Both, Heeds::NONE, |_| {}),
    ("without archers", Plan::Both, Heeds::ALL, |g| g.archers = 0),
    ("without engines", Plan::Both, Heeds::ALL, |g| {
        g.throwers = 0;
    }),
    ("without timber", Plan::Both, Heeds::ALL, |g| g.timber = 0),
    ("without stones", Plan::Both, Heeds::ALL, |g| g.rocks = 0),
    ("without garrison", Plan::Both, Heeds::ALL, |g| {
        *g = GarrisonSpec::NONE;
    }),
];

/// What is told of a castle before anything is spent: how much of the means each way in takes.
fn scouted(seed: u32, difficulty: Difficulty) -> String {
    let siege = Siege::new(Scenario::castle(seed, difficulty));
    let scout = siege.scout();
    let wall = scout.wall.map_or(String::new(), |way| {
        let (stone, takes) = (way.stone.name(), way.takes);
        format!(
            "{takes:.2} {stone} {:.1} m, {:.1} stones",
            way.height, way.needs.stones
        )
    });
    let ground = |water: bool, steepest: f32| match water {
        true => "water".to_owned(),
        false => format!("{:.0}° up", steepest.to_degrees()),
    };
    let gate = scout.gate.map_or(String::new(), |way| {
        let grate = if way.portcullis { ", portcullis" } else { "" };
        let ground = ground(way.water, way.steepest);
        format!("{:.2} {ground}{grate}, {:.0} blows", way.takes, way.blows)
    });
    let over = scout.over.map_or(String::new(), |way| {
        let ground = ground(way.water, way.steepest);
        format!(
            "{:.2} {} {ground}, {:.1} m, {} engines",
            way.takes, way.name, way.height, way.engines
        )
    });
    let strong = Castle::generate(seed, difficulty).strong;
    let weak = match (strong.walls, strong.gate) {
        (false, _) => "walls",
        (_, false) => "gate",
        _ => "ground",
    };
    format!(
        "SCOUT;{};{seed};weak {weak};{wall};{gate};{over}",
        difficulty.name()
    )
}

/// Plays every castle from `from` to `to` in every one of [`WAYS`] whose name begins with one of
/// `only`, and adds them up.
fn table(from: u32, to: u32, difficulty: Difficulty, only: &[String], practice: &Practice) {
    for seed in from..=to {
        println!("{}", scouted(seed, difficulty));
    }
    let ways: Vec<_> = WAYS
        .iter()
        .filter(|way| only.is_empty() || only.iter().any(|name| way.0.starts_with(name.as_str())))
        .collect();
    let jobs: Vec<_> = (from..=to)
        .flat_map(|seed| (0..ways.len()).map(move |way| (seed, way)))
        .collect();
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![Vec::new(); ways.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                while let Some(&(seed, way)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (_, plan, heeds, change) = ways[way];
                    let mut scenario = Scenario::castle(seed, difficulty);
                    change(&mut scenario.garrison);
                    let result = play(scenario, *plan, Crew::GOOD, *heeds, practice);
                    println!(
                        "RAW;{};{seed};{};{:?};{};{};{};{};{};{};{};{};{:?}",
                        difficulty.name(),
                        ways[way].0,
                        result.outcome,
                        result.seconds,
                        result.stones,
                        result.left,
                        result.lost,
                        result.fallen,
                        result.held,
                        result.throwers,
                        result.blows,
                        result.through
                    );
                    results.lock().expect("no panic")[way].push((seed, result));
                }
            });
        }
    });
    println!(
        "| {} {from}-{to} | won | breach | wall | standard | surrender | seconds | stones left | crew lost | theirs down | engines | mended | tick ms, worst | not won |",
        difficulty.name()
    );
    println!("|{}", "---|".repeat(14));
    let mut results = results.into_inner().expect("no panic");
    for results in &mut results {
        results.sort_by_key(|(seed, _)| *seed);
    }
    // Which way is best at every castle: won, then with the fewest people lost, then soonest.
    let mut best = vec![Vec::new(); ways.len()];
    for (index, seed) in (from..=to).enumerate() {
        let won = |way: &usize| matches!(results[*way][index].1.outcome, Outcome::Won(_));
        let cost = |way: &usize| (results[*way][index].1.lost, results[*way][index].1.seconds);
        if let Some(way) = (0..ways.len()).filter(won).min_by_key(cost) {
            best[way].push(seed.to_string());
        }
    }
    for ((name, ..), results) in ways.iter().zip(&results) {
        let count = results.len() as f64;
        let by = |how: WonBy| {
            let won = results
                .iter()
                .filter(|(_, r)| r.outcome == Outcome::Won(how));
            won.count()
        };
        let won: Vec<_> = results
            .iter()
            .filter(|(_, r)| matches!(r.outcome, Outcome::Won(_)))
            .collect();
        let of_won = |what: fn(&Result) -> f64| {
            won.iter().map(|(_, r)| what(r)).sum::<f64>() / won.len().max(1) as f64
        };
        let mean =
            |what: fn(&Result) -> f64| results.iter().map(|(_, r)| what(r)).sum::<f64>() / count;
        let failed: Vec<String> = results
            .iter()
            .filter(|(_, r)| !matches!(r.outcome, Outcome::Won(_)))
            .map(|(seed, _)| seed.to_string())
            .collect();
        println!(
            "| {name} | {}/{count} | {} | {} | {} | {} | {:.0} | {:.1} | {:.1} | {:.0}% | {:.1} | {:.1} | {:.2}, {:.0} | {} |",
            won.len(),
            by(WonBy::Breach),
            by(WonBy::Wall),
            by(WonBy::Standard),
            by(WonBy::Surrender),
            of_won(|r| r.seconds as f64),
            of_won(|r| f64::from(r.left)),
            mean(|r| r.lost as f64),
            100.0 * mean(|r| r.fallen as f64 / r.held.max(1) as f64),
            mean(|r| r.throwers as f64),
            mean(|r| f64::from(r.mended)),
            mean(|r| r.mean),
            results.iter().map(|(_, r)| r.worst).fold(0.0, f64::max),
            failed.join(" "),
        );
    }
    for ((name, ..), best) in ways.iter().zip(best) {
        println!("best by {name}: {} ({})", best.len(), best.join(" "));
    }
}

/// The first pieces of a woken castle to move faster than a crawl, and when.
fn trace(seed: u32, difficulty: Difficulty) {
    let mut siege = Siege::new(Scenario::castle(seed, difficulty));
    siege.wake();
    let mut seen = std::collections::BTreeSet::new();
    for tick in 0..3600 {
        siege.tick(&[]);
        let field = siege.field();
        for (id, piece) in field
            .pieces()
            .filter(|(_, piece)| !matches!(piece.role, Role::Engine | Role::Tower))
        {
            let speed = field.velocity(id).map_or(0.0, Vector::length);
            if speed > 0.12 && seen.len() < 14 && seen.insert(id) {
                let pose = field.pose(id).unwrap();
                println!(
                    "{tick} {speed:.2} m/s {id:?} {:?} {:.3?} {:.3?}",
                    piece.part, pose.position, pose.orientation
                );
            }
        }
    }
}

/// One siege, stone by stone.
fn watch(seed: u32, side: usize, difficulty: Difficulty) {
    let practice = Practice::new();
    let mut siege = Siege::new(Scenario {
        stones: 24,
        ..Scenario::castle(seed, difficulty)
    });
    println!("{}", describe(&Castle::generate(seed, difficulty)));
    siege.tick(&[Command::Haul { station: side }]);
    while siege.engine().state() != EngineState::Ready && siege.outcome() == Outcome::Playing {
        siege.tick(&[]);
    }
    while siege.outcome() == Outcome::Playing {
        let aim = next_shot(&siege, &practice, Heeds::NONE);
        let mut commands = turns(&siege, aim);
        commands.push(Command::Act { engine: 0 });
        siege.tick(&commands);
        let start = siege.ticks();
        let (mut worst, mut total, mut awake) = (0.0f64, 0.0, 0);
        while siege.outcome() == Outcome::Playing
            && (siege.engine().state() != EngineState::Ready
                || !siege.field().at_rest() && siege.ticks() < start + 900)
        {
            let clock = Clock::start();
            siege.tick(&[]);
            let spent = clock.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(spent);
            total += spent;
            awake = awake.max(siege.field().awake());
        }
        let ticks = siege.ticks() - start;
        let shot = siege.shots().last().expect("a shot");
        let breach = siege.breaches()[siege.scenario().stations[side].passage];
        println!(
            "{aim:.1?} hit {:.1?}, broke {}, {breach:.1?}; {ticks} ticks, at most {awake} awake, \
             mean {:.1} ms, worst {worst:.1} ms",
            shot.path.last(),
            shot.broken,
            total / ticks as f64,
        );
    }
    println!("{:?}", siege.outcome());
}

/// Whether stones that are wasted win nothing. The siege is not lost while there is a tower to send.
/// How many stones a wall takes, aimed at so high a share of what stands of it.
fn aims(seed: u32, side: usize, difficulty: Difficulty, practice: &Practice, high: f32) -> String {
    let mut siege = Siege::new(Scenario {
        stones: 20,
        daylight: None,
        garrison: GarrisonSpec::NONE,
        ..Scenario::castle(seed, difficulty)
    });
    siege.tick(&[Command::Haul { station: side }]);
    let passage = siege.scenario().stations[side].passage;
    let mut worst = 0.0f64;
    let mut last = 0;
    while siege.outcome() == Outcome::Playing && !siege.breaches()[passage].is_open() {
        let mut commands = Vec::new();
        if siege.engine().state() == EngineState::Ready
            && (siege.shots().is_empty() || siege.field().at_rest() || siege.ticks() > last + 900)
        {
            let passages = &siege.scenario().structure.passages;
            let breach = siege.breaches()[passage];
            let mark =
                breach.position(passages) + Vector(0.0, (breach.height * high).max(0.8), 0.0);
            commands = turns(&siege, shot_at(&siege, practice, Heeds::NONE, Some(mark)));
            commands.push(Command::Act { engine: 0 });
            last = siege.ticks();
        }
        let clock = Clock::start();
        siege.tick(&commands);
        worst = worst.max(clock.elapsed().as_secs_f64() * 1000.0);
        if siege.ticks() > 40_000 {
            break;
        }
    }
    let castle = Castle::generate(seed, difficulty);
    let way = siege.scout().wall.expect("a wall");
    format!(
        "AIM;{difficulty:?};{seed};{high};{};{};{:.1};{:.1};{};{worst:.1}",
        castle.style.walls.name(),
        castle.strong.walls,
        way.height,
        way.depth,
        siege.shots().len(),
    )
}

fn waste(seed: u32, difficulty: Difficulty) -> (String, bool) {
    let mut siege = Siege::new(Scenario::castle(seed, difficulty));
    carry_out(&mut siege, Plan::Both, Crew::POOR, Heeds::NONE, |_| {
        [15.0, 12.0, 10.0]
    });
    let good = !matches!(siege.outcome(), Outcome::Won(_));
    (format!("{seed}: {:?}", siege.outcome()), good)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("stand", String::as_str);
    let practice = (what == "win").then(Practice::new);
    let number = |i: usize| args.get(i).and_then(|a| a.parse::<u32>().ok());
    let (from, to) = (number(1).unwrap_or(1), number(2).unwrap_or(20));
    let difficulty = args.get(3).map_or(Difficulty::Normal, |name| {
        Difficulty::named(name).expect("easy, normal or hard")
    });
    if what == "table" {
        let only = args.get(4..).unwrap_or_default();
        return table(from, to, difficulty, only, &Practice::new());
    }
    if what == "watch" {
        return watch(from, number(2).unwrap_or(0) as usize, difficulty);
    }
    if what == "aims" {
        let practice = Practice::new();
        let jobs: Vec<_> = (from..=to)
            .flat_map(|seed| [0.3, 0.55, 0.8, 1.0].map(|high| (seed, high)))
            .collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads() {
                scope.spawn(|| {
                    while let Some(&(seed, high)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        println!("{}", aims(seed, 1, difficulty, &practice, high));
                    }
                });
            }
        });
        return;
    }
    if what == "trace" {
        return trace(from, difficulty);
    }
    let next = AtomicU32::new(from);
    let failed = AtomicU32::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed > to {
                        break;
                    }
                    let (line, good) = match (what, &practice) {
                        ("win", Some(practice)) => win(seed, difficulty, practice),
                        ("waste", _) => waste(seed, difficulty),
                        _ => stand(seed, difficulty),
                    };
                    println!("{line}");
                    if !good {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner();
    println!("{failed} of {} failed", to - from + 1);
    if failed > 0 {
        std::process::exit(1);
    }
}
