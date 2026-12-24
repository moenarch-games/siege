//! Prints state hashes for `scripts/cross-build-hashes.sh`, one a line:
//! `cargo run -p siege-sim --example state_hashes -- wall TICKS` plays the practice wall tick by
//! tick, `castle SEED TICKS` a generated castle, and `castles COUNT` sets that many castles up.

use siege_sim::{Command, EngineState, Scenario, Siege};

/// Looses with `aim` whenever the engine is ready.
fn play(mut siege: Siege, aim: &[(usize, i16)], ticks: u64) {
    let aim: Vec<_> = aim
        .iter()
        .map(|&(setting, steps)| Command::Adjust { setting, steps })
        .collect();
    siege.tick(&aim);
    while siege.ticks() < ticks {
        let ready = siege.engine().state() == EngineState::Ready;
        siege.tick(if ready { &[Command::Loose] } else { &[] });
        println!("{} {:016x}", siege.ticks(), siege.state_hash());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, default: u32| {
        args.get(i)
            .and_then(|arg| arg.parse().ok())
            .unwrap_or(default)
    };
    match args.first().map(String::as_str) {
        Some("castle") => {
            // At the gate as it stands: 8 t, 30°.
            let siege = Siege::new(Scenario::castle(number(1, 1)));
            play(siege, &[(1, 4)], u64::from(number(2, 900)));
        }
        Some("castles") => {
            for seed in 0..number(1, 100) {
                let siege = Siege::new(Scenario::castle(seed));
                println!("castle {seed} {:016x}", siege.state_hash());
            }
        }
        // 2° right and 10° earlier than the default: into the wall.
        _ => play(
            Siege::new(Scenario::practice()),
            &[(0, 4), (3, -10)],
            u64::from(number(1, 1800)),
        ),
    }
}
