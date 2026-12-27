//! The siege tower: how it stands and falls, where its bridge comes down, and who goes over it.

use siege_sim::field::TOWER;
use siege_sim::gunner::Approach;
use siege_sim::{
    Castle, Command, Difficulty, EngineState, GarrisonSpec, Health, Lands, Loss, Outcome, Prospect,
    Scenario, Side, Siege, Stance, WonBy,
};

/// A castle with level, dry ground before a wall.
const LEVEL: u32 = 308;

/// Up the southern stretch of a castle, over its battlements.
const WELL: Approach = Approach {
    stretch: 0,
    bridge: 6.0,
    party: 8.0,
    hides: 1.0,
};

fn castle(seed: u32, difficulty: Difficulty, held: bool) -> Siege {
    let mut scenario = Scenario::castle(seed, difficulty);
    if !held {
        scenario.garrison = GarrisonSpec::NONE;
    }
    Siege::new(scenario)
}

/// Sets the tower up and sends it; what was foretold of it.
fn send(siege: &mut Siege, way: Approach) -> Prospect {
    let commands = way.commands(siege);
    siege.order(&commands);
    let foretold = siege.prospect().expect("the castle has a stretch for it");
    let (engine, _) = siege.tower().expect("the castle has a stretch for it");
    siege.tick(&[Command::Act { engine }]);
    foretold
}

/// Plays on for so many seconds or until `done`, letting the bridge down when the tower is there.
fn play(siege: &mut Siege, seconds: u64, done: impl Fn(&Siege) -> bool) {
    let until = siege.ticks() + seconds * 60;
    while siege.ticks() < until && siege.outcome() == Outcome::Playing && !done(siege) {
        let (engine, tower) = siege.tower().expect("it had one");
        let ready = tower.state() == EngineState::Ready;
        let act = ready.then_some(Command::Act { engine });
        siege.tick(act.as_slice());
    }
}

fn state(siege: &Siege) -> EngineState {
    siege.tower().expect("it has one").1.state()
}

fn loss(siege: &Siege) -> Option<Loss> {
    siege.tower().expect("it has one").1.loss()
}

fn best(siege: &Siege) -> Approach {
    let heeds = siege_sim::gunner::Heeds::ALL;
    siege_sim::gunner::approach(siege, heeds).expect("a way for it")
}

#[test]
fn a_tower_comes_up_to_a_wall_without_waking_it_and_its_party_takes_the_castle() {
    let mut siege = castle(LEVEL, Difficulty::Easy, false);
    let way = best(&siege);
    let foretold = send(&mut siege, way);
    assert_eq!(foretold.lands, Lands::Well);
    for _ in 0..60 * 100 {
        if state(&siege) == EngineState::Ready {
            break;
        }
        siege.tick(&[]);
        assert_eq!(siege.field().awake(), 0, "it pushes against nothing yet");
    }
    assert_eq!(state(&siege), EngineState::Ready);
    play(&mut siege, 60, |_| false);
    assert_eq!(siege.storm().lands(), Some(Lands::Well));
    assert_eq!(siege.outcome(), Outcome::Won(WonBy::Wall));
    assert!(siege.storm().on_the_wall(siege.people()) >= 3);
}

#[test]
fn a_bridge_lies_as_it_was_foretold() {
    std::thread::scope(|scope| {
        for bridge in [3.6, 8.4] {
            scope.spawn(move || {
                let mut siege = castle(LEVEL, Difficulty::Easy, false);
                let way = Approach {
                    bridge,
                    ..best(&siege)
                };
                let foretold = send(&mut siege, way);
                assert_ne!(foretold.lands, Lands::Well, "{bridge}");
                play(&mut siege, 120, |siege| siege.storm().lands().is_some());
                let lands = siege.storm().lands();
                assert_eq!(lands, Some(foretold.lands), "{bridge}");
                play(&mut siege, 10, |_| false);
                let over = siege.storm().on_the_wall(siege.people());
                assert_eq!(over, 0, "nobody gets over a bridge that lies so");
            });
        }
    });
}

/// High, full of people and hung with hides, up a steep hill.
#[test]
fn a_top_heavy_tower_falls_over_where_it_was_foretold() {
    let way = Approach {
        stretch: 0,
        bridge: 8.4,
        party: 12.0,
        hides: 3.0,
    };
    let steep = |seed: &u32| {
        let mound = Castle::generate(*seed, Difficulty::Hard).structure.mound;
        mound.is_some_and(|mound| mound.height > 2.5)
    };
    let mut sieges = (1..100)
        .filter(steep)
        .map(|seed| castle(seed, Difficulty::Hard, false));
    let tips = |siege: &mut Siege| {
        let commands = way.commands(siege);
        siege.order(&commands);
        let foretold = siege.prospect();
        foretold.is_some_and(|foretold| foretold.footing == Stance::Tips)
    };
    let mut siege = loop {
        let mut siege = sieges.next().expect("a hill that steep");
        if tips(&mut siege) {
            break siege;
        }
    };
    let foretold = send(&mut siege, way);
    assert_eq!(foretold.footing, Stance::Tips);
    play(&mut siege, 120, |siege| loss(siege).is_some());
    assert_eq!(loss(&siege), Some(Loss::Toppled));
    play(&mut siege, 15, |_| false);
    assert!(siege.field().pose(TOWER).is_none(), "it is in pieces");
    let (engine, _) = siege.tower().expect("it had one");
    assert!(siege.is_out(engine));
}

#[test]
fn hides_keep_the_fire_off() {
    let burnt = |hides| {
        let mut siege = castle(101, Difficulty::Hard, true);
        let way = Approach {
            hides,
            ..best(&siege)
        };
        send(&mut siege, way);
        play(&mut siege, 75, |siege| loss(siege).is_some());
        siege.tower().expect("it had one").1.fire()
    };
    let (bare, covered) = std::thread::scope(|scope| {
        let bare = scope.spawn(|| burnt(0.0));
        (bare.join(), burnt(3.0))
    });
    let bare = bare.expect("no panic");
    assert!(bare > covered + 0.2, "{bare} without, {covered} with");
}

/// What the player has chosen but not done shows nowhere, so nobody on the walls acts on it.
#[test]
fn a_garrison_does_not_know_what_is_only_chosen() {
    let after = |way: Option<Approach>| {
        let mut siege = castle(101, Difficulty::Normal, true);
        if let Some(way) = way {
            let commands = way.commands(&siege);
            siege.order(&commands);
        }
        for _ in 0..60 * 20 {
            siege.tick(&[]);
        }
        let people = siege.people().all().iter();
        people
            .filter(|person| person.side == Side::Garrison)
            .map(|person| (person.at, person.doing))
            .collect::<Vec<_>>()
    };
    let last = Approach { stretch: 1, ..WELL };
    assert_eq!(after(None), after(Some(last)));
}

#[test]
fn defenders_gather_where_a_tower_is_bound_for() {
    let mut siege = castle(101, Difficulty::Normal, true);
    let way = best(&siege);
    let there = |siege: &Siege| {
        let (_, tower) = siege.tower().expect("it has one");
        let to = tower.stretch().route.to.origin;
        let guards = siege.garrison().soldiers().iter();
        guards
            .map(|soldier| &siege.people().all()[soldier.who])
            .filter(|p| p.trade == siege_sim::Trade::Guard && p.health != Health::Down)
            .filter(|p| libm::hypotf(p.at.0 - to.0, p.at.2 - to.2) < 8.0 && p.at.1 > to.1 + 2.0)
            .count()
    };
    send(&mut siege, way);
    play(&mut siege, 5, |_| false);
    let before = there(&siege);
    play(&mut siege, 100, |siege| state(siege) == EngineState::Ready);
    assert!(there(&siege) > before, "{before}, then {}", there(&siege));
}

/// Whoever is on a wall when it comes down goes with it, whoever's they are.
#[test]
fn a_party_falls_with_the_wall_under_it() {
    let mut siege = castle(LEVEL, Difficulty::Easy, false);
    let way = best(&siege);
    send(&mut siege, way);
    play(&mut siege, 120, |siege| {
        siege.storm().on_the_wall(siege.people()) >= 2
    });
    assert!(siege.storm().on_the_wall(siege.people()) >= 2);
    let section = siege.tower().expect("it has one").1.stretch().section;
    let blocks = siege.scenario().structure.sections[section].blocks.clone();
    for index in blocks {
        siege.knock_down(siege.blocks()[index]);
    }
    for _ in 0..180 {
        siege.tick(&[]);
    }
    assert_eq!(siege.storm().on_the_wall(siege.people()), 0);
}

#[test]
fn the_same_commands_give_the_same_storm() {
    let hash = || {
        let mut siege = castle(104, Difficulty::Easy, true);
        let way = best(&siege);
        send(&mut siege, way);
        play(&mut siege, 70, |_| false);
        siege.state_hash()
    };
    let (one, other) = std::thread::scope(|scope| {
        let one = scope.spawn(hash);
        (hash(), one.join().expect("no panic"))
    });
    assert_eq!(one, other);
}
