//! A campaign: the same seed is the same march, and what a siege costs and leaves goes on to the
//! next. `cargo run --release -p siege-sim --example campaign` has the gunner play whole ones.

use siege_sim::campaign::{Company, FEWEST, Gives, LEGS, MOST_PEOPLE, MOST_STONES, Report, Stage};
use siege_sim::{Campaign, Castle, Command, Difficulty, Ease, EngineState, Outcome, Siege, WayIn};

/// Taken in the morning with whole walls, nobody lost.
const CLEAN: Report = Report {
    castle: 0,
    taken: true,
    raised: false,
    fell: 0,
    stones: 4,
    early: true,
    broken: false,
};

/// Marches on to one of the castles ahead and has the siege of it go so.
fn on(campaign: &mut Campaign, report: Report) {
    campaign.choose(report.castle).expect("it is ahead");
    campaign.conclude(report).expect("it is besieged");
}

/// A march before a choice between two castles, of which the one numbered so gives what is asked for.
fn before(asked: fn(Gives) -> bool) -> (Campaign, usize) {
    (0..60)
        .find_map(|seed| {
            let mut campaign = Campaign::new(seed, Difficulty::Normal);
            on(&mut campaign, CLEAN);
            let ahead = campaign.ahead().iter();
            let castle = ahead.enumerate().find(|(_, h)| h.gives.is_some_and(asked));
            let castle = castle.map(|(index, _)| index)?;
            Some((campaign, castle))
        })
        .expect("a third of the castles give each")
}

#[test]
fn a_seed_is_the_same_march_with_a_choice_at_every_castle_between() {
    for seed in 0..12u32 {
        let difficulty = Difficulty::ALL[seed as usize % 3];
        let mut campaign = Campaign::new(seed, difficulty);
        assert_eq!(campaign, Campaign::new(seed, difficulty));
        let mut reports = Vec::new();
        for leg in 0..LEGS {
            let ahead = campaign.ahead();
            let last = leg + 1 == LEGS;
            assert_eq!(ahead.len(), if leg == 0 || last { 1 } else { 2 }, "{seed}");
            if let [one, other] = ahead {
                let weak = |seed| Castle::generate(seed, difficulty).strong;
                assert_ne!(
                    weak(one.seed),
                    weak(other.seed),
                    "{seed}: no choice of plans"
                );
                assert_ne!(one.gives, other.gives, "{seed}: no choice of gains");
            }
            if last {
                assert_eq!(ahead[0].seed, campaign.seat().seed, "{seed}");
                assert_eq!(ahead[0].gives, None, "{seed}");
            }
            let report = Report {
                castle: ahead.len() - 1,
                fell: 3,
                ..CLEAN
            };
            on(&mut campaign, report);
            reports.push(report);
            let again = Campaign::after(seed, difficulty, &reports);
            assert_eq!(again.as_ref(), Some(&campaign), "{seed}");
        }
        assert_eq!(campaign.stage(), Stage::Won);
    }
}

#[test]
fn how_a_castle_is_taken_decides_who_lives_and_what_it_leaves() {
    let (march, castle) = before(|gives| matches!(gives, Gives::Stones(_)));
    let had = march.company();
    let after = |report: Report| {
        let mut march = march.clone();
        on(&mut march, report);
        (march.company(), march.past().last().unwrap().clone())
    };
    let whole = Report {
        castle,
        fell: 9,
        stones: 1,
        ..CLEAN
    };
    let (company, account) = after(whole);
    assert_eq!((company.fit, company.hurt), (had.fit - 9, [6, 0]));
    assert_eq!(account.found, 6);
    let (late, _) = after(Report {
        early: false,
        ..whole
    });
    assert_eq!(late.hurt, [3, 0], "fewer are found in the dusk");
    let (broken, rubble) = after(Report {
        broken: true,
        ..whole
    });
    assert_eq!(broken.hurt, [0, 6], "no roof to mend under");
    assert!(rubble.cut > account.cut, "but more stones");
    let left = Report {
        taken: false,
        ..whole
    };
    let raised = Report {
        raised: true,
        ..left
    };
    let (soon, _) = after(raised);
    assert_eq!(soon.hurt, [6, 0]);
    assert!(
        (2..had.stones).contains(&soon.stones),
        "stones from the fields"
    );
    let (late, _) = after(Report {
        early: false,
        ..raised
    });
    assert_eq!(late.hurt, [3, 0]);
    let (beaten, _) = after(left);
    assert_eq!((beaten.hurt, beaten.stones), ([0, 0], soon.stones));
}

#[test]
fn the_hurt_come_back_and_an_abbey_heals_at_once() {
    let (mut march, castle) = before(|gives| gives == Gives::Abbey);
    let fell = |castle, broken| Report {
        castle,
        fell: 6,
        broken,
        ..CLEAN
    };
    let had = march.company().fit;
    let mut nursed = march.clone();
    on(&mut nursed, fell(castle, false));
    let Company { fit, hurt, .. } = nursed.company();
    assert_eq!((fit, hurt), (had, [0, 0]));
    // Without it: two castles for those hurt before broken walls.
    let Some(other) = (0..2).find(|&index| index != castle) else {
        unreachable!()
    };
    on(&mut march, fell(other, true));
    assert_eq!(march.company().hurt, [0, 4]);
    let dull = |march: &Campaign| {
        let ahead = march.ahead().iter();
        let mut plain = ahead
            .enumerate()
            .filter(|(_, h)| h.gives != Some(Gives::Abbey));
        plain.next().unwrap().0
    };
    let castle = dull(&march);
    on(&mut march, Report { castle, ..CLEAN });
    assert_eq!(march.company().hurt, [4, 0]);
    let castle = dull(&march);
    on(&mut march, Report { castle, ..CLEAN });
    assert_eq!(march.company().hurt, [0, 0]);
    assert_eq!(march.past().last().unwrap().back, 4);
    assert!(march.company().fit <= MOST_PEOPLE && march.company().stones <= MOST_STONES);
}

#[test]
fn the_seat_can_be_taken_by_a_company_that_lost_little() {
    for seed in 0..24u32 {
        let march = Campaign::new(seed, Difficulty::ALL[seed as usize % 3]);
        let seat = &march.seat().scout;
        let whole = seat.with(10, 22);
        assert_ne!(whole.ease(), Some(Ease::Hard), "{seed}: {seat:?}");
        // What it asks for is what makes it fair, and no less is enough.
        for way in WayIn::ALL {
            let Some(asks) = seat.asks(way) else {
                continue;
            };
            let takes = |people, stones| seat.with(stones, people).takes(way).unwrap();
            let fair = takes(asks.people, asks.stones);
            assert!(fair <= 0.95, "{seed}, {way:?}: {asks:?} make it {fair}");
            assert!(
                takes(asks.people - 1, asks.stones) > 0.95,
                "{seed}, {way:?}"
            );
            assert!(
                takes(asks.people, asks.stones - 1) > 0.95,
                "{seed}, {way:?}"
            );
        }
    }
}

#[test]
fn the_map_tells_what_a_castle_means_for_the_seat() {
    for seed in 0..9u32 {
        let mut march = Campaign::new(seed, Difficulty::ALL[seed as usize % 3]);
        for leg in 1..LEGS {
            let castle = march.ahead().len() - 1;
            let halt = &march.ahead()[castle];
            let then = halt.then.expect("a castle on the way");
            let costs = halt.scout.costs(then.way);
            // Taken for just what it usually costs.
            let report = Report {
                castle,
                fell: costs.people,
                stones: march.company().stones.saturating_sub(costs.stones),
                early: !costs.late,
                broken: then.way == WayIn::Wall,
                ..CLEAN
            };
            on(&mut march, report);
            assert_eq!(march.people_for_the_seat(), then.people, "{seed}, {leg}");
            assert_eq!(march.company().stones, then.stones, "{seed}, {leg}");
            assert_eq!(march.seat().scout, then.seat, "{seed}, {leg}");
        }
        assert_eq!(march.ahead()[0].then, None);
    }
}

#[test]
fn castles_left_behind_stand_at_the_seat() {
    let to_the_seat = |taken| {
        let mut march = Campaign::new(3, Difficulty::Normal);
        for _ in 1..LEGS {
            on(
                &mut march,
                Report {
                    taken,
                    raised: !taken,
                    ..CLEAN
                },
            );
        }
        march
    };
    let (clean, skipped) = (to_the_seat(true), to_the_seat(false));
    let garrison = |march: &Campaign| march.scenario(0).unwrap().garrison;
    let own = Castle::generate(clean.seat().seed, Difficulty::Normal).garrison;
    assert!(garrison(&clean).archers > own.archers);
    assert!(garrison(&skipped).archers >= garrison(&clean).archers + 4);
    assert!(garrison(&skipped).guards >= garrison(&clean).guards + 4);
    assert_eq!(skipped.left_behind(), 4);
    let siege = Siege::new(skipped.scenario(0).unwrap());
    assert_eq!(
        skipped.seat().scout,
        *siege.scout(),
        "the map tells of them"
    );
    // Who takes nothing gains nothing.
    assert_eq!(skipped.company().fit, 20);
    assert!(clean.company().stones > skipped.company().stones);
}

#[test]
fn the_company_can_be_lost_before_the_end() {
    let mut march = Campaign::new(5, Difficulty::Hard);
    let beaten = Report {
        taken: false,
        fell: march.company().fit - FEWEST + 1,
        ..CLEAN
    };
    on(&mut march, beaten);
    assert_eq!(march.stage(), Stage::Lost);
    assert!(march.ahead().is_empty() && march.choose(0).is_none());
}

#[test]
fn a_march_that_cannot_have_been_is_refused() {
    let after = |report| Campaign::after(1, Difficulty::Easy, &[report]);
    assert!(after(CLEAN).is_some());
    assert!(after(Report { castle: 1, ..CLEAN }).is_none());
    assert!(after(Report { fell: 25, ..CLEAN }).is_none());
    assert!(after(Report { stones: 9, ..CLEAN }).is_none());
}

#[test]
fn a_siege_of_the_march_is_played_with_what_the_company_has() {
    let mut march = Campaign::new(9, Difficulty::Easy);
    on(
        &mut march,
        Report {
            taken: false,
            fell: 10,
            stones: 0,
            ..CLEAN
        },
    );
    let mut siege = Siege::new(march.scenario(1).unwrap());
    assert_eq!(siege.besiegers().strength(siege.people()), (14, 14));
    assert_eq!(siege.stones(), 3);
    let ahead = &march.ahead()[1];
    assert_eq!(Some(ahead.seed), siege.scenario().seed);
    assert_eq!(
        ahead.scout,
        *siege.scout(),
        "the map tells what the siege will"
    );
    // Raised at once it is neither lost nor taken; a stone is thrown.
    siege.tick(&[Command::Act { engine: 0 }]);
    for _ in 0..240 {
        siege.tick(&[]);
    }
    assert_ne!(siege.engine().state(), EngineState::Ready);
    let report = Report::of(1, &siege);
    assert_eq!(siege.outcome(), Outcome::Playing);
    assert!(report.raised && !report.taken && report.early && report.stones == 2);
}
