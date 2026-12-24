//! The ram at the gate: what its blows do, what doors bear, and what a breach and the banner are.

use siege_sim::gunner::{Crew, Plan, carry_out};
use siege_sim::{
    Banner, Barrier, Blow, Command, Difficulty, EngineSpec, EngineState, Outcome, PassageKind,
    Role, Scenario, Siege, WonBy,
};

/// The gate of a castle on level ground whose battlements stay out of the way.
fn at_the_gate(difficulty: Difficulty, strength: f32) -> Siege {
    let mut scenario = Scenario::castle(4, difficulty);
    for engine in &mut scenario.engines {
        if let EngineSpec::Ram(spec) = engine {
            spec.strength = strength;
        }
    }
    Siege::new(scenario)
}

/// Works the ram until `enough` says so.
fn ram(siege: &mut Siege, crew: Crew, enough: impl Fn(&Siege) -> bool) {
    while siege.outcome() == Outcome::Playing && !enough(siege) {
        assert!(siege.ticks() < 40_000, "the ram never gets there");
        let commands = crew.work(siege);
        siege.tick(&commands);
    }
}

fn first_blow(draw: f32, trunk: f32, heave: Option<f32>) -> Blow {
    let mut siege = at_the_gate(Difficulty::Normal, 20.0);
    let crew = Crew {
        ram: [draw, trunk, 0.0],
        heave,
    };
    ram(&mut siege, crew, |siege| !siege.blows().is_empty());
    siege.blows()[0]
}

#[test]
fn a_blow_grows_with_draw_mass_and_a_heave_in_time() {
    let blow = |draw, trunk| first_blow(draw, trunk, None).impulse;
    let draws = [0.4, 0.8, 1.2].map(|draw| blow(draw, 1.6));
    assert!(
        draws.windows(2).all(|pair| pair[1] > pair[0] * 1.3),
        "{draws:?}"
    );
    let trunks = [1.2, 2.0, 2.8].map(|trunk| blow(0.8, trunk));
    assert!(
        trunks.windows(2).all(|pair| pair[1] > pair[0] * 1.2),
        "{trunks:?}"
    );
    // The same push does most right before the strike, and nothing after it.
    let heaved = [0.25, 0.05].map(|at| first_blow(1.0, 1.6, Some(at)).impulse);
    let let_swing = blow(1.0, 1.6);
    assert!(heaved[0] > heaved[1] * 1.05, "{heaved:?}");
    assert!(heaved[1] > let_swing, "{heaved:?} {let_swing}");
}

#[test]
fn doors_give_way_to_a_few_good_blows_and_to_many_more_bad_ones() {
    let opened = |crew| {
        let mut siege = at_the_gate(Difficulty::Normal, 200.0);
        let open = |siege: &Siege| siege.gate().is_some_and(|gate| gate.barrier().is_none());
        ram(&mut siege, crew, |siege| {
            open(siege) || siege.blows().len() >= 60
        });
        (siege.blows().len(), open(&siege))
    };
    let (good, open) = opened(Crew::GOOD);
    assert!(open && (4..=10).contains(&good), "{good} good blows");
    let (bad, _) = opened(Crew {
        ram: [0.6, 1.6, 0.0],
        heave: None,
    });
    assert!(bad >= 3 * good, "{bad} bad blows, {good} good ones");
}

#[test]
fn a_rammed_gate_is_a_breach() {
    let mut siege = at_the_gate(Difficulty::Easy, 30.0);
    carry_out(&mut siege, Plan::Ram, Crew::GOOD, |_| [0.0; 4]);
    assert_eq!(siege.outcome(), Outcome::Won(WonBy::Breach));
    let passages = &siege.scenario().structure.passages;
    let gate = passages
        .iter()
        .position(|passage| passage.kind == PassageKind::Gate)
        .expect("a gate");
    assert!(siege.breaches()[gate].is_open());
    assert!(siege.shots().is_empty(), "no stone was thrown");
}

#[test]
fn a_portcullis_is_met_before_the_doors() {
    let mut siege = at_the_gate(Difficulty::Hard, 60.0);
    let meets = |siege: &Siege| siege.gate().and_then(|gate| gate.barrier()).map(|(b, _)| b);
    assert_eq!(meets(&siege), Some(Barrier::Portcullis));
    ram(&mut siege, Crew::GOOD, |siege| {
        meets(siege) != Some(Barrier::Portcullis)
    });
    assert!(siege.blows().len() >= 4, "{:?}", siege.blows());
}

#[test]
fn stones_do_little_to_doors() {
    // Straight at the gate: every blow of a stone counts for less than a middling one of the ram.
    let mut siege = at_the_gate(Difficulty::Normal, 20.0);
    let practice = siege_sim::gunner::Practice::new();
    for _ in 0..3 {
        while siege.engine().state() != EngineState::Ready {
            siege.tick(&[]);
        }
        let aim = siege_sim::gunner::next_shot(&siege, &practice);
        let mut commands = siege_sim::gunner::turns(&siege, aim);
        commands.push(Command::Act { engine: 0 });
        siege.tick(&commands);
        for _ in 0..500 {
            siege.tick(&[]);
        }
    }
    let ram = first_blow(1.0, 1.6, Some(0.25));
    let stones: Vec<_> = siege.blows().iter().filter(|blow| !blow.rammed).collect();
    assert!(!stones.is_empty(), "no stone met the gate");
    for stone in stones {
        assert!(stone.harm < 0.7 * ram.harm, "{stone:?} {ram:?}");
    }
}

#[test]
fn the_ram_comes_up_strikes_and_goes_back_out_of_reach() {
    let mut siege = at_the_gate(Difficulty::Normal, 20.0);
    let (engine, camp) = siege.ram().map(|(at, ram)| (at, ram.way().1)).expect("one");
    assert_eq!(siege.ram().expect("a ram").1.state(), EngineState::Camped);
    let ready = |siege: &Siege| siege.engines()[engine].state() == EngineState::Ready;
    ram(&mut siege, Crew::GOOD, ready);
    let (_, there) = siege.ram().expect("a ram");
    assert!(there.way().0 < 6.0);
    let tired = there.strength().0;
    assert!(tired < there.strength().1, "the way up costs strength");
    siege.tick(&[Command::Withdraw { engine }]);
    for _ in 0..4000 {
        siege.tick(&[]);
    }
    let (_, back) = siege.ram().expect("a ram");
    assert_eq!(back.state(), EngineState::Camped);
    assert!((back.way().0 - camp).abs() < 0.01);
}

#[test]
fn the_banner_counts_only_once_its_tower_is_down() {
    let mut siege = at_the_gate(Difficulty::Normal, 20.0);
    assert_eq!(siege.banner(), Some(Banner::Flying));
    let standard = siege
        .field()
        .pieces()
        .find(|(_, piece)| piece.role == Role::Standard)
        .map(|(id, _)| id)
        .expect("a standard");
    siege.knock_down(standard);
    for _ in 0..600 {
        siege.tick(&[]);
    }
    assert_eq!(siege.banner(), Some(Banner::Down));
    assert_eq!(siege.outcome(), Outcome::Playing);
    // The tower's upper half goes too.
    let section = siege.scenario().structure.carrier.expect("a tower");
    let blocks = siege.scenario().structure.sections[section].blocks.clone();
    for index in blocks {
        siege.knock_down(siege.blocks()[index]);
    }
    for _ in 0..600 {
        siege.tick(&[]);
    }
    assert_eq!(siege.banner(), Some(Banner::Fallen));
    assert_eq!(siege.outcome(), Outcome::Won(WonBy::Standard));
}
