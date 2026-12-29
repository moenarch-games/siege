//! Plays without a window and writes frames as PNG files, to look at what a change does:
//! `cargo run --release -p siege-client -- --frames 400 --shots 2:7:6:20 --screenshot shot.png`.

use crate::camera::View;
use crate::game::Game;
use crate::gpu::Gpu;
use crate::script::Script;
use render_engine::glam::Vec3;
use siege_sim::Difficulty;
use std::path::{Path, PathBuf};

/// The command line.
#[derive(Default)]
pub struct Args {
    /// Play so many ticks offscreen instead of opening a window.
    pub frames: Option<u32>,
    /// Shots to fire ([`Script`]).
    pub shots: Script,
    /// Where the last frame goes, and with `--every N` every N-th one, numbered.
    screenshot: Option<PathBuf>,
    every: Option<u32>,
    view: Option<View>,
    /// The castle, and the side the engine starts at.
    pub seed: Option<u32>,
    pub difficulty: Difficulty,
    /// The seed of a march to go on.
    pub campaign: Option<u32>,
    /// How the ram's crew works, if by itself ([`Script::man_the_ram`]).
    ram: Option<String>,
    /// How the siege tower is set up, and that it goes at once ([`Script::send_the_tower`]).
    tower: Option<String>,
    /// How the gunner of the checks goes about it, if it plays ([`Script::plan`]).
    plan: Option<String>,
    /// How many metres the trebuchet stands back.
    back: Option<u32>,
    /// The engine the HUD and the engine's view are about.
    engine: usize,
    /// Yaw and pitch (degrees), distance, and the point looked at (metres).
    look: Option<[f32; 6]>,
    side: Option<usize>,
    /// Draw no panels.
    bare: bool,
    size: Option<(u32, u32)>,
}

const USAGE: &str = "usage: siege-client [--seed N] [--campaign N] [--difficulty easy|normal|hard] \
    [--shots HEADING:WEIGHT:RELEASE,...] [--ram DRAW:TRUNK[:HEAVE]] \
    [--tower STRETCH:BRIDGE:PARTY:HIDES] [--plan both|ram|stones|tower|cover|press|all|read] [--back METRES] [--side N] [--engine N] \
    [--look YAW:PITCH:DISTANCE:X:Y:Z] \
    [--panels on|off] [--frames N [--screenshot FILE [--every N]] [--view field|engine|castle|stone] [--size WxH]]";

impl Args {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self::default();
        while let Some(name) = args.next() {
            let value = args.next().ok_or(USAGE)?;
            let number = || value.parse::<u32>().map_err(|_| USAGE.to_owned());
            match name.as_str() {
                "--seed" => parsed.seed = Some(number()?),
                "--campaign" => parsed.campaign = Some(number()?),
                "--difficulty" => {
                    parsed.difficulty = Difficulty::named(&value).ok_or(USAGE)?;
                }
                "--ram" => parsed.ram = Some(value),
                "--tower" => parsed.tower = Some(value),
                "--plan" => parsed.plan = Some(value),
                "--back" => parsed.back = Some(number()?),
                "--engine" => parsed.engine = number()? as usize,
                "--look" => {
                    let numbers = value.split(':').map(str::parse::<f32>);
                    let numbers: Vec<f32> = numbers.collect::<Result<_, _>>().map_err(|_| USAGE)?;
                    parsed.look = Some(numbers.try_into().map_err(|_| USAGE)?);
                }
                "--panels" => parsed.bare = value == "off",
                "--side" => parsed.side = Some(number()? as usize),
                "--frames" => parsed.frames = Some(number()?),
                "--every" => parsed.every = Some(number()?.max(1)),
                "--shots" => parsed.shots = Script::parse(&value)?,
                "--screenshot" => parsed.screenshot = Some(value.into()),
                "--view" => parsed.view = Some(View::named(&value).ok_or(USAGE)?),
                "--size" => {
                    let (width, height) = value.split_once('x').ok_or(USAGE)?;
                    let side = |side: &str| side.parse::<u32>().map_err(|_| USAGE.to_owned());
                    parsed.size = Some((side(width)?.max(1), side(height)?.max(1)));
                }
                _ => return Err(USAGE.to_owned()),
            }
        }
        if let Some(crew) = &parsed.ram {
            parsed.shots.man_the_ram(crew)?;
        }
        if let Some(tower) = &parsed.tower {
            parsed.shots.send_the_tower(tower)?;
        }
        if let Some(plan) = &parsed.plan {
            parsed.shots.plan(plan)?;
        }
        Ok(parsed)
    }
}

pub fn run(args: &Args) -> Result<(), String> {
    let (width, height) = args.size.unwrap_or((1280, 720));
    let clock = std::time::Instant::now();
    let mut gpu = Gpu::offscreen(width, height)?;
    let kits = crate::load::kits();
    let read = clock.elapsed();
    let mut game = Game::new(
        &mut gpu,
        &kits,
        None,
        args.shots.clone(),
        (args.seed.unwrap_or(1), args.difficulty),
    );
    if let Some(seed) = args.campaign {
        game.go_on_a_march(&mut gpu.world, Some((seed, args.difficulty)));
    }
    game.choose(args.engine);
    game.bare = args.bare;
    if let Some(side) = args.side {
        game.haul(side);
    }
    #[allow(clippy::cast_precision_loss)]
    if let Some(back) = args.back {
        game.stand_back(back as f32);
    }
    let laid = clock.elapsed();
    gpu.warm_up();
    println!(
        "kits read in {} ms, laid out in {}, shaders in {}",
        read.as_millis(),
        (laid - read).as_millis(),
        (clock.elapsed() - laid).as_millis()
    );
    if let Some(view) = args.view {
        game.look(view);
    }
    if let Some([yaw, pitch, distance, x, y, z]) = args.look {
        let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
        game.place_camera(Vec3::new(x, y, z), yaw, pitch, distance);
    }
    let frames = args.frames.unwrap_or(1).max(1);
    let start = std::time::Instant::now();
    for frame in 1..=frames {
        // A hair over a tick, so that every frame plays exactly one. Only pictures are drawn:
        // a software GPU takes seconds for a frame.
        game.play(&mut gpu, siege_sim::TICK * 1.000_01);
        let last = frame == frames;
        if !last && args.every.is_none_or(|every| frame % every != 0) {
            continue;
        }
        game.draw(&mut gpu)?;
        let Some(path) = &args.screenshot else {
            continue;
        };
        if last {
            write(&gpu, path)?;
        } else {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            write(&gpu, &path.with_file_name(format!("{stem}-{frame:05}.png")))?;
        }
    }
    println!(
        "{} ms\n{}",
        start.elapsed().as_millis(),
        game.state(gpu.renderer())
    );
    Ok(())
}

fn write(gpu: &Gpu, path: &Path) -> Result<(), String> {
    let (width, height, pixels) = gpu.read_frame()?;
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|error| format!("{}: {error}", path.display()))
}
