//! The stretches of a castle's wall that a siege tower could be pushed up to, each with its
//! [`Route`], and what can be told of one from afar: how high it is, what has to be climbed, and
//! how the tower's bridge would come down on it.

use crate::engine::Route;
use crate::structure::{Blueprint, Footing, Frame, PassageKind, UNIT};

/// How far before a wall's middle its outer face is, its battlements' outer edge and their inner.
pub const FACE: f32 = UNIT;
pub const PARAPET: [f32; 2] = [0.585, 0.185];
/// How high the battlements stand over the walk.
pub const PARAPET_HEIGHT: f32 = 0.9;
/// A wall shorter than this (half, metres) has no room for a tower between its neighbours.
const LEAST: f32 = 3.0;
/// How far out a tower is made ready.
const CAMP: f32 = 44.0;

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    /// Which way it looks, by the compass.
    pub name: &'static str,
    /// The blueprint's section and passage.
    pub section: usize,
    pub passage: usize,
    /// The way to the middle of its foot.
    pub route: Route,
    /// The walk's height over the foot.
    pub walk: f32,
    pub half_length: f32,
}

/// The eight winds, from south over east, for a wall that looks along +Z turned by `yaw`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn wind(yaw: f32) -> &'static str {
    const COMPASS: [&str; 8] = [
        "south",
        "south-east",
        "east",
        "north-east",
        "north",
        "north-west",
        "west",
        "south-west",
    ];
    let eighth = (yaw / std::f32::consts::TAU * 8.0).round().rem_euclid(8.0) as usize;
    COMPASS[eighth % 8]
}

/// Every stretch of `structure` with room for a tower.
#[must_use]
pub fn stretches(structure: &Blueprint) -> Vec<Stretch> {
    let passages = structure.passages.iter().enumerate();
    passages
        .filter(|(_, passage)| passage.kind == PassageKind::Wall && passage.half_length >= LEAST)
        .filter_map(|(index, passage)| {
            let walks = structure.stands.iter().filter(|s| s.kind == Footing::Walk);
            let far = |at: crate::Vector| {
                let off = at - passage.centre;
                libm::hypotf(off.0, off.2)
            };
            let near = walks.min_by(|a, b| far(a.at).total_cmp(&far(b.at)))?;
            Some(Stretch {
                name: wind(passage.yaw),
                section: near.section,
                passage: index,
                route: Route {
                    // A thick wall is thicker behind.
                    to: Frame {
                        origin: passage.centre,
                        yaw: passage.yaw,
                    }
                    .moved(crate::Vector(0.0, 0.0, passage.half_depth - FACE)),
                    camp: CAMP,
                    mound: structure.mound.clone(),
                },
                walk: near.at.1 - passage.centre.1,
                half_length: passage.half_length,
            })
        })
        .collect()
}

/// How a bridge would lie on a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// On the wall, and one can run over it.
    Well,
    /// It would lean against the wall, too steep to climb.
    TooLow,
    /// It would hang down, too steep to run.
    TooHigh,
    /// It ends before the wall: the slope keeps the tower away or leans it back.
    Short,
    /// There is no walk left to step onto.
    NoWalk,
}

/// How a tower would stand on the steepest ground of its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Steady,
    /// A hasty push or a hit can tip it.
    TopHeavy,
    Tips,
}

/// What can be told of a tower's way before it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prospect {
    pub lands: Lands,
    pub footing: Stance,
    /// The walk and what stands on it now, over the wall's foot.
    pub walk: f32,
    pub top: f32,
    /// How high the bridge's hinge would be there.
    pub hinge: f32,
    /// The steepest of the way and how the tower would lean back at the wall (radians).
    pub steepest: f32,
    pub lean: f32,
    /// How high the way climbs.
    pub climb: f32,
}
