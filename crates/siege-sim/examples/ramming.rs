//! Brings a ram up to a gate and strikes: `cargo run --release -p siege-sim --example ramming --
//! [SEED] [easy|normal|hard] [DRAW] [TRUNK] [HEAVE SECONDS BEFORE THE STRIKE, or -] [STRIKE]` prints every blow.

use siege_sim::gunner::Crew;
use siege_sim::{Difficulty, Outcome, Scenario, Siege};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let real = |i: usize, default: f32| {
        args.get(i)
            .and_then(|a| a.parse::<f32>().ok())
            .unwrap_or(default)
    };
    let seed = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    let difficulty = args.get(1).and_then(|a| Difficulty::named(a));
    let mut siege = Siege::new(Scenario::castle(seed, difficulty.unwrap_or_default()));
    let crew = Crew {
        ram: [real(2, 1.0), real(3, 1.6), real(5, 0.0), real(6, 1.2)],
        heave: args.get(4).map_or(Crew::GOOD.heave, |a| a.parse().ok()),
    };
    let (mut blows, mut idle, mut worst, mut spent) = (0, 0, 0.0f64, 0.0);
    // Once its work is done, or it is, the gate still needs a moment to swing open.
    while siege.outcome() == Outcome::Playing && idle < 600 {
        idle += u32::from(siege.ram().is_none_or(|(_, ram)| ram.is_spent()));
        let commands = crew.work(&siege);
        let start = std::time::Instant::now();
        siege.tick(&commands);
        let took = start.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(took);
        spent += took;
        if siege.blows().len() > blows {
            blows = siege.blows().len();
            let ram = siege.ram().expect("the ram").1;
            println!(
                "{:6.1} s {:?} {:?} hands {:.2} frame {:.2} holds {:.2} awake {}",
                siege.ticks() as f32 / 60.0,
                siege.blows()[blows - 1],
                ram.rhythm(),
                siege.besiegers().hands(siege.people(), 1),
                ram.soundness(),
                siege.gate().map_or(0.0, |gate| gate.holds()),
                siege.field().awake()
            );
        }
    }
    let ram = siege.ram().expect("the ram").1;
    println!(
        "{:?} after {:.1} s, {blows} blows; ram {:?} at {:.2?}, hands {:.2}, frame {:.2}; mean {:.2} ms, worst {worst:.1} ms",
        siege.outcome(),
        siege.ticks() as f32 / 60.0,
        ram.state(),
        ram.way(),
        siege.besiegers().hands(siege.people(), 1),
        ram.soundness(),
        spent / siege.ticks() as f64
    );
    let (passage, breach) = (&siege.scenario().structure.passages[0], siege.breaches()[0]);
    println!("the gate's passage: {breach:?}");
    for (id, piece) in siege.field().pieces() {
        let at = siege.field().pose(id).expect("a listed piece").position;
        let off = at - passage.centre;
        if siege.outcome() == Outcome::Playing
            && off.0.abs() < 1.5
            && off.2.abs() < 2.0
            && off.1 < 3.6
        {
            println!(
                "  in it: {:?} {:?} {off:.2?} {:.2?} {:?}",
                piece.role,
                piece.part,
                siege.field().pose(id).unwrap().orientation,
                piece.form
            );
        }
    }
}
