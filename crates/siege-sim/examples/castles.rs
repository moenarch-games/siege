//! Generates many castles and checks what players rely on:
//! `cargo run --release --example castles -- stand FROM TO` wakes each and lets it stand for ten
//! seconds; `win FROM TO` has the gunner besiege each from every side, with more stones than it
//! would get, and says how many it took; `waste FROM TO` throws them over the castle.

use siege_sim::gunner::{Practice, besiege, next_shot};
use siege_sim::{Castle, Outcome, Role, Scenario, Siege};
use std::sync::atomic::{AtomicU32, Ordering};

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
fn stand(seed: u32) -> (String, bool) {
    let castle = Castle::generate(seed);
    let overlaps = castle.structure.overlaps(0.002).len();
    let mut siege = Siege::new(Scenario::castle(seed));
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
    for tick in 0..600 {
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
        .map(|(a, b)| ((a.2 - b.2).length(), a.1))
        .fold((0.0, None), |w, m| if m.0 > w.0 { m } else { w });
    let good = overlaps == 0 && slept.is_some() && worst.0 < 0.06 && before.len() == after.len();
    let line = format!(
        "{} {}: overlaps {overlaps}, slept at {slept:?}, {} awake, worst {:.3} m {:?}",
        if good { "ok  " } else { "FAIL" },
        describe(&castle),
        siege.field().awake(),
        worst.0,
        worst.1
    );
    (line, good)
}

/// The stones the gunner needs from each side.
fn win(seed: u32, practice: &Practice) -> (String, bool) {
    let castle = Castle::generate(seed);
    let mut line = describe(&castle);
    let mut fewest = u16::MAX;
    for (index, station) in castle.stations.iter().enumerate() {
        let mut siege = Siege::new(Scenario {
            stones: 24,
            ..Scenario::castle(seed)
        });
        besiege(&mut siege, index, |siege| next_shot(siege, practice));
        let used = u16::try_from(siege.shots().len()).unwrap_or(u16::MAX);
        let how = match siege.outcome() {
            Outcome::Won(by) => {
                fewest = fewest.min(used);
                format!("{used} {by:?}")
            }
            _ => "never".to_owned(),
        };
        line += &format!(" | {} {how}", station.name);
    }
    let good = fewest <= castle.stones;
    (
        format!("{} {line}", if good { "ok  " } else { "FAIL" }),
        good,
    )
}

/// Whether the stones are lost when they are wasted.
fn waste(seed: u32) -> (String, bool) {
    let mut siege = Siege::new(Scenario::castle(seed));
    besiege(&mut siege, 0, |_| [15.0, 12.0, 6.0, 10.0]);
    let good = siege.outcome() == Outcome::Lost;
    (format!("{seed}: {:?}", siege.outcome()), good)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("stand", String::as_str);
    let practice = (what == "win").then(Practice::new);
    let number = |i: usize| args.get(i).and_then(|a| a.parse::<u32>().ok());
    let (from, to) = (number(1).unwrap_or(1), number(2).unwrap_or(20));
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
                        ("win", Some(practice)) => win(seed, practice),
                        ("waste", _) => waste(seed),
                        _ => stand(seed),
                    };
                    println!("{line}");
                    if !good {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    println!("{} of {} failed", failed.into_inner(), to - from + 1);
}
