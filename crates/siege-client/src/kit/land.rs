//! The pinned kit of the field (asset-tooling's release `siege-field`): the ground's layers, trees,
//! undergrowth, rocks, what grows at the water, and the things of a siege that lie about. Read with
//! render-engine's own kit reader. Without it the ground is plain and nothing grows.

use super::Layer;
use super::art::{Files, buffers_of, file, pinned, unpack};
use super::figures::movements;
use super::folk::Clip;
use render_engine::glam::{Mat4, Quat, Vec2, Vec3};
use render_engine::layered::{Cover, LayerChannel, LayerLibrary, LayerMasks, LayerProjection};
use render_engine::layered::{LayeredSurface, Overlay, SurfaceLayer};
use render_engine::material::{
    AlphaMode, FlowSpace, HexTiling, StandardMaterial, Stochastic, WaterMaterial,
};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, ShadowCasting, TextureId, World};
use render_engine_kits::presets::{Plant, foliage};
use render_engine_kits::texture::Encoding;
use render_engine_kits::{Kit, Loader, Model};
use std::collections::HashMap;

const PIN: &str = include_str!("../../../../assets/siege-field.pin.json");
const KEYS: &str = "siege-field.";
const MOTIONS: &str = "siege-field.motion.people";

/// The ground's layers in the kit, turf first, each with the metres one repeat covers.
const LAYERS: [(&str, f32); 5] = [
    ("grass", 2.6),
    ("path", 2.3),
    ("mud", 2.1),
    ("sand", 2.4),
    ("forest", 3.0),
];

/// The kit, unpacked.
pub struct Land(Kit<HashMap<String, Vec<u8>>>);

/// A thing that grows or lies about, in its levels of detail.
#[derive(Clone, Debug, Default)]
pub struct Growth {
    /// What is drawn at each level, finest first.
    pub levels: Vec<Vec<(Layer, ShadowCasting)>>,
    /// How far each is drawn, but the last (metres, at its own size).
    pub ends: Vec<f32>,
}

/// The kit in the world.
#[derive(Default)]
pub struct Grown {
    things: HashMap<String, Growth>,
    ground: Option<LayeredSurface>,
    /// Rope of one length of the kit's, of two, and so on.
    ropes: Vec<Layer>,
}

/// How long the kit's piece of rope is, and the most of them a rope is put together of.
const ROPE: f32 = 0.5;
const LONGEST: usize = 16;

impl Land {
    /// Reads the kit's tar.
    ///
    /// # Errors
    ///
    /// If it is not the pinned one, or not what a kit is.
    pub fn read(tar: &[u8]) -> Result<Self, String> {
        pinned(tar, PIN)?;
        Self::unpinned(tar)
    }

    /// Reads a kit that is no release yet.
    ///
    /// # Errors
    ///
    /// If it is not what a kit is.
    pub fn unpinned(tar: &[u8]) -> Result<Self, String> {
        let files = unpack(tar)?.into_iter();
        let files = files.map(|(path, bytes)| (path, bytes.to_vec())).collect();
        Kit::open(files)
            .map(Self)
            .map_err(|error| error.to_string())
    }

    /// Hands everything to the GPU. A thing that cannot be read is left out and said.
    pub fn hang(&self, world: &mut World) -> Grown {
        let mut loader = Loader::new(Encoding::Rgba8);
        let mut grown = Grown::default();
        let keys: Vec<String> = self.0.keys().map(str::to_owned).collect();
        for key in keys {
            let name = key.strip_prefix(KEYS).unwrap_or(&key);
            if name.starts_with("ground.") || name.starts_with("motion.") {
                continue;
            }
            match self.thing(world, &mut loader, &key, name) {
                Ok(thing) => {
                    grown.things.insert(name.to_owned(), thing);
                }
                Err(error) => crate::log(&format!("no {name}: {error}")),
            }
        }
        grown.ropes = self.ropes(world, &grown).unwrap_or_default();
        match self.ground(world) {
            Ok(ground) => grown.ground = Some(ground),
            Err(error) => crate::log(&format!("no ground: {error}")),
        }
        grown
    }

    /// What people learn from the kit, by its names: how they stand, walk, work and fall.
    pub fn movements(&self) -> HashMap<String, Clip> {
        let read = || -> Result<HashMap<String, Clip>, String> {
            let path = self
                .0
                .scene_path(MOTIONS, "default")
                .ok_or("no movements")?;
            let files = self.0.files();
            let files = files.iter().map(|(path, bytes)| (path.clone(), &bytes[..]));
            let files: Files = files.collect();
            let gltf = gltf::Gltf::from_slice_without_validation(file(&files, path)?)
                .map_err(|error| error.to_string())?;
            let mut clips = movements(&gltf, &buffers_of(&files, path, &gltf)?)?;
            let said = self.0.descriptor().map(|all| &all["motions"]["clips"]);
            for (name, clip) in &mut clips {
                let said = said.map(|all| &all[name]);
                clip.loops = said.is_none_or(|clip| clip["loop"].as_bool() != Some(false));
                #[allow(clippy::cast_possible_truncation)]
                let stride = said.and_then(|clip| clip["metresPerLoop"].as_f64());
                clip.stride = stride.unwrap_or(0.0) as f32;
            }
            Ok(clips)
        };
        read().unwrap_or_else(|error| {
            crate::log(&format!("no new movements: {error}"));
            HashMap::new()
        })
    }

    fn thing(
        &self,
        world: &mut World,
        loader: &mut Loader,
        key: &str,
        name: &str,
    ) -> Result<Growth, String> {
        let lod = loader
            .lods(world, &self.0, key, false)
            .map_err(|error| error.to_string())?;
        let full = lod.levels.first().ok_or("it has no levels")?;
        let kind = name.split('.').next().unwrap_or_default();
        if matches!(kind, "tree" | "bush" | "water" | "flower") {
            for level in &lod.levels {
                let plant = Plant::of(full, level);
                // A crown is dark within; a flower or a reed is not.
                let plant = if matches!(kind, "tree" | "bush") {
                    plant.with_crown(&self.0, key, full)
                } else {
                    plant
                };
                for part in &level.parts {
                    // Wood is drawn as what is built is: one shader fewer to wait for, and nobody
                    // sees it sway from the castle.
                    if matches!(part.standard.alpha_mode, AlphaMode::Opaque) {
                        continue;
                    }
                    world.set_material(part.material, &foliage(&part.standard, &plant, None));
                }
            }
        }
        let count = lod.levels.len();
        let casts = |model: &Model, index: usize| {
            let parts = model.parts.iter().map(|part| {
                let layer = Layer {
                    mesh: part.mesh,
                    material: part.material,
                };
                let shadow = match kind {
                    "water" | "flower" => ShadowCasting::NONE,
                    // Small things only near the camera.
                    "bush" | "rock" => ShadowCasting {
                        sun_cascades: 2,
                        ..ShadowCasting::ALL
                    },
                    // Too far off for a shadow to be seen.
                    "tree" if index + 1 == count => ShadowCasting::NONE,
                    "tree" => {
                        let mut shadow = ShadowCasting::ALL;
                        let coarse = lod.levels.last().map(|level| &level.parts);
                        let coarse = coarse.into_iter().flatten();
                        if let Some(coarse) = coarse.into_iter().find(|it| it.name == part.name) {
                            for proxy in &mut shadow.proxies[1..] {
                                *proxy = Some(coarse.mesh);
                            }
                        }
                        shadow
                    }
                    _ => ShadowCasting::ALL,
                };
                (layer, shadow)
            });
            parts.collect::<Vec<_>>()
        };
        let levels = lod.levels.iter().enumerate();
        Ok(Growth {
            levels: levels.map(|(index, model)| casts(model, index)).collect(),
            ends: match kind {
                "tree" => vec![120.0, 300.0],
                "rock" => vec![80.0; count - 1],
                _ => vec![55.0; count - 1],
            },
        })
    }

    /// Ropes as long as any needed, so that their strands are never stretched.
    fn ropes(&self, world: &mut World, grown: &Grown) -> Option<Vec<Layer>> {
        let material = grown.get("thing.rope")?.levels.first()?.first()?.0.material;
        let scene = self.0.scene(&format!("{KEYS}thing.rope"), "default").ok()?;
        let piece = &scene.parts.first()?.mesh;
        let mut rope = MeshData::default();
        let ropes = (0..LONGEST).map(|index| {
            #[allow(clippy::cast_precision_loss)]
            let up = Vec3::Y * ROPE * index as f32;
            let first = u32::try_from(rope.positions.len()).unwrap_or(0);
            rope.positions
                .extend(piece.positions.iter().map(|&at| at + up));
            rope.normals.extend(&piece.normals);
            rope.uvs.extend(&piece.uvs);
            rope.tangents.extend(&piece.tangents);
            rope.colors.extend(&piece.colors);
            rope.indices
                .extend(piece.indices.iter().map(|corner| first + corner));
            Layer {
                mesh: world.add_mesh(&rope),
                material,
            }
        });
        Some(ropes.collect())
    }

    /// The ground's layers, uploaded as two arrays.
    fn ground(&self, world: &mut World) -> Result<LayeredSurface, String> {
        let mut colors = Vec::new();
        let mut normals = Vec::new();
        for (name, _) in LAYERS {
            let scene = self
                .0
                .scene(&format!("{KEYS}ground.{name}"), "default")
                .map_err(|error| error.to_string())?;
            let worn = &scene.parts.first().ok_or("an empty layer")?.material;
            for (texture, into) in [
                (&worn.base_color_texture, &mut colors),
                (&worn.normal_map_texture, &mut normals),
            ] {
                let texture = texture.as_ref().ok_or("a layer without its textures")?;
                let mut data = self
                    .0
                    .texture_data(texture, Encoding::Rgba8)
                    .map_err(|error| error.to_string())?;
                data.sampler.anisotropy_clamp = Some(8);
                into.push(data);
            }
        }
        let library = LayerLibrary {
            colors: world.add_texture_array(&colors),
            normals: Some(world.add_texture_array(&normals)),
        };
        let layer = |index: u32| SurfaceLayer {
            normal: Some(index),
            perceptual_roughness: if index == 2 { 0.72 } else { 0.96 },
            normal_strength: 1.15,
            // Only turf lies wide enough to show that it repeats, and it costs three times the
            // reads.
            stochastic: if index == 0 {
                Stochastic::Hex(HexTiling::default())
            } else {
                Stochastic::None
            },
            ..SurfaceLayer::new(index, LAYERS[index as usize].1)
        };
        let mut ground = LayeredSurface {
            projection: LayerProjection::World,
            sharpness: 8.0,
            ..LayeredSurface::new(library, layer(0))
        };
        // In the order they cover each other: litter, straw, dry earth, mud.
        for (index, channel) in [
            (4, LayerChannel::A),
            (3, LayerChannel::B),
            (1, LayerChannel::R),
            (2, LayerChannel::G),
        ] {
            ground = ground.with(Overlay {
                layer: layer(index),
                cover: Cover::mask(channel),
            });
        }
        Ok(ground)
    }
}

impl Grown {
    /// A rope from `a` to `b`, `radius` thick: what to draw, and where.
    pub fn rope(&self, a: Vec3, b: Vec3, radius: f32) -> Option<(Layer, Mat4)> {
        let long = a.distance(b).max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pieces = ((long / ROPE).round() as usize).clamp(1, LONGEST);
        let layer = *self.ropes.get(pieces - 1)?;
        #[allow(clippy::cast_precision_loss)]
        let whole = pieces as f32 * ROPE;
        Some((layer, between(a, b, radius, long / whole)))
    }

    /// An iron strap from `a` to `b`, `radius` wide to either side.
    pub fn strap(&self, a: Vec3, b: Vec3, radius: f32) -> Option<(Layer, Mat4)> {
        let layer = self.get("thing.hanger")?.levels.first()?.first()?.0;
        Some((layer, between(a, b, radius, a.distance(b).max(1e-3))))
    }

    /// Something by its name, `tree.oak-1`.
    pub fn get(&self, name: &str) -> Option<&Growth> {
        self.things.get(name)
    }

    /// The ground's material with its wear as a texture: how much of earth, mud, straw and litter.
    pub fn ground(&self, wear: TextureId) -> Option<StandardMaterial> {
        Some(StandardMaterial {
            layered: Some(LayeredSurface {
                masks: LayerMasks::Texture { second: None },
                ..self.ground?
            }),
            surface_mask_texture: Some(wear),
            reflectance: 0.25,
            perceptual_roughness: 1.0,
            ..StandardMaterial::default()
        })
    }
}

/// Turns what stands along +Y to reach from `a` to `b`, `radius` wide and stretched by `long`.
pub fn between(a: Vec3, b: Vec3, radius: f32, long: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::new(radius, long, radius),
        Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)),
        a,
    )
}

/// The water before a wall: still, green and brown, a little weed on it.
pub fn water(world: &mut World) -> MaterialId {
    world.add_water_material(&WaterMaterial {
        absorption: Vec3::new(2.3, 1.35, 2.1),
        scattering: Vec3::new(0.030, 0.042, 0.020),
        flow: Vec2::ZERO,
        flow_space: FlowSpace::World,
        ripple_scale: 1.1,
        ripple_strength: 0.045,
        ripple_drift: 0.10,
        perceptual_roughness: 0.10,
        waves: 0.010,
        wave_length: 0.7,
        wave_direction: Vec2::new(1.0, 0.3),
        foam: 0.10,
        foam_depth: 0.05,
        foam_width: 0.20,
        ..WaterMaterial::default()
    })
}
