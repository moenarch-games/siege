//! The pinned castle kit (kit-places' release `siege-castle`): its tar, checked against
//! `assets/kits/siege-castle.pin.json`, its parts in their variants, and the materials they wear.
//! Read with render-engine's own kit reader.

use super::read::{image, open, surface};
use render_engine::glam::Vec4;
use render_engine::material::{NormalMapSpace, StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, World};
use render_engine_kits::scene::{KitMaterial, Scene};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

/// `limestone.stretcher` is under this in the bundle, its variants the nodes of its scene.
const KEYS: &str = "siege-castle.kit.";
/// The banner's cloth.
const CLOTH: &str = "standard.cloth";
const PIN: &str = include_str!("../../../../assets/kits/siege-castle.pin.json");

/// A piece's mesh, and which of [`Art::materials`] it wears.
struct Model {
    mesh: MeshData,
    material: usize,
}

/// A material's images.
struct Images {
    color: TextureData,
    normal: TextureData,
    /// Occlusion, roughness and metalness.
    surface: TextureData,
}

/// The kit, decoded.
#[derive(Default)]
pub struct Art {
    materials: Vec<Images>,
    /// A part's name to its variants, in order.
    pieces: BTreeMap<String, Vec<Model>>,
}

/// The kit in the world: a part's name to its variants' layers.
pub type Hung = HashMap<String, Vec<Vec<super::Layer>>>;

impl Art {
    /// Reads the kit's tar.
    ///
    /// # Errors
    ///
    /// If it is not the pinned one, or not what a kit is.
    pub fn read(tar: &[u8]) -> Result<Self, String> {
        pinned(tar)?;
        Self::unpinned(tar)
    }

    /// Reads a kit that is no release yet, to look at one while it is made.
    ///
    /// # Errors
    ///
    /// If it is not what a kit is.
    pub fn unpinned(tar: &[u8]) -> Result<Self, String> {
        let kit = open(tar)?;
        let mut art = Self::default();
        let mut names: Vec<String> = Vec::new();
        for key in kit.keys() {
            let part = key
                .strip_prefix(KEYS)
                .ok_or_else(|| format!("not a part: {key}"))?;
            let scene = kit
                .scene(key, "default")
                .map_err(|error| error.to_string())?;
            let mut variants = Vec::new();
            for (mesh, worn) in in_order(part, scene)? {
                let material = match names.iter().position(|known| *known == worn.name) {
                    Some(material) => material,
                    // A material is read when a piece is the first to wear it.
                    None => {
                        art.materials.push(Images {
                            color: image(&kit, worn.base_color_texture.as_ref())?,
                            normal: image(&kit, worn.normal_map_texture.as_ref())?,
                            surface: surface(&kit, worn.metallic_roughness_texture.as_ref())?,
                        });
                        names.push(worn.name);
                        names.len() - 1
                    }
                };
                variants.push(Model { mesh, material });
            }
            art.pieces.insert(part.to_owned(), variants);
        }
        Ok(art)
    }

    /// Hands everything to the GPU.
    pub fn hang(&self, world: &mut World) -> Hung {
        let materials: Vec<(MaterialId, StandardMaterial)> = self
            .materials
            .iter()
            .map(|images| {
                let surface = Some(world.add_texture(&images.surface));
                let material = StandardMaterial {
                    base_color_texture: Some(world.add_texture(&images.color)),
                    normal_map_texture: Some(world.add_texture(&images.normal)),
                    normal_map_space: NormalMapSpace::Object,
                    metallic_roughness_texture: surface,
                    occlusion_texture: surface,
                    base_color: Vec4::ONE,
                    perceptual_roughness: 1.0,
                    metallic: 1.0,
                    reflectance: 0.3,
                    ..StandardMaterial::default()
                };
                (world.add_material(&material), material)
            })
            .collect();
        let mut hung: Hung = self
            .pieces
            .iter()
            .map(|(part, variants)| {
                let variants = variants.iter().map(|model| {
                    vec![super::Layer {
                        mesh: world.add_mesh(&model.mesh),
                        material: materials[model.material].0,
                    }]
                });
                (part.clone(), variants.collect())
            })
            .collect();
        // The cloth moves, so its baked normals cannot be used: it is lit by its mesh's.
        if let (Some(cloth), Some(models)) = (hung.get_mut(CLOTH), self.pieces.get(CLOTH)) {
            cloth[0][0].material = world.add_material(&StandardMaterial {
                normal_map_texture: None,
                metallic_roughness_texture: None,
                occlusion_texture: None,
                perceptual_roughness: 0.9,
                metallic: 0.0,
                ..materials[models[0].material].1
            });
        }
        hung
    }

    /// The banner's cloth at rest.
    pub fn cloth(&self) -> Option<&MeshData> {
        Some(&self.pieces.get(CLOTH)?[0].mesh)
    }
}

/// Checks the tar against its pin.
fn pinned(tar: &[u8]) -> Result<(), String> {
    let pin: serde_json::Value = serde_json::from_str(PIN).map_err(|error| error.to_string())?;
    let sha: String = Sha256::digest(tar)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if pin["tarSha256"].as_str() == Some(&sha) {
        Ok(())
    } else {
        Err(format!("{} is not the pinned one: {sha}", pin["release"]))
    }
}

/// The variants of a part, by their nodes: `limestone.stretcher.0` first.
fn in_order(part: &str, mut scene: Scene) -> Result<Vec<(MeshData, KitMaterial)>, String> {
    (0..scene.parts.len())
        .map(|variant| {
            let name = format!("{part}.{variant}");
            let mut nodes = scene.parts.iter();
            let at = nodes.position(|piece| piece.node == name);
            let piece = scene.parts.swap_remove(at.ok_or(format!("no {name}"))?);
            Ok((piece.mesh, piece.material))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::parts::Class;
    use siege_sim::{Material, Part};

    #[test]
    fn another_tar_is_refused() {
        assert!(Art::read(&[0; 1024]).is_err(), "it is not the pinned kit");
    }

    /// Needs `scripts/fetch-kits.sh`, which CI runs first.
    #[test]
    fn the_pinned_kit_has_every_piece_the_game_draws() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/kits/siege-castle/kit.tar"
        );
        let Ok(tar) = std::fs::read(path) else {
            assert!(std::env::var_os("CI").is_none(), "no {path}");
            return;
        };
        let art = Art::read(&tar).unwrap();
        let mut wanted: Vec<String> = ["frame", "arm", "chest", "pouch"]
            .map(|part| format!("trebuchet.{part}"))
            .into();
        wanted.extend(["granite.boulder", "standard.pole", CLOTH].map(str::to_owned));
        wanted.extend(["ram.frame", "ram.beam", "ram.wheel"].map(str::to_owned));
        wanted.extend(
            ["door-split", "door-broken", "portcullis-broken"].map(|part| format!("timber.{part}")),
        );
        for material in Material::ALL {
            wanted.push(format!("{}.fragment", material.name()));
            let class = match material {
                Material::Timber => Class::Timber,
                Material::Tile | Material::Slate => Class::Roof,
                _ => Class::Stone,
            };
            for part in Part::ALL {
                let engine = matches!(part, Part::Standard | Part::RamFrame | Part::RamBeam);
                if part.spec().class == class && !engine {
                    wanted.push(format!("{}.{}", material.name(), part.spec().name));
                }
            }
        }
        for name in wanted {
            assert!(art.pieces.contains_key(&name), "no {name}");
        }
        // A wall's plain blocks come one for every place in its masonry.
        for (part, windows) in [("stretcher", 16), ("header", 16), ("voussoir-10", 8)] {
            assert_eq!(art.pieces[&format!("brick.{part}")].len(), windows);
        }
        assert!(art.cloth().is_some());
        for images in &art.materials {
            assert_eq!(images.color.width, 2048);
            assert!(images.color.levels.len() > 8, "no mips");
        }
    }
}
