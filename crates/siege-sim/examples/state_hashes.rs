//! Prints a scripted siege's state hash per tick, for `scripts/cross-build-hashes.sh`:
//! `cargo run -p siege-sim --example state_hashes -- [TICKS]`.

use siege_sim::{Command, EngineState, Scenario, Siege};

fn main() {
    let ticks: u64 = std::env::args()
        .nth(1)
        .and_then(|ticks| ticks.parse().ok())
        .unwrap_or(1800);
    let mut siege = Siege::new(Scenario::first_breach());
    // 2° right and 10° earlier than the default: into the wall.
    siege.tick(&[
        Command::Adjust {
            setting: 0,
            steps: 4,
        },
        Command::Adjust {
            setting: 3,
            steps: -10,
        },
    ]);
    while siege.ticks() < ticks {
        let ready = siege.engine().state() == EngineState::Ready;
        siege.tick(if ready { &[Command::Loose] } else { &[] });
        println!("{} {:016x}", siege.ticks(), siege.state_hash());
    }
}
