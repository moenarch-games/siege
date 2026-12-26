//! Sends the siege tower up to a wall and prints how it goes, second by second:
//! `cargo run --release --example towering -- SEED DIFFICULTY [GARRISON] [STRETCH ASIDE BRIDGE PARTY
//! HIDES]`, where GARRISON is `held` or `empty`. Ends with what a tick cost on the way.

use siege_sim::field::TOWER;
use siege_sim::{
    Command, Difficulty, EngineState, GarrisonSpec, Health, Outcome, Scenario, Side, Siege, Vector,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    let difficulty = args.get(1).and_then(|a| Difficulty::named(a));
    let mut scenario = Scenario::castle(seed, difficulty.unwrap_or_default());
    if args.get(2).is_some_and(|a| a == "empty") {
        scenario.garrison = GarrisonSpec::NONE;
    }
    let mut siege = Siege::new(scenario);
    let Some((engine, tower)) = siege.tower() else {
        println!("no stretch of its wall has room for a tower");
        return;
    };
    let turns: Vec<Command> = (args.iter().skip(3).zip(tower.settings()).enumerate())
        .filter_map(|(setting, (value, known))| {
            let value: f32 = value.parse().ok()?;
            #[allow(clippy::cast_possible_truncation)]
            let steps = ((value - known.value) / known.step).round() as i16;
            Some(Command::Adjust {
                engine,
                setting,
                steps,
            })
        })
        .collect();
    siege.order(&turns);
    let (_, tower) = siege.tower().expect("listed");
    println!("{:?} of {}", tower.stretch().name, tower.stretches().len());
    println!("weighs {:.2?}, {:.2?}", tower.weight(), siege.prospect());
    siege.tick(&[Command::Act { engine }]);
    let mut costs: Vec<(EngineState, f64, f64, u32)> = Vec::new();
    let mut idle = 0;
    let mut most = 0.0f32;
    while siege.outcome() == Outcome::Playing && siege.ticks() < 60 * 240 && idle < 600 {
        let (_, tower) = siege.tower().expect("listed");
        let state = tower.state();
        let act = state == EngineState::Ready && tower.lean() < 1.0;
        let commands = if act {
            vec![Command::Act { engine }]
        } else {
            Vec::new()
        };
        let clock = std::time::Instant::now();
        siege.tick(&commands);
        let took = clock.elapsed().as_secs_f64() * 1000.0;
        match costs.iter_mut().find(|cost| cost.0 == state) {
            Some(cost) => *cost = (state, cost.1 + took, cost.2.max(took), cost.3 + 1),
            None => costs.push((state, took, took, 1)),
        }
        let (_, tower) = siege.tower().expect("listed");
        idle += u32::from(tower.is_spent());
        if !tower.is_spent() {
            most = most.max(tower.lean());
        }
        if siege.ticks().is_multiple_of(120) || tower.state() != state {
            let (up, whole) = siege.garrison().strength(siege.people());
            let speed = siege.field().velocity(TOWER).map_or(0.0, |v| v.length());
            println!(
                "{:6.1} s {:?} at {:.2} m, {:.2} m/s, leans {:.1}°, storeys {:.2?}, fire {:.2}, {:?}, {} over, held {:.1?}, garrison {up}/{whole}, awake {}",
                siege.ticks() as f32 / 60.0,
                tower.state(),
                tower.way().0,
                speed,
                tower.lean().to_degrees(),
                tower.storeys(),
                tower.fire(),
                siege.storm().lands(),
                siege.storm().on_the_wall(siege.people()),
                siege.storm().hold(siege.garrison(), siege.people()),
                siege.field().awake(),
            );
            if std::env::var_os("WHO").is_some() {
                who(&siege);
            }
        }
    }
    println!(
        "{:?} {:?}",
        siege.outcome(),
        siege.tower().and_then(|(_, t)| t.loss())
    );
    println!("leant {:.1}° at most", most.to_degrees());
    for (state, total, worst, ticks) in costs {
        println!(
            "{state:?}: {ticks} ticks, mean {:.3} ms, worst {worst:.2} ms",
            total / f64::from(ticks)
        );
    }
}

/// Everybody near the stretch: whose they are, along the wall, over the foot and out from it.
fn who(siege: &Siege) {
    let Some((_, tower)) = siege.tower() else {
        return;
    };
    let to = tower.stretch().route.to;
    for person in siege.people().all() {
        let off = person.at - to.origin;
        let (sin, cos) = libm::sincosf(to.yaw);
        let at = Vector(off.0 * cos - off.2 * sin, off.1, off.0 * sin + off.2 * cos);
        if person.health != Health::Down && at.0.abs() < 7.0 && at.2.abs() < 7.0 {
            let side = if person.side == Side::Garrison {
                "G"
            } else {
                "B"
            };
            print!(
                " {side} {:?} {:?} {:?} {:.1?};",
                person.trade, person.health, person.doing, at
            );
        }
    }
    println!();
}
