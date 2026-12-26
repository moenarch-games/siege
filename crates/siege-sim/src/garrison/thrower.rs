//! The engine on a tower: a bolt thrower that answers the trebuchet. Its crew lays it anew for
//! every shot, nearer each time as long as what it shoots at stays where it is. When a siege tower
//! comes it turns on that and throws stones, which meet the tower as they fly. It stands on the
//! tower's deck, and goes down with it.

use crate::TICK;
use crate::field::{Field, PieceId, Pose};
use crate::hash::Hasher;
use crate::math::{Vector, turn};
use crate::missile::{Kind, Missile, Missiles, lay};
use crate::people::{Health, People, Side};
use crate::structure::{Blueprint, Footing};

use super::{Sight, astray};

/// Half extents of the whole engine.
pub const HALF: Vector = Vector(0.75, 0.6, 1.0);
/// How far it shoots (metres).
pub const REACH: f32 = 100.0;
/// Seconds between two bolts with three at it, of which the last ones are spent aiming.
const RELOAD: f32 = 14.0;
pub const AIMING: f32 = 4.0;
/// How far off the first bolt goes (degrees), what is left of it with each one after, and the least.
const FIRST: f32 = 2.6;
const BETTER: f32 = 0.55;
const LEAST: f32 = 0.45;
/// It has to find its range again when the target has moved so far (metres).
const MOVED: f32 = 2.5;
/// What wrecks it: something that hits it, or a blow on the masonry near it (N·s).
const BREAKS: f32 = 250.0;
const SHAKEN: f32 = 1500.0;
const FELT: f32 = 2.6;

/// A stone for a siege tower: what it weighs (kg) and how fast it leaves (m/s).
pub const STONE: f32 = 42.0;
const STONE_SPEED: f32 = 36.0;
/// From how far on it turns on a tower (metres).
const AT_A_TOWER: f32 = 62.0;

/// What an engine has let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shot {
    Bolt,
    /// From where and how fast.
    Stone(Vector, Vector),
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Thrower {
    pub number: usize,
    /// The blueprint's section it stands on.
    pub section: usize,
    /// The middle of its foot.
    pub at: Vector,
    /// The yaw that turns +Z to where it points.
    pub yaw: f32,
    /// What it will shoot at next.
    pub target: Option<Vector>,
    /// Seconds until it does.
    pub ready: f32,
    /// Bolts at the same place so far, and where that was.
    ranged: u8,
    known: Vector,
    pub shots: u32,
    lost: bool,
    /// What is left of it, once it has fallen.
    pub body: Option<PieceId>,
}

/// The best places for `count` engines: corner towers with an open deck, wide ones first, not
/// side by side.
pub(super) fn sites(structure: &Blueprint, count: usize) -> Vec<Thrower> {
    let mut decks: Vec<(usize, Vector, f32)> = structure
        .shafts
        .iter()
        .filter(|shaft| shaft.curtain)
        .filter_map(|shaft| {
            let stands = structure.stands.iter();
            let own: Vec<_> = stands.filter(|s| s.section == shaft.section).collect();
            let deck = own.first().is_some_and(|s| s.kind == Footing::Deck);
            #[allow(clippy::cast_precision_loss)]
            let share = 1.0 / own.len() as f32;
            let middle = own.iter().fold(Vector::ZERO, |sum, s| sum + s.at) * share;
            deck.then_some((shaft.section, middle, shaft.reach))
        })
        .collect();
    // The gate's towers are narrow: only when there is nothing else.
    decks.sort_by(|a, b| {
        let rank = |d: &(usize, Vector, f32)| d.2 + 0.02 * d.1.2;
        rank(b).total_cmp(&rank(a))
    });
    let mut sites: Vec<Thrower> = Vec::new();
    for (section, at, _) in decks {
        if sites.len() == count {
            break;
        }
        if sites.iter().any(|site| (site.at - at).length() < 9.0) {
            continue;
        }
        let out = Vector(at.0, 0.0, at.2).unit();
        sites.push(Thrower {
            number: sites.len(),
            section,
            at,
            yaw: libm::atan2f(out.0, out.2),
            target: None,
            ready: RELOAD,
            ranged: 0,
            known: Vector::ZERO,
            shots: 0,
            lost: false,
            body: None,
        });
    }
    sites
}

impl Thrower {
    /// Whether it has been brought down or broken.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    #[must_use]
    pub(crate) fn is_loading(&self) -> bool {
        !self.lost && self.ready > AIMING
    }

    pub(super) fn tick(
        &mut self,
        people: &People,
        missiles: &mut Missiles,
        hands: f32,
        sight: &Sight,
    ) -> Option<Shot> {
        if self.lost {
            return None;
        }
        if hands <= 0.0 {
            self.target = None;
            return None;
        }
        if self.ready > AIMING {
            self.ready = (self.ready - TICK * hands).max(AIMING);
            self.target = None;
            return None;
        }
        let from = self.at + Vector(0.0, 1.1, 0.0);
        let tower = sight.tower.filter(|tower| {
            let off = tower.at - self.at;
            libm::hypotf(off.0, off.2) < AT_A_TOWER
        });
        // A tower comes on while it is aimed at and while the stone flies.
        let aim = if let Some(tower) = tower {
            let flight = (tower.at - from).length() / STONE_SPEED;
            let up = [0.75, 0.4, 0.6][self.shots as usize % 3] * tower.height;
            let ahead = tower.velocity * (flight + self.ready.max(0.0));
            Some(tower.at + ahead + Vector(0.0, up, 0.0))
        } else {
            self.target.or_else(|| self.choose(people, sight))
        };
        let aim = aim?;
        self.target = Some(aim);
        let off = aim - from;
        let to = libm::atan2f(off.0, off.2);
        // It is slewed round.
        let full = std::f32::consts::TAU;
        let left = to - self.yaw;
        let left = left - (left / full).round() * full;
        self.yaw += left.clamp(-0.9 * TICK, 0.9 * TICK);
        self.ready -= TICK * hands;
        if self.ready > 0.0 || left.abs() > 0.05 {
            self.ready = self.ready.max(0.0);
            return None;
        }
        // It has seen the tower come all the way; the trebuchet it has to find anew when it moves.
        let known = tower.map_or(sight.engine, |tower| {
            if (tower.at - self.known).length() < 16.0 {
                self.known
            } else {
                tower.at
            }
        });
        if (known - self.known).length() > MOVED {
            (self.known, self.ranged) = (known, 0);
        }
        let better = (0..self.ranged).fold(1.0, |share, _| share * BETTER);
        let spread = (FIRST * better).max(LEAST);
        self.ranged = self.ranged.saturating_add(1);
        self.shots += 1;
        (self.ready, self.target) = (RELOAD, None);
        let seed = 0xb017 + self.number as u64;
        let stream = u64::from(self.shots) * 8;
        if tower.is_some() {
            let way = lay(from, aim, STONE_SPEED)?;
            let from = from + way.unit() * 1.4;
            return Some(Shot::Stone(from, astray(way, spread, seed, stream)));
        }
        if let Some(way) = lay(from, aim, Kind::Bolt.speed()) {
            missiles.add(Missile {
                kind: Kind::Bolt,
                from: Side::Garrison,
                at: from,
                velocity: astray(way, spread, seed, stream),
                since: sight.tick,
            });
        }
        Some(Shot::Bolt)
    }

    /// Somebody at the trebuchet, in turn.
    fn choose(&self, people: &People, sight: &Sight) -> Option<Vector> {
        let there: Vec<Vector> = people
            .all()
            .iter()
            .filter(|person| {
                person.side == Side::Besiegers
                    && person.health != Health::Down
                    && (person.at - sight.engine).length() < 8.0
                    && (person.at - self.at).length() < REACH
            })
            .map(|person| person.at + Vector(0.0, 1.0, 0.0))
            .collect();
        let index = self.shots as usize * 5 + self.number;
        there.get(index % there.len().max(1)).copied()
    }

    /// Goes down with its tower, or is thrown off it at `velocity`.
    pub(super) fn fall(&mut self, field: &mut Field, velocity: Vector) {
        if self.lost {
            return;
        }
        (self.lost, self.target) = (true, None);
        let pose = Pose {
            position: self.at + Vector(0.0, HALF.1, 0.0),
            orientation: turn(self.yaw),
        };
        self.body = Some(field.wreck(HALF, pose, velocity));
    }

    /// Whatever flies into it breaks it.
    pub(super) fn meet(&mut self, field: &mut Field) {
        let middle = self.at + Vector(0.0, HALF.1, 0.0);
        let hit = field.movers.iter().find(|mover| {
            (mover.at - middle).length() < 0.9 + mover.reach
                && mover.mass * mover.velocity.length() > BREAKS
        });
        if let Some(velocity) = hit.map(|mover| mover.velocity) {
            self.fall(field, velocity * 0.3 + Vector(0.0, 1.0, 0.0));
        }
    }

    pub(super) fn shake(&mut self, field: &mut Field, at: Vector, impulse: f32) {
        let off = self.at - at;
        if impulse * (1.0 - off.length() / FELT) > SHAKEN {
            let away = Vector(off.0, 0.0, off.2).unit();
            self.fall(field, away * 1.5 + Vector(0.0, 1.5, 0.0));
        }
    }

    pub(super) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.real(self.ready);
        hasher.real(self.yaw);
        hasher.word(u64::from(self.shots) | u64::from(self.ranged) << 32);
        hasher.word(u64::from(self.lost));
    }
}
