//! A siege being played: the simulation at its fixed rate, the player's input as its commands,
//! and the frame that shows it. It knows no window; [`crate::app`] and the offscreen run feed it.

use crate::audio::Sounds;
use crate::camera::{Camera, FOV_Y, View, has_come_up, watched_tower};
use crate::controls::{self, Controls};
use crate::effects::Effects;
use crate::gpu::Gpu;
use crate::hud::{Button, Hud, Shown};
use crate::kit::Kits;
use crate::march::{self, March};
use crate::script::{Script, turns};
use crate::stage::{Motion, Stage, vec3};
use render_engine::glam::{Vec2, Vec3};
use render_engine::grading::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use render_engine::scene::{
    Ambient, Camera as Lens, Fog, FogFalloff, Scene, ShadowFilter, ShadowMapSizes, Sky, Sun,
    SunShadows, Tonemapping,
};
use siege_sim::campaign::Stage as Leg;
use siege_sim::{
    Command, Difficulty, Engine, EngineState, Material, Outcome, Scenario, Siege, TICK,
};
use winit::keyboard::KeyCode;

/// A slow frame plays at most so many ticks: the siege slows down instead of falling behind.
pub const MOST_TICKS: u32 = 4;
/// Particles catch up by at most so many ticks a frame.
const MOST_PARTICLE_STEPS: u32 = 120;
/// A held button or key turns its setting again after this long, and then this often (seconds).
const HOLD: f32 = 0.35;
const REPEAT: f32 = 0.06;
/// Keys move the camera by this share of its distance, and turn it by so many radians, a second.
const PAN: f32 = 0.75;
const TURN: f32 = 1.5;
const ZOOM: f32 = 1.4;
/// Dragging turns the camera by this many radians per layout pixel.
const ORBIT: f32 = 0.006;
/// The last ticks in which a stone is looked at after it came down, before the camera stays.
const LINGER: u64 = 150;

/// What a held pointer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Orbit,
    Pan,
}

/// A setting being turned: which way, and when it turns again.
struct Turning {
    setting: usize,
    steps: i16,
    again: f32,
}

pub struct Game {
    /// Draw no panels, for pictures.
    pub bare: bool,
    paused: bool,
    /// Draw how far the garrison's bows reach.
    reach: bool,
    siege: Siege,
    script: Script,
    commands: Vec<Command>,
    /// [`MOST_TICKS`], or what a check on a slow renderer asks for.
    pub most_ticks: u32,
    /// Time not yet played (seconds), and the time shown.
    owed: f32,
    seconds: f32,
    motion: Motion,
    stage: Stage,
    effects: Effects,
    sounds: Option<Sounds>,
    camera: Camera,
    controls: Controls,
    hud: Hud,
    /// The engine the panel and the keys are about, and its setting the keys turn.
    engine: usize,
    selected: usize,
    turning: Option<Turning>,
    pointer: Vec2,
    /// Physical pixels per layout pixel.
    density: f32,
    /// The top of every passage before the first shot (metres).
    whole: Vec<f32>,
    /// The seed being typed, if one is.
    typed: Option<String>,
    /// The campaign this siege is part of, if it is.
    march: Option<March>,
    ended: bool,
    /// The engine was sent to another side: the camera goes with it.
    hauled: bool,
    /// Ticks the particles have not seen yet.
    particle_steps: u32,
}

impl Game {
    /// Sets the first siege up in `gpu`'s world.
    pub fn new(
        gpu: &mut Gpu,
        kits: &Kits,
        sounds: Option<Sounds>,
        script: Script,
        (seed, difficulty): (u32, Difficulty),
    ) -> Self {
        let siege = Siege::new(Scenario::castle(seed, difficulty));
        let stage = Stage::new(&mut gpu.world, &siege, kits);
        let effects = Effects::new(gpu);
        gpu.set_grading(grading());
        let mut motion = Motion::default();
        motion.read(&siege);
        Self {
            whole: whole(&siege),
            typed: None,
            march: None,
            camera: Camera::new(&siege),
            siege,
            script,
            commands: Vec::new(),
            most_ticks: MOST_TICKS,
            owed: 0.0,
            seconds: 0.0,
            motion,
            stage,
            effects,
            sounds,
            controls: Controls::new(),
            bare: false,
            paused: false,
            reach: true,
            hud: Hud::for_display(),
            engine: 0,
            selected: 0,
            turning: None,
            pointer: Vec2::ZERO,
            density: 1.0,
            ended: false,
            hauled: false,
            particle_steps: 0,
        }
    }

    pub fn controls(&mut self) -> &mut Controls {
        &mut self.controls
    }

    pub fn set_density(&mut self, density: f32) {
        self.density = density;
    }

    /// A user gesture happened: the browser lets sound start.
    pub fn unlock_sound(&mut self) {
        if let Some(sounds) = &mut self.sounds {
            sounds.unlock();
        }
    }

    pub fn look(&mut self, view: View) {
        self.camera.look(view, &self.siege, self.engine);
    }

    /// Looks from anywhere at `focus`, for pictures.
    pub fn place_camera(&mut self, focus: Vec3, yaw: f32, pitch: f32, distance: f32) {
        self.camera.place(focus, yaw, pitch, distance);
    }

    /// Turns the panel and the keys to the engine numbered `engine`.
    pub fn choose(&mut self, engine: usize) {
        if engine < self.siege.engines().len() && engine != self.engine {
            self.engine = engine;
            self.selected = 0;
            self.turning = None;
            if self.camera.view() == Some(View::Engine) {
                self.look(View::Engine);
            }
        }
    }

    fn chosen(&self) -> &Engine {
        &self.siege.engines()[self.engine]
    }

    /// Hauls the engine to a side in the next tick.
    pub fn haul(&mut self, station: usize) {
        self.commands.push(Command::Haul { station });
        self.hauled = true;
    }

    /// Sets how far the trebuchet stands back (metres), for pictures.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn stand_back(&mut self, back: f32) {
        let settings = self.siege.engine().settings();
        if let Some(setting) = settings.iter().position(|s| s.name == "Stand back") {
            let known = settings[setting];
            #[allow(clippy::cast_possible_truncation)]
            let steps = ((back - known.value) / known.step).round() as i16;
            self.commands.push(Command::Adjust {
                engine: 0,
                setting,
                steps,
            });
        }
    }

    pub fn point(&mut self, at: Vec2) {
        self.pointer = at;
    }

    /// The pointer went down at `at`; whether the HUD took it.
    pub fn press(&mut self, world: &mut render_engine::world::World, at: Vec2) -> bool {
        self.pointer = at;
        let Some(button) = self.hud.button(at) else {
            return false;
        };
        self.push(world, button);
        true
    }

    pub fn release(&mut self) {
        self.turning = None;
    }

    pub fn drag(&mut self, how: Drag, by: Vec2, frame: Vec2) {
        match how {
            Drag::Orbit => {
                let by = by * (ORBIT / self.density);
                self.camera.orbit(by.x, by.y);
            }
            // The ground stays under the pointer.
            Drag::Pan => {
                let metres = self.camera.metres_per_pixel(frame.y);
                self.camera.pan(-by.x * metres, by.y * metres * 1.6);
            }
        }
    }

    /// Zooms by wheel notches or a pinch: positive comes closer.
    pub fn zoom(&mut self, notches: f32) {
        self.camera.zoom(0.88f32.powf(notches));
    }

    fn push(&mut self, world: &mut render_engine::world::World, button: Button) {
        if let Some(march) = &mut self.march {
            march.raising &= button == Button::Raise;
        }
        if self.is_mapped() && !matches!(button, Button::Look(_) | Button::Sound) {
            self.push_on_the_map(world, button);
            return;
        }
        match button {
            Button::Campaign if self.march.is_none() => self.go_on_a_march(world, None),
            // A castle of its own again; the march is kept.
            Button::Campaign => self.besiege(world, (self.seed(), self.difficulty())),
            Button::MarchOn => self.show_the_map(),
            Button::Act if self.march.is_some() && self.ended => self.show_the_map(),
            Button::Raise => self.raise(),
            Button::March(_) => {}
            // On a march nothing is done over.
            Button::Restart | Button::NewCastle | Button::Seed | Button::Level(_)
                if self.march.is_some() => {}
            Button::Turn(setting, steps) => {
                self.selected = setting;
                self.turn(setting, steps);
                self.turning = Some(Turning {
                    setting,
                    steps,
                    again: HOLD,
                });
            }
            Button::Select(setting) => {
                if setting < self.chosen().settings().len() {
                    self.selected = setting;
                }
            }
            Button::Act => {
                // The ram and the tower roll up out of the first picture: go with it.
                let engine = self.engine;
                if self.chosen().state() == EngineState::Camped && self.camera.view().is_some() {
                    self.look(View::Engine);
                }
                self.commands.push(Command::Act { engine });
            }
            Button::Engine(engine) => self.choose(engine),
            Button::Withdraw => {
                let engine = self.engine;
                self.commands.push(Command::Withdraw { engine });
            }
            Button::Level(difficulty) => self.besiege(world, (self.seed(), difficulty)),
            Button::Side(by) => {
                let count = self.siege.scenario().stations.len();
                let station = (self.siege.station() + count).wrapping_add_signed(by) % count;
                self.haul(station);
            }
            Button::Restart => self.restart(world),
            Button::NewCastle => {
                self.besiege(world, (another(self.seed()), self.difficulty()));
            }
            Button::Seed => self.ask_seed(world),
            Button::Look(view) => self.look(view),
            Button::Pause => self.paused = !self.paused,
            Button::Reach => self.reach = !self.reach,
            Button::Sound => {
                if let Some(sounds) = &mut self.sounds {
                    sounds.toggle();
                }
            }
        }
    }

    fn is_mapped(&self) -> bool {
        self.march.as_ref().is_some_and(|march| march.mapped)
    }

    fn show_the_map(&mut self) {
        if let Some(march) = &mut self.march {
            march.mapped = !matches!(march.campaign.stage(), Leg::Besieging(_));
        }
    }

    /// What a button does while the map is shown.
    fn push_on_the_map(&mut self, world: &mut render_engine::world::World, button: Button) {
        let Some(march) = &mut self.march else {
            return;
        };
        let (seed, difficulty) = (march.campaign.seed(), march.campaign.difficulty());
        match button {
            Button::Campaign => self.besiege(world, (self.seed(), self.difficulty())),
            Button::Act if march.campaign.ahead().len() == 1 => self.march_to(world, 0),
            Button::March(castle) => self.march_to(world, castle),
            Button::NewCastle => self.go_on_a_march(world, Some((another(seed), difficulty))),
            Button::Level(level) if march.campaign.past().is_empty() => {
                self.go_on_a_march(world, Some((seed, level)));
            }
            _ => {}
        }
    }

    /// Goes on with the march that is kept, or with the one asked for.
    pub fn go_on_a_march(
        &mut self,
        world: &mut render_engine::world::World,
        asked: Option<(u32, Difficulty)>,
    ) {
        let march = March::open(march::kept(), asked, (self.seed(), self.difficulty()));
        #[cfg(target_arch = "wasm32")]
        crate::web::remember(
            "campaign",
            (march.campaign.seed(), march.campaign.difficulty()),
        );
        let stage = march.campaign.stage();
        self.march = Some(march);
        // A siege that was left begins again with its morning.
        if let Leg::Besieging(castle) = stage {
            self.set_out(world, castle);
        }
    }

    /// Sets out for a castle ahead.
    fn march_to(&mut self, world: &mut render_engine::world::World, castle: usize) {
        if let Some(march) = &mut self.march
            && march.campaign.choose(castle).is_some()
        {
            march.mapped = false;
            march.keep();
            self.set_out(world, castle);
        }
    }

    /// Sets the siege of a castle of the march up.
    fn set_out(&mut self, world: &mut render_engine::world::World, castle: usize) {
        let campaign = self.march.as_ref().map(|march| &march.campaign);
        if let Some(scenario) = campaign.and_then(|campaign| campaign.scenario(castle)) {
            self.stand_before(world, scenario);
        }
    }

    /// Leaves this castle of the march untaken, when asked a second time.
    fn raise(&mut self) {
        let Some(march) = &mut self.march else {
            return;
        };
        if std::mem::replace(&mut march.raising, true) && !self.ended {
            march.conclude(&self.siege);
            self.ended = true;
            self.show_the_map();
        }
    }

    fn turn(&mut self, setting: usize, steps: i16) {
        self.commands.push(Command::Adjust {
            engine: self.engine,
            setting,
            steps,
        });
        let now = self.now_ms();
        if let Some(sounds) = &mut self.sounds {
            sounds.cue("engine.adjusted", None, now);
        }
    }

    /// The seed of the castle on the field.
    pub fn seed(&self) -> u32 {
        self.siege.scenario().seed.unwrap_or_default()
    }

    fn difficulty(&self) -> Difficulty {
        self.siege.scenario().difficulty
    }

    /// Sets out against the castle of a seed at a difficulty.
    fn besiege(&mut self, world: &mut render_engine::world::World, castle: (u32, Difficulty)) {
        self.march = None;
        self.stand_before(world, Scenario::castle(castle.0, castle.1));
        #[cfg(target_arch = "wasm32")]
        crate::web::remember("seed", castle);
    }

    fn stand_before(&mut self, world: &mut render_engine::world::World, scenario: Scenario) {
        self.typed = None;
        self.choose(0);
        self.siege = Siege::new(scenario);
        self.begin(world);
        self.script.renew();
        self.whole = whole(&self.siege);
        self.look(View::Field);
    }

    /// Lets the player type a seed: into the HUD, or on a page into the browser's own prompt,
    /// which brings a phone's keyboard up.
    fn ask_seed(&mut self, world: &mut render_engine::world::World) {
        #[cfg(target_arch = "wasm32")]
        if let Some(seed) = crate::web::ask_seed(self.seed()) {
            self.besiege(world, (seed, self.difficulty()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = world;
            self.typed = Some(String::new());
        }
    }

    /// A key for the seed being typed; whether it was one.
    pub fn type_key(&mut self, world: &mut render_engine::world::World, code: KeyCode) -> bool {
        let Some(typed) = &mut self.typed else {
            return false;
        };
        let name = format!("{code:?}");
        let digit = name.strip_prefix("Digit").or(name.strip_prefix("Numpad"));
        match code {
            KeyCode::Escape => self.typed = None,
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let seed = typed.parse();
                self.typed = None;
                if let Ok(seed) = seed {
                    self.besiege(world, (seed, self.difficulty()));
                }
            }
            _ => {
                if let Some(digit) = digit.filter(|d| d.len() == 1 && typed.len() < 9) {
                    typed.push_str(digit);
                }
            }
        }
        true
    }

    /// Sets the siege up again; the engines keep their settings and the trebuchet its place.
    fn restart(&mut self, world: &mut render_engine::world::World) {
        let station = self.siege.station();
        let engines = self.siege.engines().iter();
        let kept: Vec<Vec<f32>> = engines
            .map(|engine| engine.settings().iter().map(|s| s.value).collect())
            .collect();
        self.siege = Siege::new(self.siege.scenario().clone());
        self.begin(world);
        self.commands.push(Command::Haul { station });
        for (index, (values, engine)) in kept.iter().zip(self.siege.engines()).enumerate() {
            self.commands
                .extend(turns(index, values, engine.settings()));
        }
        if let Some(view @ (View::Stone | View::Engine)) = self.camera.view() {
            self.look(view);
        }
    }

    /// Lays a plainer country, for who draws slowly.
    #[cfg(target_arch = "wasm32")]
    pub fn simplify(&mut self, world: &mut render_engine::world::World) {
        self.stage.simplify(world, &self.siege);
    }

    /// Puts a siege that has just been set up on the stage.
    fn begin(&mut self, world: &mut render_engine::world::World) {
        self.commands.clear();
        self.stage.begin(world, &self.siege);
        self.motion = Motion::default();
        self.motion.read(&self.siege);
        self.ended = false;
        self.paused = false;
    }

    fn now_ms(&self) -> f64 {
        f64::from(self.seconds) * 1000.0
    }

    fn take_input(&mut self, world: &mut render_engine::world::World, seconds: f32) {
        for action in self.controls.take_pressed() {
            // On the map the views' numbers are the castles'.
            if self.is_mapped()
                && let Some(castle) = controls::VIEWS.iter().position(|view| *view == action)
            {
                self.push(world, Button::March(castle));
                continue;
            }
            let settings = self.chosen().settings().len();
            match action.as_str() {
                controls::ACT => self.push(world, Button::Act),
                controls::NEXT_ENGINE => {
                    self.choose((self.engine + 1) % self.siege.engines().len());
                }
                controls::WITHDRAW => self.push(world, Button::Withdraw),
                controls::NEXT_SIDE => self.push(world, Button::Side(1)),
                controls::NEW_CASTLE => self.push(world, Button::NewCastle),
                controls::RESTART => self.push(world, Button::Restart),
                controls::SOUND => self.push(world, Button::Sound),
                controls::PAUSE => self.push(world, Button::Pause),
                controls::REACH => self.push(world, Button::Reach),
                controls::CAMPAIGN if !self.hud.is_split() => self.push(world, Button::Campaign),
                _ if self.is_mapped() => {}
                controls::NEXT_SETTING => self.selected = (self.selected + 1) % settings,
                controls::PREVIOUS_SETTING => {
                    self.selected = (self.selected + settings - 1) % settings;
                }
                controls::MORE | controls::LESS => {
                    let step = if action == controls::MORE { 1 } else { -1 };
                    self.push(world, Button::Turn(self.selected, step));
                    // A phone tap can press and release between two frames.
                    self.key_released();
                }
                other => {
                    if let Some(index) = controls::VIEWS.iter().position(|view| *view == other) {
                        self.look(View::ALL[index]);
                    }
                }
            }
        }
        let axis = |less, more| self.controls.axis(less, more);
        let pan = self.camera.distance() * PAN * seconds;
        let (right, ahead) = (
            axis(controls::PAN_LEFT, controls::PAN_RIGHT) * pan,
            axis(controls::PAN_BACK, controls::PAN_AHEAD) * pan,
        );
        let turn = axis(controls::TURN_LEFT, controls::TURN_RIGHT) * TURN * seconds;
        let zoom = axis(controls::ZOOM_OUT, controls::ZOOM_IN) * ZOOM * seconds;
        if right != 0.0 || ahead != 0.0 {
            self.camera.pan(right, ahead);
        }
        if turn != 0.0 {
            self.camera.orbit(turn, 0.0);
        }
        if zoom != 0.0 {
            self.camera.zoom((-zoom).exp());
        }
        if let Some(turning) = &mut self.turning {
            turning.again -= seconds;
            if turning.again <= 0.0 {
                turning.again += REPEAT;
                let (setting, steps) = (turning.setting, turning.steps);
                self.turn(setting, steps);
            }
        }
    }

    /// Lets a held key's turning go with the key.
    pub fn key_released(&mut self) {
        if self.controls.axis(controls::LESS, controls::MORE) == 0.0 {
            self.turning = None;
        }
    }

    /// Goes with the engine if it was hauled.
    fn follow_haul(&mut self) {
        if std::mem::take(&mut self.hauled)
            && let Some(view) = self.camera.view()
        {
            self.look(view);
        }
    }

    fn tick(&mut self, gpu: &mut Gpu) {
        let mut commands = std::mem::take(&mut self.commands);
        let played = self.script.next(&self.siege);
        self.hauled |= played.iter().any(|c| matches!(c, Command::Haul { .. }));
        commands.extend(played);
        self.siege.tick(&commands);
        self.follow_haul();
        self.motion.read(&self.siege);
        let masonry = self.siege.scenario().structure.blocks.first();
        let masonry = masonry.map_or(Material::Limestone, |block| block.material);
        self.effects.tick(gpu, self.siege.events(), masonry);
        for (at, speed) in self.stage.splashes(&self.motion) {
            self.effects.splash(gpu, at, speed);
        }
        self.effects
            .warm(gpu, self.siege.scenario(), self.siege.ticks());
        if let Some((_, tower)) = self.siege.tower() {
            self.effects.burn(gpu, tower, self.siege.ticks());
        }
        let now = self.now_ms();
        if let Some(sounds) = &mut self.sounds {
            sounds.tick(self.siege.events(), now);
        }
        if !self.ended && self.siege.outcome() != Outcome::Playing {
            self.ended = true;
            if let Some(march) = &mut self.march {
                march.conclude(&self.siege);
            }
            let kind = match self.siege.outcome() {
                Outcome::Won(_) => "siege.won",
                _ => "siege.lost",
            };
            if let Some(sounds) = &mut self.sounds {
                sounds.cue(kind, None, now);
            }
        }
    }

    /// Where the stone to watch is: in the engine, in the air, or a while where it came down.
    fn watched(&self) -> Option<Vec3> {
        let engine = self.siege.engine();
        let shot = self.siege.shots().last();
        let at = |id| self.siege.field().pose(id).map(|pose| vec3(pose.position));
        match shot {
            Some(shot) if engine.loaded() != Some(shot.stone) => {
                let down = shot.landed.then(|| shot.path.last().copied()).flatten();
                if let Some(down) = down {
                    let since = self.siege.ticks().saturating_sub(shot.since);
                    if since > LINGER && engine.loaded().is_some() {
                        return None;
                    }
                    return Some(vec3(down));
                }
                at(shot.stone)
            }
            _ => engine.loaded().and_then(at),
        }
    }

    /// From the ram towards the gate, so that both are in the picture.
    fn ahead_of_the_ram(&self) -> Vec3 {
        let frame = self.siege.gate().map(|gate| gate.gate().frame);
        frame.map_or(Vec3::ZERO, |frame| {
            Vec3::new(-frame.yaw.sin(), 0.0, -frame.yaw.cos()) * 2.0
        })
    }

    /// The most seconds a frame plays, however long the last one took.
    pub fn longest(&self) -> f32 {
        (self.most_ticks as f32 * TICK).max(0.1)
    }

    /// Plays `seconds`: the ticks that fit into them.
    pub fn play(&mut self, gpu: &mut Gpu, seconds: f32) {
        self.take_input(&mut gpu.world, seconds);
        self.seconds += seconds;
        if self.is_mapped() {
            // The field behind the map stands still.
        } else if self.paused {
            // Orders are taken while time stands still, and show at once.
            let commands = std::mem::take(&mut self.commands);
            if !commands.is_empty() {
                self.siege.order(&commands);
                self.motion.read(&self.siege);
                self.follow_haul();
            }
        } else {
            self.owed += seconds;
        }
        let come_up = |game: &Self| game.siege.tower().is_some_and(|(_, t)| has_come_up(t));
        let before = come_up(self);
        let mut ticks = 0;
        while self.owed >= TICK {
            if ticks == self.most_ticks {
                self.owed = 0.0;
                break;
            }
            self.owed -= TICK;
            self.tick(gpu);
            ticks += 1;
        }
        self.particle_steps = (self.particle_steps + ticks).min(MOST_PARTICLE_STEPS);
        // Whoever goes along with the tower sees its bridge come down from beside it.
        if self.camera.view() == Some(View::Engine)
            && matches!(self.chosen(), Engine::Tower(_))
            && !before
            && come_up(self)
        {
            self.look(View::Engine);
        }
        let watched = match self.camera.view() {
            Some(View::Engine) => match self.chosen() {
                Engine::Ram(ram) => {
                    Some(vec3(ram.stand().0) + Vec3::Y * 2.0 + self.ahead_of_the_ram())
                }
                Engine::Tower(tower) => Some(watched_tower(tower)),
                Engine::Trebuchet(_) => self.watched(),
            },
            _ => self.watched(),
        };
        self.camera.tick(seconds, watched);
    }

    /// Draws the siege as it is.
    ///
    /// # Errors
    ///
    /// If the GPU fails.
    pub fn draw(&mut self, gpu: &mut Gpu) -> Result<(), String> {
        let share = (self.owed / TICK).clamp(0.0, 1.0);
        let (eye, forward) = self
            .camera
            .eye(self.siege.scenario().structure.mound.as_ref());
        self.stage.show(
            &mut gpu.world,
            &self.siege,
            &self.motion,
            share,
            (self.seconds, eye),
        );
        self.stage.mark(
            &mut gpu.world,
            &self.siege,
            self.reach && !self.bare,
            (!self.bare).then_some(self.engine),
        );
        #[allow(clippy::cast_precision_loss)]
        let size = Vec2::new(gpu.size().0 as f32, gpu.size().1 as f32);
        self.hud.lay_out(
            &Shown {
                siege: &self.siege,
                engine: self.engine,
                selected: self.selected,
                pointer: self.pointer,
                view: self.camera.view(),
                paused: self.paused,
                reach: self.reach,
                sound: self.sounds.as_ref().is_some_and(Sounds::on),
                whole: &self.whole,
                typed: self.typed.as_deref(),
                march: self.march.as_ref(),
            },
            size,
            self.density,
        );
        if let Some(sounds) = &mut self.sounds {
            sounds.pump(eye, self.camera.right());
        }
        let mut scene = scene(eye, forward, self.seconds);
        let steps = std::mem::take(&mut self.particle_steps);
        let panels = if self.bare { &[] } else { self.hud.items() };
        gpu.render(&mut scene, panels, steps)
    }

    /// What the page and its checks can read (`window.siege`).
    pub fn state(&self, renderer: &str) -> String {
        let siege = &self.siege;
        let (outcome, by) = match siege.outcome() {
            Outcome::Playing => ("playing", None),
            Outcome::Won(by) => ("won", Some(format!("{by:?}"))),
            Outcome::Lost => ("lost", None),
        };
        let settings: serde_json::Map<String, serde_json::Value> = self
            .chosen()
            .settings()
            .iter()
            .map(|s| (s.name.to_owned(), s.value.into()))
            .collect();
        let buttons: serde_json::Map<String, serde_json::Value> = self
            .hud
            .buttons()
            .map(|(button, at)| (format!("{button:?}"), serde_json::json!([at.x, at.y])))
            .collect();
        serde_json::json!({
            "renderer": renderer,
            "buttons": buttons,
            "ticks": siege.ticks(),
            "stones": siege.stones(),
            "shots": siege.shots().len(),
            "broken": siege.shots().iter().map(|shot| shot.broken).sum::<u32>(),
            "seed": siege.scenario().seed,
            "castle": siege.scenario().name,
            "blocks": siege.scenario().structure.blocks.len(),
            "side": siege.scenario().stations[siege.station()].name,
            "wall": siege.breach().map(|breach| breach.height),
            "engine": format!("{:?}", siege.engine().state()),
            "settings": settings,
            "outcome": outcome,
            "difficulty": siege.scenario().difficulty.name(),
            "banner": siege.banner().map(|banner| format!("{banner:?}")),
            "chosen": self.engine,
            "ram": siege.ram().map(|(_, ram)| serde_json::json!({
                "state": format!("{:?}", ram.state()),
                "far": ram.way().0,
                "hides": ram.hides(),
                "until": ram.until_strike(siege.field()),
            })),
            "tower": siege.tower().map(|(engine, tower)| serde_json::json!({
                "engine": engine,
                "state": format!("{:?}", tower.state()),
                "far": tower.way().0,
                "at": vec3(tower.stand().0).to_array(),
                "storeys": tower.storeys(),
                "fire": tower.fire(),
                "loss": tower.loss().map(|loss| format!("{loss:?}")),
                "lands": siege.storm().lands().map(|lands| format!("{lands:?}")),
                "onTheWall": siege.storm().on_the_wall(siege.people()),
            })),
            "blows": siege.blows().len(),
            "gate": siege.gate().map(siege_sim::Gateway::holds),
            "by": by,
            "paused": self.paused,
            "garrison": serde_json::json!({
                "up": siege.garrison().strength(siege.people()).0,
                "whole": siege.garrison().strength(siege.people()).1,
                "spirit": siege.garrison().spirit(siege.people()),
                "timber": siege.garrison().timber(),
                "engines": siege.garrison().throwers().iter().filter(|t| !t.is_lost()).count(),
                "barricades": siege.garrison().barricades().len(),
            }),
            "crews": (0..siege.engines().len()).map(|engine| {
                let muster = siege.besiegers().muster(siege.people(), engine);
                serde_json::json!([muster.fit, muster.wounded, muster.whole])
            }).collect::<Vec<_>>(),
            "camp": siege.besiegers().resting(siege.people()),
            "daylight": siege.daylight(),
            "crossing": (0..siege.engines().len()).map(|e| siege.crossing(e)).collect::<Vec<_>>(),
            "march": self.march.as_ref().map(|march| {
                let campaign = &march.campaign;
                let company = campaign.company();
                serde_json::json!({
                    "seed": campaign.seed(),
                    "difficulty": campaign.difficulty().name(),
                    "map": march.mapped,
                    "stage": format!("{:?}", campaign.stage()),
                    "people": company.fit,
                    "hurt": company.hurt,
                    "stones": company.stones,
                    "past": campaign.past().iter().map(|a| (&a.name, a.report.taken)).collect::<Vec<_>>(),
                    "ahead": campaign.ahead().iter().map(|halt| &halt.name).collect::<Vec<_>>(),
                    "seat": campaign.seat().name,
                })
            }),
            "arrows": siege.missiles().flying().len() + siege.missiles().spent().count(),
        })
        .to_string()
    }
}

/// The top of every passage.
fn whole(siege: &Siege) -> Vec<f32> {
    siege.breaches().iter().map(|b| b.height).collect()
}

/// The seed after `seed`: as far from it as any, and always the same.
fn another(seed: u32) -> u32 {
    seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 1_000_000
}

fn grading() -> ColorGrading {
    let section = ColorGradingSection {
        saturation: 1.0,
        contrast: 1.06,
        ..ColorGradingSection::default()
    };
    ColorGrading::with_identical_sections(
        ColorGradingGlobal {
            temperature: 0.0,
            ..ColorGradingGlobal::default()
        },
        section,
    )
}

/// The light of the field: a clear late afternoon, the sun over the engine's left shoulder and low
/// along the front, so that it rakes the wall and every joint and corbel casts a shadow.
fn scene(eye: Vec3, forward: Vec3, time: f32) -> Scene {
    Scene {
        camera: Lens {
            eye,
            target: eye + forward,
            up: Vec3::Y,
            fov_y: FOV_Y,
            near: 0.3,
            ev100: 12.15,
            shadow_filter: ShadowFilter::Gaussian,
            // Bright stone and turf keep their colour in it.
            tonemapping: Tonemapping::TonyMcMapface,
        },
        clear_color: Vec3::new(0.45, 0.6, 0.85),
        sun: Some(Sun {
            direction: Vec3::new(0.80, -0.62, -0.34).normalize(),
            color: Vec3::new(1.0, 0.90, 0.74),
            illuminance: 34_000.0,
            shadows: Some(SunShadows {
                first_cascade_far_bound: 28.0,
                max_distance: 260.0,
                min_caster_texels: 1.0,
                ..SunShadows::default()
            }),
        }),
        moon: None,
        sky: Some(Sky::default()),
        point_lights: Vec::new(),
        spot_lights: Vec::new(),
        shadow_maps: ShadowMapSizes::default(),
        ambient: Ambient {
            color: Vec3::new(0.80, 0.79, 0.96),
            brightness: 3_200.0,
        },
        environment: None,
        fog: Some(Fog {
            color: Vec3::new(0.52, 0.64, 0.82).extend(0.55),
            falloff: FogFalloff::Linear {
                start: 170.0,
                end: 1300.0,
            },
            ..Fog::default()
        }),
        overlay: Vec::new(),
        time,
    }
}
