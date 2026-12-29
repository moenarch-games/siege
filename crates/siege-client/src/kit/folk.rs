//! People and what they have: figures of rigid limbs that turn about their joints, and the pieces
//! around them, by the names of asset-tooling's `siege-garrison` kit. Until that kit is there, all
//! of it is built here in code, simply, with a still pose for everything a person does.

use super::{Layer, standin::Palette};
use crate::shape::Shaper;
use render_engine::glam::{EulerRot, Mat4, Quat, Vec3};
use render_engine::world::World;
use siege_sim::Doing;
use std::collections::HashMap;

/// A figure's limbs, in the order a [`Pose`] has them; a limb hangs on one before it.
pub const LIMBS: [&str; 11] = [
    "hips", "chest", "head", "arm.l", "arm.r", "hand.l", "hand.r", "thigh.l", "thigh.r", "shin.l",
    "shin.r",
];

/// How far every limb is turned, and how far the hips are from where they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub turns: [Quat; LIMBS.len()],
    pub root: Vec3,
}

impl Pose {
    pub const STILL: Self = Self {
        turns: [Quat::IDENTITY; LIMBS.len()],
        root: Vec3::ZERO,
    };

    /// The pose `share` of the way from the second to the third of four that follow each other, on
    /// a curve through them; the first or the last may only stand for one that is not there (`ends`).
    pub fn through([a, b, c, d]: [&Self; 4], share: f32, ends: [bool; 2]) -> Self {
        if share == 0.0 {
            return *b;
        }
        let (t, u) = (share, 1.0 - share);
        let mut weights = [
            -0.5 * t * u * u,
            1.0 + t * t * (1.5 * t - 2.5),
            1.0 + u * u * (1.5 * u - 2.5),
            -0.5 * u * t * t,
        ];
        // Where nothing comes before or after, it goes on as it goes.
        if ends[0] {
            weights = [
                0.0,
                weights[1] + 2.0 * weights[0],
                weights[2] - weights[0],
                weights[3],
            ];
        }
        if ends[1] {
            weights = [
                weights[0],
                weights[1] - weights[3],
                weights[2] + 2.0 * weights[3],
                0.0,
            ];
        }
        Self {
            turns: std::array::from_fn(|i| {
                let near = b.turns[i];
                let turns = [a, b, c, d].map(|pose| {
                    let turn = pose.turns[i];
                    if turn.dot(near) < 0.0 { -turn } else { turn }
                });
                let sum = turns
                    .iter()
                    .zip(weights)
                    .map(|(&turn, weight)| turn * weight);
                sum.fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |all, one| all + one)
                    .normalize()
            }),
            root: a.root * weights[0]
                + b.root * weights[1]
                + c.root * weights[2]
                + d.root * weights[3],
        }
    }

    /// This pose with the arms of `other`.
    pub fn with_the_arms_of(mut self, other: &Self) -> Self {
        for (index, limb) in LIMBS.iter().enumerate() {
            if limb.starts_with("arm") || limb.starts_with("hand") {
                self.turns[index] = other.turns[index];
            }
        }
        self
    }

    /// The pose `share` of the way to `other`.
    pub fn towards(&self, other: &Self, share: f32) -> Self {
        if share == 1.0 {
            return *other;
        }
        if share == 0.0 {
            return *self;
        }
        Self {
            turns: std::array::from_fn(|i| self.turns[i].slerp(other.turns[i], share)),
            root: self.root.lerp(other.root, share),
        }
    }
}

/// A movement, as poses the same time apart from its beginning to its end.
#[derive(Clone)]
pub struct Clip {
    pub seconds: f32,
    pub loops: bool,
    /// How far one goes in it, for one that goes somewhere (metres).
    pub stride: f32,
    pub poses: Vec<Pose>,
}

impl Clip {
    /// The pose at a share of its time; past its end it begins anew or stays.
    pub fn at(&self, share: f32) -> Pose {
        let share = if self.loops {
            share.rem_euclid(1.0)
        } else {
            share.clamp(0.0, 1.0)
        };
        let last = self.poses.len() - 1;
        #[allow(clippy::cast_precision_loss)]
        let at = share * last as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (at as usize).min(last);
        let next = (index + 1).min(last);
        if last < 3 {
            return self.poses[index].towards(&self.poses[next], at.fract());
        }
        // Through the poses in a curve, not from one to the next: limbs do not change their
        // minds thirty times a second.
        let (before, after) = if self.loops {
            ((index + last - 1) % last, (index + 2) % last)
        } else {
            (index.saturating_sub(1), (index + 2).min(last))
        };
        Pose::through(
            [before, index, next, after].map(|i| &self.poses[i]),
            at.fract(),
            [index, last - next].map(|left| !self.loops && left == 0),
        )
    }
}

/// A part of a figure or a piece: what it hangs on, where, and its mesh near and far.
#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    /// Where its joint is, from its parent's.
    pub origin: Vec3,
    pub looks: [Option<Layer>; 2],
}

/// See the module.
pub struct Folk {
    pieces: HashMap<String, Vec<Node>>,
    clips: HashMap<String, Clip>,
}

/// Every piece the game draws.
pub const PIECES: [&str; 18] = [
    "person.archer",
    "person.guard",
    "person.gunner",
    "person.crew-1",
    "person.crew-2",
    "thrower.base",
    "thrower.stock",
    "thrower.wreck",
    "bolt",
    "arrow",
    "mantlet.whole",
    "mantlet.pierced",
    "hides.1",
    "hides.2",
    "hides.3",
    "hides.4",
    "barricade",
    "prop",
];

/// What belongs to a siege tower: the pieces of asset-tooling's `siege-tower` kit, and what stands
/// for a figure of it until there is that kit. A storey, what hangs before it and what is left of
/// it are 1 high and stretched to the tower's.
pub const TOWER_PIECES: [&str; 18] = [
    "person.stormer",
    "tower.base",
    "tower.wheel",
    "tower.storey-whole",
    "tower.storey-holed",
    "tower.storey-staved",
    "tower.storey-burnt",
    "tower.top-whole",
    "tower.top-burnt",
    "tower.bridge",
    "tower.hides-1",
    "tower.hides-2",
    "tower.hides-3",
    "tower.curtain-1",
    "tower.curtain-2",
    "tower.curtain-3",
    "arrow.fire",
    "pot",
];
/// The movements it brings, and those that stand for them.
pub const TOWER_CLIPS: [(&str, &str); 3] = [("climb", "wind"), ("cross", "run"), ("fight", "work")];

/// The clip of everything a person does.
pub const fn clip_of(doing: Doing) -> &'static str {
    match doing {
        Doing::Watch => "watch",
        Doing::Walk => "walk",
        Doing::Run => "run",
        Doing::Carry => "carry",
        Doing::Draw => "draw",
        Doing::Loose => "loose",
        Doing::Duck => "duck",
        Doing::Work => "work",
        Doing::Wind => "wind",
        Doing::Push => "push",
        Doing::Heave => "heave",
        Doing::Climb => "climb",
        Doing::Cross => "cross",
        Doing::Fight => "fight",
        Doing::Reel => "reel",
        Doing::Fall => "fall",
        Doing::Lie => "lie",
        Doing::Yield => "yield",
    }
}

impl Folk {
    /// From a kit's pieces and clips, by their names.
    pub fn new(pieces: HashMap<String, Vec<Node>>, clips: HashMap<String, Clip>) -> Self {
        Self { pieces, clips }
    }

    /// Adds what a siege tower needs and is not there yet, as far as another kit has it.
    pub fn with_a_tower(
        mut self,
        world: &mut World,
        palette: &Palette,
        tower: Option<Self>,
    ) -> Self {
        if let Some(tower) = tower {
            self.pieces.extend(tower.pieces);
            self.clips.extend(tower.clips);
        }
        for name in TOWER_PIECES {
            if self.pieces.contains_key(name) {
                continue;
            }
            let parts = match name {
                "person.stormer" => self.piece("person.crew-1").to_vec(),
                _ => vec![thing_of(world, palette, name)],
            };
            self.pieces.insert(name.to_owned(), parts);
        }
        for (name, like) in TOWER_CLIPS {
            if !self.clips.contains_key(name) {
                let clip = self.clips[like].clone();
                self.clips.insert(name.to_owned(), clip);
            }
        }
        self
    }

    pub fn standin(world: &mut World, palette: &Palette) -> Self {
        let mut pieces = HashMap::new();
        for (name, colours) in PEOPLE {
            pieces.insert(
                format!("person.{name}"),
                person(world, palette, name, colours),
            );
        }
        for name in PIECES
            .into_iter()
            .filter(|name| !name.starts_with("person."))
        {
            pieces.insert(name.to_owned(), vec![thing_of(world, palette, name)]);
        }
        let clips = POSES.map(|(name, pose)| {
            let clip = Clip {
                seconds: 1.0,
                loops: true,
                stride: 0.0,
                poses: vec![still(pose)],
            };
            (name.to_owned(), clip)
        });
        Self {
            pieces,
            clips: clips.into_iter().collect(),
        }
    }

    /// Teaches everybody more movements.
    pub fn learn(&mut self, clips: HashMap<String, Clip>) {
        self.clips.extend(clips);
    }

    /// A movement by its name, if they know it.
    pub fn movement(&self, name: &str) -> Option<&Clip> {
        self.clips.get(name)
    }

    pub fn clip(&self, doing: Doing) -> &Clip {
        &self.clips[clip_of(doing)]
    }

    /// The parts of a piece by its name, for whoever draws it.
    pub fn piece(&self, name: &str) -> &[Node] {
        self.pieces.get(name).map_or(&[], Vec::as_slice)
    }
}

/// Something of timber.
fn thing_of(world: &mut World, palette: &Palette, name: &str) -> Node {
    let mut shape = Shaper::new(1.6);
    if name.starts_with("tower.") {
        tower_piece(&mut shape, name);
    } else {
        thing(&mut shape, name);
    }
    whole(Layer {
        mesh: world.add_mesh(&shape.finish()),
        material: palette.timber,
    })
}

/// A piece of a siege tower, its front along +X.
fn tower_piece(shape: &mut Shaper, name: &str) {
    use siege_sim::engine::tower::{AXLES, BASE, HALF, PLANK, WHEEL};
    let v = Vec3::new;
    let (long, wide) = (HALF.1, HALF.0);
    let name = name.trim_start_matches("tower.");
    let burnt = name.ends_with("burnt");
    let hides = name.starts_with("hides") || name.starts_with("curtain");
    if burnt {
        shape.tint(Vec3::splat(0.12));
    } else if hides {
        shape.tint(v(0.75, 0.55, 0.45));
    }
    let mut put = |from: Vec3, to: Vec3| {
        let place = Mat4::from_translation((from + to) / 2.0);
        shape.block(place, (to - from).abs() / 2.0, 0.015, 0.02, 3);
    };
    let layers = f32::from(name.as_bytes()[name.len() - 1].wrapping_sub(b'0').min(3));
    if name == "base" {
        for z in [-wide, wide] {
            put(v(-long, 0.72, z - 0.13), v(long, BASE, z + 0.13));
        }
        for x in [-AXLES, 0.0, AXLES] {
            put(v(x - 0.12, 0.4, -wide), v(x + 0.12, 0.6, wide));
        }
        put(v(-long, BASE - 0.08, -wide), v(long, BASE, wide));
    } else if name == "wheel" {
        shape.bar(v(0.0, 0.0, -0.1), v(0.0, 0.0, 0.1), (WHEEL, WHEEL), 14);
    } else if name.starts_with("storey") {
        for x in [-long + 0.1, long - 0.1] {
            for z in [-wide + 0.1, wide - 0.1] {
                put(v(x - 0.1, 0.0, z - 0.1), v(x + 0.1, 1.0, z + 0.1));
            }
        }
        put(v(-long, 0.95, -wide), v(long, 1.0, wide));
        // Boards in front and at the sides, fewer the worse it is.
        let gaps: &[usize] = match name {
            "storey-whole" => &[],
            "storey-holed" => &[3],
            "storey-staved" => &[1, 2, 3, 4],
            _ => &[1, 3, 5],
        };
        for i in (0..7usize).filter(|i| !gaps.contains(i)) {
            #[allow(clippy::cast_precision_loss)]
            let at = (i as f32 - 3.0) / 3.5;
            put(
                v(long - 0.06, 0.0, at * wide - 0.21),
                v(long, 1.0, at * wide + 0.21),
            );
            for z in [-wide, wide] {
                put(
                    v(at * long - 0.27, 0.0, z - 0.03),
                    v(at * long + 0.27, 1.0, z + 0.03),
                );
            }
        }
    } else if name.starts_with("top") {
        for z in [-wide, wide] {
            put(v(-long, 0.0, z - 0.05), v(long, 0.9, z + 0.05));
        }
        put(v(-long, 0.0, -wide), v(-long + 0.1, 0.9, wide));
    } else if name == "bridge" {
        for z in [-0.88, -0.44, 0.0, 0.44, 0.88f32] {
            put(v(0.0, -0.06, z - 0.2), v(2.0 * PLANK.2, 0.0, z + 0.2));
        }
        for x in [0.3, 1.6, 2.9] {
            put(v(x - 0.08, -0.12, -PLANK.0), v(x + 0.08, -0.06, PLANK.0));
        }
    } else if name.starts_with("hides") {
        let thick = 0.03 + 0.03 * layers;
        put(v(long, 0.02, -wide), v(long + thick, 0.98, wide));
        for z in [-1.0f32, 1.0] {
            let at = z * (wide + 0.03 + thick / 2.0);
            put(
                v(-long, 0.02, at - thick / 2.0),
                v(long, 0.98, at + thick / 2.0),
            );
        }
    } else {
        // Hung behind and beside, over those who push.
        let low = BASE + 0.1 - (0.35 * layers).min(0.95);
        for z in [-wide - 0.05, wide + 0.05] {
            put(v(-3.2, low, z - 0.03), v(2.0, BASE + 0.9, z + 0.03));
        }
        put(v(-long - 1.43, low, -1.5), v(-long - 1.37, BASE + 0.9, 1.5));
    }
}

/// A piece of one part.
fn whole(look: Layer) -> Node {
    Node {
        name: String::new(),
        parent: None,
        origin: Vec3::ZERO,
        looks: [Some(look); 2],
    }
}

/// Coat, sleeves, legs and what is on the head.
type Colours = [[f32; 3]; 4];
const RED: [f32; 3] = [0.48, 0.03, 0.025];
const MAIL: [f32; 3] = [0.28, 0.30, 0.33];
const LINEN: [f32; 3] = [0.58, 0.50, 0.36];
const BLUE: [f32; 3] = [0.03, 0.10, 0.34];
const BROWN: [f32; 3] = [0.10, 0.06, 0.035];
const LEATHER: [f32; 3] = [0.24, 0.11, 0.045];
const STRAW: [f32; 3] = [0.62, 0.46, 0.18];
const SKIN: [f32; 3] = [0.55, 0.32, 0.20];
const WHITE: [f32; 3] = [0.85, 0.83, 0.78];
const YEW: [f32; 3] = [0.40, 0.20, 0.07];
const PEOPLE: [(&str, Colours); 5] = [
    ("archer", [RED, LINEN, BROWN, MAIL]),
    ("guard", [RED, MAIL, MAIL, MAIL]),
    ("gunner", [LEATHER, RED, BROWN, LEATHER]),
    ("crew-1", [BLUE, LINEN, BROWN, BLUE]),
    ("crew-2", [LINEN, LINEN, BROWN, STRAW]),
];

/// The hips, the waist, the neck, the shoulders and the elbows, and how far to the side legs and
/// arms are: as high as the kit has them (metres).
const HIP: f32 = 0.94;
const KNEE: f32 = 0.50;
const WAIST: f32 = 0.98;
const NECK: f32 = 1.50;
const SHOULDER: f32 = 1.42;
const ELBOW: f32 = 1.13;
const LEG: f32 = 0.105;
const ARM: f32 = 0.255;

fn person(world: &mut World, palette: &Palette, name: &str, colours: Colours) -> Vec<Node> {
    let [coat, sleeve, hose, hat] = colours;
    let mut nodes: Vec<Node> = Vec::new();
    let mut heights: Vec<Vec3> = Vec::new();
    let mut add = |name: &str, on: Option<&str>, joint: Vec3, boxes: &[(Vec3, Vec3, [f32; 3])]| {
        let mut shape = Shaper::new(1.0);
        for &(from, to, colour) in boxes {
            shape.tint(Vec3::from(colour));
            let place = Mat4::from_translation((from + to) / 2.0 - joint);
            shape.block(place, (to - from).abs() / 2.0, 0.02, 0.0, 0);
        }
        let look = Layer {
            mesh: world.add_mesh(&shape.finish()),
            material: palette.leaves,
        };
        let parent = on.and_then(|on| nodes.iter().position(|node| node.name == on));
        nodes.push(Node {
            name: name.to_owned(),
            parent,
            origin: joint - parent.map_or(Vec3::ZERO, |parent| heights[parent]),
            looks: [Some(look); 2],
        });
        heights.push(joint);
    };
    let v = Vec3::new;
    add(
        "hips",
        None,
        v(0.0, HIP, 0.0),
        &[(v(-0.15, 0.68, -0.21), v(0.15, 1.0, 0.21), coat)],
    );
    add(
        "chest",
        Some("hips"),
        v(0.0, WAIST, 0.0),
        &[(v(-0.13, 0.98, -0.21), v(0.13, 1.48, 0.21), coat)],
    );
    add(
        "head",
        Some("chest"),
        v(0.0, NECK, 0.0),
        &[
            (v(-0.09, 1.5, -0.08), v(0.10, 1.72, 0.08), SKIN),
            (v(-0.17, 1.68, -0.16), v(0.17, 1.80, 0.16), hat),
        ],
    );
    for (side, z) in [("l", -ARM), ("r", ARM)] {
        add(
            &format!("arm.{side}"),
            Some("chest"),
            v(0.0, SHOULDER, z),
            &[(v(-0.06, 1.12, z - 0.055), v(0.06, 1.47, z + 0.055), sleeve)],
        );
        add(
            &format!("hand.{side}"),
            Some(&format!("arm.{side}")),
            v(0.0, ELBOW, z),
            &[
                (v(-0.05, 0.88, z - 0.045), v(0.05, 1.14, z + 0.045), sleeve),
                (v(-0.05, 0.78, z - 0.04), v(0.05, 0.88, z + 0.04), SKIN),
            ],
        );
    }
    for (side, z) in [("l", -LEG), ("r", LEG)] {
        add(
            &format!("thigh.{side}"),
            Some("hips"),
            v(0.0, HIP, z),
            &[(v(-0.08, 0.48, z - 0.07), v(0.08, 0.94, z + 0.07), hose)],
        );
        add(
            &format!("shin.{side}"),
            Some(&format!("thigh.{side}")),
            v(0.0, KNEE, z),
            &[
                (v(-0.06, 0.07, z - 0.06), v(0.06, 0.52, z + 0.06), hose),
                (v(-0.07, 0.0, z - 0.06), v(0.16, 0.09, z + 0.06), BROWN),
            ],
        );
    }
    add(
        "hurt.head",
        Some("head"),
        v(0.0, NECK, 0.0),
        &[(v(-0.19, 1.62, -0.18), v(0.19, 1.83, 0.18), WHITE)],
    );
    if name == "archer" {
        add(
            "bow",
            Some("hand.l"),
            v(0.0, 0.8, -ARM),
            &[(v(-0.9, 0.79, -ARM - 0.02), v(0.9, 0.83, -ARM + 0.02), YEW)],
        );
    }
    nodes
}

/// The things around people, their fronts ahead along +X like the people's.
fn thing(shape: &mut Shaper, name: &str) {
    let v = Vec3::new;
    let mut put = |from: Vec3, to: Vec3| {
        let place = Mat4::from_translation((from + to) / 2.0);
        shape.block(place, (to - from).abs() / 2.0, 0.015, 0.02, 3);
    };
    let (group, more) = name.split_once('.').unwrap_or((name, ""));
    match (group, more) {
        ("thrower", "base") => {
            put(v(-0.6, 0.0, -0.12), v(0.6, 0.14, 0.12));
            put(v(-0.12, 0.0, -0.6), v(0.12, 0.14, 0.6));
            put(v(-0.1, 0.1, -0.1), v(0.1, PIVOT, 0.1));
        }
        ("thrower", _) => {
            // Its foot is where the stand's is; a wreck has its middle there.
            let y = if more == "stock" { PIVOT + 0.1 } else { 0.0 };
            put(v(-1.0, y - 0.08, -0.1), v(0.8, y + 0.08, 0.1));
            for (from, to) in [(0.25, 0.42), (-0.42, -0.25)] {
                put(v(0.45, y + from, -0.55), v(0.62, y + to, 0.55));
            }
            put(v(0.3, y - 0.03, -1.0), v(0.4, y + 0.05, 1.0));
        }
        ("bolt", _) => put(v(-0.55, -0.03, -0.03), v(0.65, 0.03, 0.03)),
        ("arrow", "fire") => {
            put(v(-0.45, -0.02, -0.02), v(0.55, 0.02, 0.02));
            put(v(0.3, -0.06, -0.06), v(0.5, 0.06, 0.06));
        }
        ("arrow", _) => put(v(-0.45, -0.02, -0.02), v(0.55, 0.02, 0.02)),
        ("pot", _) => put(v(-0.16, -0.18, -0.16), v(0.16, 0.18, 0.16)),
        ("mantlet", _) => {
            put(v(-0.05, -0.95, -1.15), v(0.05, 0.95, 1.15));
            put(v(-0.8, -0.95, -0.7), v(-0.7, 0.5, -0.6));
            put(v(-0.8, -0.95, 0.6), v(-0.7, 0.5, 0.7));
        }
        ("hides", steps) => {
            let low = 2.6 - 0.4 * steps.parse::<f32>().unwrap_or(1.0);
            for z in [-1.5, 1.5] {
                put(v(-2.8, low, z - 0.03), v(2.8, 2.6, z + 0.03));
            }
            for x in [-2.8, 2.8] {
                put(v(x - 0.03, low.max(1.6), -1.5), v(x + 0.03, 2.6, 1.5));
            }
        }
        ("barricade", _) => {
            for z in [-1.4, -0.7, 0.0, 0.7, 1.4] {
                put(v(-0.1, 0.0, z - 0.1), v(0.1, 2.0, z + 0.1));
            }
            for y in [0.3, 0.9, 1.5] {
                put(v(0.1, y - 0.13, -1.6), v(0.2, y + 0.13, 1.6));
            }
        }
        _ => shape.beam(
            v(-2.05, 0.08, 0.0),
            v(-0.05, 1.6, 0.0),
            0.2,
            0.2,
            Vec3::Y,
            1,
        ),
    }
}

/// How high over its deck the engine on a tower turns (metres).
pub const PIVOT: f32 = 1.02;

/// A still pose: degrees that hips, chest, head, arms, hands, thighs and shins swing ahead, left
/// before right, and how much lower the hips are.
type Still = ([f32; 11], f32);

const POSES: [(&str, Still); 15] = [
    (
        "watch",
        ([0., 0., 0., 4., 4., 16., 16., 3., -3., -3., -1.], 0.),
    ),
    (
        "walk",
        ([0., -5., 0., 20., -20., 20., 20., -24., 24., -8., -8.], 0.),
    ),
    (
        "run",
        (
            [0., -16., 8., 44., -44., 74., 74., -40., 40., -60., -10.],
            0.,
        ),
    ),
    (
        "carry",
        ([0., -8., 6., 30., 62., 40., 104., -24., 24., -8., -8.], 0.),
    ),
    (
        "draw",
        ([0., 0., 0., 90., 84., 2., 130., 14., -12., -8., -6.], 0.03),
    ),
    (
        "loose",
        ([0., 4., 0., 90., 60., 2., 96., 14., -12., -8., -6.], 0.03),
    ),
    (
        "duck",
        (
            [
                0., -50., -12., 128., 128., 112., 112., 104., 44., -122., -128.,
            ],
            0.46,
        ),
    ),
    (
        "work",
        (
            [0., -34., 14., 66., 72., 28., 10., 40., -12., -38., -24.],
            0.11,
        ),
    ),
    (
        "wind",
        (
            [0., -40., 14., 80., 80., 10., 10., 40., 6., -46., -30.],
            0.13,
        ),
    ),
    (
        "push",
        (
            [0., -34., 22., 96., 96., 22., 22., 24., -24., -8., -20.],
            0.,
        ),
    ),
    (
        "heave",
        (
            [0., -20., 10., 70., 70., 14., 14., 44., -28., -36., -8.],
            0.1,
        ),
    ),
    (
        "reel",
        (
            [-58., -8., 30., 74., 74., 10., 10., 62., 48., -90., -86.],
            0.47,
        ),
    ),
    (
        "fall",
        (
            [0., 12., 16., 120., 70., 28., 24., 58., -22., -52., -60.],
            0.,
        ),
    ),
    (
        "lie",
        (
            [88., -2., 6., 12., 38., 18., 30., 6., 26., -10., -44.],
            0.81,
        ),
    ),
    (
        "yield",
        ([0., -3., 10., 168., 168., 24., 24., 2., -2., 0., 0.], 0.),
    ),
];

fn still((degrees, lower): Still) -> Pose {
    Pose {
        turns: degrees.map(|by| Quat::from_euler(EulerRot::XYZ, 0.0, 0.0, by.to_radians())),
        root: Vec3::Y * -lower,
    }
}

/// Where every part of a posed piece is, its parts in order.
pub fn posed(nodes: &[Node], place: Mat4, pose: &Pose, out: &mut Vec<Mat4>) {
    out.clear();
    for node in nodes {
        let on = node.parent.map_or(place, |parent| out[parent]);
        let limb = LIMBS.iter().position(|limb| *limb == node.name);
        let turn = limb.map_or(Quat::IDENTITY, |limb| pose.turns[limb]);
        let root = if limb == Some(0) {
            pose.root
        } else {
            Vec3::ZERO
        };
        out.push(on * Mat4::from_rotation_translation(turn, node.origin + root));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_runs_through_its_poses() {
        let high = Pose {
            root: Vec3::Y,
            ..Pose::STILL
        };
        let mut clip = Clip {
            seconds: 1.0,
            loops: false,
            stride: 0.0,
            poses: vec![Pose::STILL, high],
        };
        assert!((clip.at(0.25).root.y - 0.25).abs() < 1e-6);
        assert!((clip.at(7.0).root.y - 1.0).abs() < 1e-6);
        clip.loops = true;
        assert!((clip.at(1.25).root.y - 0.25).abs() < 1e-6);
    }

    #[test]
    fn everybody_has_all_limbs_and_they_hang_together() {
        let mut world = World::mirrored();
        let kit = super::super::Kit::new(&mut world, &super::super::Kits::default());
        for (name, _) in PEOPLE {
            let nodes = kit.folk().piece(&format!("person.{name}"));
            for limb in LIMBS {
                assert!(nodes.iter().any(|node| node.name == limb), "{name} {limb}");
            }
            let mut places = Vec::new();
            posed(nodes, Mat4::IDENTITY, &Pose::STILL, &mut places);
            let head = nodes.iter().position(|node| node.name == "head").unwrap();
            assert!((places[head].w_axis.y - NECK).abs() < 1e-5);
        }
    }
}
