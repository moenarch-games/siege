//! Generates many castles and checks what players rely on:
//! `cargo run --release --example castles -- stand FROM TO` wakes each and lets it stand for ten
//! seconds; `win FROM TO [DIFFICULTY]` has the gunner besiege each with its own stones and crew: by
//! stones at the gate and at a wall, by the ram, and by both at once; `watch SEED SIDE` tells every
//! stone of one siege with what it cost to simulate; `waste FROM TO [DIFFICULTY]` throws them over the
//! castle while the ram taps at the door. Difficulties are easy, normal and hard.

use siege_sim::gunner::{Crew, Plan, Practice, carry_out, next_shot, turns};
use siege_sim::{Castle, Command, Difficulty, EngineState, Outcome, Role, Scenario, Siege, Vector};
use std::sync::atomic::{AtomicU32, Ordering};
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
            .filter(|(_, p)| p.role != Role::Engine && p.role != Role::Boulder)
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

/// Which plans win with the castle's own stones and crew, and what they use.
fn win(seed: u32, difficulty: Difficulty, practice: &Practice) -> (String, bool) {
    let castle = Castle::generate(seed, difficulty);
    let mut line = describe(&castle);
    let mut good = false;
    let plans = [
        ("gate", Plan::Stones(0)),
        ("wall", Plan::Stones(1)),
        ("ram", Plan::Ram),
        ("both", Plan::Both),
    ];
    for (name, plan) in plans {
        let mut siege = Siege::new(Scenario::castle(seed, difficulty));
        carry_out(&mut siege, plan, Crew::GOOD, |siege| {
            next_shot(siege, practice)
        });
        let blows = siege.blows().iter().filter(|blow| blow.rammed).count();
        let how = match siege.outcome() {
            Outcome::Won(by) => {
                good = true;
                format!("{by:?}")
            }
            _ => "fails".to_owned(),
        };
        let left = siege.ram().map_or(0.0, |(_, ram)| ram.strength().0);
        line += &format!(
            " | {name} {how} {} stones {blows} blows, crew {left:.1}, {} s",
            siege.shots().len(),
            siege.ticks() / 60
        );
    }
    (
        format!("{} {line}", if good { "ok  " } else { "FAIL" }),
        good,
    )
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
            .filter(|(_, piece)| piece.role != Role::Engine)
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
    while siege.outcome() == Outcome::Playing {
        let aim = next_shot(&siege, &practice);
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

/// Whether the stones are lost when they are wasted.
fn waste(seed: u32, difficulty: Difficulty) -> (String, bool) {
    let mut siege = Siege::new(Scenario::castle(seed, difficulty));
    carry_out(&mut siege, Plan::Both, Crew::POOR, |_| {
        [15.0, 12.0, 6.0, 10.0]
    });
    let good = siege.outcome() == Outcome::Lost;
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
    if what == "watch" {
        return watch(from, number(2).unwrap_or(0) as usize, difficulty);
    }
    if what == "trace" {
        return trace(from, difficulty);
    }
    let next = AtomicU32::new(from);
    let failed = AtomicU32::new(0);
    std::thread::scope(|scope| {
        for _ in 0..3 {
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
