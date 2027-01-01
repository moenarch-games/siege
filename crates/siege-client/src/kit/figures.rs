//! The kits of people and what they have (`assets/kits/siege-garrison` and `siege-tower`), read into the
//! parts and movements of [`Folk`] with render-engine's own kit reader. One opaque material for all
//! of it.

use super::Layer;
use super::folk::{Clip, Folk, LIMBS, Node, Pose};
use super::read::{Kit, image, open, surface};
use render_engine::glam::{Mat4, Vec3, Vec4};
use render_engine::material::{StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine::world::World;
use render_engine_kits::scene::Scene;
use render_engine_kits::{Joint, Skeleton, Transform};
use std::collections::HashMap;

/// A clip is kept as so many poses a second; one that loops ends as it begins.
const POSES: f32 = 30.0;

/// A part as read: its name, what it hangs on, where, and its mesh.
struct Part {
    name: String,
    parent: Option<usize>,
    origin: Vec3,
    mesh: Option<MeshData>,
}

/// The kit, decoded.
pub struct Figures {
    /// Every piece near and, if it has one, far.
    pieces: HashMap<String, [Vec<Part>; 2]>,
    clips: HashMap<String, Clip>,
    color: TextureData,
    /// Occlusion, roughness and metalness.
    surface: TextureData,
}

impl Figures {
    /// Reads the tar of either kit.
    ///
    /// # Errors
    ///
    /// If it is not what a kit is.
    pub fn read(tar: &[u8]) -> Result<Self, String> {
        let kit = open(tar)?;
        let mut pieces: HashMap<String, [Vec<Part>; 2]> = HashMap::new();
        let mut clips = HashMap::new();
        let mut images = None;
        for key in kit.keys() {
            // The kit's own name, and then the piece's.
            let (_, name) = key.split_once('.').ok_or(format!("not a piece: {key}"))?;
            // One figure's clips are everybody's: all have the same limbs and movements.
            if name.starts_with("person.") && clips.is_empty() {
                clips = movements(&kit, key)?;
            }
            for variant in kit.variants(key) {
                let scene = kit.scene(key, variant).map_err(|error| error.to_string())?;
                if images.is_none() {
                    let worn = &scene
                        .parts
                        .first()
                        .ok_or(format!("{key}: no mesh"))?
                        .material;
                    images = Some((
                        image(&kit, worn.base_color_texture.as_ref())?,
                        surface(&kit, worn.metallic_roughness_texture.as_ref())?,
                    ));
                }
                let level = usize::from(variant != "default");
                let parts = parts(&nodes(&kit, key, variant)?, scene)
                    .map_err(|error| format!("{key}: {error}"))?;
                pieces.entry(name.to_owned()).or_default()[level] = parts;
            }
        }
        let (color, surface) = images.ok_or("an empty kit")?;
        Ok(Self {
            pieces,
            clips,
            color,
            surface,
        })
    }

    /// Hands everything to the GPU.
    pub fn hang(&self, world: &mut World) -> Folk {
        let surface = Some(world.add_texture(&self.surface));
        let material = StandardMaterial {
            base_color_texture: Some(world.add_texture(&self.color)),
            metallic_roughness_texture: surface,
            occlusion_texture: surface,
            base_color: Vec4::ONE,
            perceptual_roughness: 1.0,
            metallic: 1.0,
            reflectance: 0.3,
            ..StandardMaterial::default()
        };
        let material = world.add_material(&material);
        let mut hang = |part: &Part| {
            let mesh = world.add_mesh(part.mesh.as_ref()?);
            Some(Layer { mesh, material })
        };
        let pieces = self.pieces.iter().map(|(name, [near, far])| {
            let nodes = near.iter().map(|part| {
                let look = hang(part);
                // A piece with one level is drawn with it however far it is.
                let simple = if far.is_empty() {
                    look
                } else {
                    far.iter()
                        .find(|other| other.name == part.name)
                        .and_then(&mut hang)
                };
                Node {
                    name: part.name.clone(),
                    parent: part.parent,
                    origin: part.origin,
                    looks: [look, simple],
                }
            });
            (name.clone(), nodes.collect())
        });
        Folk::new(pieces.collect(), self.clips.clone())
    }
}

/// The glTF of a scene for its nodes, which the kit reader does not keep: it has every mesh where
/// it is in the scene, and what moves here are limbs on joints without a skin
/// (moritzbrantner/render-engine#720).
fn nodes(kit: &Kit, key: &str, variant: &str) -> Result<gltf::Gltf, String> {
    let path = kit.scene_path(key, variant).ok_or(format!("no {key}"))?;
    let bytes = kit.read(path).map_err(|error| error.to_string())?;
    gltf::Gltf::from_slice_without_validation(&bytes).map_err(|error| format!("{path}: {error}"))
}

/// Where a node is from its parent.
fn place(node: &gltf::Node) -> Vec3 {
    Vec3::from(node.transform().decomposed().0)
}

/// The parts of a scene, each after what it hangs on, its mesh from its own joint.
fn parts(gltf: &gltf::Gltf, mut scene: Scene) -> Result<Vec<Part>, String> {
    /// `base` is where the node's parent is from the part `on`, and `above` where it is in the scene.
    fn walk(
        node: &gltf::Node,
        (on, base, above): (Option<usize>, Vec3, Vec3),
        scene: &mut Scene,
        parts: &mut Vec<Part>,
    ) -> Result<(), String> {
        let (origin, at) = (base + place(node), above + place(node));
        let name = node.name().unwrap_or_default().to_owned();
        // What only holds others together is no part; its place counts.
        let next = if node.mesh().is_some() || LIMBS.contains(&name.as_str()) {
            let mesh = node.mesh().map(|_| {
                let mut pieces = scene.parts.iter();
                let piece = pieces.position(|piece| piece.node == name);
                let mut mesh = scene
                    .parts
                    .swap_remove(piece.ok_or(format!("no {name}"))?)
                    .mesh;
                for position in &mut mesh.positions {
                    *position -= at;
                }
                Ok::<_, String>(mesh)
            });
            parts.push(Part {
                name,
                parent: on,
                origin,
                mesh: mesh.transpose()?,
            });
            (Some(parts.len() - 1), Vec3::ZERO, at)
        } else {
            (on, origin, at)
        };
        node.children()
            .try_for_each(|child| walk(&child, next, scene, parts))
    }
    let mut parts = Vec::new();
    let root = (None, Vec3::ZERO, Vec3::ZERO);
    gltf.scenes()
        .next()
        .ok_or("no scene")?
        .nodes()
        .try_for_each(|node| walk(&node, root, &mut scene, &mut parts))?;
    Ok(parts)
}

/// Every clip of `key`, by its name.
pub(super) fn movements(kit: &Kit, key: &str) -> Result<HashMap<String, Clip>, String> {
    let gltf = nodes(kit, key, "default")?;
    // The limbs as the joints of a skeleton, in their order.
    let joints = LIMBS.map(|limb| {
        let node = gltf.nodes().find(|node| node.name() == Some(limb));
        Ok(Joint {
            name: limb.to_owned(),
            parent: None,
            base: Mat4::IDENTITY,
            rest: Transform {
                translation: place(&node.ok_or(format!("{key}: no {limb}"))?),
                ..Transform::IDENTITY
            },
            inverse_bind: Mat4::IDENTITY,
        })
    });
    let joints = joints.into_iter().collect::<Result<_, String>>()?;
    let skeleton = Skeleton::new(joints).map_err(|error| error.to_string())?;
    let clips = kit
        .clips(key, "default", &skeleton)
        .map_err(|error| error.to_string())?;
    let rest = skeleton.rest_pose();
    let clips = clips.into_iter().map(|read| {
        let seconds = read.duration().max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = (seconds * POSES).ceil().max(1.0) as u16;
        let poses = (0..=last).map(|i| {
            let mut joints = rest.clone();
            read.sample(seconds * f32::from(i) / f32::from(last), &mut joints)
                .map_err(|error| error.to_string())?;
            Ok(Pose {
                turns: std::array::from_fn(|limb| joints[limb].rotation),
                // Only the hips move from where they are at rest.
                root: joints[0].translation - rest[0].translation,
            })
        });
        let clip = Clip {
            seconds,
            loops: !matches!(read.name(), "draw" | "loose"),
            stride: 0.0,
            poses: poses.collect::<Result<_, String>>()?,
        };
        Ok((read.name().to_owned(), clip))
    });
    clips.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::folk::{PIECES, TOWER_CLIPS, TOWER_PIECES, clip_of};
    use siege_sim::Doing;

    /// Needs `scripts/pack-kits.sh`, which CI runs first.
    fn fetched(kit: &str) -> Option<Vec<u8>> {
        let path = format!(
            "{}/../../target/kits/{kit}/kit.tar",
            env!("CARGO_MANIFEST_DIR")
        );
        let tar = std::fs::read(&path).ok();
        assert!(
            tar.is_some() || std::env::var_os("CI").is_none(),
            "no {path}"
        );
        tar
    }

    #[test]
    fn the_tower_has_every_piece_and_movement() {
        let Some(tar) = fetched("siege-tower") else {
            return;
        };
        let figures = Figures::read(&tar).unwrap();
        for name in TOWER_PIECES {
            assert!(figures.pieces.contains_key(name), "no {name}");
        }
        for (name, _) in TOWER_CLIPS {
            let clip = &figures.clips[name];
            assert!(clip.poses.iter().any(|pose| *pose != clip.poses[0]));
        }
    }

    #[test]
    fn the_kit_has_every_figure_and_movement() {
        let Some(tar) = fetched("siege-garrison") else {
            return;
        };
        let figures = Figures::read(&tar).unwrap();
        for name in PIECES {
            assert!(figures.pieces.contains_key(name), "no {name}");
        }
        for (name, [near, far]) in &figures.pieces {
            if !name.starts_with("person.") {
                continue;
            }
            for limb in LIMBS {
                for parts in [near, far] {
                    assert!(parts.iter().any(|part| part.name == limb), "{name} {limb}");
                }
            }
        }
        for doing in [
            Doing::Watch,
            Doing::Walk,
            Doing::Run,
            Doing::Carry,
            Doing::Draw,
            Doing::Loose,
            Doing::Duck,
            Doing::Work,
            Doing::Wind,
            Doing::Push,
            Doing::Heave,
            Doing::Reel,
            Doing::Fall,
            Doing::Lie,
            Doing::Yield,
        ] {
            let name = clip_of(doing);
            let clip = &figures.clips[name];
            assert!(clip.seconds > 0.3, "{name}");
            let moves = clip.poses.iter().any(|pose| *pose != clip.poses[0]);
            assert!(moves || name == "lie", "{name} stands still");
        }
    }
}
