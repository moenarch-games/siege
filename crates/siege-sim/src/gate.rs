//! What closes a gate and how it gives way. The leaves, the bar behind them and the portcullis
//! before them are held by the piers and the sill: nothing pushes them aside. Each takes blows
//! until it is spent, a little more bent and splintered each time; then the gate stands open.
//!
//! A door gives and springs back, so a blow counts only by what it has beyond [`GIVE`], and a
//! stone that bounces off it does little beside a beam with a crew behind it.

use physics_engine::approximate::{JointId, Motor};

use crate::field::{Event, Field, Hit, PieceId, Pose, RAM_BEAM, Role};
use crate::hash::Hasher;
use crate::math::{Vector, compose, turn, undone};
use crate::parts::Part;
use crate::structure::{Blueprint, Gate};

/// What a door takes without harm (N·s).
pub const GIVE: f32 = 1500.0;
/// What breaks a bar, a leaf and a portcullis (N·s beyond [`GIVE`], added up).
pub const BAR: f32 = 34_000.0;
pub const LEAF: f32 = 42_000.0;
pub const PORTCULLIS: f32 = 24_000.0;
/// What a timber propped against the doors gives back to each of them.
pub const PROP: f32 = 7_000.0;
/// How much of a flying stone's blow counts: it glances off and drops.
const STONE_SHARE: f32 = 0.3;
/// How much of a blow at the seam goes on into the leaves, and how much of one at a leaf's middle
/// still reaches the bar.
const SEAM_INTO_LEAF: f32 = 0.4;
const LEAF_INTO_BAR: f32 = 0.35;
/// Ticks without another touch that end a blow, and the longest one lasts.
const QUIET: u8 = 5;
const LONGEST: u8 = 16;
/// How far a freed leaf swings open (radians), how fast and how hard it is shouldered (N·m).
const OPEN: f32 = 1.8;
const OPENING: f32 = 1.6;
const SHOULDERS: f32 = 6_000.0;
/// How far a freed leaf stands off its pier (metres), which the blows have shifted: it would jam.
const CLEAR: f32 = 0.08;
/// A pier that has moved this far (metres) holds its leaf no longer.
const PIER_MOVED: f32 = 0.12;
/// How worn the gate is when its leaves sag, and by how much: the turn inwards (radians).
const SAGS: [(f32, f32); 3] = [(0.25, 0.035), (0.5, 0.08), (0.75, 0.14)];

/// What a blow fell on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barrier {
    Portcullis,
    Doors,
}

/// One blow on the gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub barrier: Barrier,
    /// Whether the ram struck it, or a stone.
    pub rammed: bool,
    /// How far right of the seam, seen from outside (metres).
    pub aside: f32,
    /// How hard it was (N·s).
    pub impulse: f32,
    /// What it did beyond what the gate shrugs off.
    pub harm: f32,
}

/// A blow still going on.
#[derive(Clone, Copy, Debug)]
struct Landing {
    barrier: Barrier,
    rammed: bool,
    impulse: f32,
    /// Where it lands, weighed by the impulse.
    moment: Vector,
    ticks: u8,
    quiet: u8,
}

/// Something that takes blows.
#[derive(Clone, Copy, Debug)]
struct Timber {
    id: PieceId,
    whole: f32,
    left: f32,
}

impl Timber {
    fn new(id: PieceId, whole: f32) -> Self {
        Self {
            id,
            whole,
            left: whole,
        }
    }

    /// Its strength left, 1 to 0.
    fn share(self) -> f32 {
        (self.left / self.whole).max(0.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct Leaf {
    timber: Timber,
    /// The pier block it hangs on, and where that stood.
    post: PieceId,
    post_at: Vector,
    /// Where it hangs whole, and its hinges' edge in its own frame.
    pose: Pose,
    edge: Vector,
    /// Which way it opens.
    way: f32,
    hinge: Option<JointId>,
    freed: bool,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Gateway {
    gate: Gate,
    leaves: [Leaf; 2],
    bar: Option<Timber>,
    portcullis: Option<Timber>,
    landing: Option<Landing>,
    sagging: usize,
    props: u8,
}

impl Gateway {
    /// Closes the gate of `structure`, whose blocks stand on `field` as `blocks`.
    pub(crate) fn new(
        field: &Field,
        structure: &Blueprint,
        gate: &Gate,
        blocks: &[PieceId],
        toughness: f32,
    ) -> Self {
        let leaves = gate.leaves.map(|(leaf, post)| {
            let (block, pier) = (&structure.blocks[leaf], &structure.blocks[post]);
            let half = block.part.single().unwrap_or(Vector::ZERO);
            let to_post = turn(-block.yaw).rotate(pier.position - block.position);
            Leaf {
                timber: Timber::new(blocks[leaf], LEAF * toughness),
                post: blocks[post],
                post_at: pier.position,
                pose: field.pose(blocks[leaf]).unwrap_or(Pose {
                    position: block.position,
                    orientation: turn(block.yaw),
                }),
                edge: Vector(half.0.copysign(to_post.0), 0.0, 0.0),
                way: -to_post.0.signum(),
                hinge: None,
                freed: false,
            }
        });
        Self {
            gate: *gate,
            leaves,
            bar: Some(Timber::new(blocks[gate.bar], BAR * toughness)),
            portcullis: gate
                .portcullis
                .map(|index| Timber::new(blocks[index], PORTCULLIS * toughness)),
            landing: None,
            sagging: 0,
            props: 0,
        }
    }

    #[must_use]
    pub fn gate(&self) -> &Gate {
        &self.gate
    }

    /// What a ram meets next, and how far before the gate's middle its face is; none once the way
    /// is open.
    #[must_use]
    pub fn barrier(&self) -> Option<(Barrier, f32)> {
        if self.portcullis.is_some() {
            let half = Part::Portcullis.single().map_or(0.0, |half| half.2);
            return Some((Barrier::Portcullis, half));
        }
        self.bar.map(|_| {
            let half = Part::Door.single().map_or(0.0, |half| half.2);
            let back = turn(-self.gate.frame.yaw);
            let at = back.rotate(self.leaves[0].pose.position - self.gate.frame.origin);
            (Barrier::Doors, at.2 + half)
        })
    }

    /// The strength left in what the ram meets next, 1 to 0.
    #[must_use]
    pub fn holds(&self) -> f32 {
        match (self.portcullis, self.bar) {
            (Some(portcullis), _) => portcullis.share(),
            (None, Some(bar)) => bar.share().min(self.weakest_leaf()),
            _ => 0.0,
        }
    }

    /// How worn the doors are, 0 to 1, whatever hangs before them.
    #[must_use]
    pub fn worn(&self) -> f32 {
        1.0 - self
            .bar
            .map_or(0.0, |bar| bar.share().min(self.weakest_leaf()))
    }

    /// The timbers that prop the doors from behind.
    #[must_use]
    pub fn props(&self) -> u8 {
        self.props
    }

    /// One more timber is wedged against the doors: they bear so much more again.
    pub(crate) fn prop(&mut self) {
        let Some(bar) = &mut self.bar else {
            return;
        };
        let leaves = self.leaves.iter_mut().map(|leaf| &mut leaf.timber);
        for timber in leaves.chain([bar]) {
            timber.left = (timber.left + PROP).min(timber.whole);
        }
        self.props += 1;
    }

    fn weakest_leaf(&self) -> f32 {
        self.leaves[0]
            .timber
            .share()
            .min(self.leaves[1].timber.share())
    }

    /// How worn a piece of the gate is, 0 to 1; none if it is no part of it or gone.
    #[must_use]
    pub fn wear(&self, id: PieceId) -> Option<f32> {
        if let Some(portcullis) = self.portcullis.filter(|timber| timber.id == id) {
            return Some(1.0 - portcullis.share());
        }
        let bar = self.bar.map_or(0.0, Timber::share);
        if self.bar.is_some_and(|timber| timber.id == id) {
            return Some(1.0 - bar);
        }
        // What bends the bar tears at both leaves.
        let leaf = self.leaves.iter().find(|leaf| leaf.timber.id == id)?;
        Some(1.0 - leaf.timber.share().min(0.15 + 0.85 * bar))
    }

    /// Counts the tick's blows; returns the one that ended, if one did.
    pub(crate) fn tick(&mut self, field: &mut Field, hits: &[Hit]) -> Option<Blow> {
        for hit in hits {
            let barrier = if self.portcullis.is_some_and(|timber| timber.id == hit.on) {
                Barrier::Portcullis
            } else if self
                .leaves
                .iter()
                .any(|leaf| leaf.timber.id == hit.on && !leaf.freed)
                || self.bar.is_some_and(|timber| timber.id == hit.on)
            {
                Barrier::Doors
            } else {
                continue;
            };
            let (rammed, share) = match hit.by {
                Some((RAM_BEAM, _)) => (true, 1.0),
                Some((_, Role::Boulder)) => (false, STONE_SHARE),
                _ => continue,
            };
            let landing = self.landing.get_or_insert(Landing {
                barrier,
                rammed,
                impulse: 0.0,
                moment: Vector::ZERO,
                ticks: 0,
                quiet: 0,
            });
            landing.impulse += hit.impulse * share;
            landing.moment += hit.at * (hit.impulse * share);
            landing.quiet = 0;
        }
        self.mind_the_piers(field);
        let landing = self.landing.as_mut()?;
        landing.ticks += 1;
        landing.quiet += 1;
        if landing.quiet < QUIET && landing.ticks < LONGEST {
            return None;
        }
        let landing = self.landing.take()?;
        Some(self.land(field, landing))
    }

    fn land(&mut self, field: &mut Field, landing: Landing) -> Blow {
        let at = landing.moment * (1.0 / landing.impulse.max(1.0));
        let frame = self.gate.frame;
        let aside = turn(-frame.yaw).rotate(at - frame.origin).0;
        let harm = (landing.impulse - GIVE).max(0.0);
        let inwards = turn(frame.yaw).rotate(Vector(0.0, 0.0, -1.0));
        if landing.rammed {
            field.report(Event::Rammed {
                at,
                impulse: landing.impulse,
            });
        }
        match landing.barrier {
            Barrier::Portcullis => {
                if let Some(portcullis) = &mut self.portcullis {
                    portcullis.left -= harm;
                    if portcullis.left <= 0.0 {
                        let id = portcullis.id;
                        self.portcullis = None;
                        field.free(id, Vector::ZERO);
                        field.burst(id, inwards * 1.5);
                    }
                }
            }
            Barrier::Doors => {
                let half = Part::Door.single().map_or(0.8, |half| half.0);
                let seam = (1.0 - aside.abs() / half).clamp(0.0, 1.0);
                if let Some(bar) = &mut self.bar {
                    bar.left -= harm * (LEAF_INTO_BAR + (1.0 - LEAF_INTO_BAR) * seam);
                }
                let into = harm * (1.0 - (1.0 - SEAM_INTO_LEAF) * seam);
                // At the seam both leaves take it.
                for (index, leaf) in self.leaves.iter_mut().enumerate() {
                    let own = (index == 0) == (aside < 0.0);
                    leaf.timber.left -= if own { into } else { into * seam };
                }
                self.give(field, inwards);
            }
        }
        Blow {
            barrier: landing.barrier,
            rammed: landing.rammed,
            aside,
            impulse: landing.impulse,
            harm,
        }
    }

    /// Bends or opens the doors as far as they are spent.
    fn give(&mut self, field: &mut Field, inwards: Vector) {
        let spent = self.bar.is_none_or(|bar| bar.left <= 0.0) || self.weakest_leaf() <= 0.0;
        if spent {
            if let Some(bar) = self.bar.take() {
                field.free(bar.id, Vector::ZERO);
                field.burst(bar.id, inwards * 2.0);
            }
            for index in 0..2 {
                let leaf = self.leaves[index].timber;
                if leaf.left <= 0.0 && field.piece(leaf.id).is_some() {
                    field.free(leaf.id, Vector::ZERO);
                    field.burst(leaf.id, inwards * 2.0);
                    self.leaves[index].freed = true;
                } else {
                    self.open(field, index);
                }
            }
            field.report(Event::Opened {
                at: self.gate.frame.origin + Vector(0.0, 1.5, 0.0),
            });
            return;
        }
        let worn = 1.0 - self.holds();
        let sagging = SAGS.iter().filter(|(from, _)| worn >= *from).count();
        if sagging > self.sagging && self.portcullis.is_none() {
            self.sagging = sagging;
            for leaf in self.leaves.iter().filter(|leaf| !leaf.freed) {
                // Inwards about its hinges.
                let turned = turn(leaf.way * SAGS[sagging - 1].1);
                let orientation = compose(leaf.pose.orientation, turned);
                let hinges = leaf.pose.position + leaf.pose.orientation.rotate(leaf.edge);
                let position = hinges - orientation.rotate(leaf.edge);
                field.fix(
                    leaf.timber.id,
                    Part::Door,
                    Pose {
                        position,
                        orientation,
                    },
                );
            }
        }
    }

    /// Lets a leaf go on its hinges; the besiegers shoulder it open.
    fn open(&mut self, field: &mut Field, index: usize) {
        let leaf = &mut self.leaves[index];
        if leaf.freed || field.piece(leaf.timber.id).is_none() {
            return;
        }
        leaf.freed = true;
        let inwards = turn(self.gate.frame.yaw).rotate(Vector(0.0, 0.0, -1.0));
        field.free(
            leaf.timber.id,
            inwards * CLEAR + Vector(0.0, CLEAR / 2.0, 0.0),
        );
        let (Some(post), Some(pose)) = (field.pose(leaf.post), field.pose(leaf.timber.id)) else {
            return;
        };
        let hinges = pose.position + pose.orientation.rotate(leaf.edge);
        let back = undone(post.orientation);
        let limits = if leaf.way > 0.0 {
            [-0.2, OPEN]
        } else {
            [-OPEN, 0.2]
        };
        let hinge = field.hinge(
            Vector::Y,
            (leaf.post, back.rotate(hinges - post.position)),
            (leaf.timber.id, leaf.edge),
            Some(limits),
        );
        field.drive_hinge(
            hinge,
            Motor::Position {
                angle: leaf.way * OPEN,
                max_rate: OPENING,
                max_torque: SHOULDERS,
            },
        );
        leaf.hinge = Some(hinge);
    }

    /// The gate stands and falls with its piers: once one has moved, nothing is barred any more.
    fn mind_the_piers(&mut self, field: &mut Field) {
        let moved = |leaf: &Leaf| {
            let pose = field.pose(leaf.post);
            pose.is_none_or(|pose| (pose.position - leaf.post_at).length() > PIER_MOVED)
        };
        if self.barrier().is_none() || !self.leaves.iter().any(moved) {
            return;
        }
        let inwards = turn(self.gate.frame.yaw).rotate(Vector(0.0, 0.0, -1.0));
        for timber in [self.bar.take(), self.portcullis.take()]
            .into_iter()
            .flatten()
        {
            // Wrenched out of its grooves it comes to pieces; whole it would stand in the way.
            field.free(timber.id, Vector::ZERO);
            field.burst(timber.id, inwards);
        }
        for index in 0..2 {
            self.open(field, index);
        }
        field.report(Event::Opened {
            at: self.gate.frame.origin + Vector(0.0, 1.5, 0.0),
        });
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for timber in [self.bar, self.portcullis] {
            hasher.real(timber.map_or(-1.0, |timber| timber.left));
        }
        for leaf in &self.leaves {
            hasher.real(leaf.timber.left);
            hasher.word(u64::from(leaf.freed));
        }
        hasher.real(self.landing.map_or(0.0, |landing| landing.impulse));
    }
}
