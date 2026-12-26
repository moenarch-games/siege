//! The people of a siege: where they stand, what they do to each other and what the castle does to
//! them when it comes down.

use siege_sim::gunner::{Crew, Heeds, Plan, Practice, aim_at, carry_out, next_shot, turns};
use siege_sim::posts::Kind;
use siege_sim::{
    Command, Difficulty, Doing, EngineState, GarrisonSpec, Health, Outcome, Person, Role, Scenario,
    Side, Siege, Trade, Vector, WonBy,
};

fn castle(seed: u32, difficulty: Difficulty) -> Siege {
    Siege::new(Scenario::castle(seed, difficulty))
}

fn wait(siege: &mut Siege, seconds: u32) {
    for _ in 0..seconds * 60 {
        siege.tick(&[]);
    }
}

fn up(siege: &Siege, side: Side) -> usize {
    let up = |person: &&Person| person.side == side && person.health != Health::Down;
    siege.people().all().iter().filter(up).count()
}

/// Turns a setting of the trebuchet to its least or its most.
fn turn(setting: usize, steps: i16) -> Command {
    Command::Adjust {
        engine: 0,
        setting,
        steps,
    }
}
const BACK: usize = 3;

#[test]
fn a_garrison_mans_its_castle_without_waking_a_stone() {
    for difficulty in Difficulty::ALL {
        let mut siege = castle(4, difficulty);
        let garrison = siege.garrison();
        assert!(garrison.soldiers().len() >= 8, "{difficulty:?}");
        // Everybody stands on a post of their own.
        let nodes = garrison.posts().nodes();
        for (index, one) in garrison.soldiers().iter().enumerate() {
            assert!(matches!(nodes[one.post].kind, Kind::Post(_)));
            let mut others = garrison.soldiers()[..index].iter();
            assert!(others.all(|other| other.post != one.post));
        }
        for _ in 0..1200 {
            siege.tick(&[]);
            assert!(!siege.field().stirred(), "something of the castle woke");
        }
        // Bows of an easy castle do not carry as far as the trebuchet.
        let shoots = siege.missiles().spent().count() > 0;
        assert_eq!(shoots, difficulty != Difficulty::Easy, "{difficulty:?}");
    }
}

#[test]
fn a_harder_castle_is_held_by_more_who_do_more() {
    let [easy, normal, hard] = Difficulty::ALL.map(|d| GarrisonSpec::of(d, 75));
    for (less, more) in [(easy, normal), (normal, hard)] {
        assert!(less.archers < more.archers && less.guards < more.guards);
        assert!(less.throwers < more.throwers && less.timber < more.timber);
        assert!(less.spread > more.spread && less.rest > more.rest);
        assert!(less.hold < more.hold && less.breaks > more.breaks);
    }
    assert_eq!(easy.throwers, 0);
}

/// How many wounds the crew of the trebuchet takes in a minute, set up like this.
fn wounds(steps: &[Command]) -> usize {
    [2, 4, 7]
        .into_iter()
        .map(|seed| {
            let mut scenario = Scenario::castle(seed, Difficulty::Normal);
            scenario.garrison.throwers = 0;
            let mut siege = Siege::new(scenario);
            siege.tick(steps);
            wait(&mut siege, 60);
            let people = siege.people().all().iter();
            let hurt = people.filter(|person| person.side == Side::Besiegers);
            hurt.map(|person| person.health as usize).sum::<usize>()
        })
        .sum()
}

#[test]
fn distance_keeps_arrows_off_the_crew() {
    let near = wounds(&[turn(BACK, -9)]);
    let away = wounds(&[turn(BACK, 9)]);
    assert!(near >= 3, "{near}");
    assert_eq!(away, 0);
}

#[test]
fn a_stone_on_a_wall_walk_clears_it() {
    let practice = Practice::new();
    let mut siege = castle(4, Difficulty::Normal);
    let gate = siege.scenario().structure.gate.expect("a gate").frame;
    let there = |siege: &Siege| -> Vec<usize> {
        let garrison = siege.garrison();
        let nodes = garrison.posts().nodes();
        let on = garrison.soldiers().iter();
        on.filter(|one| (nodes[one.post].at - gate.origin).length() < 9.0)
            .map(|one| one.who)
            .collect()
    };
    let before = there(&siege);
    assert!(!before.is_empty());
    let one = &siege.people().all()[before[0]];
    let aim = aim_at(&siege, &practice, one.at + Vector(0.0, 0.8, 0.0));
    while siege.engine().state() != EngineState::Ready {
        siege.tick(&[]);
    }
    let mut commands = turns(&siege, aim);
    commands.push(Command::Act { engine: 0 });
    siege.tick(&commands);
    wait(&mut siege, 12);
    let people = siege.people().all();
    let out = before
        .iter()
        .filter(|&&who| people[who].health == Health::Down);
    assert!(out.count() >= 1, "nobody was hit");
}

/// Whoever is up stands on something; whoever has lost it lies below or is falling.
#[test]
fn nobody_stands_on_air_when_the_walls_come_down() {
    let practice = Practice::new();
    for seed in [3, 8] {
        let mut scenario = Scenario::castle(seed, Difficulty::Hard);
        // They do not give up here.
        scenario.garrison.breaks = 0.0;
        scenario.garrison.hold = 1000.0;
        let mut siege = Siege::new(scenario);
        carry_out(
            &mut siege,
            Plan::Stones(1),
            Crew::GOOD,
            Heeds::NONE,
            |siege| next_shot(siege, &practice, Heeds::NONE),
        );
        let garrison = siege.garrison();
        let nodes = garrison.posts().nodes();
        assert!(
            nodes.iter().any(|node| node.lost),
            "{seed}: nothing came down"
        );
        let mound = siege.scenario().structure.mound.as_ref();
        for person in siege.people().all() {
            let ground = mound.map_or(0.0, |m| m.height_at(person.at.0, person.at.2));
            if person.side == Side::Besiegers || person.at.1 < ground + 1.0 {
                continue;
            }
            // High up: on masonry within a step under the feet, or falling.
            let field = siege.field();
            let carried = field.pieces().any(|(id, piece)| {
                matches!(piece.role, Role::Block | Role::Rubble)
                    && field.pose(id).is_some_and(|pose| {
                        let off = pose.position - person.at;
                        off.0.abs() < 2.2 && off.2.abs() < 2.2 && off.1.abs() < 2.4
                    })
            });
            assert!(carried || person.body.is_some(), "{seed}: {person:?}");
        }
    }
}

#[test]
fn an_engine_goes_down_with_its_tower() {
    let mut siege = castle(4, Difficulty::Hard);
    let thrower = siege.garrison().throwers()[0].clone();
    let blocks = siege.scenario().structure.sections[thrower.section]
        .blocks
        .clone();
    for index in blocks {
        siege.knock_down(siege.blocks()[index]);
    }
    wait(&mut siege, 6);
    let after = &siege.garrison().throwers()[0];
    assert!(after.is_lost());
    let body = siege
        .field()
        .pose(after.body.expect("a wreck"))
        .expect("it lies");
    assert!(body.position.1 < thrower.at.1 - 2.0, "{body:?}");
    let crew = siege.garrison().soldiers().iter();
    let near = crew.filter(|one| one.trade == Trade::Gunner).filter(|one| {
        let person = &siege.people().all()[one.who];
        person.health != Health::Down && person.at.1 > thrower.at.1 - 0.5
    });
    let still = near
        .filter(|one| (siege.people().all()[one.who].at - thrower.at).length() < 3.0)
        .count();
    assert_eq!(still, 0, "somebody stands where the tower was");
}

#[test]
fn a_battered_gate_is_propped_until_the_timber_is_gone() {
    let run = |timber| {
        let mut scenario = Scenario::castle(4, Difficulty::Normal);
        scenario.garrison = GarrisonSpec {
            archers: 0,
            throwers: 0,
            rocks: 0,
            timber,
            ..scenario.garrison
        };
        scenario.gate_toughness = 3.0;
        let mut siege = Siege::new(scenario);
        // Three blows, then the ram stands idle.
        while siege.blows().len() < 4 {
            let commands = Crew::GOOD.work(&siege);
            siege.tick(&commands);
        }
        let struck = siege.gate().expect("a gate").holds();
        wait(&mut siege, 40);
        let gate = siege.gate().expect("a gate");
        (
            struck,
            gate.holds(),
            gate.props(),
            siege.garrison().timber(),
        )
    };
    let (struck, left, props, _) = run(0);
    assert!(
        (struck - left).abs() < 1e-3 && props == 0,
        "{struck} {left}"
    );
    let (struck, mended, props, timber) = run(3);
    assert!(mended > struck + 0.02 && props > 0, "{struck} {mended}");
    assert_eq!(timber + u16::from(props), 3);
}

#[test]
fn a_garrison_gives_up_once_somebody_can_get_in_and_not_before() {
    let mut scenario = Scenario::castle(5, Difficulty::Easy);
    // A few lost would do.
    scenario.garrison.breaks = 0.95;
    let mut siege = Siege::new(scenario);
    let section = siege.tower().expect("a tower").1.stretches()[0].section;
    let blocks = siege.scenario().structure.sections[section].blocks.clone();
    let knock = |siege: &mut Siege, blocks: std::ops::Range<usize>| {
        for index in blocks {
            siege.knock_down(siege.blocks()[index]);
        }
    };
    // The walk goes from under them, but what is left of the wall is still a wall.
    knock(&mut siege, blocks.start + blocks.len() * 3 / 4..blocks.end);
    wait(&mut siege, 12);
    assert!(siege.garrison().spirit(siege.people()) < 0.95);
    assert_eq!(siege.outcome(), Outcome::Playing);
    knock(&mut siege, blocks);
    wait(&mut siege, 12);
    assert_eq!(siege.outcome(), Outcome::Won(WonBy::Surrender));
    let yields = siege.people().all().iter();
    assert!(yields.filter(|p| p.doing == Doing::Yield).count() > 0);
}

#[test]
fn a_siege_is_lost_with_the_last_of_the_crews() {
    let mut scenario = Scenario::castle(4, Difficulty::Hard);
    // Enough for all three to be tried, and no more.
    scenario.company = 16;
    scenario.garrison.archers = 60;
    scenario.garrison.reach = 200.0;
    scenario.garrison.spread = 1.0;
    let mut siege = Siege::new(scenario);
    let came = up(&siege, Side::Besiegers);
    // The ram and the tower go, the trebuchet's crew stands in the open.
    let acts = [1, 2].map(|engine| Command::Act { engine });
    siege.tick(&[acts[0], acts[1]]);
    for _ in 0..240 {
        wait(&mut siege, 1);
        if siege.outcome() != Outcome::Playing {
            break;
        }
    }
    assert_eq!(siege.outcome(), Outcome::Lost);
    // The tower burns under its party: who got out of it still stands, without an engine to work.
    let left = up(&siege, Side::Besiegers);
    assert!(left * 2 < came, "{left} of {came}");
}

#[test]
fn orders_can_be_given_while_time_stands_still() {
    let aim = [turn(0, 4), turn(1, 2)];
    let mut one = castle(4, Difficulty::Normal);
    let mut other = one.clone();
    one.order(&aim);
    one.order(&[Command::Act { engine: 0 }]);
    assert_eq!(one.ticks(), 0);
    one.tick(&[]);
    other.tick(&[aim[0], aim[1], Command::Act { engine: 0 }]);
    assert_eq!(one.state_hash(), other.state_hash());
}
