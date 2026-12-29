//! The pinned kits of people and what they have (asset-tooling's releases `siege-garrison` and
//! `siege-tower`), read into the parts and
//! movements of [`Folk`]. One opaque material for all of it.

use super::Layer;
use super::art::{Files, buffers_of, file, geometry, image, json, pinned, unpack};
use super::folk::{Clip, Folk, LIMBS, Node, Pose};
use render_engine::glam::{Quat, Vec3, Vec4};
use render_engine::material::{StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine::world::World;
use serde_json::Value;
use std::collections::HashMap;

const PINS: [&str; 2] = [
    include_str!("../../../../assets/siege-garrison.pin.json"),
    include_str!("../../../../assets/siege-tower.pin.json"),
];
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
    /// Reads the garrison kit's tar.
    ///
    /// # Errors
    ///
    /// If it is not the pinned one, or not what a kit is.
    pub fn read(tar: &[u8]) -> Result<Self, String> {
        pinned(tar, PINS[0])?;
        Self::unpinned(tar)
    }

    /// Reads the siege tower kit's tar.
    ///
    /// # Errors
    ///
    /// If it is not the pinned one, or not what a kit is.
    pub fn tower(tar: &[u8]) -> Result<Self, String> {
        pinned(tar, PINS[1])?;
        Self::unpinned(tar)
    }

    /// Reads a kit that is no release yet.
    ///
    /// # Errors
    ///
    /// If it is not what a kit is.
    pub fn unpinned(tar: &[u8]) -> Result<Self, String> {
        let files = unpack(tar)?;
        let manifest: Value = json(file(&files, "manifest.json")?)?;
        let mut pieces: HashMap<String, [Vec<Part>; 2]> = HashMap::new();
        let mut clips = HashMap::new();
        let mut images = None;
        for asset in manifest["assets"].as_array().ok_or("no assets")? {
            let text = |name: &str| {
                asset[name]
                    .as_str()
                    .ok_or(format!("an asset has no {name}"))
            };
            let (key, path) = (text("key")?, text("path")?);
            // The kit's own name, and then the piece's.
            let (_, name) = key.split_once('.').ok_or(format!("not a piece: {key}"))?;
            let level = usize::from(text("variant")? != "default");
            let error = |error: String| format!("{key}: {error}");
            let gltf = gltf::Gltf::from_slice_without_validation(file(&files, path)?)
                .map_err(|e| error(e.to_string()))?;
            let buffers = buffers_of(&files, path, &gltf).map_err(error)?;
            let parts = parts(&gltf, &buffers).map_err(error)?;
            pieces.entry(name.to_owned()).or_default()[level] = parts;
            // One figure's clips are everybody's: all have the same limbs and movements.
            if name.starts_with("person.") && level == 0 && clips.is_empty() {
                clips = movements(&gltf, &buffers).map_err(error)?;
            }
            if images.is_none() {
                images = Some(images_of(&files, path, &gltf).map_err(error)?);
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

/// The parts of a scene, each after what it hangs on.
fn parts(gltf: &gltf::Gltf, buffers: &[&[u8]]) -> Result<Vec<Part>, String> {
    fn walk(
        node: &gltf::Node,
        (parent, base): (Option<usize>, Vec3),
        buffers: &[&[u8]],
        parts: &mut Vec<Part>,
    ) -> Result<(), String> {
        let origin = base + Vec3::from(node.transform().decomposed().0);
        let name = node.name().unwrap_or_default().to_owned();
        let mesh = node.mesh();
        // What only holds others together is no part; its place counts.
        let on = if mesh.is_some() || LIMBS.contains(&name.as_str()) {
            let mesh = mesh.map(|mesh| geometry(buffers, &mesh)).transpose()?;
            parts.push(Part {
                name,
                parent,
                origin,
                mesh,
            });
            (Some(parts.len() - 1), Vec3::ZERO)
        } else {
            (parent, origin)
        };
        node.children()
            .try_for_each(|child| walk(&child, on, buffers, parts))
    }
    let mut parts = Vec::new();
    let scene = gltf.scenes().next().ok_or("no scene")?;
    scene
        .nodes()
        .try_for_each(|node| walk(&node, (None, Vec3::ZERO), buffers, &mut parts))?;
    Ok(parts)
}

/// A value over time, as a glTF sampler has it: between its keys in a straight line.
fn sampled<T: Copy>(times: &[f32], values: &[T], at: f32, mix: impl Fn(T, T, f32) -> T) -> T {
    let next = times.partition_point(|&time| time <= at);
    let (a, b) = (next.saturating_sub(1), next.min(times.len() - 1));
    let whole = (times[b] - times[a]).max(1e-6);
    mix(
        values[a],
        values[b],
        ((at - times[a]) / whole).clamp(0.0, 1.0),
    )
}

/// Every clip of a scene, by its name.
pub(super) fn movements(
    gltf: &gltf::Gltf,
    buffers: &[&[u8]],
) -> Result<HashMap<String, Clip>, String> {
    use gltf::animation::util::ReadOutputs;
    let mut clips = HashMap::new();
    for animation in gltf.animations() {
        let name = animation.name().ok_or("a nameless clip")?.to_owned();
        let mut turns: Vec<(usize, Vec<f32>, Vec<Quat>)> = Vec::new();
        let mut roots: Option<(Vec<f32>, Vec<Vec3>)> = None;
        for channel in animation.channels() {
            let target = channel.target().node();
            let limb = LIMBS.iter().position(|limb| Some(*limb) == target.name());
            let Some(limb) = limb else { continue };
            let reader = channel.reader(|buffer| buffers.get(buffer.index()).copied());
            let times: Vec<f32> = reader.read_inputs().ok_or("no times")?.collect();
            match reader.read_outputs().ok_or("no values")? {
                ReadOutputs::Rotations(values) => {
                    turns.push((
                        limb,
                        times,
                        values.into_f32().map(Quat::from_array).collect(),
                    ));
                }
                // Only the hips move from where they are at rest.
                ReadOutputs::Translations(values) if limb == 0 => {
                    let rest = Vec3::from(target.transform().decomposed().0);
                    roots = Some((times, values.map(|at| Vec3::from(at) - rest).collect()));
                }
                _ => {}
            }
        }
        let ends = turns.iter().filter_map(|(_, times, _)| times.last());
        let seconds = ends.copied().fold(0.0, f32::max).max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = (seconds * POSES).ceil().max(1.0) as u16;
        let poses = (0..=last).map(|i| {
            let at = seconds * f32::from(i) / f32::from(last);
            let mut pose = Pose::STILL;
            for (limb, times, values) in &turns {
                pose.turns[*limb] = sampled(times, values, at, Quat::slerp);
            }
            if let Some((times, values)) = &roots {
                pose.root = sampled(times, values, at, Vec3::lerp);
            }
            pose
        });
        let clip = Clip {
            seconds,
            loops: !matches!(name.as_str(), "draw" | "loose"),
            stride: 0.0,
            poses: poses.collect(),
        };
        clips.insert(name, clip);
    }
    Ok(clips)
}

fn images_of(
    files: &Files,
    path: &str,
    gltf: &gltf::Gltf,
) -> Result<(TextureData, TextureData), String> {
    let scene: Value = json(file(files, path)?)?;
    let material = gltf.materials().next().ok_or("no material")?;
    let shown = material.pbr_metallic_roughness();
    let color = shown.base_color_texture().map(|t| t.texture().index());
    let surface = shown
        .metallic_roughness_texture()
        .map(|t| t.texture().index());
    Ok((
        image(files, path, &scene, color, true, 0)?,
        image(files, path, &scene, surface, false, 1)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::folk::{PIECES, TOWER_CLIPS, TOWER_PIECES, clip_of};
    use siege_sim::Doing;

    /// Needs `scripts/fetch-kits.sh`, which CI runs first.
    fn fetched(kit: &str) -> Option<Vec<u8>> {
        let path = format!("{}/../../target/{kit}/kit.tar", env!("CARGO_MANIFEST_DIR"));
        let tar = std::fs::read(&path).ok();
        assert!(
            tar.is_some() || std::env::var_os("CI").is_none(),
            "no {path}"
        );
        tar
    }

    #[test]
    fn the_pinned_tower_has_every_piece_and_movement() {
        let Some(tar) = fetched("siege-tower") else {
            return;
        };
        let figures = Figures::tower(&tar).unwrap();
        for name in TOWER_PIECES {
            assert!(figures.pieces.contains_key(name), "no {name}");
        }
        for (name, _) in TOWER_CLIPS {
            let clip = &figures.clips[name];
            assert!(clip.poses.iter().any(|pose| *pose != clip.poses[0]));
        }
    }

    #[test]
    fn the_pinned_kit_has_every_figure_and_movement() {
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
