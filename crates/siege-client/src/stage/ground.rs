//! The lie of the land around a castle: how high the ground is, how deep the water, what the
//! ground is worn to and what grows on it. Everything that draws the country asks this one place, so
//! that turf, grass, trees and water agree. The simulation's ground is flat but for the castle's
//! mound; so is this wherever a stone or a wheel can get, but for the bed under the water.

use noise_kernels::{Permutation, simplex4};
use render_engine::glam::{Vec2, Vec3};
use siege_sim::moat::Moat;
use siege_sim::mound::Mound;
use siege_sim::{Blueprint, EngineSpec, Scenario, Vector};

/// Flat out to here from the castle's middle (metres).
pub const FLAT: f32 = 175.0;
/// How far below the field the water's surface lies, and its bed.
pub const WATER: f32 = -0.16;
const BED: f32 = 0.80;
/// Nothing is drawn deeper in it than this, so that a heap of stones shows.
const DROWNED: f32 = 0.55;
/// How far out the ram's and the tower's ways, and the besiegers' own, are trodden.
const TRODDEN: f32 = 62.0;

/// What is at a place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    pub height: f32,
    /// How far down the bed is from the field, in the water before a wall; none elsewhere.
    pub depth: f32,
    /// How much of the turf has gone: to dry earth, to mud, to straw and stubble, to leaf litter.
    pub earth: f32,
    pub mud: f32,
    pub straw: f32,
    pub litter: f32,
    /// What the turf's own colour is multiplied by.
    pub tint: Vec3,
    /// Close-cropped grass, high grass, and grain.
    pub grass: [f32; 3],
    /// How many flowers are in it.
    pub flowers: f32,
}

/// See the module.
pub struct Ground {
    waves: Waves,
    moat: Option<Moat>,
    mound: Option<Mound>,
    pub feet: Feet,
    /// How far the castle reaches from its middle, towards any side.
    reach: f32,
    /// Where engines stand, and how far around them the ground is trampled.
    stands: Vec<(Vec2, f32)>,
    /// Ways that are walked and driven: from, to, half as wide as this.
    ways: Vec<(Vec2, Vec2, f32)>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn flat(at: Vector) -> Vec2 {
    Vec2::new(at.0, at.2)
}

impl Ground {
    pub fn new(scenario: &Scenario) -> Self {
        let structure = &scenario.structure;
        let reach = structure
            .blocks
            .iter()
            .map(|block| flat(block.position).length())
            .fold(8.0, f32::max);
        let mut stands = Vec::new();
        let mut ways = Vec::new();
        for (_, at, _, worn) in super::camp::places(scenario) {
            if worn > 0.0 {
                stands.push((at, worn));
            }
        }
        for (index, station) in scenario.stations.iter().enumerate() {
            let foot = flat(station.foot);
            let out = foot.normalize_or(Vec2::Y);
            stands.push((foot, if index == 0 { 8.0 } else { 6.0 }));
            // Its people wait behind it, and carts bring its stones.
            let behind = foot + out * 24.0 + out.perp() * 7.0;
            stands.push((behind, 4.5));
            ways.push((foot, behind, 0.9));
        }
        for engine in &scenario.engines {
            let routes = match engine {
                EngineSpec::Ram(ram) => vec![&ram.route],
                EngineSpec::Tower(tower) => tower.stretches.iter().map(|s| &s.route).collect(),
                EngineSpec::Trebuchet(_) => Vec::new(),
            };
            // A tower is made ready at the first; nobody has been where it has not.
            for route in routes.into_iter().take(1) {
                let camp = flat(route.to.at(Vector(0.0, 0.0, route.camp)));
                stands.push((camp, 6.0));
                ways.push((camp, flat(scenario.stations[0].foot), 0.9));
            }
        }
        Self {
            waves: Waves::new(scenario.seed.unwrap_or(5)),
            moat: structure.moat.clone(),
            mound: structure.mound.clone(),
            feet: Feet::new(structure),
            reach,
            stands,
            ways,
        }
    }

    /// How far the castle reaches from its middle.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Noise about −1..1 whose hills and hollows are about `size` across.
    pub fn noise(&self, x: f32, z: f32, size: f32) -> f32 {
        self.waves.at(x / size, z / size)
    }

    /// Whether nobody has a way or a place anywhere near.
    pub fn is_waste(&self, at: Vec2) -> bool {
        let trodden = |&(from, to, _): &(Vec2, Vec2, f32)| {
            let along = to - from;
            let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            (at - from - along * share).length() < 7.0
        };
        let stood = |&(stand, size): &(Vec2, f32)| (at - stand).length() < size + 6.0;
        !(at.x.abs() < 12.0 && at.y > 0.0
            || self.ways.iter().any(trodden)
            || self.stands.iter().any(stood))
    }

    /// How deep the bed lies under a place, 0 on dry land; its banks slope.
    pub fn depth(&self, x: f32, z: f32) -> f32 {
        let Some(moat) = &self.moat else {
            return 0.0;
        };
        if Vec2::new(x, z).length() > self.reach + 16.0 || moat.within(Vector(x, 0.0, z)) < -1.6 {
            return 0.0;
        }
        // The water ends abruptly where a dry side begins: what is around a place rounds that off.
        let mut sum = 0.0;
        for (dx, dz) in [
            (0.0, 0.0),
            (0.55, 0.0),
            (-0.55, 0.0),
            (0.0, 0.55),
            (0.0, -0.55),
            (0.8, 0.8),
            (-0.8, 0.8),
            (0.8, -0.8),
            (-0.8, -0.8),
        ] {
            let within = moat.within(Vector(x + dx, 0.0, z + dz));
            sum += ((within + 0.35) / 1.0).clamp(0.0, 1.0);
        }
        let share = (sum / 9.0 * 1.12).min(1.0);
        let uneven = 1.0 + 0.10 * self.noise(x, z, 2.2) + 0.07 * self.noise(x, z, 0.9);
        BED * smooth(0.0, 1.0, share) * uneven
    }

    /// How far something at a place is drawn below where the simulation has it, whose water has no
    /// bed: what comes to lie in the water lies on the ground of it.
    pub fn sink(&self, at: Vec3) -> f32 {
        if self.moat.is_none() || !(-1.0..2.4).contains(&at.y) {
            return 0.0;
        }
        self.depth(at.x, at.z).min(DROWNED) * (1.0 - smooth(0.3, 2.4, at.y))
    }

    /// The hills' height; the field between them is flat.
    pub fn hill(&self, x: f32, z: f32) -> f32 {
        let far = Vec2::new(x, z).length() - FLAT;
        if far <= 0.0 {
            return 0.0;
        }
        // Valleys lead out between them, here and there.
        let way = Vec2::new(x, z).normalize_or(Vec2::X) * 1.15;
        let open = smooth(-0.55, 0.5, self.noise(way.x, way.y, 1.0));
        let near = smooth(0.0, 260.0, far) * (0.30 + 0.70 * open);
        let back = smooth(180.0, 950.0, far) * (0.45 + 0.55 * open);
        let ridge = 0.5 + 0.5 * self.noise(x + 700.0, z - 300.0, 460.0);
        near * (24.0 + 15.0 * self.noise(x, z, 170.0) + 6.0 * self.noise(x, z, 75.0))
            + back
                * (22.0
                    + 105.0 * ridge * ridge * (3.0 - 2.0 * ridge)
                    + 9.0 * self.noise(x, z, 210.0))
            + near * 1.6 * self.noise(x, z, 34.0)
    }

    pub fn rise(&self, x: f32, z: f32) -> f32 {
        let mound = self.mound.as_ref();
        mound.map_or(0.0, |mound| mound.height_at(x, z))
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.rise(x, z) + self.hill(x, z) - self.depth(x, z)
    }

    /// How thick trees stand: woods with clearings, thicker up the hills, out of every engine's way.
    pub fn wood(&self, x: f32, z: f32) -> f32 {
        let far = Vec2::new(x, z).length();
        if far < 112.0 {
            return 0.0;
        }
        let grown = self.noise(x, z, 95.0) + 0.45 * self.noise(x, z, 38.0);
        let height = smooth(6.0, 34.0, self.hill(x, z));
        smooth(
            0.18,
            0.62,
            grown + 0.40 * height + 0.25 * smooth(150.0, 260.0, far) - 0.14
                + 0.25 * smooth(400.0, 800.0, far),
        ) * smooth(112.0, 128.0, far)
    }

    /// The plot of the manor's fields a place is in: what grows there and how far its edge is.
    fn plot(&self, x: f32, z: f32) -> Option<(Crop, f32, f32)> {
        let far = Vec2::new(x, z).length();
        if !(100.0..460.0).contains(&far) {
            return None;
        }
        // Strips that follow the land, a little askew.
        let turned =
            Vec2::from_angle(0.42 + 0.25 * self.noise(x, z, 420.0)).rotate(Vec2::new(x, z));
        let bent = turned + Vec2::new(3.0 * self.noise(z, x, 60.0), 0.0);
        let size = Vec2::new(27.0, 88.0);
        let cell = (bent / size).floor();
        let within = bent - cell * size;
        let edge = within.min(size - within).min_element();
        // Neighbours are tilled together: open fields, with waste between them.
        let middle = (cell + 0.5) * size;
        if middle.length() < 138.0 || self.noise(middle.x, middle.y, 230.0) < 0.05 {
            return None;
        }
        let draw = self.noise(cell.x * 7.3 + 90.0, cell.y * 5.1, 1.0);
        let crop = match draw {
            d if d < -0.32 => Crop::Ploughed,
            d if d < 0.10 => Crop::Grain,
            d if d < 0.36 => Crop::Stubble,
            _ => Crop::Fallow,
        };
        Some((crop, edge, within.x))
    }

    /// The gate's track, `z` metres before it.
    fn track_middle(&self, z: f32) -> f32 {
        5.0 * self.noise(z, 0.0, 60.0) * ((z - 34.0) / 50.0).clamp(0.0, 1.0)
    }

    /// How trodden the track to the gate is, 0 to 1, and how deep in a rut a place on it is.
    fn track(&self, x: f32, z: f32) -> (f32, f32) {
        if z < 1.0 || z > 640.0 {
            return (0.0, 0.0);
        }
        let wide = 1.7 + 2.2 * (1.0 - (z - 5.0) / 14.0).clamp(0.0, 1.0);
        let off = x - self.track_middle(z);
        let trodden = (1.30 - (off / wide).abs() + 0.35 * self.noise(x, z, 3.0)).clamp(0.0, 1.0)
            * ((z - 1.0) / 2.0).clamp(0.0, 1.0);
        // Two ruts of the carts that went in and out.
        let rut = (off.abs() - 0.78 + 0.05 * self.noise(x, z, 5.0)).abs();
        let rut = trodden * (1.0 - rut / 0.30).max(0.0) * ((z - 7.0) / 6.0).clamp(0.0, 1.0);
        (trodden, rut)
    }

    /// Everything about a place.
    pub fn spot(&self, x: f32, z: f32) -> Spot {
        let at = Vec2::new(x, z);
        let far = at.length();
        let hill = self.hill(x, z);
        let depth = self.depth(x, z);
        let rise = self.rise(x, z);
        let wood = self.wood(x, z);

        let mut earth = 0.0f32;
        let mut mud = 0.0f32;
        let mut straw = 0.0f32;
        let mut foot = 0.0f32;
        let (track, rut) = if x.abs() < 14.0 {
            self.track(x, z)
        } else {
            (0.0, 0.0)
        };
        if far < 135.0 {
            let (coarse, fine) = (self.noise(x, z, 5.0), self.noise(x, z, 1.7));
            let ragged = 0.34 * coarse + 0.22 * fine;
            // The ward, and wherever engines and their people have stood.
            let worn = |away: f32, size: f32| (1.32 - away / size + ragged).clamp(0.0, 1.0);
            earth = worn(far, self.reach * 0.95);
            for &(stand, size) in &self.stands {
                let away = (at - stand).length();
                earth = earth.max(worn(away, size));
                // Churned up in the middle.
                mud = mud.max(0.75 * worn(away + 1.5, size * 0.55));
            }
            for &(from, to, half) in &self.ways {
                let along = to - from;
                let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                let bend = Vec2::new(self.noise(x, z, 26.0), self.noise(z, x, 26.0)) * 1.6;
                let away = (at + bend - from - along * share).length();
                if away < 4.0 {
                    earth = earth.max(0.82 * worn(away, half));
                }
            }
            // Bare, damp ground with crumbled mortar along the walls.
            if far < self.reach + 5.0 {
                let away = self.feet.distance(at);
                foot = (1.15 - away / 1.2 + 0.5 * self.noise(x, z, 2.6)).clamp(0.0, 1.0);
            }
            // The rubbish and the marsh of the water's edge.
            let bank = smooth(0.0, 0.16, depth);
            mud = mud.max(foot * (0.80 - 0.35 * track)).max(bank);
        }
        // Cropped bare here and there, by beasts and rabbits.
        let bare = self.noise(x - 80.0, z, 9.0)
            + 0.5 * self.noise(x, z, 3.1)
            + 0.3 * self.noise(x, z, 70.0);
        earth = earth.max(0.55 * smooth(0.72, 1.25, bare));
        earth = earth.max(0.94 * track);
        mud = mud.max(0.85 * rut);

        // Green in the hollows, bleached on the rises, in patches.
        let patch = 0.5 + 0.32 * self.noise(x, z, 46.0) + 0.24 * self.noise(x, z, 13.0);
        let lush = Vec3::new(0.40, 0.73, 0.43);
        let pale = Vec3::new(0.64, 0.81, 0.54);
        let mut tint = lush.lerp(pale, patch.clamp(0.0, 1.0));
        tint *= 1.0 + 0.13 * self.noise(x, z, 6.3) + 0.10 * self.noise(z, x, 2.4);
        let mut short = 1.0 - 0.45 * patch;
        let mut high = smooth(
            0.12,
            0.62,
            self.noise(x + 40.0, z, 21.0) + 0.3 * self.noise(x, z, 6.0),
        );
        let mut grain = 0.0;
        // The besiegers' beasts and boots keep the field short.
        high *= 0.5 + 0.5 * smooth(TRODDEN, TRODDEN + 34.0, far);

        if let Some((crop, edge, across)) = self.plot(x, z)
            && wood < 0.35
            && track < 0.1
        {
            let inside = smooth(0.5, 1.7, edge + 0.4 * self.noise(x, z, 2.5));
            let ridge = 0.5 + 0.5 * (across * std::f32::consts::TAU / 4.5).cos();
            match crop {
                Crop::Ploughed => {
                    earth = earth.max(inside * 0.92);
                    mud = mud.max(inside * 0.55 * ridge);
                }
                Crop::Grain => {
                    straw = inside * 0.85;
                    grain = inside;
                }
                Crop::Stubble => {
                    straw = inside * (0.45 + 0.3 * ridge);
                    earth = earth.max(0.25 * inside);
                }
                Crop::Fallow => tint = tint.lerp(Vec3::new(0.62, 1.0, 0.45), 0.6 * inside),
            }
            if !matches!(crop, Crop::Fallow) {
                short *= 1.0 - inside;
                high *= 1.0 - inside;
            }
        }
        let litter = smooth(0.25, 0.75, wood);
        // From afar a wood is dark: its floor and what stands on it.
        let distant = smooth(300.0, 520.0, far);
        tint = tint.lerp(
            Vec3::new(0.13, 0.27, 0.17),
            0.92 * smooth(0.15, 0.6, wood) * distant,
        );
        // Heath and bare tops far up.
        tint = tint.lerp(Vec3::new(0.62, 0.62, 0.42), 0.6 * smooth(70.0, 130.0, hill));

        let bare = (earth * 1.25).max(mud * 1.3).min(1.0);
        let grown =
            (1.0 - bare).max(0.0) * (1.0 - smooth(0.02, 0.10, depth)) * (1.0 - 0.8 * litter);
        // Nobody mows under the walls' feet and beside a track.
        let fringe = (foot * (1.0 - foot) * 4.0).max(if track > 0.0 {
            track * (1.0 - track) * 3.0
        } else {
            0.0
        });
        let bankside = smooth(0.0, 0.02, depth) * (1.0 - smooth(0.04, 0.12, depth));
        Spot {
            height: rise + hill - depth - 0.035 * rut,
            depth,
            earth,
            mud: mud.min(1.0),
            straw,
            litter: litter * (1.0 - distant),
            tint,
            grass: [
                short * grown,
                (0.95 * high * grown)
                    .max(0.7 * fringe * grown)
                    .max(0.6 * bankside),
                grain * grown,
            ],
            flowers: grown
                * smooth(0.0, 0.7, self.noise(x + 210.0, z, 31.0))
                * (0.35 + 0.65 * high)
                * (1.0 - grain),
        }
    }
}

/// Smooth noise looked up in a table, as a million places are asked for a dozen kinds of it. It repeats
/// after [`Waves::PERIOD`] of its hills.
struct Waves(Vec<f32>);

impl Waves {
    const SIDE: usize = 512;
    const PERIOD: f32 = 32.0;

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn new(seed: u32) -> Self {
        let lattice = Permutation::from_seed(u64::from(seed));
        // A sheet rolled up both ways, so that its edges meet.
        let round = f64::from(Self::PERIOD) / std::f64::consts::TAU;
        let ring: Vec<(f64, f64)> = (0..Self::SIDE)
            .map(|i| {
                let turn = i as f64 / Self::SIDE as f64 * std::f64::consts::TAU;
                (turn.sin() * round, turn.cos() * round)
            })
            .collect();
        let rows = ring.iter().flat_map(|v| ring.iter().map(move |u| (u, v)));
        Self(
            rows.map(|(u, v)| simplex4(&lattice, u.0, u.1, v.0, v.1) as f32)
                .collect(),
        )
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn at(&self, u: f32, v: f32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        const SCALE: f32 = Waves::SIDE as f32 / Waves::PERIOD;
        let (u, v) = (u * SCALE, v * SCALE);
        let (left, top) = (u.floor(), v.floor());
        let (s, t) = (u - left, v - top);
        let mask = Self::SIDE - 1;
        let (i, j) = (left as i32 as usize & mask, top as i32 as usize & mask);
        let row = |j: usize| {
            let row = (j & mask) * Self::SIDE;
            let (a, b) = (self.0[row + i], self.0[row + ((i + 1) & mask)]);
            a + (b - a) * s
        };
        let (a, b) = (row(j), row(j + 1));
        a + (b - a) * t
    }
}

/// What grows on a plot.
#[derive(Clone, Copy, Debug)]
enum Crop {
    Ploughed,
    Grain,
    Stubble,
    Fallow,
}

/// Where the walls stand on the ground.
pub struct Feet {
    /// The middle of every bottom block and the way it faces: out of the castle.
    pub outer: Vec<(Vec2, Vec2)>,
    /// By square metre, how near the next block is.
    near: std::collections::HashMap<(i32, i32), Vec<Vec2>>,
}

impl Feet {
    fn new(structure: &Blueprint) -> Self {
        let mut this = Self {
            outer: Vec::new(),
            near: std::collections::HashMap::new(),
        };
        for block in &structure.blocks {
            let stone = matches!(block.part.spec().class, siege_sim::parts::Class::Stone);
            if !stone || block.place.course != 0 {
                continue;
            }
            let at = flat(block.position);
            let out = Vec2::new(block.yaw.sin(), block.yaw.cos());
            let along = out.perp();
            let half = block.part.single().unwrap_or(siege_sim::Vector::ZERO);
            // Some blocks reach further along the wall than into it.
            let reach = Vec2::new((half.0 - 0.3).max(0.0), (half.2 - 0.3).max(0.0));
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let part = at + along * (reach.x * x) + out * (reach.y * z);
                this.near.entry(Self::cell(part)).or_default().push(part);
            }
            this.outer.push((at + out * reach.y, out));
        }
        this
    }

    #[allow(clippy::cast_possible_truncation)]
    fn cell(at: Vec2) -> (i32, i32) {
        ((at.x / 3.0).floor() as i32, (at.y / 3.0).floor() as i32)
    }

    /// How far `at` is from the next wall's face, no more than 3 m.
    pub fn distance(&self, at: Vec2) -> f32 {
        let (x, z) = Self::cell(at);
        let mut nearest = 3.3f32;
        for near in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, z + j))) {
            for part in self.near.get(&near).into_iter().flatten() {
                nearest = nearest.min((*part - at).length());
            }
        }
        (nearest - 0.3).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::Difficulty;

    /// Stones land and wheels roll on the simulation's ground: what is drawn has to be there.
    #[test]
    fn the_field_lies_where_the_simulation_has_it() {
        for seed in 0..12 {
            let scenario = Scenario::castle(seed, Difficulty::Hard);
            let ground = Ground::new(&scenario);
            for i in 0..400_u16 {
                let turn = f32::from(i) * 2.4;
                let away = f32::from(i) * 0.4;
                let (x, z) = (turn.sin() * away, turn.cos() * away);
                let mound = scenario.structure.mound.as_ref();
                let there = mound.map_or(0.0, |mound| mound.height_at(x, z));
                let spot = ground.spot(x, z);
                assert!((spot.height + spot.depth - there).abs() < 0.05, "{x} {z}");
                let moat = scenario.structure.moat.as_ref();
                let wet = moat.map_or(-1.0, |moat| moat.within(Vector(x, 0.0, z)));
                assert!(wet > -2.0 || spot.depth < 1e-3, "water at {x} {z}");
                assert!(wet < 1.2 || spot.depth > 0.5, "no water at {x} {z}");
            }
        }
    }
}
