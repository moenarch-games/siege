//! What pieces look like, by the names of the castle kit (asset-tooling's `siege-castle`):
//! `limestone.stretcher`, `timber.door`, `granite.fragment`, `trebuchet.arm`. A piece comes in
//! variants. What the kit does not have is built here in code, so the game never waits for art.

mod standin;

use render_engine::glam::Vec3;
use render_engine::world::{MaterialId, MeshId, World};
use siege_sim::{Material, Part};
use standin::Standin;
pub use standin::{CHEST, Palette, cloth_at};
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

/// See the module.
pub struct Kit {
    standin: Standin,
    made: HashMap<String, Vec<Layer>>,
}

impl Kit {
    pub fn new(world: &mut World) -> Self {
        Self {
            standin: Standin::new(world),
            made: HashMap::new(),
        }
    }

    /// The materials of what no kit has: ground, trees, ropes, traces.
    pub fn plain(&self) -> &Palette {
        self.standin.palette()
    }

    /// A structure's part.
    pub fn part(&mut self, world: &mut World, part: Part, material: Material, pick: u32) -> Look {
        let name = format!("{}.{}", material.name(), part.spec().name);
        self.look(world, &name, pick, Vec3::ONE)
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

    fn look(&mut self, world: &mut World, name: &str, pick: u32, scale: Vec3) -> Look {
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
