//! What each stretch of some castles offers a siege tower, before it goes:
//! `cargo run --release --example ways -- FROM TO DIFFICULTY`.

use siege_sim::gunner::{Approach, Heeds, approach};
use siege_sim::stretch::PARAPET_HEIGHT;
use siege_sim::{Difficulty, Lands, Scenario, Siege, Stance};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number =
        |i: usize, default: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(default);
    let (from, to) = (number(0, 101), number(1, 132));
    let difficulty = args
        .get(2)
        .and_then(|a| Difficulty::named(a))
        .unwrap_or_default();
    println!(
        "wind: walk and steepest slope; the bridges that lie well (s steady, h top-heavy, T tips)"
    );
    let mut none = 0;
    for seed in from..=to {
        let siege = Siege::new(Scenario::castle(seed, difficulty));
        let mut line = format!("{seed}:");
        let stretches = siege
            .tower()
            .map_or(&[][..], |(_, tower)| tower.stretches());
        for (index, stretch) in stretches.iter().enumerate() {
            let (_, tower) = siege.tower().expect("it has stretches");
            let mut good = Vec::new();
            let mut steepest = 0.0;
            for step in 0..9u8 {
                let bridge = 3.6 + 0.6 * f32::from(step);
                let way = Approach {
                    stretch: index,
                    aside: 0.0,
                    bridge,
                    party: 8.0,
                    hides: 2.0,
                };
                let prospect = tower
                    .tried(way)
                    .prospect(stretch.walk + PARAPET_HEIGHT, true);
                steepest = prospect.steepest.to_degrees();
                if prospect.lands == Lands::Well {
                    let footing = match prospect.footing {
                        Stance::Steady => 's',
                        Stance::TopHeavy => 'h',
                        Stance::Tips => 'T',
                    };
                    good.push(format!("{bridge:.1}{footing}"));
                }
            }
            line += &format!(
                " | {} {:.1} m {steepest:.0}° {}",
                stretch.name,
                stretch.walk,
                good.join(" ")
            );
        }
        let best = approach(&siege, Heeds::ALL);
        none += u32::from(best.is_none());
        match best {
            Some(way) => println!(
                "{line} | best {}, {:.1}",
                stretches[way.stretch].name, way.bridge
            ),
            None => println!("{line} | no way"),
        }
    }
    println!("{none} of {} have no way for a tower", to + 1 - from);
}
