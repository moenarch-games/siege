//! What pieces look like, by the names of the castle kit (moenarch-games/kit-places' `siege-castle`):
//! `limestone.stretcher`, `timber.door`, `granite.fragment`, `trebuchet.arm`. A piece comes in
//! variants. People and what they have are [`folk`]'s, from `siege-garrison`. What a kit does not have, or all of it when the kit could not be read, is built here
//! in code, so the game never waits for art.

mod art;
mod figures;
pub mod folk;
pub mod land;
mod read;
mod standin;

use crate::shape::Shaper;
pub use art::Art;
pub use figures::Figures;
use folk::Folk;
pub use land::Land;
use render_engine::glam::{Mat4, Vec3};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, MeshId, World};
use siege_sim::{Corner, Material, Part, Place, Trim};
use standin::Standin;
pub use standin::{CHEST, Palette};
use std::collections::HashMap;

/// A mesh and its material; a piece has one for each material it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub mesh: MeshId,
    pub material: MaterialId,
}

/// A piece ready to draw: its layers, and how much its mesh is stretched to the piece's size.
#[derive(Clone, Debug)]
pub struct Look {
    pub layers: Vec<Layer>,
    pub scale: Vec3,
}

/// The kits as read; what is missing is drawn with stand-ins.
#[derive(Default)]
pub struct Kits {
    pub castle: Option<Art>,
    pub garrison: Option<Figures>,
    /// The siege tower and who goes over its bridge.
    pub tower: Option<Figures>,
    /// The land around, and what lies about on it.
    pub field: Option<Land>,
}

/// See the module.
pub struct Kit {
    standin: Standin,
    /// The kit's own pieces, if there is a kit.
    art: Option<art::Hung>,
    /// The standard's cloth at rest.
    cloth: MeshData,
    made: HashMap<String, Vec<Layer>>,
    bar: MeshId,
    folk: Folk,
    land: land::Grown,
}

impl Kit {
    pub fn new(world: &mut World, kits: &Kits) -> Self {
        let art = kits.castle.as_ref();
        let mut bar = Shaper::new(0.3);
        bar.bar(Vec3::ZERO, Vec3::Y, (1.0, 1.0), 6);
        let standin = Standin::new(world);
        let folk = match &kits.garrison {
            Some(figures) => figures.hang(world),
            None => Folk::standin(world, standin.palette()),
        };
        let tower = kits.tower.as_ref().map(|figures| figures.hang(world));
        Self {
            bar: world.add_mesh(&bar.finish()),
            folk: {
                let mut folk = folk.with_a_tower(world, standin.palette(), tower);
                if let Some(field) = &kits.field {
                    folk.learn(field.movements());
                }
                folk
            },
            art: art.map(|art| art.hang(world)),
            cloth: art
                .and_then(Art::cloth)
                .cloned()
                .unwrap_or_else(standin::cloth),
            land: kits
                .field
                .as_ref()
                .map(|field| field.hang(world))
                .unwrap_or_default(),
            standin,
            made: HashMap::new(),
        }
    }

    /// A round bar 1 long along Y and as thick, to be stretched: streaks and lines on the ground.
    pub fn bar(&self) -> MeshId {
        self.bar
    }

    /// A rope from `a` to `b`: what to draw, and where.
    pub fn rope_between(&self, a: Vec3, b: Vec3, radius: f32) -> (Layer, Mat4) {
        self.land.rope(a, b, radius).unwrap_or_else(|| {
            let material = self.plain().rope;
            let mesh = self.bar;
            let place = land::between(a, b, radius, a.distance(b).max(1e-3));
            (Layer { mesh, material }, place)
        })
    }

    /// An iron strap from `a` to `b`.
    pub fn strap_between(&self, a: Vec3, b: Vec3, radius: f32) -> (Layer, Mat4) {
        self.land.strap(a, b, radius).unwrap_or_else(|| {
            let material = self.plain().iron;
            let mesh = self.bar;
            let place = land::between(a, b, radius, a.distance(b).max(1e-3));
            (Layer { mesh, material }, place)
        })
    }

    /// People and what they have.
    pub fn folk(&self) -> &Folk {
        &self.folk
    }

    /// The land, and what grows and lies on it.
    pub fn land(&self) -> &land::Grown {
        &self.land
    }

    /// The materials of what no kit has: ground, trees, ropes, traces.
    pub fn plain(&self) -> &Palette {
        self.standin.palette()
    }

    /// A structure's part, `worn` so far (0 to 1) by a ram. Walls are one piece of masonry that
    /// runs on from block to block: which stretch of it a block shows, and whether it is dressed
    /// as a foot, a corner or a string course, is its place's to say. `pick` chooses among what
    /// has no place.
    pub fn part(
        &mut self,
        world: &mut World,
        (part, material): (Part, Material),
        place: Place,
        worn: f32,
        pick: u32,
    ) -> Look {
        let plain = format!("{}.{}", material.name(), part.spec().name);
        let window = window(part, place);
        let dressed = dress(part, place).or(damage(part, worn));
        if let Some(name) = dressed.map(|dress| format!("{plain}-{dress}"))
            && self.has(&name)
        {
            return self.look(world, &name, window.unwrap_or(pick), Vec3::ONE);
        }
        let windows = window.filter(|_| self.variants(&plain) >= WINDOWS);
        self.look(world, &plain, windows.unwrap_or(pick), Vec3::ONE)
    }

    fn has(&self, name: &str) -> bool {
        self.variants(name) > 0
    }

    fn variants(&self, name: &str) -> usize {
        let art = self.art.as_ref().and_then(|art| art.get(name));
        art.map_or(0, Vec::len)
    }

    /// A broken piece of `half` extents.
    pub fn fragment(
        &mut self,
        world: &mut World,
        material: Material,
        half: Vec3,
        pick: u32,
    ) -> Look {
        let name = format!("{}.fragment", material.name());
        self.look(world, &name, pick, half)
    }

    /// A boulder of `radius`.
    pub fn boulder(&mut self, world: &mut World, radius: f32, pick: u32) -> Look {
        self.look(world, "granite.boulder", pick, Vec3::splat(radius))
    }

    /// A piece by its whole name, as it is.
    pub fn piece(&mut self, world: &mut World, name: &str) -> Vec<Layer> {
        self.look(world, name, 0, Vec3::ONE).layers
    }

    /// The positions and normals of `standard.cloth` in the wind.
    pub fn cloth_at(&self, seconds: f32) -> (Vec<Vec3>, Vec<Vec3>) {
        self.cloth
            .positions
            .iter()
            .zip(&self.cloth.normals)
            .map(|(&at, &normal)| standin::wave(seconds, at, normal))
            .unzip()
    }

    fn look(&mut self, world: &mut World, name: &str, pick: u32, scale: Vec3) -> Look {
        // The kit has the standard in two pieces: the pole that stands and the cloth that flies.
        let name = if name == "timber.standard" {
            "standard.pole"
        } else {
            name
        };
        if let Some(variants) = self.art.as_ref().and_then(|art| art.get(name)) {
            let layers = variants[pick as usize % variants.len()].clone();
            return Look { layers, scale };
        }
        let key = format!("{name}.{}", pick % standin::VARIANTS);
        let layers = match self.made.get(&key) {
            Some(layers) => layers.clone(),
            None => {
                let layers = self.standin.build(world, name, pick % standin::VARIANTS);
                self.made.insert(key, layers.clone());
                layers
            }
        };
        Look { layers, scale }
    }
}

/// A part with at least so many variants shows a window of its wall in each.
const WINDOWS: usize = 8;

/// Which window of the wall's masonry a block at `place` shows: the masonry repeats every four
/// courses and eight units (a ring's every two blocks).
fn window(part: Part, place: Place) -> Option<u32> {
    let (along, course) = (u32::from(place.along), u32::from(place.course) % 4);
    match part {
        Part::Stretcher => Some(course * 4 + along / 2 % 4),
        // Only odd courses end in one.
        Part::Header => Some(course / 2 * 8 + along % 8),
        Part::Voussoir8 | Part::Voussoir10 | Part::Voussoir12 => Some(course * 2 + along % 2),
        _ => None,
    }
}

/// How a block at `place` is dressed, as the kit names it.
fn dress(part: Part, place: Place) -> Option<String> {
    let trim = match place.trim {
        Trim::Plain => None,
        Trim::Plinth => Some("plinth"),
        Trim::String => Some("string"),
    };
    let corner = match place.corner {
        Corner::Left => "-left",
        Corner::Right => "-right",
        Corner::None | Corner::Both => "",
    };
    match part {
        Part::Stretcher => match trim {
            Some(trim) => Some(format!("{trim}{corner}")),
            None if corner.is_empty() => None,
            None => Some(format!("quoin{corner}")),
        },
        Part::Header if place.corner != Corner::None => Some("quoin".to_owned()),
        Part::Header | Part::Half if place.trim == Trim::String => Some("string".to_owned()),
        Part::Voussoir8 | Part::Voussoir10 | Part::Voussoir12 => trim.map(str::to_owned),
        _ => None,
    }
}

/// How worn a part of the gate has to be to show it.
const SPLIT: f32 = 0.3;
const BROKEN: f32 = 0.68;

/// How a part of the gate looks that is `worn` so far.
fn damage(part: Part, worn: f32) -> Option<String> {
    let stage = wear_stage(part, worn);
    (stage > 0).then(|| if stage == 2 { "broken" } else { "split" }.to_owned())
}

/// Which of its looks a part of the gate `worn` so far has: a new one is drawn when it changes.
pub fn wear_stage(part: Part, worn: f32) -> u8 {
    match part {
        Part::Door if worn >= BROKEN => 2,
        Part::Door if worn >= SPLIT => 1,
        Part::Portcullis if worn >= 0.5 => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::{Castle, Difficulty};
    use std::collections::BTreeSet;

    /// What the kit has to have, in the kit's words.
    #[test]
    fn a_castle_asks_for_windows_and_dresses_the_kit_names() {
        let mut dresses = BTreeSet::new();
        for seed in 0..30 {
            for block in &Castle::generate(seed, Difficulty::Hard).structure.blocks {
                if let Some(dress) = dress(block.part, block.place) {
                    dresses.insert(format!("{}-{dress}", block.part.spec().name));
                }
                let most = if block.part.spec().name.starts_with("voussoir") {
                    8
                } else {
                    16
                };
                assert!(window(block.part, block.place).is_none_or(|window| window < most));
            }
        }
        for name in [
            "header-quoin",
            "stretcher-plinth",
            "stretcher-quoin-left",
            "stretcher-string",
            "voussoir-10-plinth",
        ] {
            assert!(dresses.contains(name), "{name} is not in {dresses:?}");
        }
    }

    #[test]
    fn doors_show_what_they_took() {
        let looks = [0.0, 0.4, 0.9].map(|worn| damage(Part::Door, worn));
        assert_eq!(looks, [None, Some("split".into()), Some("broken".into())]);
        assert_eq!(damage(Part::Bar, 0.9), None);
    }
}
