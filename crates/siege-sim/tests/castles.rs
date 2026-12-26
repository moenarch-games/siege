//! Generated castles: whatever the seed, they stand, differ and can be won.
//! `cargo run --release -p siege-sim --example castles` checks many more seeds.

use std::collections::BTreeSet;

use siege_sim::castle::{Castle, Difficulty, MOST_BLOCKS, MOST_IN_A_SECTION};
use siege_sim::gunner::{Crew, Heeds, Plan, Practice, besiege, carry_out, next_shot};
use siege_sim::{Command, EngineState, GarrisonSpec, Outcome, Part, Role, Scenario, Siege, Vector};

#[test]
fn every_seed_gives_a_whole_castle_and_always_the_same() {
    for seed in 0..200u32 {
        let difficulty = Difficulty::ALL[seed as usize % 3];
        let castle = Castle::generate(seed, difficulty);
        let structure = &castle.structure;
        assert_eq!(castle, Castle::generate(seed, difficulty), "{seed}");
        assert!(structure.blocks.len() <= MOST_BLOCKS, "{seed}");
        assert!(structure.gate.is_some(), "{seed}");
        assert!(structure.standard.is_some(), "{seed}");
        assert!((5..=20).contains(&castle.stones), "{seed}");
        for section in &structure.sections {
            assert!(section.blocks.len() <= MOST_IN_A_SECTION, "{seed}");
        }
        let of = |part| structure.blocks.iter().filter(|b| b.part == part).count();
        assert_eq!(of(Part::Door), 2, "{seed}");
        let grates = of(Part::Portcullis);
        assert!(
            grates <= usize::from(difficulty != Difficulty::Easy),
            "{seed}"
        );
        assert!(structure.carrier.is_some(), "{seed}");
        assert!(of(Part::Merlon) > 10, "{seed}");
        // One place before every side, the gate's first, none named twice.
        let names: BTreeSet<_> = castle.stations.iter().map(|s| s.name).collect();
        assert!(names.len() >= 4, "{seed}");
        assert_eq!(names.len(), castle.stations.len(), "{seed}");
    }
}

#[test]
fn blocks_do_not_start_inside_each_other() {
    for seed in 0..40u32 {
        let difficulty = Difficulty::ALL[seed as usize % 3];
        let overlaps = Castle::generate(seed, difficulty).structure.overlaps(0.002);
        assert!(overlaps.is_empty(), "{seed}: {overlaps:?}");
    }
}

#[test]
fn seeds_differ_in_size_height_and_material() {
    let castles: Vec<_> = (0..60)
        .map(|seed| Castle::generate(seed, Difficulty::Normal))
        .collect();
    let kinds = |of: &dyn Fn(&Castle) -> usize| castles.iter().map(of).collect::<BTreeSet<_>>();
    assert_eq!(kinds(&|c| c.style.walls as usize).len(), 4);
    assert!(kinds(&|c| c.style.towers as usize).len() >= 3);
    assert!(kinds(&|c| c.stations.len()).len() >= 3);
    // Each of what makes one way in harder is at some of them, and not at others.
    let share = |of: &dyn Fn(&Castle) -> bool| castles.iter().filter(|c| of(c)).count();
    for some in [
        share(&|c| c.structure.moat.is_some()),
        share(&|c| c.structure.mound.is_some()),
        share(&|c| c.structure.gate.is_some_and(|g| g.portcullis.is_some())),
    ] {
        assert!((8..=52).contains(&some), "{some} of 60");
    }
    assert!(kinds(&|c| c.structure.blocks.len()).len() > 40);
}

/// Wakes a castle up and waits until it sleeps again: nothing may have moved.
fn stands(seed: u32) {
    let difficulty = Difficulty::ALL[seed as usize % 3];
    let mut siege = Siege::new(Scenario::castle(seed, difficulty));
    let places = |siege: &Siege| -> Vec<(_, Vector)> {
        let field = siege.field();
        field
            .pieces()
            .filter(|(_, piece)| matches!(piece.role, Role::Block | Role::Standard))
            .map(|(id, _)| (id, field.pose(id).expect("listed").position))
            .collect()
    };
    let before = places(&siege);
    siege.wake();
    assert!(siege.field().awake() > 1000, "{seed}: it did not wake");
    let slept = (0..600).any(|_| {
        siege.tick(&[]);
        siege.field().at_rest()
    });
    assert!(slept, "{seed}: {} still awake", siege.field().awake());
    let after = places(&siege);
    assert_eq!(before.len(), after.len(), "{seed}: a block broke");
    for ((id, was), (_, is)) in before.iter().zip(&after) {
        let moved = (*is - *was).length();
        assert!(moved < 0.06, "{seed}: {id:?} moved {moved} m");
    }
}

// Side by side, so that they take the time of one.
macro_rules! castles_left_alone_stand {
    ($($name:ident: $seeds:expr),+ $(,)?) => {$(
        #[test]
        fn $name() {
            $seeds.into_iter().for_each(stands);
        }
    )+};
}
castles_left_alone_stand! {
    castles_1_to_3_left_alone_stand: 1..=3,
    castles_4_to_6_left_alone_stand: 4..=6,
    castles_7_to_9_left_alone_stand: 7..=9,
    castles_10_to_12_left_alone_stand: 10..=12,
    // Merlons that stood end to end on one stretcher used to tip off these.
    castles_with_weak_battlements_stand: [15, 265],
}

#[test]
fn a_castle_falls_to_a_gunner_who_aims_and_not_to_one_who_does_not() {
    let practice = Practice::new();
    let mut siege = Siege::new(Scenario::castle(3, Difficulty::Normal));
    siege.tick(&[Command::Haul { station: 1 }]);
    besiege(&mut siege, |siege| next_shot(siege, &practice, Heeds::ALL));
    assert!(
        matches!(siege.outcome(), Outcome::Won(_)),
        "{:?}",
        siege.outcome()
    );
    let mut siege = Siege::new(Scenario::castle(3, Difficulty::Normal));
    carry_out(&mut siege, Plan::Both, Crew::POOR, Heeds::NONE, |_| {
        [15.0, 12.0, 10.0]
    });
    // Its tower has not been used, so it is not over.
    assert_eq!(siege.outcome(), Outcome::Playing);
}

/// On each difficulty a castle falls to stones and ram together, with what it gives the besiegers.
#[test]
fn castles_of_every_difficulty_can_be_won() {
    let practice = Practice::new();
    std::thread::scope(|scope| {
        for difficulty in Difficulty::ALL {
            let practice = &practice;
            scope.spawn(move || {
                let mut siege = Siege::new(Scenario::castle(101, difficulty));
                carry_out(&mut siege, Plan::Both, Crew::GOOD, Heeds::ALL, |siege| {
                    next_shot(siege, practice, Heeds::ALL)
                });
                assert!(
                    matches!(siege.outcome(), Outcome::Won(_)),
                    "{difficulty:?}: {:?}",
                    siege.outcome()
                );
            });
        }
    });
}

#[test]
fn a_harder_castle_is_larger_and_its_gate_stronger() {
    for seed in 0..60 {
        let [easy, normal, hard] =
            Difficulty::ALL.map(|difficulty| Castle::generate(seed, difficulty));
        assert!(easy.gate_toughness < normal.gate_toughness, "{seed}");
        assert!(normal.gate_toughness < hard.gate_toughness, "{seed}");
    }
    let blocks = |difficulty| -> usize {
        (0..60)
            .map(|seed| Castle::generate(seed, difficulty).structure.blocks.len())
            .sum()
    };
    assert!(blocks(Difficulty::Easy) < blocks(Difficulty::Hard));
}

#[test]
fn stones_break_a_gate_in_too_but_not_with_a_castle_s_budget() {
    let practice = Practice::new();
    let mut siege = Siege::new(Scenario {
        stones: 60,
        garrison: GarrisonSpec::NONE,
        ..Scenario::castle(10, Difficulty::Normal)
    });
    besiege(&mut siege, |siege| next_shot(siege, &practice, Heeds::NONE));
    let gate = siege.scenario().stations[0].passage;
    assert!(siege.breaches()[gate].is_open(), "{:?}", siege.breaches());
    let budget = usize::from(Castle::generate(10, Difficulty::Normal).stones);
    assert!(siege.shots().len() > budget, "{}", siege.shots().len());
}

#[test]
fn the_engine_is_hauled_only_while_it_is_loaded_and_shoots_at_the_castle_from_every_side() {
    let mut siege = Siege::new(Scenario::castle(1, Difficulty::Normal));
    let stations = siege.scenario().stations.clone();
    for (index, station) in stations.iter().enumerate() {
        siege.tick(&[Command::Haul { station: index }]);
        assert_eq!(siege.station(), index);
        assert_eq!(siege.engine().stand().0, station.foot);
        let ahead = siege_sim::math::forward(station.towards);
        let target = siege.scenario().structure.passages[station.passage].centre;
        let off = target - station.foot;
        assert!(off.dot(ahead) > 0.99 * libm::hypotf(off.0, off.2));
    }
    // It has to be set up where it was hauled to.
    siege.tick(&[Command::Act { engine: 0 }]);
    assert_eq!(siege.engine().state(), EngineState::Moving);
    while siege.engine().state() == EngineState::Moving {
        siege.tick(&[]);
    }
    siege.tick(&[Command::Act { engine: 0 }]);
    assert_eq!(siege.engine().state(), EngineState::Throwing);
    siege.tick(&[Command::Haul { station: 0 }]);
    assert_eq!(siege.station(), stations.len() - 1);
    siege.tick(&[Command::Haul { station: 99 }]);
    assert_eq!(siege.station(), stations.len() - 1);
}
