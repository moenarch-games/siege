//! The window (or the page's canvas): it feeds the pointer, the wheel, touches and keys to the
//! [`Game`] and draws a frame whenever the display wants one.

use crate::audio::Sounds;
use crate::game::{Drag, Game};
use crate::gpu::Gpu;
use crate::kit::Kits;
use crate::script::Script;
use render_engine::glam::Vec2;
use siege_sim::Difficulty;
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

/// The GPU, and the castle kit if it could be read.
pub type GpuReady = Result<(Gpu, Kits), String>;

/// Browsers report a wheel notch as about this many pixels.
const PIXELS_PER_NOTCH: f64 = 90.0;

/// A finger on the canvas.
struct Finger {
    id: u64,
    at: Vec2,
}

pub struct App {
    proxy: EventLoopProxy<GpuReady>,
    window: Option<Arc<Window>>,
    /// The GPU comes later in a browser.
    playing: Option<(Gpu, Game)>,
    script: Script,
    castle: (u32, Difficulty),
    /// The seed of the march to go on, if one is asked for.
    campaign: Option<u32>,
    pointer: Vec2,
    drag: Option<(MouseButton, Drag)>,
    fingers: Vec<Finger>,
    last: Option<Instant>,
    #[cfg(target_arch = "wasm32")]
    parked: bool,
    /// Everything has been drawn once: the page has taken its note away.
    #[cfg(target_arch = "wasm32")]
    shown: bool,
    /// How long the last frames took, until the country has been made plainer for it.
    #[cfg(target_arch = "wasm32")]
    pace: Option<Pace>,
    /// When the next frame is due until then.
    #[cfg(target_arch = "wasm32")]
    next: Instant,
}

/// Finds out whether frames keep taking long, as without a graphics card.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Pace {
    /// The first frames make shaders and say nothing.
    seen: usize,
    last: [f32; 6],
}

#[cfg(target_arch = "wasm32")]
impl Pace {
    /// Whether a frame that took `seconds` is one of too many slow ones. One long pause is none.
    fn is_slow(&mut self, seconds: f32) -> bool {
        /// A frame may take so long (seconds).
        const LONG: f32 = 0.12;
        self.last[self.seen % self.last.len()] = seconds;
        self.seen += 1;
        let slow = self.last.iter().filter(|&&took| took > LONG).count();
        #[allow(clippy::cast_precision_loss)]
        let mean = self.last.iter().sum::<f32>() / self.last.len() as f32;
        self.seen > self.last.len() + 2 && slow > 1 && mean > LONG
    }
}

#[allow(clippy::cast_possible_truncation)]
fn point(at: PhysicalPosition<f64>) -> Vec2 {
    Vec2::new(at.x as f32, at.y as f32)
}

impl App {
    pub fn new(
        proxy: EventLoopProxy<GpuReady>,
        script: Script,
        castle: (u32, Difficulty),
        campaign: Option<u32>,
    ) -> Self {
        Self {
            proxy,
            window: None,
            playing: None,
            script,
            castle,
            campaign,
            pointer: Vec2::ZERO,
            drag: None,
            fingers: Vec::new(),
            last: None,
            #[cfg(target_arch = "wasm32")]
            parked: false,
            #[cfg(target_arch = "wasm32")]
            shown: false,
            #[cfg(target_arch = "wasm32")]
            pace: Some(Pace::default()),
            #[cfg(target_arch = "wasm32")]
            next: Instant::now(),
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some((gpu, game))) = (&self.window, &mut self.playing) else {
            return;
        };
        let size = window.inner_size();
        let resized = (size.width, size.height) != gpu.size();
        if resized {
            gpu.resize(size.width, size.height);
        }
        #[allow(clippy::cast_possible_truncation)]
        game.set_density(window.scale_factor() as f32);
        let now = Instant::now();
        let took = self
            .last
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32());
        let seconds = took.min(game.longest());
        #[cfg(target_arch = "wasm32")]
        let seconds = {
            let waiting = crate::web::waiting();
            // Keep the last picture while the host pairs phones or pauses both views.
            if waiting && self.parked && self.shown && !resized {
                window.request_redraw();
                return;
            }
            self.parked = waiting;
            // Frames keep the browser from handing over the shaders they wait for: few, till then.
            if !self.shown && gpu.is_warming_up() && now < self.next {
                window.request_redraw();
                return;
            }
            self.next = now + std::time::Duration::from_millis(300);
            if self.shown
                && gpu.renderer() == "webgl2"
                && self.pace.as_mut().is_some_and(|pace| pace.is_slow(took))
            {
                crate::log("a frame takes long here: a plainer country");
                self.pace = None;
                crate::web::remember_slow();
                game.simplify(&mut gpu.world);
            }
            if waiting || !self.shown { 0.0 } else { seconds }
        };
        game.play(gpu, seconds);
        if let Err(error) = game.draw(gpu) {
            crate::fail(&error);
            event_loop.exit();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            // The loading note stays, and the siege waits, until everything can be drawn.
            if !self.shown && !gpu.is_warming_up() {
                self.shown = true;
                gpu.add_reflections();
                crate::web::ready();
            }
            crate::web::publish(&game.state(gpu.renderer()));
        }
        window.request_redraw();
    }

    fn button(&mut self, button: MouseButton, state: ElementState) {
        let Some((gpu, game)) = &mut self.playing else {
            return;
        };
        if state == ElementState::Released {
            game.release();
            if self.drag.is_some_and(|(held, _)| held == button) {
                self.drag = None;
            }
            return;
        }
        game.unlock_sound();
        let how = match button {
            MouseButton::Left if game.press(&mut gpu.world, self.pointer) => return,
            MouseButton::Left => Drag::Orbit,
            MouseButton::Right | MouseButton::Middle => Drag::Pan,
            _ => return,
        };
        self.drag = Some((button, how));
    }

    /// One finger turns the camera or presses the HUD, two move it and pinch.
    fn touch(&mut self, touch: Touch) {
        let Some((gpu, game)) = &mut self.playing else {
            return;
        };
        let at = point(touch.location);
        #[allow(clippy::cast_precision_loss)]
        let frame = Vec2::new(gpu.size().0 as f32, gpu.size().1 as f32);
        match touch.phase {
            TouchPhase::Started => {
                game.unlock_sound();
                if !game.press(&mut gpu.world, at) {
                    self.fingers.push(Finger { id: touch.id, at });
                }
            }
            TouchPhase::Moved => {
                let Some(index) = self.fingers.iter().position(|f| f.id == touch.id) else {
                    return;
                };
                let by = at - self.fingers[index].at;
                if let [one, two] = &self.fingers[..] {
                    let other = if index == 0 { two.at } else { one.at };
                    let (was, is) = (self.fingers[index].at.distance(other), at.distance(other));
                    game.drag(Drag::Pan, by / 2.0, frame);
                    game.zoom((is.max(1.0) / was.max(1.0)).log2() * 5.0);
                } else {
                    game.drag(Drag::Orbit, by, frame);
                }
                self.fingers[index].at = at;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                game.release();
                self.fingers.retain(|finger| finger.id != touch.id);
            }
        }
    }
}

impl ApplicationHandler<GpuReady> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        #[allow(unused_mut)]
        let mut attributes = Window::default_attributes()
            .with_title("Siege")
            .with_inner_size(LogicalSize::new(1280, 720));
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            // The page's style sizes the canvas.
            attributes = Window::default_attributes().with_append(true);
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                crate::fail(&format!("no window: {error}"));
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window.clone());
        let proxy = self.proxy.clone();
        let create = async move {
            #[cfg(target_arch = "wasm32")]
            let kits = crate::load::kits().await;
            #[cfg(not(target_arch = "wasm32"))]
            let kits = crate::load::kits();
            let ready = Gpu::new(window).await.map(|gpu| (gpu, kits));
            let _ = proxy.send_event(ready);
        };
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(create);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(create);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, gpu: GpuReady) {
        match gpu {
            Ok((mut gpu, kits)) => {
                let script = std::mem::take(&mut self.script);
                #[allow(unused_mut)]
                let mut game = Game::new(&mut gpu, &kits, Some(Sounds::new()), script, self.castle);
                if let Some(seed) = self.campaign {
                    game.go_on_a_march(&mut gpu.world, Some((seed, self.castle.1)));
                }
                // `?catchup=60`: a check whose frames take a second still sees the siege in time.
                #[cfg(target_arch = "wasm32")]
                if let Some(most) = crate::web::query("catchup").and_then(|n| n.parse().ok()) {
                    game.most_ticks = most;
                }
                #[cfg(target_arch = "wasm32")]
                if gpu.renderer() == "webgl2" && crate::web::is_slow() {
                    self.pace = None;
                    game.simplify(&mut gpu.world);
                }
                gpu.warm_up();
                self.playing = Some((gpu, game));
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            Err(error) => {
                crate::fail(&error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.draw(event_loop),
            WindowEvent::MouseInput { button, state, .. } => self.button(button, state),
            WindowEvent::Touch(touch) => self.touch(touch),
            WindowEvent::CursorMoved { position, .. } => {
                let by = point(position) - self.pointer;
                self.pointer = point(position);
                if let Some((gpu, game)) = &mut self.playing {
                    game.point(self.pointer);
                    if let Some((_, how)) = self.drag {
                        #[allow(clippy::cast_precision_loss)]
                        let frame = Vec2::new(gpu.size().0 as f32, gpu.size().1 as f32);
                        game.drag(how, by, frame);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some((_, game)) = &mut self.playing {
                    #[allow(clippy::cast_possible_truncation)]
                    let notches = match delta {
                        MouseScrollDelta::LineDelta(_, lines) => lines,
                        MouseScrollDelta::PixelDelta(by) => (by.y / PIXELS_PER_NOTCH) as f32,
                    };
                    game.zoom(notches.clamp(-3.0, 3.0));
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let (Some((gpu, game)), PhysicalKey::Code(code)) =
                    (&mut self.playing, event.physical_key)
                {
                    let down = event.state.is_pressed();
                    if down && game.type_key(&mut gpu.world, code) {
                        return;
                    }
                    game.controls().key(code, down, event.repeat);
                    if down {
                        game.unlock_sound();
                    } else {
                        game.key_released();
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.drag = None;
                self.fingers.clear();
                if let Some((_, game)) = &mut self.playing {
                    game.controls().release_all();
                    game.release();
                }
            }
            _ => {}
        }
    }
}
