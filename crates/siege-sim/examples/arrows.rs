//! How arrows do against a crew at different distances: `cargo run --release -p siege-sim --example
//! arrows -- [easy|normal|hard]` prints the wounds of a minute and how many arrows were shot.
use siege_sim::{Command, Difficulty, Event, Scenario, Side, Siege};

fn main() {
    let named = std::env::args()
        .nth(1)
        .and_then(|name| Difficulty::named(&name));
    let difficulty = named.unwrap_or_default();
    let ways: [(&str, i16); 4] = [
        ("12 m nearer", -9),
        ("in its place", 0),
        ("8 m back", 2),
        ("20 m back", 9),
    ];
    for (name, back) in ways {
        for throwers in [0, 1] {
            let (mut wounds, mut shots, mut bolts, mut down) = (0, 0, 0, 0);
            for seed in 101..109 {
                let mut scenario = Scenario::castle(seed, difficulty);
                scenario.garrison.throwers *= throwers;
                let mut siege = Siege::new(scenario);
                let turn = |setting, steps| Command::Adjust {
                    engine: 0,
                    setting,
                    steps,
                };
                siege.tick(&[turn(3, back)]);
                for _ in 0..3600 {
                    siege.tick(&[]);
                    for event in siege.events() {
                        match event {
                            Event::Shot { bolt, .. } => {
                                shots += 1;
                                bolts += i32::from(*bolt);
                            }
                            Event::Hurt {
                                garrison: false, ..
                            } => wounds += 1,
                            _ => {}
                        }
                    }
                }
                let people = siege.people().all().iter();
                down += people
                    .filter(|p| p.side == Side::Besiegers && p.health == siege_sim::Health::Down)
                    .count();
            }
            println!(
                "{name:24} engines {throwers}: {:.1} wounds, {:.1} down, {:.1} shots ({:.1} bolts) a minute",
                f64::from(wounds) / 8.0,
                down as f64 / 8.0,
                f64::from(shots) / 8.0,
                f64::from(bolts) / 8.0
            );
        }
    }
}
