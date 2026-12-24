//! Fires scripted shots and prints what they did: `cargo run --release --example range`.
//! Arguments are shots, `HEADING:WEIGHT:SLING:RELEASE` in settings' units (default: a sweep).

use std::time::Instant;

use siege_sim::{Command, EngineState, Event, Outcome, Scenario, Siege, Vector};

fn set(siege: &mut Siege, index: usize, value: f32) {
    let setting = siege.engine().settings()[index];
    #[allow(clippy::cast_possible_truncation)]
    let steps = ((value - setting.value) / setting.step).round() as i16;
    siege.tick(&[Command::Adjust {
        engine: 0,
        setting: index,
        steps,
    }]);
}

/// The wall seen from the engine: `#` standing blocks, `+` rubble, `o` boulders.
fn elevation(siege: &Siege) -> String {
    use siege_sim::{Form, Role, math::turned_extents};
    let mut picture = String::new();
    for row in (0..14).rev() {
        for column in -36..36 {
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = (column as f32 * 0.3 + 0.15, row as f32 * 0.4 + 0.2);
            let mut mark = ' ';
            for (id, piece) in siege.field().pieces() {
                let Some(pose) = siege.field().pose(id) else {
                    continue;
                };
                let (half, sign) = match (piece.form, piece.role) {
                    (Form::Box(half), Role::Block) => (half, '#'),
                    (Form::Box(half), Role::Rubble) => (half, '+'),
                    (Form::Ball(r), _) => (Vector(r, r, r), 'o'),
                    _ => continue,
                };
                let reach = turned_extents(half, pose.orientation);
                let at = pose.position;
                if (at.0 - x).abs() < reach.0
                    && (at.1 - y).abs() < reach.1
                    && at.2.abs() < 0.6 + reach.2
                    && mark != '#'
                {
                    mark = sign;
                }
            }
            picture.push(mark);
        }
        picture.push('\n');
    }
    picture
}

fn main() {
    let shots: Vec<[f32; 4]> = std::env::args()
        .skip(1)
        .map(|shot| {
            let mut parts = shot.split(':').map(|part| part.parse().expect("a number"));
            std::array::from_fn(|_| parts.next().expect("four settings"))
        })
        .collect();
    if shots.is_empty() {
        // An empty field: where stones come down.
        let mut scenario = Scenario::practice();
        scenario.structure = siege_sim::Blueprint::default();
        for weight in [7.0, 8.0, 9.0, 10.0, 12.0] {
            for sling in [5.0, 6.0, 7.0] {
                print!("{weight:4} t {sling} m:");
                for release in [40.0, 35.0, 30.0, 25.0, 20.0, 15.0, 0.0] {
                    let mut siege = Siege::new(scenario.clone());
                    set(&mut siege, 1, weight);
                    set(&mut siege, 2, sling);
                    set(&mut siege, 3, release);
                    siege.tick(&[Command::Act { engine: 0 }]);
                    while siege.shots()[0].path.len() < 900 && !siege.shots()[0].landed {
                        siege.tick(&[]);
                        if siege.ticks() > 2000 {
                            break;
                        }
                    }
                    let end = siege.shots()[0]
                        .path
                        .last()
                        .copied()
                        .unwrap_or(Vector::ZERO);
                    let top = siege.shots()[0]
                        .path
                        .iter()
                        .map(|p| p.1)
                        .fold(0.0, f32::max);
                    print!("  {release}° {:6.1} m (top {top:4.1})", 70.0 - end.2);
                    if let Some(p) = siege.shots()[0].path.iter().find(|p| p.2 < 0.6) {
                        print!(" [{:.1}]", p.1);
                    }
                }
                println!();
            }
        }
        return;
    }
    let mut siege = Siege::new(Scenario::practice());
    for shot in shots {
        while siege.engine().state() != EngineState::Ready && siege.outcome() == Outcome::Playing {
            siege.tick(&[]);
        }
        for (index, value) in shot.into_iter().enumerate() {
            set(&mut siege, index, value);
        }
        let start = siege.ticks();
        siege.tick(&[Command::Act { engine: 0 }]);
        let (mut worst, mut total, mut peak) = (0.0f64, 0.0, 0.0f32);
        while siege.outcome() == Outcome::Playing
            && (siege.ticks() < start + 300 || !siege.field().at_rest())
            && siege.ticks() < start + 1500
        {
            let clock = Instant::now();
            siege.tick(&[]);
            let spent = clock.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(spent);
            total += spent;
            for event in siege.events() {
                if let Event::Struck { impulse, .. } = event {
                    peak = peak.max(*impulse);
                }
            }
        }
        let fired = siege.shots().last().expect("a shot");
        println!(
            "{shot:?}: hit {:.1?}, broke {}, peak {peak:.0} N·s, breach {:.2?}, {:?}, {} ticks, worst {worst:.1} ms, mean {:.1} ms, {:016x}",
            fired.path.last(),
            fired.broken,
            siege.breach().map(|b| (b.along, b.height)),
            siege.outcome(),
            siege.ticks() - start,
            total / (siege.ticks() - start) as f64,
            siege.state_hash(),
        );
        println!("{}", elevation(&siege));
    }
}
