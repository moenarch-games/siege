//! A campaign: the same seed is the same march, and what a siege costs and leaves goes on to the
//! next. `cargo run --release -p siege-sim --example campaign` has the gunner play whole ones.

use siege_sim::campaign::{
    Build, Company, FEWEST, Gives, Halt, LEGS, MOST_PEOPLE, MOST_STONES, Report, Stage,
};
use siege_sim::{
    Asks, Campaign, Castle, Command, Crew, Difficulty, Ease, EngineState, Means, Outcome, Siege,
    Skill, Skills, WayIn,
};

/// Taken in the morning with whole walls, nobody lost.
const CLEAN: Report = Report {
    castle: 0,
    taken: true,
    raised: false,
    fell: 0,
    stones: 4,
    early: true,
    broken: false,
    through: None,
    learned: 0,
    fell_of: [0; 3],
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
                let differ = match campaign.asked() {
                    None => weak(one.seed) != weak(other.seed),
                    Some(_) => one.suits != other.suits,
                };
                assert!(differ, "{seed}: no choice of plans");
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

/// What brings one nearer to the seat is not what gives most.
#[test]
fn the_castle_that_suits_the_crew_the_seat_asks_for_gives_less() {
    let mut chosen = 0;
    for seed in 0..12 {
        let mut march = Campaign::new(seed, Difficulty::Normal);
        let asked = march.asked().unwrap();
        // The first one is for another crew: whoever only goes on from there trains the wrong one.
        let first = &march.ahead()[0].scout;
        assert_ne!(first.easiest(), Some(asked), "{seed}: {first:?}");
        on(&mut march, CLEAN);
        let [one, other] = march.ahead() else {
            panic!("a choice")
        };
        let (suits, not) = if one.suits == Some(true) {
            (one, other)
        } else {
            (other, one)
        };
        assert_eq!((suits.suits, not.suits), (Some(true), Some(false)));
        let takes = |halt: &Halt| halt.scout.takes(asked).unwrap();
        assert!(takes(not) > 1.1, "{seed}: the crew has work here: {not:?}");
        assert_ne!(not.scout.easiest(), Some(asked), "{seed}: {not:?}");
        let (Some(Gives::People(less) | Gives::Stones(less)), more) = (suits.gives, not.gives)
        else {
            continue;
        };
        assert_eq!(less, 3, "{seed}");
        if let Some(Gives::People(more) | Gives::Stones(more)) = more {
            assert_eq!(more, 6, "{seed}");
            chosen += 1;
        }
    }
    assert!(chosen > 0);
}

/// The two castles of a choice: the one with work for the crew the seat asks for, and the other.
fn work_and_other(march: &Campaign) -> (&Halt, &Halt) {
    let [one, other] = march.ahead() else {
        panic!("a choice")
    };
    if one.suits == Some(true) {
        (one, other)
    } else {
        (other, one)
    }
}

/// The way in that takes the least of the means, which marches are drawn by. Another may be likelier to fall.
fn lightest(halt: &Halt) -> Option<WayIn> {
    let takes = |way: &WayIn| halt.scout.takes(*way).unwrap_or(f32::INFINITY);
    let ways = WayIn::ALL.into_iter();
    ways.min_by(|a, b| takes(a).total_cmp(&takes(b)))
}

/// The castles before each of the three choices of a march whose company knows what the first castle taught it.
fn choices(seed: u32) -> (WayIn, Vec<Campaign>) {
    let mut march = Campaign::new(seed, Difficulty::ALL[1 + seed as usize % 2]);
    let taught = Report {
        through: lightest(&march.ahead()[0]),
        learned: 8,
        ..CLEAN
    };
    on(&mut march, taught);
    let mut before = Vec::new();
    while !march.is_at_the_seat() {
        before.push(march.clone());
        on(&mut march, CLEAN);
    }
    (march.asked().unwrap(), before)
}

/// Whether a company of so many whose crew for this way in has this skill has what it takes, by the measure marches are
/// drawn by.
fn has_enough(halt: &Halt, way: WayIn, (people, stones): (u16, u16), skill: Skill) -> bool {
    let mut skills = Skills::default();
    skills[way as usize] = skill;
    let means = Means {
        people,
        stones,
        skills,
    };
    halt.scout.with(means).takes(way).unwrap() <= 0.95
}

/// Of the first ninety castles drawn for one choice of this march none has walls that are too much for a green crew: it is
/// looked for further on, and is still no work for the crew.
#[test]
fn a_castle_without_work_is_found_for_every_choice() {
    let mut march = Campaign::new(6963, Difficulty::Normal);
    on(&mut march, CLEAN);
    while !march.is_at_the_seat() {
        let (_, other) = work_and_other(&march);
        let most = (MOST_PEOPLE, MOST_STONES);
        let enough = has_enough(other, WayIn::Wall, most, Skill::Green);
        assert!(!enough, "{other:?}");
        on(&mut march, CLEAN);
    }
}

/// By what castles take, neither the easier nor the harder one is always the right one; and where the seat asks for the ram, a
/// low wall beside the gate looks easier: so no habit trains its crew.
#[test]
fn looks_do_not_tell_which_castle_is_the_right_one() {
    // By the crew asked for: how often the castle with work looks easier and harder, where it is not held.
    let mut looks = [[0; 2]; 2];
    let (mut gates, mut astray) = (0, 0);
    for seed in 0..24 {
        let (asked, choices) = choices(seed);
        for march in &choices {
            let (work, other) = work_and_other(march);
            if matches!(work.build, Build::Watched(_) | Build::Cramped) {
                continue;
            }
            looks[asked as usize][usize::from(work.scout.least() > other.scout.least())] += 1;
            if asked == WayIn::Gate {
                gates += 1;
                astray += u32::from(lightest(work) == Some(WayIn::Wall));
            }
        }
    }
    let [[easy, hard], rams] = looks;
    // A lighter gate is as well the easier castle as the harder one.
    assert!(rams.into_iter().all(|times| 4 * times >= gates), "{rams:?}");
    // The easier castle hardly ever teaches the trebuchet's, or who only takes what is easy would learn it, too.
    assert!(hard >= 5 * easy, "{easy} easier, {hard} harder");
    assert!(2 * astray >= gates, "{astray} of {gates}");
}

/// Always to go where the seat's crew has work is a habit, too, and never to go there: before some of the choices that
/// castle is held like the seat, which beats who comes too soon. For the trebuchet it is one of the first two; for the
/// ram, whose crew needs only one lesson, they take turns with those that teach, so that nobody goes long without one.
#[test]
fn sometimes_the_work_is_too_much_for_who_comes_too_soon() {
    let (mut fair, mut hard, mut first) = ([0; 2], [0; 2], [0; 2]);
    for seed in 0..24 {
        let (asked, choices) = choices(seed);
        let held: Vec<_> = choices
            .iter()
            .map(work_and_other)
            .enumerate()
            .filter(|(_, (work, _))| {
                !has_enough(work, asked, (20, 10), Skill::Green)
                    && !has_enough(work, asked, (24, 12), Skill::Green)
            })
            .collect();
        let legs: Vec<_> = held.iter().map(|&(leg, _)| leg).collect();
        let turns: &[&[usize]] = match asked {
            WayIn::Gate => &[&[0, 2], &[1]],
            _ => &[&[0], &[1]],
        };
        assert!(turns.contains(&&legs[..]), "{seed}, {asked:?}: {legs:?}");
        if asked == WayIn::Gate {
            first[legs[0]] += 1;
        }
        for (_, (work, other)) in held {
            // Every other way takes more than there is, and the other castle can be had.
            for way in WayIn::ALL.into_iter().filter(|&way| way != asked) {
                let takes = work.scout.takes(way).unwrap();
                assert!(takes > 0.95, "{seed}, {way:?}: {takes}");
            }
            assert!(other.scout.ease().unwrap().is_good(), "{seed}: {other:?}");
            if has_enough(work, asked, (24, 12), Skill::Seasoned) {
                fair[asked as usize] += 1;
            } else {
                hard[asked as usize] += 1;
            }
        }
    }
    assert!(first.into_iter().all(|times| times >= 3), "{first:?}");
    assert!(fair[0] >= 2 && hard[0] >= 2, "{fair:?} fair, {hard:?} hard");
    assert!(fair[1] > hard[1], "{fair:?} fair, {hard:?} hard");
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
    assert_eq!((account.found, account.cut), (6, 8));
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
    assert_eq!(rubble.cut, 6, "and fewer whole stones");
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
fn the_seat_falls_to_the_crew_it_asks_for_and_to_no_other() {
    let mut asked = [0; 3];
    for seed in 0..24u32 {
        let march = Campaign::new(seed, Difficulty::ALL[seed as usize % 3]);
        let seat = &march.seat().scout;
        // A company that has lost little, with one crew of this skill.
        let looks = |way: WayIn, skill: Skill| {
            let mut skills = Skills::default();
            skills[way as usize] = skill;
            let whole = Means {
                people: 22,
                stones: 11,
                skills,
            };
            seat.with(whole).takes(way).unwrap_or(9.0)
        };
        match march.asked() {
            None => assert_eq!(march.difficulty(), Difficulty::Easy),
            Some(asks) => {
                asked[asks as usize] += 1;
                assert!(seat.ease() >= Some(Ease::Hard), "{seed}: on the first day");
                // At a wall it is a veteran crew that brings it off; a seasoned one is a few stones short.
                assert!(looks(asks, Skill::Veteran) <= 0.95, "{seed}: {seat:?}");
                let short = if asks == WayIn::Wall { 1.2 } else { 1.0 };
                let seasoned = looks(asks, Skill::Seasoned);
                assert!(seasoned <= 0.95 * short, "{seed}: {seasoned}, {seat:?}");
                for way in WayIn::ALL.into_iter().filter(|&way| way != asks) {
                    let takes = looks(way, Skill::Veteran);
                    assert!(takes > 1.0, "{seed}, {way:?} beside {asks:?}: {takes}");
                }
            }
        }
        // What it asks for is what makes it fair, and no less is enough.
        for way in WayIn::ALL {
            let Some(asks) = seat.asks(way, Skill::Green) else {
                continue;
            };
            let is_fair = |people, stones| {
                let means = Means {
                    people,
                    stones,
                    ..Means::default()
                };
                seat.with(means).ease_of(way).unwrap().is_good()
            };
            let Asks { people, stones } = asks;
            assert!(is_fair(people, stones), "{seed}, {way:?}: {asks:?}");
            assert!(!is_fair(people - 1, stones), "{seed}, {way:?}: {asks:?}");
            // A gate and a tower's way ask for people alone.
            assert_eq!(stones > 0, way == WayIn::Wall, "{seed}: {asks:?}");
            assert!(
                stones == 0 || !is_fair(people, stones - 1),
                "{seed}, {way:?}: {asks:?}"
            );
        }
    }
    assert!(asked[0] > 0 && asked[1] > 0, "{asked:?}");
}

#[test]
fn the_map_tells_what_a_castle_means_for_the_seat() {
    let mut to_the_end = 0;
    for seed in 0..9u32 {
        let mut march = Campaign::new(seed, Difficulty::ALL[seed as usize % 3]);
        for leg in 1..LEGS {
            let castle = march.ahead().len() - 1;
            let halt = &march.ahead()[castle];
            let then = halt.then.expect("a castle on the way");
            let costs = halt.scout.costs(then.way);
            let Company { fit, crews, .. } = march.company();
            // Taken for just what it usually costs, and those who fall are of the band that did it.
            let engine = then.way as usize;
            let band = [6, 8, 16][engine].min(fit);
            let fell = costs.people.min(fit);
            let mut fell_of = [0; 3];
            fell_of[engine] = (fell * crews[engine].fit).div_ceil(band.max(1));
            let report = Report {
                castle,
                fell,
                stones: march.company().stones.saturating_sub(costs.stones),
                early: !costs.late,
                broken: then.way == WayIn::Wall,
                through: Some(then.way),
                learned: band.min(fit - fell),
                fell_of,
                ..CLEAN
            };
            on(&mut march, report);
            assert_eq!(march.for_the_seat(), then.means, "{seed}, {leg}");
            if march.stage() == Stage::Lost {
                // So few are left that nobody goes on.
                break;
            }
            assert_eq!(march.seat().scout, then.seat, "{seed}, {leg}");
        }
        if march.stage() == Stage::Marching {
            assert_eq!(march.ahead()[0].then, None);
            to_the_end += 1;
        }
    }
    assert!(to_the_end >= 6, "{to_the_end} of 9");
}

#[test]
fn a_crew_learns_by_taking_a_castle_and_what_it_knows_goes_with_its_people() {
    let mut march = Campaign::new(3, Difficulty::Normal);
    let gate = Report {
        through: Some(WayIn::Gate),
        learned: 7,
        ..CLEAN
    };
    let ram = |march: &Campaign| march.company().skills()[WayIn::Gate as usize];
    assert_eq!(ram(&march), Skill::Green);
    on(&mut march, gate);
    assert_eq!(ram(&march), Skill::Seasoned);
    let scenario = march.scenario(0).unwrap();
    assert_eq!(scenario.skills, march.company().skills());
    assert_eq!(scenario.crews, [0, 7, 0]);
    // Two steps, no more.
    let mut twice = march.clone();
    on(&mut twice, gate);
    assert_eq!(ram(&twice), Skill::Veteran);
    on(&mut twice, gate);
    assert_eq!(ram(&twice), Skill::Veteran);
    // Four of the seven fall: three cannot show the others, until those who live are back.
    let some_fell = Report {
        fell: 4,
        fell_of: [0, 4, 0],
        ..CLEAN
    };
    let mut hurt = march.clone();
    on(&mut hurt, some_fell);
    assert_eq!(hurt.company().crews[1].fit, 3);
    assert_eq!(ram(&hurt), Skill::Green);
    on(&mut hurt, CLEAN);
    assert_eq!(ram(&hurt), Skill::Seasoned);
    // Beaten, nobody comes back, and it is forgotten.
    let beaten = Report {
        taken: false,
        ..some_fell
    };
    on(&mut march, beaten);
    assert_eq!(march.company().crews[1], Crew::default());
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
    let way = clean.asked().unwrap();
    let own = Castle::seat(clean.seat().seed, Difficulty::Normal, way).garrison;
    assert!(garrison(&clean).archers > own.archers);
    assert!(garrison(&skipped).archers >= garrison(&clean).archers + 16);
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
            stones: 2,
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
