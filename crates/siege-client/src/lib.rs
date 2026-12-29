//! Siege's client: one crate for the native window and the browser page. [`game`] plays a
//! [`siege_sim::Siege`] and shows it; [`app`] gives it a window, [`run`] also an offscreen frame
//! for captures.

mod app;
mod audio;
mod camera;
mod controls;
mod effects;
mod game;
mod gpu;
mod hud;
mod kit;
mod load;
mod march;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
#[cfg(any(test, target_arch = "wasm32"))]
mod pace;
mod script;
mod shape;
mod stage;
mod texture;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(target_arch = "wasm32")]
use script::Script;
use winit::event_loop::EventLoop;

/// Opens the window (or the page's canvas) and plays until it closes; with `--frames` it plays
/// offscreen instead.
///
/// # Panics
///
/// If the platform has no event loop.
pub fn run() {
    #[cfg(not(target_arch = "wasm32"))]
    let (shots, castle, campaign) = match offscreen::Args::parse(std::env::args().skip(1)) {
        Ok(args) if args.frames.is_some() => {
            if let Err(error) = offscreen::run(&args) {
                fail(&error);
                std::process::exit(1);
            }
            return;
        }
        Ok(args) => {
            let castle = (args.seed.unwrap_or_else(any_seed), args.difficulty);
            (args.shots, castle, args.campaign)
        }
        Err(error) => {
            fail(&error);
            std::process::exit(2);
        }
    };
    #[cfg(target_arch = "wasm32")]
    let shots = {
        let shots = Script::parse(&web::query("shots").unwrap_or_default());
        let planned = shots.and_then(|mut shots| {
            web::query("plan").map_or(Ok(()), |plan| shots.plan(&plan))?;
            Ok(shots)
        });
        planned.unwrap_or_else(|error| {
            log(&error);
            Script::default()
        })
    };
    #[cfg(target_arch = "wasm32")]
    let castle = {
        let seed = web::query("seed").and_then(|seed| seed.parse().ok());
        let difficulty = web::query("difficulty");
        let difficulty = difficulty.and_then(|name| siege_sim::Difficulty::named(&name));
        (
            seed.unwrap_or_else(any_seed),
            difficulty.unwrap_or_default(),
        )
    };
    // The address of a march leads to it: to the one kept here, if it is that one.
    #[cfg(target_arch = "wasm32")]
    let campaign = web::query("campaign")
        .filter(|_| web::query("seat").is_none())
        .and_then(|seed| seed.parse().ok());
    #[cfg(target_arch = "wasm32")]
    if campaign.is_none() {
        web::remember("seed", castle);
    }
    let event_loop = EventLoop::<app::GpuReady>::with_user_event()
        .build()
        .expect("an event loop");
    #[allow(unused_mut)]
    let mut app = app::App::new(event_loop.create_proxy(), shots, castle, campaign);
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(error) = event_loop.run_app(&mut app) {
        fail(&error.to_string());
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
    }
}

/// A seed from the clock, for a player who asks for none.
fn any_seed() -> u32 {
    let now = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default();
    now.subsec_micros()
        .wrapping_mul(7)
        .wrapping_add(u32::try_from(now.as_secs() % 86_400).unwrap_or(0))
        % 1_000_000
}

fn log(message: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&message.into());
}

/// A fatal error: logged, and shown on the page in the browser.
fn fail(message: &str) {
    log(message);
    #[cfg(target_arch = "wasm32")]
    web::show_error(message);
}
