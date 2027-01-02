//! Castles from seeds. [`Castle::generate`] draws a plan (the ward's corners, how high and of
//! what the walls are, the towers, the gate and what stands inside) and has
//! [`crate::structure`]'s builders stack it. The same seed gives the same castle on every
//! machine.
//!
//! The ward is a polygon on a circle, so any whole number of blocks a side closes: four equal
//! pairs give a rectangle, anything else an irregular plan. Towers stand on its corners, walls
//! between them and the gatehouse in the middle of the side that looks along +Z.

use crate::garrison::GarrisonSpec;
use crate::hash::unit;
use crate::material::Material;
use crate::math::{Vector, turn};
use crate::moat::Moat;
use crate::mound::Mound;
use crate::scout::{Means, WayIn, through_a_thick_wall};
use crate::structure::{
    Blueprint, Courses, Frame, GAP, GATE_UNITS, PassageKind, Ring, Top, UNIT, hall_extents, side,
};

/// Blocks in one castle, at most: what a browser loads and draws without trouble. Asleep they
/// cost the simulation nothing.
pub const MOST_BLOCKS: usize = 2000;
/// Blocks that wake together, at most: one structure of a castle.
pub const MOST_IN_A_SECTION: usize = 400;

/// What the besiegers have brought to throw.
const STONES: u16 = 8;
/// How far the engine stands from the side it shoots at (metres).
const RANGE: f32 = 66.0;
/// Room left between what stands in the ward and the walls around it.
const YARD: f32 = 1.6;
/// Level ground before the gate of a castle on a mound: a ram's length and a little.
const FORECOURT: f32 = 7.2;
/// The hill of a castle that is to be out of a tower's reach (metres).
const HILL: f32 = 3.0;
/// How low the walls are of one that heavy stones are to have a chance at (courses).
const LOW: u16 = 4;
/// The square towers beside the gate, in blocks a side.
const FLANK: u16 = 2;

/// What a castle is built of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub walls: Material,
    pub towers: Material,
    pub roofs: Material,
}

/// How hard a castle is to take, chosen with it: what it is built of, how high, on what, how its
/// gate is closed and what its besieger has to spend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Difficulty {
    /// Soft stone, lower walls, hardly a rise, and more to spend.
    Easy,
    #[default]
    Normal,
    /// Hard stone, higher walls on a hill, a portcullis before heavier doors, and less to spend.
    Hard,
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Normal, Self::Hard];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|difficulty| difficulty.name().eq_ignore_ascii_case(name))
    }
}

/// A place the engine may stand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Station {
    /// The side of the castle it faces, by the compass (−Z is north).
    pub name: &'static str,
    pub foot: Vector,
    /// The heading that points at that side (radians).
    pub towards: f32,
    /// The wall or the gate straight ahead: an index into the passages.
    pub passage: usize,
}

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Castle {
    pub seed: u32,
    pub name: String,
    pub style: Style,
    pub structure: Blueprint,
    pub stations: Vec<Station>,
    pub difficulty: Difficulty,
    /// What is hard to take of it.
    pub strong: Strong,
    /// The stones its besieger gets.
    pub stones: u16,
    /// How many besiegers there are, for all engines together.
    pub company: u16,
    /// How long the day lasts (seconds).
    pub daylight: u16,
    /// Who holds it.
    pub garrison: GarrisonSpec,
    /// How much the gate bears, beside an ordinary one.
    pub gate_toughness: f32,
}

/// Draws numbers from a seed, one stream after the other.
struct Draw {
    seed: u64,
    stream: u64,
}

impl Draw {
    fn next(&mut self) -> f32 {
        self.stream += 1;
        unit(self.seed, self.stream)
    }

    fn chance(&mut self, share: f32) -> bool {
        self.next() < share
    }

    /// A whole number from `least` to `most`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn between(&mut self, least: u16, most: u16) -> u16 {
        least + (self.next() * f32::from(most - least + 1)) as u16
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        #[allow(clippy::cast_possible_truncation)]
        let index = self.between(0, from.len() as u16 - 1);
        from[usize::from(index)]
    }
}

/// What a castle's builders spent on. It never was enough for everything: every castle has a way in
/// that is easier than the others, and whoever finds it needs less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strong {
    /// Hard stone: a breach takes more stones than there are.
    pub walls: bool,
    /// A portcullis before heavier doors, and mostly water before both.
    pub gate: bool,
    /// Water before every wall, or a hill that falls away right under them: no way for a siege tower.
    pub ground: bool,
}

impl Strong {
    /// Two of the three.
    fn draw(draw: &mut Draw) -> Self {
        let weak = draw.between(0, 2);
        Self {
            walls: weak != 0,
            gate: weak != 1,
            ground: weak != 2,
        }
    }
}

/// The towers on the corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corner {
    Square(u16),
    Round(Ring),
}

impl Corner {
    /// From its middle to where a wall may begin.
    fn reach(self) -> f32 {
        match self {
            Self::Square(blocks) => side(blocks) / 2.0,
            Self::Round(ring) => ring.reach(),
        }
    }
}

/// What stands in the ward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Inner {
    Keep(u16),
    Hall,
}

impl Inner {
    fn extents(self) -> (f32, f32) {
        match self {
            Self::Keep(blocks) => (side(blocks) / 2.0, side(blocks) / 2.0),
            Self::Hall => hall_extents(),
        }
    }
}

/// The numbers a castle is stacked from.
#[derive(Clone, Debug)]
struct Plan {
    style: Style,
    corner: Corner,
    /// Wall units a side between the towers; the first side is the gate's.
    sides: Vec<u16>,
    /// Wall units between each gate tower and the corner.
    wings: u16,
    wall_courses: u16,
    tower_courses: Vec<u16>,
    tops: Vec<Top>,
    flank_courses: u16,
    inner: Inner,
    inner_courses: u16,
    mound: f32,
    strong: Strong,
}

impl Plan {
    /// The plan of `seed` before a difficulty has its way with it, and the castle's name.
    fn of(seed: u32) -> (String, Self) {
        let mut draw = Draw {
            seed: u64::from(seed) ^ 0x51e6_e000_0000_0000,
            stream: 0,
        };
        let name = name(&mut draw);
        (name, Self::draw(&mut draw))
    }

    fn draw(draw: &mut Draw) -> Self {
        use Material::{Brick, Granite, Limestone, Sandstone, Slate, Tile};
        let (walls, towers) = draw.pick(&[
            (Limestone, Limestone),
            (Limestone, Granite),
            (Sandstone, Sandstone),
            (Sandstone, Limestone),
            (Brick, Brick),
            (Brick, Sandstone),
            (Granite, Granite),
        ]);
        let style = Style {
            walls,
            towers,
            roofs: draw.pick(&[Slate, Tile]),
        };
        let corners = draw.pick(&[4u16, 4, 4, 5, 5, 6]);
        let wings = draw.between(1, 3) * 2;
        let gate = 2 * wings + 2 * (2 * FLANK + 1) + GATE_UNITS;
        let mut sides = vec![gate];
        let rectangle = corners == 4 && draw.chance(0.6);
        if rectangle {
            let deep = draw.between(9, 14) * 2;
            sides.extend([deep, gate, deep]);
        } else {
            let (least, most) = match corners {
                4 => (9, 13),
                5 => (7, 10),
                _ => (6, 8),
            };
            sides.extend((1..corners).map(|_| draw.between(least, most) * 2));
        }
        let corner = if rectangle && draw.chance(0.55) {
            Corner::Square(3)
        } else {
            Corner::Round(draw.pick(&Ring::ALL))
        };
        let wall_courses = draw.between(6, 10);
        let height = wall_courses + draw.between(2, 4);
        let roofed = draw.pick(&[0.0, 0.5, 1.0]);
        let mut tower_courses = Vec::new();
        let mut tops = Vec::new();
        for _ in 0..corners {
            tower_courses.push(height + draw.between(0, 1));
            tops.push(if draw.chance(roofed) {
                Top::Roof(style.roofs)
            } else {
                Top::Battlements
            });
        }
        Self {
            style,
            corner,
            sides,
            wings,
            wall_courses,
            tower_courses,
            tops,
            flank_courses: wall_courses.max(7) + draw.between(2, 3),
            inner: if draw.chance(0.45) {
                Inner::Hall
            } else {
                Inner::Keep(draw.between(4, 5))
            },
            inner_courses: height + draw.between(2, 3),
            mound: draw.pick(&[0.0, 0.0, 1.2, 2.0, 3.0]),
            strong: Strong::draw(draw),
        }
    }

    /// The plan as `difficulty` has it. The draws are the same, so a seed is the same castle at
    /// heart.
    fn hardened(mut self, difficulty: Difficulty) -> Self {
        use Material::{Brick, Granite, Limestone, Sandstone};
        let courses = |plan: &mut Self, by: fn(u16) -> u16| {
            for courses in [
                &mut plan.wall_courses,
                &mut plan.flank_courses,
                &mut plan.inner_courses,
            ]
            .into_iter()
            .chain(&mut plan.tower_courses)
            {
                *courses = by(*courses);
            }
        };
        self.style.walls = match (self.strong.walls, self.style.walls, difficulty) {
            (true, _, Difficulty::Easy) => Limestone,
            (true, Granite | Limestone, _) | (true, _, Difficulty::Hard) => Granite,
            (true, ..) => Limestone,
            (false, Brick, _) => Brick,
            (false, ..) => Sandstone,
        };
        if self.strong.walls {
            self.style.towers = self.style.walls;
        }
        match difficulty {
            Difficulty::Easy => {
                if self.wall_courses > 7 {
                    courses(&mut self, |courses| courses - 2);
                }
                self.mound = self.mound.min(1.2);
            }
            Difficulty::Normal => {}
            Difficulty::Hard => {
                if self.wall_courses < 10 {
                    courses(&mut self, |courses| courses + 1);
                }
                if self.mound > 0.0 {
                    self.mound = (self.mound + 1.0).min(3.0);
                }
            }
        }
        // Strong walls are thick; weak ones are not even high. Weak ground is level.
        if !self.strong.walls && self.wall_courses > 8 {
            courses(&mut self, |courses| courses - 2);
        }
        if !self.strong.ground {
            self.mound = 0.0;
        } else if !self.strong.gate {
            // The way to a weak gate goes up as well.
            self.mound = self.mound.min(1.2);
        }
        self
    }

    /// The plan as the lord of a march's end has it: see [`Castle::seat`].
    fn hardened_but_for(mut self, way: WayIn, difficulty: Difficulty) -> Self {
        self.strong = Strong {
            walls: true,
            gate: way != WayIn::Gate,
            ground: true,
        };
        self = self.hardened(difficulty);
        self.mound = HILL;
        self.style.walls = Material::Granite;
        self.style.towers = Material::Granite;
        if way == WayIn::Wall {
            let by = self.wall_courses - LOW;
            self.wall_courses -= by;
            self.flank_courses -= by;
            self.inner_courses -= by;
            for courses in &mut self.tower_courses {
                *courses -= by;
            }
        }
        self
    }

    /// The ward's corners, counter-clockwise from above, the gate's side first and square to +Z.
    fn corners(&self) -> Vec<Vector> {
        let lengths: Vec<f32> = self
            .sides
            .iter()
            .enumerate()
            .map(|(index, &units)| {
                // The gate's side has two towers and a bay in it, with air around them.
                let gaps = if index == 0 { 6.0 } else { 2.0 };
                f32::from(units) * UNIT + 2.0 * self.corner.reach() + gaps * GAP
            })
            .collect();
        // Opposite walls of a rectangle are as far apart at both ends.
        let lengths: Vec<f32> = if self.is_rectangle() {
            let deep = lengths[1].max(lengths[3]);
            vec![lengths[0], deep, lengths[0], deep]
        } else {
            lengths
        };
        // The circle through all corners: the angles its chords take add up to a full turn.
        let angle = |length: f32, radius: f32| 2.0 * libm::asinf((length / 2.0 / radius).min(1.0));
        let longest = lengths.iter().copied().fold(0.0, f32::max);
        let (mut small, mut large) = (longest / 2.0, lengths.iter().sum::<f32>());
        for _ in 0..40 {
            let radius = f32::midpoint(small, large);
            let sum: f32 = lengths.iter().map(|&length| angle(length, radius)).sum();
            if sum > std::f32::consts::TAU {
                small = radius;
            } else {
                large = radius;
            }
        }
        let radius = f32::midpoint(small, large);
        let mut turned = -angle(lengths[0], radius) / 2.0;
        let mut corners = Vec::new();
        for &length in &lengths {
            corners.push(turn(turned).rotate(Vector(0.0, 0.0, radius)));
            turned += angle(length, radius);
        }
        // Around the origin.
        #[allow(clippy::cast_precision_loss)]
        let middle = corners
            .iter()
            .fold(Vector::ZERO, |sum, &corner| sum + corner)
            * (1.0 / corners.len() as f32);
        corners.iter().map(|&corner| corner - middle).collect()
    }

    fn is_rectangle(&self) -> bool {
        matches!(self.sides[..], [a, b, c, d] if a == c && b == d)
    }

    fn stack(&self) -> (Blueprint, Vec<Vector>) {
        let Style {
            walls,
            towers,
            roofs,
        } = self.style;
        let up = Vector(0.0, self.mound, 0.0);
        let corners = self.corners();
        let mut it = Blueprint::default();
        for index in 0..corners.len() {
            let (from, to) = (corners[index], corners[(index + 1) % corners.len()]);
            let along = to - from;
            let yaw = libm::atan2f(-along.2, along.0);
            let frame = Frame {
                origin: (from + to) * 0.5 + up,
                yaw,
            };
            if index == 0 {
                self.gatehouse(&mut it, frame);
            } else {
                self.wall(&mut it, frame, self.sides[index]);
            }
        }
        for (index, &corner) in corners.iter().enumerate() {
            let (courses, top) = (self.tower_courses[index], self.tops[index]);
            // Turned like the side that begins there: a rectangle's towers are square to it.
            let along = corners[(index + 1) % corners.len()] - corner;
            let frame = Frame {
                origin: corner + up,
                yaw: libm::atan2f(-along.2, along.0),
            };
            match self.corner {
                Corner::Square(blocks) => it.tower(frame, towers, blocks, courses, top),
                Corner::Round(ring) => it.round_tower(frame, towers, ring, courses, top),
            }
        }
        let (inner, frame) = self.place_inner(&corners);
        let frame = frame.moved(up);
        match inner {
            Inner::Keep(blocks) => it.keep(frame, towers, blocks, self.inner_courses),
            Inner::Hall => it.hall(frame, walls, roofs, self.inner_courses),
        }
        (it, corners)
    }

    fn wall(&self, it: &mut Blueprint, frame: Frame, units: u16) {
        let courses = Courses::up_to(self.wall_courses);
        if self.strong.walls {
            it.thick_wall(frame, self.style.walls, units, courses);
        } else {
            it.wall(frame, self.style.walls, units, courses);
        }
    }

    /// The gate's side: a wing, a tower, the bay, a tower and the other wing.
    fn gatehouse(&self, it: &mut Blueprint, frame: Frame) {
        let bay = f32::from(GATE_UNITS) * UNIT / 2.0;
        let flank = side(FLANK) / 2.0;
        let wing = f32::from(self.wings) * UNIT / 2.0;
        it.gate_bay(
            frame,
            self.style.towers,
            self.wall_courses,
            self.strong.gate,
        );
        for side in [-1.0, 1.0] {
            // The towers stand forward, so the gate lies back between them.
            let tower = Vector(side * (bay + GAP + flank), 0.0, UNIT);
            it.tower(
                frame.moved(tower),
                self.style.towers,
                FLANK,
                self.flank_courses,
                Top::Battlements,
            );
            let wall = Vector(side * (bay + 2.0 * GAP + 2.0 * flank + wing), 0.0, 0.0);
            self.wall(it, frame.moved(wall), self.wings);
        }
    }

    /// What stands in the ward, and where: as far from the gate as it finds room, square to one
    /// of the walls. A plan without room for its hall gets a keep, and a small ward a small one.
    fn place_inner(&self, corners: &[Vector]) -> (Inner, Frame) {
        let edges: Vec<(Vector, Vector, f32)> = (0..corners.len())
            .map(|index| {
                let along = corners[(index + 1) % corners.len()] - corners[index];
                let yaw = libm::atan2f(-along.2, along.0);
                (corners[index], turn(yaw).rotate(Vector::Z), yaw)
            })
            .collect();
        let reach = self.corner.reach() + YARD;
        let fits = |inner: Inner, frame: Frame| {
            let (x, z) = inner.extents();
            let box_corners =
                [(-x, -z), (x, -z), (x, z), (-x, z)].map(|(x, z)| frame.at(Vector(x, 0.0, z)));
            box_corners.iter().all(|&at| {
                edges
                    .iter()
                    .all(|&(from, out, _)| (at - from).dot(out) < -(2.0 * UNIT + YARD))
            }) && corners.iter().all(|&tower| {
                let local = turn(-frame.yaw).rotate(tower - frame.origin).abs();
                let off = Vector((local.0 - x).max(0.0), 0.0, (local.2 - z).max(0.0));
                off.length() > reach
            })
        };
        for inner in [self.inner, Inner::Keep(4), Inner::Keep(3)] {
            for back in (0..12u8).rev() {
                for aside in [0i8, 1, -1, 2, -2, 3, -3, 4, -4] {
                    for &(_, _, yaw) in &edges {
                        let origin = Vector(f32::from(aside), 0.0, -f32::from(back) * 0.75);
                        let frame = Frame { origin, yaw };
                        if fits(inner, frame) {
                            return (inner, frame);
                        }
                    }
                }
            }
        }
        (Inner::Keep(3), Frame::default())
    }
}

impl Strong {
    /// Whether it is strong against those who go in this way.
    #[must_use]
    pub fn against(self, way: WayIn) -> bool {
        match way {
            WayIn::Wall => self.walls,
            WayIn::Gate => self.gate,
            WayIn::Over => self.ground,
        }
    }
}

impl Castle {
    /// The castle of `seed` at `difficulty`.
    #[must_use]
    pub fn generate(seed: u32, difficulty: Difficulty) -> Self {
        Self::build(seed, difficulty, None)
    }

    /// The castle of `seed` as somebody would have it who can have everything: with thick walls, a strong
    /// gate and a hill no tower gets up, but for what the crew that goes in this way knows how to deal with.
    #[must_use]
    pub fn seat(seed: u32, difficulty: Difficulty, but_for: WayIn) -> Self {
        Self::build(seed, difficulty, Some(but_for))
    }

    /// What the castle of `seed` is strong in at `difficulty`, without building it.
    #[must_use]
    pub fn strong_in(seed: u32, difficulty: Difficulty) -> Strong {
        Plan::of(seed).1.hardened(difficulty).strong
    }

    /// How likely a green crew that has these means gets through the walls of the castle of `seed`, if they are thick,
    /// without building it: at least so. Only one that is built lower for its many stones is likelier.
    pub(crate) fn through_its_walls(seed: u32, difficulty: Difficulty, means: Means) -> f32 {
        let plan = Plan::of(seed).1.hardened(difficulty);
        let top = Courses::up_to(plan.wall_courses).top();
        let timber = GarrisonSpec::of(difficulty, 1).timber;
        through_a_thick_wall(plan.style.walls, top, timber, means)
    }

    fn build(seed: u32, difficulty: Difficulty, but_for: Option<WayIn>) -> Self {
        let (name, mut plan) = Plan::of(seed);
        if let Some(way) = but_for {
            plan = plan.hardened_but_for(way, difficulty);
        } else {
            plan = plan.hardened(difficulty);
        }
        let (mut structure, mut corners) = plan.stack();
        // A plan with too many stones for the page is built lower.
        let too_many = |structure: &Blueprint| {
            structure.blocks.len() > MOST_BLOCKS
                || structure
                    .sections
                    .iter()
                    .any(|section| section.blocks.len() > MOST_IN_A_SECTION)
        };
        while too_many(&structure) && plan.wall_courses > 6 {
            plan.wall_courses -= 1;
            plan.flank_courses -= 1;
            plan.inner_courses -= 1;
            for courses in &mut plan.tower_courses {
                *courses -= 1;
            }
            (structure, corners) = plan.stack();
        }
        if plan.mound > 0.0 {
            // Room for the corner towers; before the gate, for a ram and those who work it.
            let margin = plan.corner.reach() + 1.2;
            let mut margins = vec![margin; corners.len()];
            margins[0] = margin.max(FORECOURT);
            structure.mound = Some(Mound {
                height: plan.mound,
                run: plan.mound * 2.4,
                outline: widened(&corners, &margins),
            });
        } else {
            // What has no hill has water.
            let engines = GarrisonSpec::of(difficulty, structure.stands.len()).throwers;
            let sure = quietest(seed, &structure, &corners, usize::from(engines));
            let open = open(seed, corners.len(), sure, plan.strong);
            let sides: Vec<bool> = open.map(|open| !open).collect();
            if sides.contains(&true) {
                structure.moat = Some(Moat {
                    outline: corners.clone(),
                    sides,
                });
            }
        }
        let stations = stations(&structure);
        // What is brought along is the same whatever stands there: the castle decides what it does.
        let (company, daylight, doors) = match difficulty {
            Difficulty::Easy => (24, 480, 0.85),
            Difficulty::Normal => (20, 300, 1.0),
            Difficulty::Hard => (20, 270, 1.15),
        };
        let gate_toughness = doors * if plan.strong.gate { 1.2 } else { 0.5 };
        Self {
            seed,
            name,
            style: plan.style,
            garrison: GarrisonSpec::of(difficulty, structure.stands.len()),
            structure,
            stations,
            difficulty,
            strong: plan.strong,
            stones: STONES,
            company,
            daylight,
            gate_toughness,
        }
    }
}

/// Which sides of a castle without a hill are dry: the gate's where the gate is not strong, or now and
/// then all the same, and of the others `sure` and some more, or none where the ground is strong.
/// Drawn apart from the rest of a seed.
fn open(seed: u32, sides: usize, sure: usize, strong: Strong) -> impl Iterator<Item = bool> {
    let drawn = move |side: usize| unit(u64::from(seed) ^ 0x3a7e_4d17, side as u64);
    (0..sides).map(move |side| match side {
        0 => !strong.gate || drawn(side) < 0.3,
        _ => !strong.ground && (side == sure || drawn(side) < 0.5),
    })
}

/// The side, but for the gate's, that is farthest from the engines on the towers.
fn quietest(seed: u32, structure: &Blueprint, corners: &[Vector], engines: usize) -> usize {
    let engines = crate::garrison::thrower::sites(structure, engines);
    let quiet = |side: usize| {
        let middle = (corners[side] + corners[(side + 1) % corners.len()]) * 0.5;
        let far = engines.iter().map(|engine| (engine.at - middle).length());
        far.fold(f32::INFINITY, f32::min)
    };
    // Where nothing is up there, any.
    let others = corners.len() - 1;
    let from = seed as usize % others;
    (0..others)
        .map(|side| 1 + (from + side) % others)
        .max_by(|&a, &b| quiet(a).total_cmp(&quiet(b)))
        .unwrap_or(1)
}

/// A convex outline with every side moved out by its margin.
fn widened(corners: &[Vector], margins: &[f32]) -> Vec<Vector> {
    let count = corners.len();
    let out = |index: usize| {
        let along = (corners[(index + 1) % count] - corners[index % count]).unit();
        Vector(-along.2, 0.0, along.0)
    };
    (0..count)
        .map(|index| {
            // Where the two sides that meet here meet again.
            let before = (index + count - 1) % count;
            let (one, other) = (out(before), out(index));
            let (a, b, cos) = (margins[before], margins[index], one.dot(other));
            let sin = 1.0 - cos * cos;
            corners[index] + one * ((a - b * cos) / sin) + other * ((b - a * cos) / sin)
        })
        .collect()
}

/// One place before every side, the gate's first.
fn stations(structure: &Blueprint) -> Vec<Station> {
    let mut stations: Vec<Station> = Vec::new();
    for (index, passage) in structure.passages.iter().enumerate() {
        let full = std::f32::consts::TAU;
        let same = |station: &Station| {
            let off = station.towards + passage.yaw;
            (off - (off / full).round() * full).abs() < 0.01
        };
        // The gate's wings share its place.
        if passage.kind == PassageKind::Tower || stations.iter().any(same) {
            continue;
        }
        let out = turn(passage.yaw).rotate(Vector::Z);
        let foot = passage.centre + out * RANGE;
        stations.push(Station {
            name: crate::stretch::wind(passage.yaw),
            foot: Vector(foot.0, 0.0, foot.2),
            towards: -passage.yaw,
            passage: index,
        });
    }
    stations
}

/// A castle's name.
fn name(draw: &mut Draw) -> String {
    const FIRST: [&str; 16] = [
        "Falken",
        "Hohen",
        "Raben",
        "Stein",
        "Wolfs",
        "Greifen",
        "Alten",
        "Eber",
        "Hirsch",
        "Drachen",
        "Linden",
        "Königs",
        "Rauhen",
        "Schwarzen",
        "Sonnen",
        "Adlers",
    ];
    const LAST: [&str; 10] = [
        "burg", "stein", "fels", "eck", "berg", "wart", "au", "tal", "hort", "brunn",
    ];
    let first = draw.pick(&FIRST);
    loop {
        let last = draw.pick(&LAST);
        if !first.to_lowercase().contains(last) {
            return format!("{first}{last}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_are_as_hard_as_their_plan_says() {
        let means = Means {
            people: crate::campaign::MOST_PEOPLE,
            stones: crate::campaign::MOST_STONES,
            ..Means::default()
        };
        for seed in 0..24 {
            let difficulty = Difficulty::ALL[seed as usize % 3];
            let castle = Castle::generate(seed, difficulty);
            assert_eq!(castle.strong, Castle::strong_in(seed, difficulty));
            if castle.strong.walls {
                let siege = crate::Siege::new(crate::Scenario::castle(seed, difficulty));
                let stands = siege.scout().with(means).open_to(WayIn::Wall);
                let planned = Castle::through_its_walls(seed, difficulty, means);
                assert!(planned < stands + 1e-3, "{seed}: {planned} for {stands}");
            }
        }
    }

    #[test]
    fn a_square_is_widened_on_every_side() {
        let square = [(-2.0, 2.0), (2.0, 2.0), (2.0, -2.0), (-2.0, -2.0)];
        let square = square.map(|(x, z)| Vector(x, 0.0, z));
        let wide = widened(&square, &[1.0; 4]);
        for (at, was) in wide.iter().zip(square) {
            assert!((*at - was * 1.5).length() < 1e-5, "{at:?}");
        }
    }
}
