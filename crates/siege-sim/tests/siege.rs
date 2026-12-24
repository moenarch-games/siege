//! Scripted sieges: what the player relies on, checked on the real simulation.

use siege_sim::{
    Blueprint, Command, EngineState, Outcome, Role, Scenario, Siege, Vector, WonBy, math::forward,
};

const HEADING: usize = 0;
const WEIGHT: usize = 1;
const SLING: usize = 2;
const RELEASE: usize = 3;

/// Settings of a shot that hits the middle of the wall: heading 2°, 7 t, 6 m, 20°.
const ON_THE_WALL: [f32; 4] = [2.0, 7.0, 6.0, 20.0];
/// One that goes far over it.
const OVER: [f32; 4] = [6.0, 10.0, 6.0, 10.0];

fn open_field() -> Siege {
    Siege::new(Scenario {
        structure: Blueprint::default(),
        ..Scenario::practice()
    })
}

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

fn aim(siege: &mut Siege, shot: [f32; 4]) {
    for (index, value) in shot.into_iter().enumerate() {
        set(siege, index, value);
    }
}

/// Looses once the engine is ready and plays until the shot is down and still, or decided.
fn shoot(siege: &mut Siege, shot: [f32; 4]) {
    let loaded = (0..1200).any(|_| {
        siege.tick(&[]);
        siege.engine().state() == EngineState::Ready
    });
    assert!(loaded, "the engine is never ready again");
    aim(siege, shot);
    siege.tick(&[Command::Act { engine: 0 }]);
    assert_eq!(siege.engine().state(), EngineState::Throwing);
    for tick in 0..900 {
        siege.tick(&[]);
        let landed = siege.shots().last().is_some_and(|shot| shot.landed);
        if siege.outcome() != Outcome::Playing || tick > 300 && landed && siege.field().at_rest() {
            break;
        }
    }
}

/// Plays like someone who looks: at the lowest stretch of the wall, low while it stands and then
/// where it is still too high.
fn besiege(siege: &mut Siege) {
    let [mut heading, weight, sling, _] = ON_THE_WALL;
    for stone in 0..siege.scenario().stones {
        let breach = siege.breach().expect("a passage");
        if stone > 1 {
            // Two degrees point 2.4 m to the right.
            heading = breach.along / 1.2;
        }
        let release = match breach.height {
            _ if stone < 2 => 21.0,
            high if high > 3.5 => 19.0,
            high if high > 2.5 => 20.0,
            _ => 22.0,
        };
        shoot(siege, [heading, weight, sling, release]);
        if siege.outcome() != Outcome::Playing {
            break;
        }
    }
}

/// Where a stone comes down on an empty field: how far ahead along `heading` and how far aside.
fn range(shot: [f32; 4]) -> (f32, f32) {
    let mut siege = open_field();
    aim(&mut siege, shot);
    siege.tick(&[Command::Act { engine: 0 }]);
    while !siege.shots()[0].landed {
        siege.tick(&[]);
        assert!(siege.ticks() < 2000, "{shot:?} never comes down");
    }
    let (foot, _) = siege.engine().stand();
    let flown = *siege.shots()[0].path.last().expect("a path") - foot;
    let heading = shot[HEADING].to_radians();
    let side = siege_sim::math::right(heading);
    (flown.dot(forward(heading)), flown.dot(side))
}

#[test]
fn a_heavier_counterweight_throws_farther() {
    let [heading, _, sling, release] = ON_THE_WALL;
    let ranges =
        [6.0, 7.0, 8.0, 10.0, 12.0].map(|weight| range([heading, weight, sling, release]).0);
    assert!(
        ranges.windows(2).all(|pair| pair[1] > pair[0] + 3.0),
        "{ranges:?}"
    );
}

#[test]
fn the_sling_and_the_release_change_the_shot() {
    let [heading, weight, sling, release] = ON_THE_WALL;
    let there = range(ON_THE_WALL).0;
    let short = range([heading, weight, sling - 1.0, release]).0;
    let late = range([heading, weight, sling, release + 10.0]).0;
    assert!((there - short).abs() > 3.0, "{there} {short}");
    // Later is flatter, and here shorter; a single degree is only a small correction.
    assert!(late < there - 3.0, "{there} {late}");
    let nudged = range([heading, weight, sling, release + 1.0]).0;
    assert!((there - nudged).abs() < 3.0, "{there} {nudged}");
}

#[test]
fn the_stone_flies_where_the_engine_points() {
    for heading in [-20.0, -7.5, 0.0, 0.5, 20.0] {
        let (far, aside) = range([heading, 8.0, 6.0, 25.0]);
        assert!(far > 70.0, "{heading}°: {far} m");
        assert!(aside.abs() < 0.02 * far, "{heading}°: {aside} m aside");
    }
}

#[test]
fn a_wall_left_alone_stands_still_and_sleeps() {
    let mut siege = Siege::new(Scenario::practice());
    let field = siege.field();
    let before: Vec<_> = field
        .pieces()
        .filter(|(_, piece)| piece.role == Role::Block)
        .map(|(id, _)| (id, field.pose(id).expect("a block").position))
        .collect();
    assert_eq!(before.len(), siege.scenario().structure.blocks.len());
    for _ in 0..90 {
        siege.tick(&[]);
    }
    assert!(siege.field().at_rest(), "{} awake", siege.field().awake());
    for _ in 0..600 {
        siege.tick(&[]);
    }
    for (id, position) in before {
        let moved = (siege.field().pose(id).expect("a block").position - position).length();
        assert!(moved < 0.01, "{id:?} moved {moved} m");
    }
    assert!(siege.field().at_rest());
    assert_eq!(siege.outcome(), Outcome::Playing);
}

#[test]
fn a_hit_breaks_blocks_out_and_repeated_hits_open_a_breach() {
    let mut siege = Siege::new(Scenario::practice());
    let whole = siege.breach().expect("a passage").height;
    shoot(&mut siege, ON_THE_WALL);
    let first = siege.shots()[0].broken;
    assert!((3..100).contains(&first), "broke {first}");
    assert_eq!(siege.outcome(), Outcome::Playing);
    let mut siege = Siege::new(Scenario::practice());
    besiege(&mut siege);
    assert_eq!(siege.outcome(), Outcome::Won(WonBy::Breach));
    let breach = siege.breach().expect("a passage");
    assert!(
        breach.is_open() && breach.height < whole / 2.0,
        "{breach:?}"
    );
}

#[test]
fn unsupported_blocks_come_down() {
    let mut siege = Siege::new(Scenario::practice());
    let high = |siege: &Siege| {
        let field = siege.field();
        field
            .pieces()
            .filter(|(id, piece)| {
                let at = field.pose(*id).expect("listed").position;
                piece.role == Role::Block && at.1 > 3.0 && at.0.abs() < 7.0
            })
            .count()
    };
    let before = high(&siege);
    besiege(&mut siege);
    let after = high(&siege);
    assert!(after + 6 <= before, "{before} high blocks, then {after}");
}

#[test]
fn a_shot_depends_on_its_settings_alone() {
    let mut siege = open_field();
    for shot in [ON_THE_WALL, OVER, ON_THE_WALL] {
        shoot(&mut siege, shot);
    }
    let [first, _, third] = siege.shots() else {
        panic!("three shots");
    };
    // To the ground; there the third may meet the first.
    let flight = |path: &[Vector]| path[..path.len().min(200)].to_vec();
    assert_eq!(flight(&first.path), flight(&third.path));
}

#[test]
fn the_same_commands_give_the_same_state() {
    let play = || {
        let mut siege = Siege::new(Scenario::practice());
        let mut hashes = Vec::new();
        for shot in [ON_THE_WALL, OVER] {
            shoot(&mut siege, shot);
            hashes.push(siege.state_hash());
        }
        hashes
    };
    let first = play();
    assert_eq!(first, play());
    assert_ne!(first[0], first[1]);
}

#[test]
fn spending_every_stone_without_a_breach_loses() {
    let mut siege = Siege::new(Scenario {
        stones: 2,
        ..Scenario::practice()
    });
    assert_eq!(siege.stones(), 2);
    shoot(&mut siege, OVER);
    assert_eq!(siege.outcome(), Outcome::Playing);
    shoot(&mut siege, OVER);
    assert_eq!(siege.stones(), 0);
    for _ in 0..1600 {
        siege.tick(&[Command::Act { engine: 0 }]);
    }
    assert_eq!(siege.outcome(), Outcome::Lost);
    assert_eq!(siege.shots().len(), 2, "no stone is left to throw");
    assert_eq!(siege.engine().state(), EngineState::Empty);
}

#[test]
fn settings_stay_in_range_and_on_their_steps() {
    let mut siege = open_field();
    for (index, setting) in siege.engine().settings().to_vec().into_iter().enumerate() {
        for (steps, end) in [(i16::MAX, setting.max), (i16::MIN, setting.min)] {
            siege.tick(&[Command::Adjust {
                engine: 0,
                setting: index,
                steps,
            }]);
            assert_eq!(
                siege.engine().settings()[index].value,
                end,
                "{}",
                setting.name
            );
        }
    }
    set(&mut siege, SLING, 5.0);
    set(&mut siege, WEIGHT, 6.0);
    set(&mut siege, RELEASE, 12.0);
    siege.tick(&[Command::Adjust {
        engine: 0,
        setting: 99,
        steps: 1,
    }]);
    assert_eq!(siege.engine().settings()[RELEASE].value, 12.0);
}
