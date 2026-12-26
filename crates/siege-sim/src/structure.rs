//! Structures as data: a [`Blueprint`] lists the blocks to stack, the passages a breach may open,
//! the gate, the standard and the ground they stand on. The builders here stack walls, towers and
//! a gate bay; [`crate::castle`] puts them together.

use crate::material::Material;
use crate::math::{Quaternion, Vector, turn};
use crate::moat::Moat;
use crate::mound::Mound;
use crate::parts::Part;

/// Blocks are this much narrower than their place in the bond on each side, so neighbours in a
/// course do not start pressed together.
pub const JOINT: f32 = 0.004;
/// The masonry's unit: a stretcher is `2 × 1 × 1` of them.
pub const UNIT: f32 = 0.6;
/// Air between two structures side by side: each falls on its own, and only what is hit wakes.
pub const GAP: f32 = 0.05;

/// A merlon's half extents.
const MERLON: Vector = match Part::Merlon.spec().boxes {
    [only] => only.half,
    _ => panic!("a merlon is one box"),
};

/// How far merlons stand back from the wall's face, so that they do not rest on its very edge.
/// Further, and those of round towers would touch the corners of the deck.
const SET_BACK: f32 = 0.015;

/// One block at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub part: Part,
    pub material: Material,
    /// Where the part's origin is.
    pub position: Vector,
    /// The turn about +Y (radians). At 0 the part's face looks along +Z.
    pub yaw: f32,
    pub place: Place,
}

/// Where a block is in its wall, for whoever draws it: a wall is one piece of masonry to look at,
/// whatever blocks it falls into. The simulation makes nothing of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place {
    /// How many units along its face the block begins, seen from outside from left to right; in a
    /// round tower, how many blocks.
    pub along: u16,
    /// Its course, from the ground.
    pub course: u16,
    pub trim: Trim,
    /// Which of its ends shows, seen from outside.
    pub corner: Corner,
}

/// What a block is dressed as beyond its wall's plain masonry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Trim {
    #[default]
    Plain,
    /// The wall's spreading foot.
    Plinth,
    /// The course the battlements or a roof stand on.
    String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Corner {
    #[default]
    None,
    Left,
    Right,
    Both,
}

impl Place {
    /// The dress of `course` in a wall of so many.
    fn at(along: u16, course: u16, courses: Courses) -> Self {
        Self {
            along,
            course,
            trim: match course {
                top if top + 1 == courses.to => Trim::String,
                0 => Trim::Plinth,
                _ => Trim::Plain,
            },
            corner: Corner::None,
        }
    }
}

/// A stretch of a castle a storming party would go through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub kind: PassageKind,
    /// The middle of its foot.
    pub centre: Vector,
    /// Its outer side looks along +Z turned by this.
    pub yaw: f32,
    /// Half its length, along the wall.
    pub half_length: f32,
    /// Half the depth, through the wall, in which stones in the way count.
    pub half_depth: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageKind {
    Wall,
    Tower,
    Gate,
}

/// What closes the gate, as indices into the blocks: two door leaves, each hinged to a block of
/// the pier beside it, the bar behind them and perhaps a portcullis before them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// (leaf, pier block).
    pub leaves: [(usize, usize); 2],
    pub bar: usize,
    pub portcullis: Option<usize>,
    /// The middle of its sill, its outer side towards +Z of the frame.
    pub frame: Frame,
    /// The section it is in: an index into the sections.
    pub section: usize,
}

/// Blocks that belong together and touch nothing else.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: &'static str,
    pub blocks: std::ops::Range<usize>,
}

/// A place on a structure where somebody can stand and look out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The section it is on: an index into the sections.
    pub section: usize,
    /// Where the feet are.
    pub at: Vector,
    /// Out is along +Z turned by this.
    pub yaw: f32,
    pub kind: Footing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    /// On top of a wall, behind its battlements.
    Walk,
    /// On a tower's timber deck.
    Deck,
    /// Under a tower's roof, which has to be there.
    Loft,
}

/// A hollow tower: people go up and down in it, and through it from wall to wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaft {
    pub section: usize,
    /// The middle of its foot.
    pub foot: Vector,
    /// From its middle to its outer face, about.
    pub reach: f32,
    /// The top of its masonry over its foot.
    pub top: f32,
    /// It is part of the curtain, not of what stands in the ward.
    pub curtain: bool,
}

/// Everything that stands on the field before the first shot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blueprint {
    pub blocks: Vec<Block>,
    pub sections: Vec<Section>,
    pub passages: Vec<Passage>,
    pub stands: Vec<Stand>,
    pub shafts: Vec<Shaft>,
    pub gate: Option<Gate>,
    /// Where the defenders' standard stands (its foot).
    pub standard: Option<Vector>,
    /// The section that carries it: an index into the sections.
    pub carrier: Option<usize>,
    /// The rise it all stands on; none on level ground.
    pub mound: Option<Mound>,
    /// The water before it, on level ground.
    pub moat: Option<Moat>,
}

/// Where a structure stands: its own +X runs along it and +Z looks out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub origin: Vector,
    pub yaw: f32,
}

impl Frame {
    #[must_use]
    pub fn at(self, local: Vector) -> Vector {
        self.origin + self.orientation().rotate(local)
    }

    #[must_use]
    pub fn orientation(self) -> Quaternion {
        turn(self.yaw)
    }

    /// The frame at `local` in this one.
    #[must_use]
    pub fn moved(self, local: Vector) -> Self {
        Self {
            origin: self.at(local),
            ..self
        }
    }
}

/// How high the courses go: the first course's number and one past the last. Courses are
/// [`UNIT`] high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Courses {
    pub from: u16,
    pub to: u16,
}

impl Courses {
    #[must_use]
    pub const fn up_to(to: u16) -> Self {
        Self { from: 0, to }
    }

    fn each(self) -> std::ops::Range<u16> {
        self.from..self.to
    }

    /// The top's height above the ground.
    #[must_use]
    pub fn top(self) -> f32 {
        f32::from(self.to) * UNIT
    }
}

/// The middle height of a course.
fn middle(course: u16) -> f32 {
    (f32::from(course) + 0.5) * UNIT
}

/// How a round tower is made: this many blocks a course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    Eight,
    Ten,
    Twelve,
}

impl Ring {
    pub const ALL: [Self; 3] = [Self::Eight, Self::Ten, Self::Twelve];

    #[must_use]
    pub const fn blocks(self) -> u16 {
        match self {
            Self::Eight => 8,
            Self::Ten => 10,
            Self::Twelve => 12,
        }
    }

    const fn parts(self) -> [Part; 3] {
        match self {
            Self::Eight => [Part::Voussoir8, Part::DeckR8, Part::RoofR8],
            Self::Ten => [Part::Voussoir10, Part::DeckR10, Part::RoofR10],
            Self::Twelve => [Part::Voussoir12, Part::DeckR12, Part::RoofR12],
        }
    }

    /// From the middle to the inner face of its blocks, which meet there.
    #[must_use]
    pub fn inner(self) -> f32 {
        UNIT / libm::tanf(std::f32::consts::PI / f32::from(self.blocks()))
    }

    /// The radius of the circle around it.
    #[must_use]
    pub fn reach(self) -> f32 {
        libm::hypotf(self.inner() + UNIT, UNIT)
    }
}

/// What a tower carries on its top course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// Battlements around a timber deck.
    Battlements,
    Roof(Material),
}

/// How far under a roof's foot people stand in a loft (metres).
const UNDER_ROOF: f32 = 1.5;

/// How many merlons an edge `units` long carries.
fn merlons_on(units: u16) -> u16 {
    (units + 2) / 4
}

/// The units its merlons and the gaps between them leave over.
fn spare(units: u16) -> u16 {
    units - (merlons_on(units) * 4).saturating_sub(2).min(units)
}

/// The deck and the roof of a square tower `blocks` a side.
fn square_parts(blocks: u16) -> (Part, Option<Part>) {
    match blocks {
        0..=2 => (Part::DeckS2, Some(Part::RoofS2)),
        3 => (Part::DeckS3, Some(Part::RoofS3)),
        4 => (Part::DeckS4, None),
        _ => (Part::DeckS5, None),
    }
}

/// The side of a square tower `blocks` a side.
#[must_use]
pub fn side(blocks: u16) -> f32 {
    f32::from(2 * blocks + 1) * UNIT
}

impl Blueprint {
    /// A single curtain wall between two towers on level ground: small enough for the tests of
    /// what a stone does.
    #[must_use]
    pub fn practice_wall() -> Self {
        let mut blueprint = Self::default();
        let (units, blocks) = (24, 3);
        let half_length = f32::from(units) * UNIT / 2.0;
        blueprint.wall(
            Frame::default(),
            Material::Limestone,
            units,
            Courses::up_to(8),
        );
        for towards in [-1.0, 1.0] {
            let away = half_length + side(blocks) / 2.0 + GAP;
            let frame = Frame::default().moved(Vector(towards * away, 0.0, 0.0));
            blueprint.tower(frame, Material::Granite, blocks, 11, Top::Battlements);
        }
        blueprint.standard = Some(Vector(-3.6, 0.0, -6.0));
        blueprint
    }

    fn section(&mut self, name: &'static str, build: impl FnOnce(&mut Self)) {
        let from = self.blocks.len();
        build(self);
        self.sections.push(Section {
            name,
            blocks: from..self.blocks.len(),
        });
    }

    /// The section stacked last is hollow and has stairs in it.
    fn shaft(&mut self, frame: Frame, reach: f32, courses: u16, curtain: bool) {
        self.shafts.push(Shaft {
            section: self.sections.len() - 1,
            foot: frame.origin,
            reach,
            top: f32::from(courses) * UNIT,
            curtain,
        });
    }

    fn passage(&mut self, kind: PassageKind, frame: Frame, half_length: f32, half_depth: f32) {
        self.passages.push(Passage {
            kind,
            centre: frame.origin,
            yaw: frame.yaw,
            half_length,
            half_depth,
        });
    }

    /// Stacks a wall `units` long and two units thick around `frame`, with merlons on its outer
    /// edge.
    pub fn wall(&mut self, frame: Frame, material: Material, units: u16, courses: Courses) {
        self.section("wall", |it| {
            it.masonry(frame, material, units, courses, false);
        });
        let half_length = f32::from(units) * UNIT / 2.0;
        self.passage(PassageKind::Wall, frame, half_length, UNIT);
    }

    /// The same half as thick again, towards the ward.
    pub fn thick_wall(&mut self, frame: Frame, material: Material, units: u16, courses: Courses) {
        self.section("wall", |it| {
            it.masonry(frame, material, units, courses, true);
        });
        let half_length = f32::from(units) * UNIT / 2.0;
        let middle = frame.moved(Vector(0.0, 0.0, -UNIT / 2.0));
        self.passage(PassageKind::Wall, middle, half_length, 1.5 * UNIT);
    }

    /// English bond: a course of paired stretchers, then a course of headers that tie both faces
    /// together. In a thick wall headers and stretchers change places from course to course, so that
    /// the headers tie its middle to one face and then to the other.
    fn masonry(
        &mut self,
        frame: Frame,
        material: Material,
        units: u16,
        courses: Courses,
        thick: bool,
    ) {
        let start = -f32::from(units) * UNIT / 2.0;
        // A stone's middle, `wide` units long and starting `from` units along.
        let along = |from: u16, wide: f32| start + (f32::from(from) + wide / 2.0) * UNIT;
        for course in courses.each() {
            let y = middle(course);
            if course % 2 == 0 {
                // Under merlons that would each stand on one stretcher, it starts with a half.
                let first = u16::from(course + 1 == courses.to && spare(units) == 0);
                for from in (0..first).chain((first..units).step_by(2)) {
                    let (part, wide) = if from >= first && from + 1 < units {
                        (Part::Stretcher, 2.0)
                    } else {
                        (Part::Half, 1.0)
                    };
                    // The back's stones look inwards.
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let behind = units - from - wide as u16;
                    let faces = [(0.5, 0.0, from), (-0.5, std::f32::consts::PI, behind)];
                    for (z, yaw, begins) in faces.into_iter().take(if thick { 1 } else { 2 }) {
                        let at = Vector(along(from, wide), y, z * UNIT);
                        let place = Place::at(begins, course, courses);
                        self.placed(frame, part, material, at, yaw, place);
                    }
                }
                if thick {
                    for from in 0..units {
                        let at = Vector(along(from, 1.0), y, -UNIT);
                        let place = Place::at(units - 1 - from, course, courses);
                        let yaw = std::f32::consts::PI;
                        self.placed(frame, Part::Header, material, at, yaw, place);
                    }
                }
            } else {
                for from in 0..units {
                    let at = Vector(along(from, 1.0), y, 0.0);
                    let place = Place::at(from, course, courses);
                    self.placed(frame, Part::Header, material, at, 0.0, place);
                }
                for from in (0..units).step_by(2).filter(|_| thick) {
                    let (part, wide) = if from + 1 < units {
                        (Part::Stretcher, 2)
                    } else {
                        (Part::Half, 1)
                    };
                    let at = Vector(along(from, f32::from(wide)), y, -1.5 * UNIT);
                    let place = Place::at(units - from - wide, course, courses);
                    self.placed(frame, part, material, at, std::f32::consts::PI, place);
                }
            }
        }
        self.merlons(units, |it, from| {
            let at = Vector(
                start + (from + 1.0) * UNIT,
                courses.top() + MERLON.1,
                UNIT - MERLON.2 - SET_BACK,
            );
            it.block(frame, Part::Merlon, material, at, 0.0);
        });
        // One behind every merlon and one in every gap between them.
        let section = self.sections.len();
        let places = (units.saturating_sub(spare(units)) / 2).max(1);
        for place in 0..places {
            let from = f32::from(spare(units)) / 2.0 + 1.0 + 2.0 * f32::from(place);
            self.stands.push(Stand {
                section,
                at: frame.at(Vector(start + from * UNIT, courses.top(), -0.3 * UNIT)),
                yaw: frame.yaw,
                kind: Footing::Walk,
            });
        }
    }

    /// The stands of a tower's top: `count` around its middle, `out` from it.
    fn lookouts(&mut self, frame: Frame, (count, out): (u16, f32), up: f32, kind: Footing) {
        let section = self.sections.len();
        for place in 0..count {
            let yaw = std::f32::consts::TAU * (f32::from(place) + 0.5) / f32::from(count);
            let at = turn(yaw).rotate(Vector(0.0, 0.0, out)) + Vector(0.0, up, 0.0);
            self.stands.push(Stand {
                section,
                at: frame.at(at),
                yaw: frame.yaw + yaw,
                kind,
            });
        }
    }

    /// Calls `place` with where each merlon of an edge `units` long starts: two units long, with
    /// two between them and the same left over at both ends. A merlon has to stand across a joint: end
    /// to end on a single block it rocks that block loose and falls.
    fn merlons(&mut self, units: u16, mut place: impl FnMut(&mut Self, f32)) {
        let count = merlons_on(units);
        let left = spare(units);
        for merlon in 0..count {
            place(self, f32::from(left) / 2.0 + f32::from(merlon * 4));
        }
    }

    /// Stacks a square hollow tower.
    pub fn tower(&mut self, frame: Frame, material: Material, blocks: u16, courses: u16, top: Top) {
        self.section("tower", |it| {
            it.keep_ring(frame, material, [blocks; 2], courses);
            it.crown_square(frame, material, blocks, courses, top);
        });
        let half = side(blocks) / 2.0;
        self.shaft(frame, half, courses, true);
        self.passage(PassageKind::Tower, frame, half, half);
    }

    /// Rings one unit thick, `[across, deep]` blocks a side, the corners tied by turning every
    /// other course.
    fn keep_ring(&mut self, frame: Frame, material: Material, sides: [u16; 2], courses: u16) {
        let [across, deep] = sides.map(|blocks| (side(blocks) - UNIT) / 2.0);
        for course in 0..courses {
            let y = middle(course);
            // The pinwheel turns the other way on every other course, so joints never line up.
            let hand = if course % 2 == 0 { 1.0 } else { -1.0 };
            for (index, blocks) in sides.into_iter().enumerate() {
                for block in 0..blocks {
                    let part = if course % 4 == 3 && block == blocks / 2 {
                        Part::Loop
                    } else {
                        Part::Stretcher
                    };
                    let along = hand * ((f32::from(block) * 2.0 + 1.0) * UNIT - side(blocks) / 2.0);
                    let quarter = std::f32::consts::FRAC_PI_2;
                    let faces = if index == 0 {
                        [
                            (Vector(along, y, deep), 0.0),
                            (Vector(-along, y, -deep), 2.0 * quarter),
                        ]
                    } else {
                        [
                            (Vector(across, y, -along), quarter),
                            (Vector(-across, y, along), -quarter),
                        ]
                    };
                    // Seen from outside the first block of a side is its left one, or its right one
                    // where the pinwheel turns the other way.
                    let units = 2 * blocks + 1;
                    let begins = if hand > 0.0 {
                        2 * block
                    } else {
                        units - 2 * block - 2
                    };
                    let mut place = Place::at(begins, course, Courses::up_to(courses));
                    if block == 0 {
                        place.corner = if hand > 0.0 {
                            Corner::Left
                        } else {
                            Corner::Right
                        };
                    }
                    for (at, yaw) in faces {
                        self.placed(frame, part, material, at, yaw, place);
                    }
                }
            }
        }
    }

    fn crown_square(
        &mut self,
        frame: Frame,
        material: Material,
        blocks: u16,
        courses: u16,
        top: Top,
    ) {
        let height = f32::from(courses) * UNIT;
        let (deck, roof) = square_parts(blocks);
        if let (Top::Roof(cover), Some(roof)) = (top, roof) {
            self.block(frame, roof, cover, Vector(0.0, height, 0.0), 0.0);
            let out = side(blocks) / 2.0 - UNIT - 0.35;
            self.lookouts(frame, (4, out * 1.2), height - UNDER_ROOF, Footing::Loft);
            return;
        }
        self.deck(frame, deck, height);
        let units = 2 * blocks + 1;
        let edge = side(blocks) / 2.0;
        // The top course's blocks start at the corner or a unit from it, by its pinwheel's hand;
        // counted from the other end, the merlons stand across their joints.
        let level = u16::from(courses.is_multiple_of(2));
        let hand = if spare(units - 1) / 2 % 2 == level {
            -1.0
        } else {
            1.0
        };
        for quarter in 0..4u8 {
            let yaw = f32::from(quarter) * std::f32::consts::FRAC_PI_2;
            // One unit short of the next corner, where the next side's merlons begin.
            self.merlons(units - 1, |it, from| {
                let along = hand * ((from + 1.0) * UNIT - edge);
                let at =
                    turn(yaw).rotate(Vector(along, height + MERLON.1, edge - MERLON.2 - SET_BACK));
                it.block(frame, Part::Merlon, material, at, yaw);
            });
        }
    }

    fn deck(&mut self, frame: Frame, deck: Part, height: f32) {
        let thick = deck.single().map_or(0.1, |half| half.1);
        let at = Vector(0.0, height + thick, 0.0);
        self.block(frame, deck, Material::Timber, at, 0.0);
        let half = deck.single().map_or(1.0, |half| half.0);
        let around = if half < 1.3 { 4 } else { 8 };
        let ring = (around, half - 0.4);
        self.lookouts(frame, ring, height + 2.0 * thick, Footing::Deck);
    }

    /// Stacks a round hollow tower.
    pub fn round_tower(
        &mut self,
        frame: Frame,
        material: Material,
        ring: Ring,
        courses: u16,
        top: Top,
    ) {
        let [stone, deck, roof] = ring.parts();
        let step = std::f32::consts::TAU / f32::from(ring.blocks());
        let around = |place: f32, out: f32, y: f32| {
            let yaw = place * step;
            (
                turn(yaw).rotate(Vector(0.0, 0.0, out)) + Vector(0.0, y, 0.0),
                yaw,
            )
        };
        self.section("round tower", |it| {
            for course in 0..courses {
                let shift = f32::from(course % 2) / 2.0;
                for block in 0..ring.blocks() {
                    let place = f32::from(block) + shift;
                    let (at, yaw) = around(place, ring.inner() + UNIT / 2.0, middle(course));
                    let place = Place::at(block, course, Courses::up_to(courses));
                    it.placed(frame, stone, material, at, yaw, place);
                }
            }
            let height = f32::from(courses) * UNIT;
            if let Top::Roof(cover) = top {
                it.block(frame, roof, cover, Vector(0.0, height, 0.0), 0.0);
                let ring = (6, ring.inner() - 0.35);
                it.lookouts(frame, ring, height - UNDER_ROOF, Footing::Loft);
                return;
            }
            it.deck(frame, deck, height);
            // Across the joints of the top course.
            let shift = f32::from(courses % 2) / 2.0;
            for merlon in (0..ring.blocks()).step_by(2) {
                let (at, yaw) = around(
                    f32::from(merlon) + shift,
                    ring.inner() + UNIT - MERLON.2 - SET_BACK,
                    height + MERLON.1,
                );
                it.block(frame, Part::Merlon, material, at, yaw);
            }
        });
        self.shaft(frame, ring.reach(), courses, true);
        self.passage(PassageKind::Tower, frame, ring.reach(), ring.reach());
    }

    /// The bay between two gate towers, [`GATE_UNITS`] wide: piers, an arch, two barred leaves
    /// behind them, a portcullis between them if it has one, and the wall above.
    pub fn gate_bay(&mut self, frame: Frame, material: Material, courses: u16, portcullis: bool) {
        const PIER: u16 = 4;
        const ARCH: u16 = 6;
        let section = self.sections.len();
        let mut leaves = [(0, 0); 2];
        let (mut bar, mut grate) = (0, None);
        self.section("gate", |it| {
            let half = Part::Door.single().expect("a leaf is one box");
            for (index, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let mut post = 0;
                for course in 0..PIER {
                    if course == 2 {
                        post = it.blocks.len();
                    }
                    let at = Vector(side * 3.0 * UNIT, middle(course), 0.0);
                    let place = Place {
                        course,
                        corner: Corner::Both,
                        ..Place::default()
                    };
                    it.placed(frame, Part::Header, material, at, 0.0, place);
                }
                leaves[index] = (it.blocks.len(), post);
                // On the sill, or its weight would drag at the pier.
                let at = Vector(side * (half.0 + 0.01), half.1, -UNIT - half.2 - 0.02);
                it.block(frame, Part::Door, Material::Timber, at, 0.0);
            }
            bar = it.blocks.len();
            let thick = Part::Bar.single().map_or(0.1, |half| half.2);
            let behind = -UNIT - 2.0 * half.2 - thick - 0.03;
            let at = Vector(0.0, BAR_HEIGHT, behind);
            it.block(frame, Part::Bar, Material::Timber, at, 0.0);
            if portcullis {
                grate = Some(it.blocks.len());
                let half = Part::Portcullis.single().map_or(1.18, |half| half.1);
                let at = Vector(0.0, half + 0.02, 0.0);
                it.block(frame, Part::Portcullis, Material::Timber, at, 0.0);
            }
            let spring = f32::from(PIER) * UNIT;
            for (z, yaw) in [(0.5, 0.0), (-0.5, std::f32::consts::PI)] {
                it.block(
                    frame,
                    Part::Arch,
                    material,
                    Vector(0.0, spring, z * UNIT),
                    yaw,
                );
            }
            it.masonry(
                frame,
                material,
                GATE_UNITS,
                Courses {
                    from: ARCH,
                    to: courses.max(ARCH + 1),
                },
                false,
            );
        });
        self.gate = Some(Gate {
            leaves,
            bar,
            portcullis: grate,
            frame,
            section,
        });
        self.passage(PassageKind::Gate, frame, 2.5 * UNIT, 1.5 * UNIT);
    }

    /// A great tower, `blocks` a side, with the standard on its deck.
    pub fn keep(&mut self, frame: Frame, material: Material, blocks: u16, courses: u16) {
        self.section("keep", |it| {
            it.keep_ring(frame, material, [blocks; 2], courses);
            it.crown_square(frame, material, blocks, courses, Top::Battlements);
        });
        self.shaft(frame, side(blocks) / 2.0, courses, false);
        self.raise_standard(frame, square_parts(blocks).0, courses);
    }

    /// A hall under a gabled roof with a stair turret at its end that carries the standard.
    /// [`HALL`] says how much room it takes.
    pub fn hall(&mut self, frame: Frame, material: Material, cover: Material, courses: u16) {
        const LOW: u16 = 6;
        let [across, deep] = HALL_BLOCKS;
        let hall = frame.moved(Vector(-(side(TURRET) + GAP) / 2.0, 0.0, 0.0));
        self.section("hall", |it| {
            it.keep_ring(hall, material, [across, deep], LOW);
            let bays = (2 * across + 1) / 3;
            for bay in 0..bays {
                let along = (f32::from(bay) + 0.5) * 3.0 * UNIT - side(across) / 2.0;
                let at = Vector(along, f32::from(LOW) * UNIT, 0.0);
                // The bays' ridge runs along the part's +Z; the last one shows its gable.
                let yaw = if bay * 2 < bays { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2;
                it.block(hall, Part::RoofBay, cover, at, yaw);
            }
        });
        let turret = frame.moved(Vector((side(across) + GAP) / 2.0, 0.0, 0.0));
        self.section("turret", |it| {
            it.keep_ring(turret, material, [TURRET; 2], courses);
            it.crown_square(turret, material, TURRET, courses, Top::Battlements);
        });
        self.shaft(turret, side(TURRET) / 2.0, courses, false);
        self.raise_standard(turret, square_parts(TURRET).0, courses);
    }

    fn raise_standard(&mut self, frame: Frame, deck: Part, courses: u16) {
        let thick = deck.single().map_or(0.1, |half| 2.0 * half.1);
        self.standard = Some(frame.at(Vector(0.0, f32::from(courses) * UNIT + thick, 0.0)));
        self.carrier = self.sections.len().checked_sub(1);
    }

    fn block(&mut self, frame: Frame, part: Part, material: Material, at: Vector, yaw: f32) {
        self.placed(frame, part, material, at, yaw, Place::default());
    }

    fn placed(
        &mut self,
        frame: Frame,
        part: Part,
        material: Material,
        at: Vector,
        yaw: f32,
        place: Place,
    ) {
        self.blocks.push(Block {
            part,
            material,
            position: frame.at(at),
            yaw: frame.yaw + yaw,
            place,
        });
    }
}

/// The width of [`Blueprint::gate_bay`] in units.
pub const GATE_UNITS: u16 = 7;
/// How high the gate's bar lies.
const BAR_HEIGHT: f32 = 1.45;
const HALL_BLOCKS: [u16; 2] = [7, 4];
const TURRET: u16 = 2;

/// Half the room a hall with its turret takes, along and across.
#[must_use]
pub fn hall_extents() -> (f32, f32) {
    let [across, deep] = HALL_BLOCKS;
    (
        (side(across) + side(TURRET) + GAP) / 2.0,
        side(deep) / 2.0 + 0.3,
    )
}

impl Blueprint {
    /// The pairs of blocks whose boxes overlap by more than `tolerance` metres: a blueprint
    /// that has any starts by pushing itself apart.
    #[must_use]
    pub fn overlaps(&self, tolerance: f32) -> Vec<(usize, usize)> {
        // Each solid box: its block, centre, half extents and yaw.
        let boxes: Vec<(usize, Vector, Vector, f32)> = self
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(index, block)| {
                let joint = if block.part.single().is_some() {
                    JOINT
                } else {
                    0.0
                };
                block.part.spec().boxes.iter().map(move |solid| {
                    let at = block.position + turn(block.yaw).rotate(solid.centre);
                    let half = Vector(solid.half.0 - joint, solid.half.1, solid.half.2 - joint);
                    (index, at, half, block.yaw)
                })
            })
            .collect();
        let mut pairs = Vec::new();
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let off = b.1 - a.1;
                let near = a.2.length() + b.2.length();
                if a.0 == b.0
                    || off.0.abs() > near
                    || off.2.abs() > near
                    || a.2.1 + b.2.1 - off.1.abs() <= tolerance
                {
                    continue;
                }
                // Boxes turned about +Y are apart if a side of either separates them.
                let depth = [a.3, b.3]
                    .into_iter()
                    .flat_map(|yaw| [turn(yaw).rotate(Vector::X), turn(yaw).rotate(Vector::Z)])
                    .map(|axis| {
                        let reach = |half: Vector, yaw: f32| {
                            let q = turn(yaw);
                            (q.rotate(Vector::X).dot(axis) * half.0).abs()
                                + (q.rotate(Vector::Z).dot(axis) * half.2).abs()
                        };
                        reach(a.2, a.3) + reach(b.2, b.3) - off.dot(axis).abs()
                    })
                    .fold(f32::INFINITY, f32::min);
                if depth > tolerance {
                    pairs.push((a.0, b.0));
                }
            }
        }
        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_practice_walls_blocks_do_not_overlap() {
        let blueprint = Blueprint::practice_wall();
        assert_eq!(blueprint.overlaps(0.001), []);
        assert!(blueprint.blocks.len() > 300, "{}", blueprint.blocks.len());
    }

    #[test]
    fn overlapping_blocks_are_found() {
        let mut blueprint = Blueprint::default();
        let mut place = |x: f32, yaw: f32| {
            let at = Vector(x, 0.3, 0.0);
            blueprint.block(Frame::default(), Part::Half, Material::Brick, at, yaw);
        };
        place(0.0, 0.0);
        place(0.55, 0.0);
        // Its corner reaches the second's side.
        place(1.25, std::f32::consts::FRAC_PI_4);
        place(3.0, 0.0);
        assert_eq!(blueprint.overlaps(0.001), [(0, 1), (1, 2)]);
    }
}
