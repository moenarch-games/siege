//! The mind of the garrison: from what is seen, who goes where and what is mended. It only gives
//! [`Order`]s, so anything else that gives them can hold a castle.

use super::works::{Mending, Task, Work};
use super::{Garrison, Sight};
use crate::breach::CLIMBABLE;
use crate::math::Vector;
use crate::people::{People, Trade};
use crate::structure::PassageKind;

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Go to a post and do something there.
    Man {
        soldier: usize,
        post: usize,
        task: Task,
    },
    /// Begin a work; it takes a timber.
    Begin(Work),
    /// Help with the work begun last, which is at `spot`.
    Join { soldier: usize, spot: Vector },
}

/// How many archers change their posts at once, and by how much better a new one has to be.
const MOVING: usize = 2;
const WORTH: f32 = 2.5;
/// How many drop stones, and how many mend one thing.
const DROPPERS: usize = 3;
const MENDERS: usize = 3;
/// How near the ram brings them to the gate (metres).
const COMING: f32 = 32.0;
/// How worn a gate is propped, and with how many timbers at most.
const WORN: f32 = 0.12;
const MOST_PROPS: u8 = 4;
/// A wall as low as this (metres) and this share of its height is raised with timber.
const LOW: f32 = 3.1;
const LOWERED: f32 = 0.72;
/// How high a barricade is over what it stands on, and at least over the ground.
const BARS: f32 = 1.4;
const LEAST: f32 = 2.7;

/// What the garrison does next.
#[must_use]
pub fn decide(garrison: &Garrison, people: &People, sight: &Sight) -> Vec<Order> {
    let mut orders = Vec::new();
    let mut hands = free_hands(garrison, people);
    // Whoever comes over the wall is more urgent than what comes through it.
    let threatened = threatened(garrison, sight);
    let bridged = sight.tower.is_some_and(|tower| tower.bridged) || !sight.over.is_empty();
    if bridged {
        defend(
            garrison,
            people,
            (threatened, bridged),
            &mut hands,
            &mut orders,
        );
    }
    mend(garrison, sight, &mut hands, &mut orders);
    drop_stones(garrison, people, sight, &mut hands, &mut orders);
    if !bridged {
        defend(
            garrison,
            people,
            (threatened, bridged),
            &mut hands,
            &mut orders,
        );
    }
    // Whoever is left over goes back to a post.
    let mut free = garrison.free_posts();
    for soldier in hands {
        let one = &garrison.soldiers()[soldier];
        let idle = matches!(one.task, Task::Idle | Task::Rocks | Task::Defend);
        if idle && let Some(post) = nearest(garrison, people, soldier, &free) {
            free.retain(|&other| other != post);
            orders.push(Order::Man {
                soldier,
                post,
                task: Task::Post,
            });
        }
    }
    gather(garrison, people, sight, &mut free, &mut orders);
    orders
}

/// How near a siege tower has to be to show which stretch of wall it is bound for (metres), and
/// how far along the wall from there they gather.
const SHOWS: f32 = 32.0;
const AROUND: f32 = 7.0;

/// The place on the walls a siege tower is bound for: straight ahead of it. The section and the
/// place.
fn threatened(garrison: &Garrison, sight: &Sight) -> Option<(usize, Vector)> {
    let tower = sight.tower?;
    let nodes = garrison.posts().nodes();
    let off = |post: usize| {
        let to = nodes[post].at - tower.at;
        let ahead = to.dot(tower.ahead);
        let aside = libm::hypotf(to.0 - tower.ahead.0 * ahead, to.2 - tower.ahead.2 * ahead);
        (ahead, aside)
    };
    let walks = garrison.posts().stands().filter(|&post| {
        let walk = nodes[post].kind == crate::posts::Kind::Post(crate::structure::Footing::Walk);
        let (ahead, aside) = off(post);
        // The near side of the castle, not the far one.
        let out = crate::math::turn(nodes[post].yaw).rotate(Vector::Z);
        walk && ahead > 0.0 && ahead < SHOWS && aside < 3.0 && out.dot(tower.ahead) < -0.5
    });
    let post = walks.min_by(|&a, &b| off(a).1.total_cmp(&off(b).1))?;
    Some((nodes[post].section?, nodes[post].at))
}

/// Half the width a bridge comes down on, and what it may throw about beside it: whoever gets over
/// first has a moment before they close in.
const UNDER: f32 = 2.4;

/// Men-at-arms gather on the stretch a siege tower is bound for, clear of where its bridge comes
/// down until that has.
fn defend(
    garrison: &Garrison,
    people: &People,
    (place, bridged): (Option<(usize, Vector)>, bool),
    hands: &mut Vec<usize>,
    orders: &mut Vec<Order>,
) {
    let Some((section, at)) = place else {
        return;
    };
    let nodes = garrison.posts().nodes();
    // Whoever is there or on the way stays.
    hands.retain(|&index| {
        let one = &garrison.soldiers()[index];
        one.task != Task::Defend || nodes[one.post].section != Some(section)
    });
    let taken = |post: usize| {
        let mut soldiers = garrison.soldiers().iter();
        soldiers.any(|one| {
            one.post == post && one.task == Task::Defend && people.get(one.who).is_able()
        })
    };
    let mut posts: Vec<usize> = garrison
        .posts()
        .stands()
        .filter(|&post| {
            let node = nodes[post];
            let near = (node.at - at).length() < AROUND;
            let clear = bridged || (node.at - at).length() > UNDER;
            node.section == Some(section) && !node.lost && near && clear && !taken(post)
        })
        .collect();
    posts.sort_by(|&a, &b| {
        let far = |post: usize| (nodes[post].at - at).length();
        far(b).total_cmp(&far(a))
    });
    while !hands.is_empty() {
        let Some(post) = posts.pop() else {
            return;
        };
        let Some(soldier) = nearest_of(garrison, people, hands, nodes[post].at) else {
            return;
        };
        orders.push(Order::Man {
            soldier,
            post,
            task: Task::Defend,
        });
    }
}

/// Takes the nearest of `hands` to a place.
fn nearest_of(
    garrison: &Garrison,
    people: &People,
    hands: &mut Vec<usize>,
    at: Vector,
) -> Option<usize> {
    let far = |index: usize| (people.get(garrison.soldiers()[index].who).at - at).length();
    let near = (0..hands.len()).min_by(|&a, &b| far(hands[a]).total_cmp(&far(hands[b])))?;
    Some(hands.swap_remove(near))
}

/// The men-at-arms who are not mending.
fn free_hands(garrison: &Garrison, people: &People) -> Vec<usize> {
    let numbered = garrison.soldiers().iter().enumerate();
    numbered
        .filter(|(_, one)| {
            one.trade == Trade::Guard
                && people.get(one.who).is_able()
                && !matches!(one.task, Task::Mend(_))
        })
        .map(|(index, _)| index)
        .collect()
}

fn nearest(garrison: &Garrison, people: &People, soldier: usize, posts: &[usize]) -> Option<usize> {
    let from = people.get(garrison.soldiers()[soldier].who).at;
    let far = |post: usize| (garrison.posts().nodes()[post].at - from).length();
    let posts = posts.iter().copied();
    posts.min_by(|&a, &b| far(a).total_cmp(&far(b)))
}

/// The most urgent thing to mend: an open way in, then the gate, then a wall that is low.
fn mend(garrison: &Garrison, sight: &Sight, hands: &mut Vec<usize>, orders: &mut Vec<Order>) {
    if garrison.timber() == 0 || hands.is_empty() || garrison.works().len() > 1 {
        return;
    }
    let ram_near = sight
        .ram
        .is_some_and(|(_, far, coming)| coming && far < 7.0);
    let mut wanted: Option<(f32, Work)> = None;
    let mut want = |urgent: f32, work: Work| {
        if wanted.as_ref().is_none_or(|(known, _)| urgent > *known) {
            wanted = Some((urgent, work));
        }
    };
    for breach in sight.breaches {
        let passage = &sight.passages[breach.passage];
        let gate = passage.kind == PassageKind::Gate;
        let closed = sight.gate.is_none_or(|gate| gate.closed);
        // Nobody builds in a gateway that is shut, or that a ram stands in.
        if passage.kind == PassageKind::Tower || gate && (closed || ram_near) {
            continue;
        }
        let known = garrison.barricades().iter().any(|barricade| {
            barricade.passage == breach.passage && (barricade.along - breach.along).abs() < 1.2
        });
        let begun = garrison.works().iter().any(|work| {
            matches!(work.what, Mending::Barricade { passage, .. } if passage == breach.passage)
        });
        let low = breach.height < LOW && breach.height < LOWERED * sight.whole[breach.passage];
        if known || begun || !low {
            continue;
        }
        let what = Mending::Barricade {
            passage: breach.passage,
            along: breach.along,
            foot: breach.height,
            top: (breach.height + BARS).max(LEAST),
        };
        let work = Work::new(what, (passage.centre, passage.yaw), passage.half_depth);
        want(if breach.height <= CLIMBABLE { 3.0 } else { 1.0 }, work);
    }
    if let Some(gate) = sight.gate.filter(|gate| gate.closed && gate.worn > WORN) {
        let begun = (garrison.works().iter()).any(|work| work.what == Mending::Prop);
        if !begun && gate.props < MOST_PROPS {
            let frame = (gate.frame.origin, gate.frame.yaw);
            want(1.0 + gate.worn, Work::new(Mending::Prop, frame, 1.0));
        }
    }
    let Some((_, work)) = wanted else {
        return;
    };
    let spot = work.at;
    let far = |index: usize| {
        let post = garrison.soldiers()[index].last;
        (garrison.posts().nodes()[post].at - spot).length()
    };
    hands.sort_by(|&a, &b| far(a).total_cmp(&far(b)));
    orders.push(Order::Begin(work));
    for soldier in hands.drain(..MENDERS.min(hands.len())) {
        orders.push(Order::Join { soldier, spot });
    }
}

/// Men-at-arms go over the gate when the ram comes near it.
fn drop_stones(
    garrison: &Garrison,
    people: &People,
    sight: &Sight,
    hands: &mut Vec<usize>,
    orders: &mut Vec<Order>,
) {
    let (Some(gate), Some((_, far, true))) = (sight.gate, sight.ram) else {
        return;
    };
    if far > COMING || !gate.closed || garrison.rocks() == 0 {
        return;
    }
    let mut there = 0;
    hands.retain(|&index| {
        let stays = garrison.soldiers()[index].task == Task::Rocks;
        there += usize::from(stays);
        !stays
    });
    let nodes = garrison.posts().nodes();
    let over = |post: usize| nodes[post].section == Some(gate.section) && !nodes[post].lost;
    let mut posts: Vec<usize> = garrison.posts().stands().filter(|&p| over(p)).collect();
    // Whoever else holds one of them can stay: there is room for two.
    let taken = |post: usize| {
        let mut soldiers = garrison.soldiers().iter();
        soldiers
            .any(|one| one.post == post && one.task == Task::Rocks && people.get(one.who).is_able())
    };
    posts.retain(|&post| !taken(post));
    while there < DROPPERS && !hands.is_empty() {
        let Some(post) = posts.pop() else {
            return;
        };
        let at = nodes[post].at;
        let Some(soldier) = nearest_of(garrison, people, hands, at) else {
            return;
        };
        orders.push(Order::Man {
            soldier,
            post,
            task: Task::Rocks,
        });
        there += 1;
    }
}

/// What a post is worth to an archer now: over the way of the ram or the siege tower, then in
/// reach of the trebuchet.
fn worth(garrison: &Garrison, sight: &Sight, post: usize) -> f32 {
    let node = garrison.posts().nodes()[post];
    let mut worth = 0.0f32;
    if let (Some(gate), Some((ram, far, true))) = (sight.gate, sight.ram)
        && gate.closed
    {
        let off = (node.at - gate.frame.origin).length();
        let out = crate::math::turn(node.yaw).rotate(Vector::Z);
        let looks = (ram - node.at).unit().dot(out) > 0.1;
        if far < COMING + 4.0 && off < 16.0 && looks {
            worth = 8.0 - 0.3 * off;
        }
    }
    if let Some(tower) = sight.tower {
        let off = tower.at - node.at;
        let far = libm::hypotf(off.0, off.2);
        let out = crate::math::turn(node.yaw).rotate(Vector::Z);
        if far < COMING + 8.0 && off.dot(out) > 0.35 * far {
            worth = worth.max(8.5 - 0.08 * far);
        }
    }
    let off = sight.engine - node.at;
    let far = libm::hypotf(off.0, off.2);
    let out = crate::math::turn(node.yaw).rotate(Vector::Z);
    if far < garrison.spec().reach && off.dot(out) > 0.3 * far {
        worth = worth.max(5.0);
    }
    worth
}

/// A few archers at a time go where they are needed.
fn gather(
    garrison: &Garrison,
    people: &People,
    sight: &Sight,
    free: &mut Vec<usize>,
    orders: &mut Vec<Order>,
) {
    for _ in 0..MOVING {
        let Some((best, post)) = free
            .iter()
            .map(|&post| (worth(garrison, sight, post), post))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
        else {
            return;
        };
        let given = |index: usize| {
            orders
                .iter()
                .any(|order| matches!(order, Order::Man { soldier, .. } if *soldier == index))
        };
        let to = garrison.posts().nodes()[post].at;
        let one = garrison
            .soldiers()
            .iter()
            .enumerate()
            .filter(|(index, one)| {
                one.trade == Trade::Archer
                    && one.is_there()
                    && people.get(one.who).is_able()
                    && !given(*index)
            })
            .map(|(index, one)| {
                let far = (people.get(one.who).at - to).length();
                let gain = best - worth(garrison, sight, one.post) - 0.06 * far;
                (gain, index)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, soldier)) = one.filter(|&(gain, _)| gain > WORTH) else {
            return;
        };
        free.retain(|&other| other != post);
        orders.push(Order::Man {
            soldier,
            post,
            task: Task::Post,
        });
    }
}
