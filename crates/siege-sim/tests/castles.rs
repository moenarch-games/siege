//! Generated castles: whatever the seed, they stand, differ and can be won.
//! `cargo run --release -p siege-sim --example castles` checks many more seeds.

use std::collections::BTreeSet;

use siege_sim::castle::{Castle, MOST_BLOCKS, MOST_IN_A_SECTION};
use siege_sim::gunner::{Practice, besiege, next_shot};
use siege_sim::{Command, EngineState, Outcome, Part, Role, Scenario, Siege, Vector};

#[test]
fn every_seed_gives_a_whole_castle_and_always_the_same() {
    for seed in 0..200 {
        let castle = Castle::generate(seed);
        let structure = &castle.structure;
        assert_eq!(castle, Castle::generate(seed), "{seed}");
        assert!(structure.blocks.len() <= MOST_BLOCKS, "{seed}");
        assert!(structure.gate.is_some(), "{seed}");
        assert!(structure.standard.is_some(), "{seed}");
        assert!((5..=20).contains(&castle.stones), "{seed}");
        for section in &structure.sections {
            assert!(section.blocks.len() <= MOST_IN_A_SECTION, "{seed}");
        }
        let of = |part| structure.blocks.iter().filter(|b| b.part == part).count();
        assert_eq!(of(Part::Door), 2, "{seed}");
        assert!(of(Part::Merlon) > 10, "{seed}");
        // One place before every side, the gate's first, none named twice.
        let names: BTreeSet<_> = castle.stations.iter().map(|s| s.name).collect();
        assert!(names.len() >= 4, "{seed}");
        assert_eq!(names.len(), castle.stations.len(), "{seed}");
    }
}

#[test]
fn blocks_do_not_start_inside_each_other() {
    for seed in 0..40 {
        let overlaps = Castle::generate(seed).structure.overlaps(0.002);
        assert!(overlaps.is_empty(), "{seed}: {overlaps:?}");
    }
}

#[test]
fn seeds_differ_in_size_height_and_material() {
    let castles: Vec<_> = (0..60).map(Castle::generate).collect();
    let kinds = |of: &dyn Fn(&Castle) -> usize| castles.iter().map(of).collect::<BTreeSet<_>>();
    assert_eq!(kinds(&|c| c.style.walls as usize).len(), 4);
    assert!(kinds(&|c| c.style.towers as usize).len() >= 3);
    assert!(kinds(&|c| c.stations.len()).len() >= 3);
    assert!(kinds(&|c| usize::from(c.stones)).len() >= 5);
    assert!(kinds(&|c| c.structure.blocks.len()).len() > 40);
}

/// Wakes a castle up and waits until it sleeps again: nothing may have moved.
fn stands(seed: u32) {
    let mut siege = Siege::new(Scenario::castle(seed));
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
    let mut siege = Siege::new(Scenario::castle(3));
    siege.tick(&[Command::Haul { station: 1 }]);
    besiege(&mut siege, |siege| next_shot(siege, &practice));
    assert!(
        matches!(siege.outcome(), Outcome::Won(_)),
        "{:?}",
        siege.outcome()
    );
    let mut siege = Siege::new(Scenario::castle(3));
    besiege(&mut siege, |_| [15.0, 12.0, 6.0, 10.0]);
    assert_eq!(siege.outcome(), Outcome::Lost);
}

#[test]
fn the_gate_can_be_broken_in() {
    let practice = Practice::new();
    let mut siege = Siege::new(Scenario {
        stones: 20,
        ..Scenario::castle(10)
    });
    besiege(&mut siege, |siege| next_shot(siege, &practice));
    let gate = siege.scenario().stations[0].passage;
    assert!(siege.breaches()[gate].is_open(), "{:?}", siege.breaches());
}

#[test]
fn the_engine_is_hauled_only_while_it_is_loaded_and_shoots_at_the_castle_from_every_side() {
    let mut siege = Siege::new(Scenario::castle(1));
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
    siege.tick(&[Command::Loose]);
    assert_eq!(siege.engine().state(), EngineState::Throwing);
    siege.tick(&[Command::Haul { station: 0 }]);
    assert_eq!(siege.station(), stations.len() - 1);
    siege.tick(&[Command::Haul { station: 99 }]);
    assert_eq!(siege.station(), stations.len() - 1);
}
