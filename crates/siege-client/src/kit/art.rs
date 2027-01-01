//! The pinned castle kit (kit-places' release `siege-castle`): its tar, checked against
//! `assets/kits/siege-castle.pin.json`, read into meshes, materials and textures. Kits are packed as
//! plain tars of glTF scenes with their buffers and KTX2 (Basis Universal) textures beside them.

use basisu::{DecodeFlags, TargetFormat, Transcoder};
use render_engine::glam::{Vec2, Vec3, Vec4};
use render_engine::material::{NormalMapSpace, Sampler, StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine::wgpu::TextureFormat;
use render_engine::world::{MaterialId, World};
use serde_json::Value;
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

/// A material's images, by their paths in the tar.
struct Images {
    color: TextureData,
    normal: TextureData,
    /// Occlusion, roughness and metalness.
    surface: TextureData,
}

/// The kit, decoded.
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
        pinned(tar, PIN)?;
        Self::unpinned(tar)
    }

    /// Reads a kit that is no release yet, to look at one while it is made.
    ///
    /// # Errors
    ///
    /// If it is not what a kit is.
    pub fn unpinned(tar: &[u8]) -> Result<Self, String> {
        let files = unpack(tar)?;
        let manifest: Value = json(file(&files, "manifest.json")?)?;
        let mut art = Self {
            materials: Vec::new(),
            pieces: BTreeMap::new(),
        };
        let mut names: Vec<String> = Vec::new();
        for asset in manifest["assets"].as_array().ok_or("no assets")? {
            let key = asset["key"].as_str().ok_or("an asset has no key")?;
            let part = key
                .strip_prefix(KEYS)
                .ok_or_else(|| format!("not a part: {key}"))?;
            let path = asset["path"].as_str().ok_or("an asset has no path")?;
            let scene: Value = json(file(&files, path)?)?;
            let variants = variants(&files, path, part, &scene, &mut names, &mut art.materials)
                .map_err(|error| format!("{key}: {error}"))?;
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

/// Checks a tar against its pin.
pub(super) fn pinned(tar: &[u8], pin: &str) -> Result<(), String> {
    let pin = json(pin.as_bytes())?;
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

pub(super) fn json(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|error| error.to_string())
}

pub(super) type Files<'a> = HashMap<String, &'a [u8]>;

pub(super) fn file<'a>(files: &Files<'a>, path: &str) -> Result<&'a [u8], String> {
    files.get(path).copied().ok_or_else(|| format!("no {path}"))
}

/// The files of a tar.
pub(super) fn unpack(tar: &[u8]) -> Result<Files<'_>, String> {
    const BLOCK: usize = 512;
    let mut files = Files::new();
    let mut at = 0;
    while let Some(header) = tar.get(at..at + BLOCK) {
        if header[0] == 0 {
            break;
        }
        let text = |from: usize, len: usize| {
            let field = &header[from..from + len];
            let end = field.iter().position(|&b| b == 0).unwrap_or(len);
            String::from_utf8_lossy(&field[..end]).trim().to_owned()
        };
        let size = usize::from_str_radix(&text(124, 12), 8).map_err(|_| "a bad tar".to_owned())?;
        let (name, prefix) = (text(0, 100), text(345, 155));
        let body = tar
            .get(at + BLOCK..at + BLOCK + size)
            .ok_or("a tar cut short")?;
        if matches!(header[156], b'0' | 0) {
            let name = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            files.insert(name, body);
        }
        at += BLOCK + size.div_ceil(BLOCK) * BLOCK;
    }
    Ok(files)
}

/// `uri` as seen from the file at `base`.
fn beside(base: &str, uri: &str) -> String {
    let mut path: Vec<&str> = base.split('/').collect();
    path.pop();
    for step in uri.split('/') {
        match step {
            ".." => {
                path.pop();
            }
            "." => {}
            step => path.push(step),
        }
    }
    path.join("/")
}

/// The buffers of the scene at `path`.
pub(super) fn buffers_of<'a>(
    files: &Files<'a>,
    path: &str,
    gltf: &gltf::Gltf,
) -> Result<Vec<&'a [u8]>, String> {
    let buffers = gltf.buffers().map(|buffer| match buffer.source() {
        gltf::buffer::Source::Uri(uri) => file(files, &beside(path, uri)),
        gltf::buffer::Source::Bin => Err("a buffer inside".to_owned()),
    });
    buffers.collect()
}

/// A mesh's only primitive.
pub(super) fn geometry(buffers: &[&[u8]], mesh: &gltf::Mesh) -> Result<MeshData, String> {
    let primitive = mesh.primitives().next().ok_or("an empty mesh")?;
    let reader = primitive.reader(|buffer| buffers.get(buffer.index()).copied());
    Ok(MeshData {
        positions: reader
            .read_positions()
            .ok_or("no positions")?
            .map(Vec3::from)
            .collect(),
        normals: reader
            .read_normals()
            .ok_or("no normals")?
            .map(Vec3::from)
            .collect(),
        uvs: reader
            .read_tex_coords(0)
            .ok_or("no texture coordinates")?
            .into_f32()
            .map(Vec2::from)
            .collect(),
        colors: reader
            .read_colors(0)
            .ok_or("no colours")?
            .into_rgba_f32()
            .map(Vec4::from)
            .collect(),
        indices: reader
            .read_indices()
            .ok_or("no indices")?
            .into_u32()
            .collect(),
        ..MeshData::default()
    })
}

/// A texture of `scene`, by its number.
pub(super) fn image(
    files: &Files,
    path: &str,
    scene: &Value,
    texture: Option<usize>,
    srgb: bool,
    skip: u32,
) -> Result<TextureData, String> {
    let texture = &scene["textures"][texture.ok_or("a texture is missing")?];
    let source = texture["extensions"]["KHR_texture_basisu"]["source"]
        .as_u64()
        .and_then(|source| usize::try_from(source).ok())
        .ok_or("a texture is not KTX2")?;
    let uri = scene["images"][source]["uri"]
        .as_str()
        .ok_or("an image has no URI")?;
    transcode(file(files, &beside(path, uri))?, srgb, skip)
}

/// The meshes of a part's scene in order, `limestone.stretcher.0` first; a material is read when
/// one is the first to wear it.
fn variants(
    files: &Files,
    path: &str,
    part: &str,
    scene: &Value,
    names: &mut Vec<String>,
    materials: &mut Vec<Images>,
) -> Result<Vec<Model>, String> {
    let gltf = gltf::Gltf::from_slice_without_validation(file(files, path)?)
        .map_err(|error| error.to_string())?;
    let buffers = buffers_of(files, path, &gltf)?;
    (0..gltf.nodes().filter(|node| node.mesh().is_some()).count())
        .map(|variant| {
            let name = format!("{part}.{variant}");
            let node = gltf.nodes().find(|node| node.name() == Some(&name));
            let mesh = node
                .and_then(|node| node.mesh())
                .ok_or(format!("no {name}"))?;
            model(&buffers, &mesh, (files, path, scene), names, materials)
        })
        .collect()
}

fn model(
    buffers: &[&[u8]],
    mesh: &gltf::Mesh,
    (files, path, scene): (&Files, &str, &Value),
    names: &mut Vec<String>,
    materials: &mut Vec<Images>,
) -> Result<Model, String> {
    let primitive = mesh.primitives().next().ok_or("an empty mesh")?;
    let data = geometry(buffers, mesh)?;
    let worn = primitive.material();
    let name = worn.name().ok_or("a nameless material")?;
    let material = match names.iter().position(|known| known == name) {
        Some(material) => material,
        None => {
            let shown = worn.pbr_metallic_roughness();
            let image = |texture, srgb, skip| image(files, path, scene, texture, srgb, skip);
            materials.push(Images {
                color: image(
                    shown.base_color_texture().map(|t| t.texture().index()),
                    true,
                    0,
                )?,
                normal: image(worn.normal_texture().map(|t| t.texture().index()), false, 0)?,
                // Half the colour's texels: it varies slowly, and the GPU holds it unpacked.
                surface: image(
                    shown
                        .metallic_roughness_texture()
                        .map(|t| t.texture().index()),
                    false,
                    1,
                )?,
            });
            names.push(name.to_owned());
            names.len() - 1
        }
    };
    Ok(Model {
        mesh: data,
        material,
    })
}

/// A KTX2 texture with its mips but the first `skip`, unpacked: what every GPU reads.
fn transcode(bytes: &[u8], srgb: bool, skip: u32) -> Result<TextureData, String> {
    let error = |error| format!("a texture: {error:?}");
    let transcoder = Transcoder::new(bytes).map_err(error)?;
    let (width, height) = transcoder.base_dimensions();
    let levels = (skip..transcoder.level_count())
        .map(|level| {
            transcoder
                .transcode(level, TargetFormat::Rgba32, DecodeFlags::NONE)
                .map_err(error)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TextureData {
        width: (width >> skip).max(1),
        height: (height >> skip).max(1),
        format: if srgb {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        levels,
        sampler: Sampler {
            anisotropy_clamp: Some(8),
            ..Sampler::default()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::parts::Class;
    use siege_sim::{Material, Part};

    #[test]
    fn paths_and_tars_are_read() {
        assert_eq!(beside("scenes/a/default.gltf", "../../b.bin"), "b.bin");
        assert_eq!(beside("scenes/a/default.gltf", "b.bin"), "scenes/a/b.bin");
        let mut tar = vec![0; 1536];
        tar[..5].copy_from_slice(b"a.txt");
        tar[124..135].copy_from_slice(b"00000000003");
        tar[512..515].copy_from_slice(b"abc");
        assert_eq!(unpack(&tar).unwrap()["a.txt"], b"abc");
        assert!(unpack(&tar[..513]).is_err());
        assert!(Art::read(&tar).is_err(), "it is not the pinned kit");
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
