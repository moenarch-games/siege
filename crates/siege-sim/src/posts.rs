//! Where people can be on a castle and how they get there: a net of posts on the walls and
//! towers, stairs inside the towers and a way around the ward, made from the blueprint. A post
//! remembers the block under it. While that sleeps nobody has to look at it; once it has moved,
//! the post is lost, whoever stands there falls, and the way along the wall is cut.

use crate::field::{Field, PieceId};
use crate::math::{Vector, turn};
use crate::structure::{Blueprint, Footing, PassageKind, Stand};

/// A block that has moved this far (metres) or leans past this (its up axis' height) carries
/// nobody any more.
const GIVES: f32 = 0.35;
const LEANS: f32 = 0.9;
/// How far inside a wall one walks around the ward (metres).
const ALONG: f32 = 1.1;

/// What a node of the net is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A blueprint's stand.
    Post(Footing),
    /// Inside a tower.
    Stair,
    /// On the ground of the ward.
    Yard,
}

#[derive(Clone, Copy, Debug)]
struct Support {
    piece: PieceId,
    was: Vector,
}

/// See the module.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: Kind,
    pub section: Option<usize>,
    pub at: Vector,
    pub yaw: f32,
    support: Option<Support>,
    /// What it stood on has given way.
    pub lost: bool,
}

/// See the module.
#[derive(Clone, Debug, Default)]
pub struct Posts {
    nodes: Vec<Node>,
    edges: Vec<Vec<usize>>,
    /// The posts come first, in the blueprint's order.
    stands: usize,
}

impl Posts {
    /// The net of `structure`, whose blocks are `blocks` on the field.
    #[must_use]
    pub(crate) fn new(structure: &Blueprint, blocks: &[PieceId]) -> Self {
        let mut net = Self {
            stands: structure.stands.len(),
            ..Self::default()
        };
        for stand in &structure.stands {
            let index = under(structure, stand);
            net.node(Node {
                kind: Kind::Post(stand.kind),
                section: Some(stand.section),
                at: stand.at,
                yaw: stand.yaw,
                support: index.map(|index| Support {
                    piece: blocks[index],
                    was: structure.blocks[index].position,
                }),
                lost: false,
            });
        }
        // Along each wall.
        for next in 1..net.stands {
            let (a, b) = (&structure.stands[next - 1], &structure.stands[next]);
            if a.section == b.section && a.kind == Footing::Walk {
                net.join(next - 1, next);
            }
        }
        net.towers(structure, blocks);
        net.ward(structure);
        net
    }

    fn node(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.edges.push(Vec::new());
        self.nodes.len() - 1
    }

    fn join(&mut self, a: usize, b: usize) {
        self.edges[a].push(b);
        self.edges[b].push(a);
    }

    /// Stairs in every tower: to its top, to the walls that end at it, and down to its door.
    fn towers(&mut self, structure: &Blueprint, blocks: &[PieceId]) {
        for shaft in &structure.shafts {
            // It gives way with the middle of its masonry.
            let section = structure.sections[shaft.section].blocks.clone();
            let height = |index: usize| structure.blocks[index].position.1 - shaft.foot.1;
            let middle = section.min_by(|&a, &b| {
                let off = |index| (height(index) - 0.6 * shaft.top).abs();
                off(a).total_cmp(&off(b))
            });
            let support = middle.map(|index| Support {
                piece: blocks[index],
                was: structure.blocks[index].position,
            });
            let stair = self.node(Node {
                kind: Kind::Stair,
                section: Some(shaft.section),
                at: shaft.foot + Vector(0.0, 0.7 * shaft.top, 0.0),
                yaw: 0.0,
                support,
                lost: false,
            });
            let inwards = if shaft.curtain {
                -1.0f32
            } else {
                // The keep's door looks towards the gate.
                1.0
            };
            let to = Vector(shaft.foot.0, 0.0, shaft.foot.2).unit() * inwards;
            let to = if shaft.curtain { to } else { Vector::Z };
            let door = self.node(Node {
                kind: Kind::Yard,
                section: None,
                at: shaft.foot + to * (shaft.reach + 0.9),
                yaw: 0.0,
                support: None,
                lost: false,
            });
            self.join(stair, door);
            for (stand, post) in structure.stands.iter().enumerate().take(self.stands) {
                let off = post.at - shaft.foot;
                let own = post.section == shaft.section;
                let ends = post.kind == Footing::Walk
                    && shaft.curtain
                    && libm::hypotf(off.0, off.2) < shaft.reach + 1.9;
                if own || ends {
                    self.join(stair, stand);
                }
            }
        }
    }

    /// The way around the ward, along the inside of the walls, that joins all doors.
    fn ward(&mut self, structure: &Blueprint) {
        for passage in &structure.passages {
            if passage.kind != PassageKind::Tower {
                self.node(Node {
                    kind: Kind::Yard,
                    section: None,
                    at: behind(passage.centre, passage.yaw, 0.0, passage.half_depth),
                    yaw: passage.yaw,
                    support: None,
                    lost: false,
                });
            }
        }
        let mut ring: Vec<usize> = (0..self.nodes.len())
            .filter(|&index| self.nodes[index].kind == Kind::Yard)
            .collect();
        let doors = structure.shafts.len();
        let inner: Vec<usize> = structure
            .shafts
            .iter()
            .zip(&ring[..doors.min(ring.len())])
            .filter(|(shaft, _)| !shaft.curtain)
            .map(|(_, &door)| door)
            .collect();
        ring.retain(|index| !inner.contains(index));
        let around = |index: usize| {
            let at = self.nodes[index].at;
            libm::atan2f(at.0, at.2)
        };
        ring.sort_by(|&a, &b| around(a).total_cmp(&around(b)));
        if ring.len() < 2 {
            return;
        }
        for (at, &here) in ring.iter().enumerate() {
            self.join(here, ring[(at + 1) % ring.len()]);
        }
        for door in inner {
            let from = self.nodes[door].at;
            let near = ring.iter().copied().min_by(|&a, &b| {
                let far = |index: usize| (self.nodes[index].at - from).length();
                far(a).total_cmp(&far(b))
            });
            if let Some(near) = near {
                self.join(door, near);
            }
        }
    }

    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The posts' numbers.
    #[must_use]
    pub fn stands(&self) -> std::ops::Range<usize> {
        0..self.stands
    }

    /// The node of the ward nearest to `at`.
    pub(crate) fn yard(&self, at: Vector) -> Option<usize> {
        let yard = (0..self.nodes.len()).filter(|&i| self.nodes[i].kind == Kind::Yard);
        yard.min_by(|&a, &b| {
            let far = |i: usize| (self.nodes[i].at - at).length();
            far(a).total_cmp(&far(b))
        })
    }

    /// Looks at what has moved under the posts. Costs nothing while everything sleeps.
    pub(crate) fn tick(&mut self, field: &Field) {
        if !field.stirred() {
            return;
        }
        for node in self.nodes.iter_mut().filter(|node| !node.lost) {
            let Some(support) = node.support else {
                continue;
            };
            if field.piece(support.piece).is_some() && field.asleep(support.piece) {
                continue;
            }
            node.lost = field.pose(support.piece).is_none_or(|pose| {
                (pose.position - support.was).length() > GIVES
                    || pose.orientation.rotate(Vector::Y).1 < LEANS
            });
        }
    }

    /// The nodes from `from` to `to`, without `from`, over what still stands.
    pub(crate) fn way(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let count = self.nodes.len();
        let mut far = vec![f32::INFINITY; count];
        let mut before = vec![usize::MAX; count];
        let mut done = vec![false; count];
        far[from] = 0.0;
        while let Some(here) = (0..count)
            .filter(|&index| !done[index] && far[index].is_finite())
            .min_by(|&a, &b| far[a].total_cmp(&far[b]))
        {
            if here == to {
                let mut way = Vec::new();
                let mut at = to;
                while at != from {
                    way.push(at);
                    at = before[at];
                }
                way.reverse();
                return Some(way);
            }
            done[here] = true;
            for &next in &self.edges[here] {
                if self.nodes[next].lost {
                    continue;
                }
                let on = far[here] + (self.nodes[next].at - self.nodes[here].at).length();
                if on < far[next] {
                    (far[next], before[next]) = (on, here);
                }
            }
        }
        None
    }
}

/// The ground behind a wall whose foot's middle is `centre`, `along` it.
pub(crate) fn behind(centre: Vector, yaw: f32, along: f32, half_depth: f32) -> Vector {
    centre + turn(yaw).rotate(Vector(along, 0.0, -(half_depth + ALONG)))
}

/// The block a stand is on: the one under the feet, or the roof over a loft.
fn under(structure: &Blueprint, stand: &Stand) -> Option<usize> {
    let range = structure.sections[stand.section].blocks.clone();
    if stand.kind == Footing::Loft {
        return range
            .rev()
            .find(|&index| structure.blocks[index].part.spec().name.starts_with("roof"));
    }
    range.rev().find(|&index| {
        let block = &structure.blocks[index];
        let Some(half) = block.part.single() else {
            return false;
        };
        let at = turn(-block.yaw).rotate(stand.at - block.position);
        at.0.abs() < half.0 + 0.02 && at.2.abs() < half.2 + 0.02 && (at.1 - half.1).abs() < 0.05
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Castle, Difficulty};

    /// On whole castles every post stands on something and everybody gets everywhere.
    #[test]
    fn every_post_is_on_a_block_and_can_be_reached() {
        for seed in 0..60 {
            let difficulty = Difficulty::ALL[seed as usize % 3];
            let structure = Castle::generate(seed, difficulty).structure;
            #[allow(clippy::cast_possible_truncation)]
            let blocks: Vec<_> = (0..structure.blocks.len())
                .map(|index| PieceId(index as u32))
                .collect();
            let posts = Posts::new(&structure, &blocks);
            let yard = posts.yard(Vector::ZERO).expect("a ward");
            for stand in posts.stands() {
                let node = posts.nodes()[stand];
                assert!(node.support.is_some(), "{seed}: {node:?} floats");
                assert!(posts.way(yard, stand).is_some(), "{seed}: {node:?}");
            }
            assert!(posts.stands().len() > 30, "{seed}: {}", posts.stands);
        }
    }
}
