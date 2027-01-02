//! The HUD: the engine's settings as buttons and bars, the stones left, how far the wall is
//! down, where the last stone went, and how the siege ended. It is laid out anew every frame
//! from the siege; the engine panel shows whatever [`siege_sim::Engine::settings`] lists. The map of
//! a campaign is in [`map`].

mod map;

use crate::camera::View;
use crate::march::March;
use crate::ui::{self, CAP_HEIGHT, Item, advance};
use render_engine::glam::{Vec2, Vec4};
use siege_sim::breach::{Breach, CLIMBABLE};
use siege_sim::engine::{GOOD_HEAVE, MOST_STEP, Timing};
use siege_sim::math::turn;
use siege_sim::storm::HOLDERS;
use siege_sim::structure::PassageKind;
use siege_sim::{
    Banner, Barrier, Blow, Difficulty, Ease, Engine, EngineState, Lands, Loss, Outcome, Ram,
    Scenario, Scout, Setting, Shot, Siege, Skill, Stance, Tower, Vector, WayIn, WonBy,
};

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Turn a setting down or up, for as long as it is held.
    Turn(usize, i16),
    Select(usize),
    /// Haul the engine this many sides on.
    Side(isize),
    /// The chosen engine's next piece of work.
    Act,
    /// Choose the engine numbered so.
    Engine(usize),
    /// Take the ram back from the walls.
    Withdraw,
    Restart,
    NewCastle,
    /// Besiege this castle at another difficulty.
    Level(Difficulty),
    /// Type the castle's seed.
    Seed,
    Look(View),
    Sound,
    /// Stop time or let it go on; orders can be given meanwhile.
    Pause,
    /// Show or hide how far the garrison's bows reach.
    Reach,
    /// Go on a campaign, or leave the one there is for a single siege; it is kept.
    Campaign,
    /// Set out for one of the castles ahead.
    March(usize),
    /// Go on from a siege that is over to the map.
    MarchOn,
    /// Leave this castle untaken; asked twice.
    Raise,
}

#[derive(Clone, Copy, Debug)]
struct Region {
    from: Vec2,
    to: Vec2,
    button: Button,
}

/// What the HUD shows beside the siege itself.
pub struct Shown<'a> {
    pub siege: &'a Siege,
    /// The engine the panel is about.
    pub engine: usize,
    /// Its setting the keys turn.
    pub selected: usize,
    pub pointer: Vec2,
    pub view: Option<View>,
    pub sound: bool,
    pub paused: bool,
    pub reach: bool,
    /// The top of every passage before the first shot (metres).
    pub whole: &'a [f32],
    /// The seed being typed.
    pub typed: Option<&'a str>,
    /// The campaign this siege is part of.
    pub march: Option<&'a March>,
}

#[derive(Default)]
pub struct Hud {
    split: bool,
    items: Vec<Item>,
    regions: Vec<Region>,
    scale: f32,
    /// Whether the castle's panel stands beside the engine's instead of above it.
    beside: bool,
}

const INK: Vec4 = Vec4::new(0.90, 0.87, 0.80, 1.0);
const FADED: Vec4 = Vec4::new(0.50, 0.47, 0.41, 1.0);
const PANEL: Vec4 = Vec4::new(0.012, 0.011, 0.010, 0.78);
const RAISED: Vec4 = Vec4::new(0.09, 0.08, 0.07, 0.95);
const LIT: Vec4 = Vec4::new(0.20, 0.17, 0.13, 0.98);
const EMBER: Vec4 = Vec4::new(0.86, 0.25, 0.035, 1.0);
const EMBER_LIT: Vec4 = Vec4::new(1.0, 0.38, 0.08, 1.0);
const GARRISON: Vec4 = Vec4::new(0.55, 0.05, 0.035, 1.0);
const GOLD: Vec4 = Vec4::new(0.93, 0.62, 0.16, 1.0);

#[derive(Clone, Copy)]
enum Side {
    Left,
    Middle,
    Right,
}

impl Hud {
    pub fn for_display() -> Self {
        #[cfg(target_arch = "wasm32")]
        let split = crate::web::query("seat").is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let split = false;
        Self {
            split,
            ..Self::default()
        }
    }

    /// One of several views on a screen, which the page around them governs.
    pub fn is_split(&self) -> bool {
        self.split
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Every button and its middle, for the page's checks.
    pub fn buttons(&self) -> impl Iterator<Item = (Button, Vec2)> + '_ {
        self.regions
            .iter()
            .map(|region| (region.button, (region.from + region.to) / 2.0))
    }

    /// The button under `at`, topmost first.
    pub fn button(&self, at: Vec2) -> Option<Button> {
        let hit = |r: &&Region| at.cmpge(r.from).all() && at.cmplt(r.to).all();
        self.regions.iter().rev().find(hit).map(|r| r.button)
    }

    fn rect(&mut self, at: Vec2, size: Vec2, radius: f32, color: Vec4) {
        self.items.push(Item::Rect {
            position: at,
            size,
            radius: radius * self.scale,
            color,
        });
    }

    /// `text` with its capitals centred on `at.y`.
    fn text(&mut self, text: &str, at: Vec2, size: f32, color: Vec4, side: Side) {
        let size = (size * self.scale).round();
        let shift = match side {
            Side::Left => 0.0,
            Side::Middle => advance(text, size) / 2.0,
            Side::Right => advance(text, size),
        };
        let pen = Vec2::new(at.x - shift, at.y + size * CAP_HEIGHT / 2.0).round();
        self.items.extend(ui::glyphs(text, pen, size, color));
    }

    fn click(&mut self, at: Vec2, size: Vec2, button: Button) {
        self.regions.push(Region {
            from: at,
            to: at + size,
            button,
        });
    }

    fn push(&mut self, label: &str, at: Vec2, size: Vec2, on: bool, pointer: Vec2, button: Button) {
        let over = pointer.cmpge(at).all() && pointer.cmplt(at + size).all();
        self.rect(at, size, 5.0, if over { LIT } else { RAISED });
        let color = if on { GOLD } else { INK };
        self.text(label, at + size / 2.0, 15.0, color, Side::Middle);
        self.click(at, size, button);
    }

    /// Lays the HUD out in a frame of `size` pixels whose layout pixel is `density` of them.
    pub fn lay_out(&mut self, shown: &Shown, size: Vec2, density: f32) {
        self.items.clear();
        self.regions.clear();
        // The layout is made for 1280×720 and shrinks on a phone, down to what can be read.
        let room = (size.x / density / 1280.0).min(size.y / density / 720.0);
        self.scale = density * room.clamp(0.62, 1.3);
        // Where even that is too high for the castle's panel above the engine's, the castle's
        // stands beside it.
        let above = self.engine_height(shown) + CASTLE.y * self.scale + 40.0 * self.scale;
        self.beside = above > size.y;
        if let Some(march) = shown.march.filter(|march| march.mapped) {
            self.map(shown, march, size);
            return;
        }
        if !self.split {
            self.castle_panel(shown);
        }
        self.engine_panel(shown, size);
        self.siege_panel(shown, size);
        if !self.split {
            self.view_buttons(shown, size);
        }
        self.last_shot(shown, size);
        if shown.siege.outcome() != Outcome::Playing {
            self.ending(shown, size);
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn engine_height(&self, shown: &Shown) -> f32 {
        (236.0 + 43.0 * most_rows(shown.siege) as f32) * self.scale
    }

    #[allow(clippy::cast_precision_loss)]
    fn engine_panel(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let engine = &shown.siege.engines()[shown.engine];
        let settings = engine.settings();
        let (width, row) = (322.0 * s, 43.0 * s);
        // As high as the engine with the most settings makes it: the panel stays where it is.
        let rows = most_rows(shown.siege);
        let height = self.engine_height(shown);
        let at = Vec2::new(16.0 * s, size.y - height - 16.0 * s);
        self.rect(at, Vec2::new(width, height), 8.0, PANEL);
        self.click(at, Vec2::new(width, height), Button::Select(usize::MAX));
        let left = at.x + 16.0 * s;
        let right = at.x + width - 16.0 * s;
        self.tabs(shown, at, width);
        let at = at + Vec2::Y * 34.0 * s;
        let (doing, label, ready) = work(shown.siege, shown.engine);
        let label = if self.split {
            label.replace(" ·  SPACE", " ·  ACT")
        } else {
            label
        };
        let title = at.y + 24.0 * s;
        let color = if ready { GOLD } else { FADED };
        self.text(&doing, Vec2::new(left, title), 14.0, color, Side::Left);
        self.danger(shown.siege, engine, Vec2::new(right, title));
        let crew = Vec2::new(left, at.y + 45.0 * s);
        self.muster(shown.siege, shown.engine, crew, right);
        let state = Vec2::new(left, at.y + 60.0 * s);
        match engine {
            Engine::Ram(ram) => self.shed(shown, ("Shed", ram.soundness()), None, state, right),
            Engine::Tower(tower) => {
                let sound = tower.storeys().into_iter().fold(1.0, f32::min);
                let fire = Some(tower.fire()).filter(|fire| *fire > 0.0);
                self.shed(shown, ("Frame", sound), fire, state, right);
            }
            Engine::Trebuchet(_) => self.side(shown, Vec2::new(left, at.y + 62.0 * s), right),
        }
        let mut y = at.y + 104.0 * s;
        for (index, setting) in settings.iter().enumerate() {
            let selected = index == shown.selected;
            let line = Vec2::new(at.x + 6.0 * s, y);
            let line_size = Vec2::new(width - 12.0 * s, row - 3.0 * s);
            if selected {
                self.rect(line, line_size, 5.0, Vec4::new(0.10, 0.085, 0.065, 0.9));
                let mark = Vec2::new(3.0 * s, line_size.y);
                self.rect(line, mark, 1.5, EMBER);
            }
            self.click(line, line_size, Button::Select(index));
            let middle = y + 17.0 * s;
            let color = if selected { INK } else { FADED };
            self.text(
                setting.name,
                Vec2::new(left, middle),
                15.0,
                color,
                Side::Left,
            );
            let knob = Vec2::new(32.0 * s, 32.0 * s);
            let more = Vec2::new(right - knob.x, y + 5.0 * s);
            let less = Vec2::new(right - knob.x - 98.0 * s, y + 5.0 * s);
            self.push(
                "−",
                less,
                knob,
                false,
                shown.pointer,
                Button::Turn(index, -1),
            );
            self.push(
                "+",
                more,
                knob,
                false,
                shown.pointer,
                Button::Turn(index, 1),
            );
            let value = Vec2::new((less.x + knob.x + more.x) / 2.0, y + 21.0 * s);
            let read = reading(engine, setting);
            let size = if read.len() > 8 { 13.0 } else { 16.0 };
            self.text(&read, value, size, INK, Side::Middle);
            // Where the value is in its range.
            let bar = Vec2::new(left, y + 33.0 * s);
            let bar_size = Vec2::new(less.x - left - 16.0 * s, 3.0 * s);
            self.rect(bar, bar_size, 1.5, Vec4::new(0.16, 0.15, 0.13, 1.0));
            let share = (setting.value - setting.min) / (setting.max - setting.min);
            let dot = 9.0 * s;
            let dot_at =
                bar + Vec2::new(bar_size.x * share - dot / 2.0, bar_size.y / 2.0 - dot / 2.0);
            let color = if selected { EMBER } else { FADED };
            self.rect(dot_at, Vec2::splat(dot), 4.5, color);
            y += row;
        }
        if let Some(ram) = engine.as_ram() {
            self.gate(shown, ram, Vec2::new(left, y), right);
        }
        if let Some(tower) = engine.as_tower() {
            self.prospect(shown.siege, tower, Vec2::new(left, y));
        }
        y += row * (rows - settings.len()) as f32;
        match engine
            .as_ram()
            .map(|ram| ram.until_strike(shown.siege.field()))
        {
            Some(Some(left_over)) => {
                let meter = Vec2::new(left, y + 6.0 * s);
                self.swing(left_over, meter, right - left);
            }
            _ => {
                let hint = settings.get(shown.selected);
                let hint = hint.map_or_else(String::new, |s| advice(shown.siege, engine, s));
                self.text(
                    &hint,
                    Vec2::new(left, y + 13.0 * s),
                    13.0,
                    FADED,
                    Side::Left,
                );
            }
        }
        let button = Vec2::new(left, y + 32.0 * s);
        let button_size = Vec2::new(right - left, 48.0 * s);
        let over =
            shown.pointer.cmpge(button).all() && shown.pointer.cmplt(button + button_size).all();
        let color = match (ready, over) {
            (true, false) => EMBER,
            (true, true) => EMBER_LIT,
            _ => RAISED,
        };
        self.rect(button, button_size, 6.0, color);
        let color = if ready { Vec4::ONE } else { FADED };
        self.text(
            &label,
            button + button_size / 2.0,
            19.0,
            color,
            Side::Middle,
        );
        self.click(button, button_size, Button::Act);
    }

    /// The engines, to choose between.
    #[allow(clippy::cast_precision_loss)]
    fn tabs(&mut self, shown: &Shown, at: Vec2, width: f32) {
        let s = self.scale;
        let engines = shown.siege.engines();
        let tab = Vec2::new((width - 12.0 * s) / engines.len() as f32, 32.0 * s);
        for (index, engine) in engines.iter().enumerate() {
            let place = at + Vec2::new(6.0 * s + tab.x * index as f32, 6.0 * s);
            let on = index == shown.engine;
            let over = shown.pointer.cmpge(place).all() && shown.pointer.cmplt(place + tab).all();
            let color = match (on, over) {
                (true, _) => RAISED,
                (false, true) => LIT,
                _ => Vec4::ZERO,
            };
            self.rect(place, tab - Vec2::X * 4.0 * s, 5.0, color);
            let middle = place + tab / 2.0 - Vec2::X * 2.0 * s;
            let color = if on { INK } else { FADED };
            let name = engine.name().to_uppercase();
            self.text(&name, middle, 16.0, color, Side::Middle);
            self.click(place, tab, Button::Engine(index));
        }
    }

    /// A named share of something, as a bar.
    fn share(&mut self, name: &str, share: f32, at: Vec2, right: f32, color: Vec4) {
        let s = self.scale;
        self.text(name, Vec2::new(at.x, at.y), 14.0, FADED, Side::Left);
        let bar = Vec2::new(at.x + 74.0 * s, at.y - 4.0 * s);
        let size = Vec2::new(right - bar.x, 8.0 * s);
        self.rect(bar, size, 3.0, Vec4::new(0.12, 0.11, 0.10, 1.0));
        let filled = Vec2::new(size.x * share.clamp(0.0, 1.0), size.y);
        self.rect(bar, filled, 3.0, color);
    }

    /// How many bows reach an engine where it stands.
    fn danger(&mut self, siege: &Siege, engine: &Engine, at: Vec2) {
        if siege.garrison().spec().is_none() {
            return;
        }
        let bows = bows_on(siege, engine.stand().0);
        let (text, color) = match (engine.state(), bows) {
            // Its people wait out of reach until it is to go.
            (EngineState::Camped | EngineState::Wrecked, _) => return,
            (_, 0) => ("Out of bowshot".to_owned(), FADED),
            (_, 1) => ("1 bow reaches it".to_owned(), EMBER_LIT),
            (_, bows) => (format!("{bows} bows reach it"), EMBER_LIT),
        };
        self.text(&text, at, 13.0, color, Side::Right);
    }

    /// An engine's people, one dot each: up, hurt or out; and how many wait to take a place.
    #[allow(clippy::cast_precision_loss)]
    fn muster(&mut self, siege: &Siege, engine: usize, at: Vec2, right: f32) {
        let s = self.scale;
        let besiegers = siege.besiegers();
        let muster = besiegers.muster(siege.people(), engine);
        self.text("Crew", at, 14.0, FADED, Side::Left);
        // A tower has a lot of people: two rows of small dots.
        let many = muster.whole > 8;
        let (dot, step) = if many {
            (7.0 * s, 10.0)
        } else {
            (11.0 * s, 15.0)
        };
        for i in 0..muster.whole {
            let color = if i < muster.fit {
                INK
            } else if i < muster.fit + muster.wounded {
                EMBER_LIT
            } else {
                Vec4::new(0.12, 0.11, 0.10, 1.0)
            };
            let (column, row) = if many { (i % 8, i / 8) } else { (i, 0) };
            let drop = if many { row as f32 * 9.0 - 8.0 } else { -5.5 };
            let place = Vec2::new(at.x + (74.0 + step * column as f32) * s, at.y + drop * s);
            self.rect(place, Vec2::splat(dot), 5.5, color);
        }
        let driven = besiegers.bands().get(engine).is_some_and(|b| b.driven_off);
        let text = match (driven, besiegers.resting(siege.people())) {
            (true, _) => "driven off".to_owned(),
            (_, (0, 0)) => "camp is empty".to_owned(),
            (_, (fit, 0)) => format!("{fit} rest in camp"),
            (_, (fit, hurt)) => format!("{fit} in camp, {hurt} hurt"),
        };
        self.text(&text, Vec2::new(right, at.y), 13.0, FADED, Side::Right);
    }

    /// What is left of an engine's house, how far it burns, and the way back.
    fn shed(
        &mut self,
        shown: &Shown,
        (name, sound): (&str, f32),
        fire: Option<f32>,
        at: Vec2,
        right: f32,
    ) {
        let s = self.scale;
        let back = Vec2::new(66.0 * s, 28.0 * s);
        let place = Vec2::new(right - back.x, at.y + 5.0 * s);
        self.push(
            "B Back",
            place,
            back,
            false,
            shown.pointer,
            Button::Withdraw,
        );
        let end = place.x - 12.0 * s;
        let line = Vec2::new(at.x, at.y + 19.0 * s);
        match fire {
            Some(fire) => {
                self.share(name, sound, line - Vec2::Y * 7.0 * s, end, INK);
                self.share("Fire", fire, line + Vec2::Y * 9.0 * s, end, EMBER_LIT);
            }
            None => self.share(name, sound, line, end, INK),
        }
    }

    /// What can be told of a siege tower's way before it goes, and then how it fares over the wall.
    fn prospect(&mut self, siege: &Siege, tower: &Tower, at: Vec2) {
        let s = self.scale;
        let Some(prospect) = siege.prospect() else {
            return;
        };
        let camped = tower.state() == EngineState::Camped;
        let lands = siege.storm().lands().unwrap_or(prospect.lands);
        let over = prospect.hinge - prospect.top;
        let (bridge, good) = match lands {
            Lands::Well => (
                format!(
                    "Bridge {:.1} m, wall {:.1} m: it lands",
                    prospect.hinge, prospect.top
                ),
                true,
            ),
            Lands::TooLow => (
                format!("Bridge {:.1} m too low for this wall", -over),
                false,
            ),
            Lands::TooHigh => (format!("Bridge {over:.1} m too high for this wall"), false),
            Lands::Short => (
                "The slope leans it back: bridge too short".to_owned(),
                false,
            ),
            Lands::NoWalk => ("No walk is left there to step on".to_owned(), false),
        };
        let line = at + Vec2::Y * 9.0 * s;
        self.text(
            &bridge,
            line,
            13.0,
            if good { INK } else { EMBER_LIT },
            Side::Left,
        );
        let (sent, whole) = {
            let muster = siege.storm().on_the_wall(siege.people());
            (muster, siege.storm().hold(siege.garrison(), siege.people()))
        };
        let (text, good) = if tower.state() == EngineState::Bridged {
            let (held, needed) = whole;
            (
                format!("{sent} on the wall, held {held:.0} of {needed:.0} s"),
                sent > 0,
            )
        } else {
            let steep = prospect.steepest.to_degrees();
            let weight = tower.weight().0 / 1000.0;
            let water = siege.tower().and_then(|(engine, _)| siege.to_cross(engine));
            let slope = match water {
                Some(left) => format!("water, {left:.0} s to cross"),
                None if steep < 1.0 => "level way".to_owned(),
                None => format!("way up to {steep:.0}°"),
            };
            match prospect.footing {
                Stance::Steady => (format!("{weight:.1} t, {slope}: steady"), true),
                Stance::TopHeavy => (format!("{weight:.1} t, {slope}: top-heavy"), false),
                Stance::Tips => (format!("{weight:.1} t, {slope}: it will tip"), !camped),
            }
        };
        let line = line + Vec2::Y * 19.0 * s;
        self.text(
            &text,
            line,
            13.0,
            if good { INK } else { EMBER_LIT },
            Side::Left,
        );
    }

    /// What is left of what the ram strikes, and how well its crew is in step.
    fn gate(&mut self, shown: &Shown, ram: &Ram, at: Vec2, right: f32) {
        let s = self.scale;
        let gate = shown.siege.gate();
        let (name, holds) = match gate.and_then(|gate| gate.barrier()) {
            Some((Barrier::Portcullis, _)) => ("Portcullis", gate.map_or(0.0, |g| g.holds())),
            Some((Barrier::Doors, _)) => ("Doors", gate.map_or(0.0, |g| g.holds())),
            None => ("Gate open", 0.0),
        };
        self.share(name, holds, at + Vec2::Y * 12.0 * s, right, EMBER);
        let line = at.y + 32.0 * s;
        let water = shown.siege.ram().and_then(|(e, _)| shown.siege.to_cross(e));
        if let Some(left) = water {
            let said = format!("Water before the gate: {left:.0} s to cross with all hands");
            self.text(&said, Vec2::new(at.x, line), 13.0, EMBER_LIT, Side::Left);
            return;
        }
        self.text("In step", Vec2::new(at.x, line), 14.0, FADED, Side::Left);
        for i in 0..MOST_STEP {
            let place = Vec2::new(at.x + 74.0 * s + f32::from(i) * 16.0 * s, line - 5.0 * s);
            let color = if i < ram.rhythm().0 { GOLD } else { RAISED };
            self.rect(place, Vec2::splat(10.0 * s), 5.0, color);
        }
        if let Some(blow) = shown.siege.blows().iter().rev().find(|blow| blow.rammed) {
            let said = Vec2::new(right, line);
            self.text(&verdict(blow, ram), said, 13.0, INK, Side::Right);
        }
    }

    /// The beam on its way to the gate: when it strikes at the right end, and when a heave tells.
    fn swing(&mut self, left: f32, at: Vec2, width: f32) {
        const WHOLE: f32 = 0.75;
        let s = self.scale;
        let height = 14.0 * s;
        self.rect(
            at,
            Vec2::new(width, height),
            3.0,
            Vec4::new(0.12, 0.11, 0.10, 1.0),
        );
        let x = |seconds: f32| width * (1.0 - (seconds / WHOLE).clamp(0.0, 1.0));
        let [late, early] = GOOD_HEAVE;
        let good = Vec2::new(x(early), 0.0);
        self.rect(at + good, Vec2::new(x(late) - x(early), height), 2.0, GOLD);
        let mark = Vec2::new(x(left) - 2.0 * s, -4.0 * s);
        self.rect(at + mark, Vec2::new(4.0 * s, 22.0 * s), 1.5, Vec4::ONE);
    }

    /// Which side the engine stands at, with a button to either hand.
    fn side(&mut self, shown: &Shown, at: Vec2, right: f32) {
        let s = self.scale;
        let siege = shown.siege;
        let station = siege.scenario().stations[siege.station()];
        let middle = at.y + 17.0 * s;
        let rest = Vec2::new(66.0 * s, 28.0 * s);
        let place = Vec2::new(at.x, at.y + 3.0 * s);
        self.push(
            "B Rest",
            place,
            rest,
            false,
            shown.pointer,
            Button::Withdraw,
        );
        let knob = Vec2::new(32.0 * s, 32.0 * s);
        let less = Vec2::new(right - knob.x - 138.0 * s, at.y + s);
        let more = Vec2::new(right - knob.x, at.y + s);
        for (label, at, by) in [("‹", less, -1), ("›", more, 1)] {
            self.push(label, at, knob, false, shown.pointer, Button::Side(by));
        }
        let between = Vec2::new((less.x + knob.x + more.x) / 2.0, middle);
        self.text(station.name, between, 15.0, INK, Side::Middle);
    }

    /// The castle: its name, what it is built of, and its seed with the way to another.
    fn castle_panel(&mut self, shown: &Shown) {
        let s = self.scale;
        let scenario = shown.siege.scenario();
        let aside = if self.beside { 338.0 * s } else { 0.0 };
        let at = Vec2::new(16.0 * s + aside, 16.0 * s);
        // On a march there is no other castle to choose.
        let less = if shown.march.is_some() { 60.0 } else { 0.0 };
        let panel = (CASTLE - Vec2::Y * less) * s;
        self.rect(at, panel, 8.0, PANEL);
        self.click(at, panel, Button::Select(usize::MAX));
        let left = at.x + 14.0 * s;
        let title = Vec2::new(left, at.y + 21.0 * s);
        self.text(&scenario.name, title, 20.0, INK, Side::Left);
        let built = Vec2::new(left, at.y + 45.0 * s);
        self.text(&built_of(scenario), built, 13.0, FADED, Side::Left);
        if let Some(march) = shown.march {
            self.on_the_march(shown, march, Vec2::new(left, at.y + 63.0 * s));
            return;
        }
        let button = Vec2::new(107.0 * s, 30.0 * s);
        let place = Vec2::new(left, at.y + 63.0 * s);
        let seed = match (shown.typed, scenario.seed) {
            (Some(typed), _) => format!("Seed {typed}_"),
            (None, Some(seed)) => format!("Seed {seed}"),
            (None, None) => String::new(),
        };
        let typing = shown.typed.is_some();
        self.push(&seed, place, button, typing, shown.pointer, Button::Seed);
        let place = place + Vec2::new(button.x + 8.0 * s, 0.0);
        self.push(
            "N New castle",
            place,
            button,
            false,
            shown.pointer,
            Button::NewCastle,
        );
        self.levels(shown, Vec2::new(left, at.y + 101.0 * s));
        let place = Vec2::new(left, at.y + 137.0 * s);
        let button = Vec2::new(222.0 * s, 30.0 * s);
        self.push(
            "C  March on five castles",
            place,
            button,
            false,
            shown.pointer,
            Button::Campaign,
        );
    }

    /// How hard the castle is to take, to choose; the castle is set up anew.
    fn levels(&mut self, shown: &Shown, at: Vec2) {
        let s = self.scale;
        let button = Vec2::new(71.0 * s, 28.0 * s);
        for (level, x) in Difficulty::ALL.into_iter().zip([0.0, 75.5, 151.0]) {
            let place = at + Vec2::new(x * s, 0.0);
            let on = shown.siege.scenario().difficulty == level;
            let what = Button::Level(level);
            self.push(level.name(), place, button, on, shown.pointer, what);
        }
    }

    fn siege_panel(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let siege = shown.siege;
        let panel = Vec2::new(420.0 * s, 104.0 * s);
        // In the middle, or right of the castle's where that stands in the way.
        let aside = if self.beside { 616.0 * s } else { 0.0 };
        let left = ((size.x - panel.x) / 2.0).round().max(aside);
        let at = Vec2::new(left, 14.0 * s);
        self.rect(at, panel, 8.0, PANEL);
        let left = at.x + 16.0 * s;
        let line = at.y + 21.0 * s;
        self.text("STONES", Vec2::new(left, line), 14.0, FADED, Side::Left);
        let dot = 13.0 * s;
        if let Some(left) = siege.daylight() {
            let right = Vec2::new(at.x + panel.x - 14.0 * s, line);
            let color = if left < 60.0 { EMBER_LIT } else { INK };
            let text = format!("{} of daylight", clock(left));
            self.text(&text, right, 13.0, color, Side::Right);
        }
        for i in 0..siege.scenario().stones {
            let there = i < siege.stones();
            let place = Vec2::new(left + 72.0 * s + f32::from(i) * 18.0 * s, line - dot / 2.0);
            let color = if there {
                INK
            } else {
                Vec4::new(0.12, 0.11, 0.10, 1.0)
            };
            self.rect(place, Vec2::splat(dot), 6.5, color);
        }
        self.garrison(
            siege,
            Vec2::new(left, at.y + 81.0 * s),
            at.x + panel.x - 14.0 * s,
        );
        // The breach nearest to done, or what the engine faces before any is begun.
        let structure = &siege.scenario().structure;
        let facing = siege.scenario().stations[siege.station()].passage;
        let share = |b: &&Breach| b.height / shown.whole[b.passage].max(0.1);
        let lowest = siege
            .breaches()
            .iter()
            .min_by(|a, b| share(a).total_cmp(&share(b)))
            .filter(|b| share(b) < 0.97);
        let Some(breach) = lowest.or(siege.breaches().get(facing)) else {
            return;
        };
        let whole = shown.whole[breach.passage].max(0.1);
        let under = at + Vec2::Y * (panel.y + 6.0 * s);
        if is_untouched(siege) {
            self.scout(siege.scout(), under, panel.x);
        } else {
            self.banner(siege, under, panel.x);
        }
        let what = match structure.passages[breach.passage].kind {
            PassageKind::Wall => "WALL",
            PassageKind::Tower => "TOWER",
            PassageKind::Gate => "GATE",
        };
        let line = at.y + 51.0 * s;
        self.text(what, Vec2::new(left, line), 14.0, FADED, Side::Left);
        let bar = Vec2::new(left + 72.0 * s, line - 5.0 * s);
        let bar_size = Vec2::new(176.0 * s, 10.0 * s);
        self.rect(bar, bar_size, 3.0, Vec4::new(0.12, 0.11, 0.10, 1.0));
        let share = (breach.height / whole).clamp(0.0, 1.0);
        let filled = Vec2::new(bar_size.x * share, bar_size.y);
        self.rect(bar, filled, 3.0, if breach.is_open() { GOLD } else { INK });
        // The mark the wall has to come down to.
        let mark = bar.x + bar_size.x * CLIMBABLE / whole;
        let mark = Vec2::new(mark - s, bar.y - 4.0 * s);
        self.rect(mark, Vec2::new(2.0 * s, 18.0 * s), 0.0, EMBER);
        let (held, needed) = siege.hold();
        let text = if breach.is_open() && needed > 1.0 {
            format!("open for {held:.0} of {needed:.0} s")
        } else if breach.is_open() {
            "breached".to_owned()
        } else {
            format!("{:.1} m, breach at {CLIMBABLE:.1} m", breach.height)
        };
        let right = Vec2::new(at.x + panel.x - 14.0 * s, line);
        self.text(&text, right, 13.0, INK, Side::Right);
    }

    /// What a rider tells of the ways in before anything is spent: what each has against it, about
    /// what it would take, and how that looks.
    fn scout(&mut self, scout: &Scout, at: Vec2, width: f32) {
        let s = self.scale;
        let planks = |way| scout.means.skills[way as usize] == Skill::Veteran;
        let rows = [
            scout.wall.map(|w| {
                let thick = match (w.cramped, w.depth > 1.5) {
                    (true, _) => "iron-cramped ",
                    (false, true) => "thick ",
                    (false, false) => "",
                };
                // So many as make it fair, like the word beside it.
                let (stone, high, stones) = (w.stone.name(), w.height, w.fair().stones.ceil());
                let takes = if stones < 50.0 {
                    format!("about {stones:.0} stones")
                } else {
                    "no stone cracks it".to_owned()
                };
                let said = format!("{thick}{stone}, {high:.0} m: {takes}");
                (WayIn::Wall, "Through a wall", said, w.ease())
            }),
            scout.gate.map(|g| {
                let way = way(g.water, planks(WayIn::Gate), g.steepest);
                let said = if g.outlasts_a_day() {
                    format!("{way}ironbound: only if they give up")
                } else {
                    let bars = if g.portcullis { "portcullis" } else { "doors" };
                    let screened = scout.means.skills[WayIn::Gate as usize] > Skill::Green;
                    let screened = if screened { " screened" } else { "" };
                    format!(
                        "{way}{bars}: {:.0} blows, {} bows{screened}",
                        g.blows, g.bows
                    )
                };
                (WayIn::Gate, "Through the gate", said, g.ease())
            }),
            scout.over.map(|o| {
                let engines = match o.engines {
                    0 => String::new(),
                    1 => ", an engine near".to_owned(),
                    n => format!(", {n} engines near"),
                };
                let ground = way(o.water, planks(WayIn::Over), o.steepest);
                let (name, high) = (o.name, o.height);
                let said = match o.footing {
                    Stance::Tips => format!("{ground}{name}: too steep for a tower"),
                    Stance::TopHeavy => format!("{ground}{name}, {high:.0} m, top-heavy{engines}"),
                    Stance::Steady => format!("{ground}{name}, {high:.0} m{engines}"),
                };
                (WayIn::Over, "Over a wall", said, o.ease())
            }),
        ];
        let rows: Vec<_> = rows.into_iter().flatten().collect();
        if rows.is_empty() {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let height = (12.0 + 20.0 * rows.len() as f32) * s;
        self.rect(at, Vec2::new(width, height), 6.0, PANEL);
        let mut line = at + Vec2::new(16.0, 16.0) * s;
        for (way, name, said, ease) in rows {
            let (word, color) = judged(ease);
            // Whoever knows the engine is named instead of the way.
            match scout.means.skills[way as usize] {
                Skill::Green => self.text(name, line, 13.0, FADED, Side::Left),
                skill => {
                    let name = match way {
                        WayIn::Wall => "Wall",
                        WayIn::Gate => "Gate",
                        WayIn::Over => "Tower",
                    };
                    let name = format!("{name}, {}", skill.name());
                    self.text(&name, line, 13.0, GOLD, Side::Left);
                }
            }
            self.text(&said, line + Vec2::X * 108.0 * s, 13.0, INK, Side::Left);
            let end = Vec2::new(at.x + width - 14.0 * s, line.y);
            self.text(word, end, 13.0, color, Side::Right);
            line.y += 20.0 * s;
        }
    }

    /// How much fight is left in the garrison, with the mark at which it gives up, and what it has
    /// left to fight with.
    #[allow(clippy::cast_precision_loss)]
    fn garrison(&mut self, siege: &Siege, at: Vec2, right: f32) {
        let s = self.scale;
        let garrison = siege.garrison();
        if garrison.spec().is_none() {
            return;
        }
        self.text("GARRISON", at, 14.0, FADED, Side::Left);
        let bar = Vec2::new(at.x + 72.0 * s, at.y - 5.0 * s);
        let size = Vec2::new(176.0 * s, 10.0 * s);
        self.rect(bar, size, 3.0, Vec4::new(0.12, 0.11, 0.10, 1.0));
        let spirit = garrison.spirit(siege.people()).clamp(0.0, 1.0);
        self.rect(bar, Vec2::new(size.x * spirit, size.y), 3.0, GARRISON);
        let mark = Vec2::new(bar.x + size.x * garrison.breaks() - s, bar.y - 4.0 * s);
        self.rect(mark, Vec2::new(2.0 * s, 18.0 * s), 0.0, EMBER);
        let (up, whole) = garrison.strength(siege.people());
        let text = if garrison.has_yielded() {
            "given up".to_owned()
        } else if spirit <= garrison.spec().breaks {
            // Only whole walls keep them from it.
            format!("{up} of {whole} up: get in!")
        } else {
            let timber = garrison.timber();
            format!("{up} of {whole} up, {timber} timbers")
        };
        self.text(&text, Vec2::new(right, at.y), 13.0, INK, Side::Right);
    }

    /// Says what is going on over the wall, or why a fallen banner does not count yet.
    fn banner(&mut self, siege: &Siege, at: Vec2, width: f32) {
        let s = self.scale;
        let on_the_wall = siege.storm().on_the_wall(siege.people());
        let (held, needed) = siege.storm().hold(siege.garrison(), siege.people());
        let line = match siege.banner() {
            _ if held > 0.0 => format!("The wall is yours: held for {held:.0} of {needed:.0} s."),
            _ if on_the_wall > 0 => format!(
                "{on_the_wall} on the wall: {HOLDERS} have to hold it with nobody left to fight."
            ),
            Some(Banner::Down) => {
                "The banner lies, but its tower stands: bring that down.".to_owned()
            }
            Some(Banner::Exposed) => "Its tower is down, but the banner still flies.".to_owned(),
            _ => return,
        };
        let line = line.as_str();
        self.rect(at, Vec2::new(width, 28.0 * s), 6.0, PANEL);
        let middle = at + Vec2::new(width / 2.0, 14.0 * s);
        self.text(line, middle, 14.0, GOLD, Side::Middle);
    }

    fn view_buttons(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let button = Vec2::new(82.0 * s, 30.0 * s);
        let x = size.x - button.x - 14.0 * s;
        let mut y = 14.0 * s;
        for (index, view) in View::ALL.into_iter().enumerate() {
            let label = format!("{} {}", index + 1, view.name());
            let on = shown.view == Some(view);
            let at = Vec2::new(x, y);
            self.push(&label, at, button, on, shown.pointer, Button::Look(view));
            y += button.y + 5.0 * s;
        }
        y += 6.0 * s;
        let sound = if shown.sound { "M Sound" } else { "M Muted" };
        let pause = if shown.paused { "P Go on" } else { "P Pause" };
        // On a march nothing is done over.
        let again = shown.march.is_none();
        for (label, on, what) in [
            (pause, shown.paused, Button::Pause),
            ("V Reach", shown.reach, Button::Reach),
            (sound, false, Button::Sound),
        ]
        .into_iter()
        .chain(again.then_some(("R Restart", false, Button::Restart)))
        {
            self.push(label, Vec2::new(x, y), button, on, shown.pointer, what);
            y += button.y + 5.0 * s;
        }
    }

    fn last_shot(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let siege = shown.siege;
        let shots = siege.shots();
        let flown = shots.iter().enumerate().rev().find(|(_, shot)| shot.landed);
        let lines = match flown {
            Some((index, shot)) => [
                format!("Stone {}: {}", index + 1, whereabouts(siege, shot)),
                match shot.broken {
                    0 => "No blocks broken".to_owned(),
                    1 => "1 block broken".to_owned(),
                    n => format!("{n} blocks broken"),
                },
            ],
            None if self.split => return,
            None => [
                "Open a way in and keep it open, or hold a stretch of wall.".to_owned(),
                "T for ram and tower, P to stop time. Drag turns, right-drag moves, wheel zooms"
                    .to_owned(),
            ],
        };
        let wide = lines
            .iter()
            .map(|line| advance(line, (15.0 * s).round()))
            .fold(0.0, f32::max);
        let panel = Vec2::new(wide + 32.0 * s, 58.0 * s);
        let at = size - panel - Vec2::splat(16.0 * s);
        self.rect(at, panel, 8.0, PANEL);
        for (i, line) in lines.iter().enumerate() {
            let place = Vec2::new(
                at.x + 16.0 * s,
                at.y + (19.0 + 21.0 * if i == 0 { 0.0 } else { 1.0 }) * s,
            );
            let color = if i == 0 { INK } else { FADED };
            self.text(line, place, 15.0, color, Side::Left);
        }
    }

    fn ending(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let siege = shown.siege;
        let used = spent(siege);
        let (title, line, color) = match siege.outcome() {
            Outcome::Won(WonBy::Breach) => (
                "THE CASTLE IS BREACHED",
                format!("The way in is open {used}."),
                GOLD,
            ),
            Outcome::Won(WonBy::Standard) => (
                "THE BANNER IS DOWN",
                format!("Its tower is rubble {used}."),
                GOLD,
            ),
            Outcome::Won(WonBy::Surrender) => {
                let (up, whole) = siege.garrison().strength(siege.people());
                (
                    "THE GARRISON GIVES UP",
                    format!("{up} of {whole} are left {used}."),
                    GOLD,
                )
            }
            Outcome::Won(WonBy::Wall) => {
                let there = siege.storm().on_the_wall(siege.people());
                ("OVER THE WALL", format!("{there} hold it {used}."), GOLD)
            }
            _ => ("THE CASTLE HOLDS", why_lost(siege).to_owned(), INK),
        };
        let wide = if shown.march.is_some() { 560.0 } else { 480.0 };
        let panel = Vec2::new(wide * s, 182.0 * s);
        let at = Vec2::new((size.x - panel.x) / 2.0, 104.0 * s).round();
        self.rect(at, panel, 10.0, Vec4::new(0.012, 0.011, 0.010, 0.9));
        self.click(at, panel, Button::Select(usize::MAX));
        let middle = at.x + panel.x / 2.0;
        self.text(
            title,
            Vec2::new(middle, at.y + 34.0 * s),
            30.0,
            color,
            Side::Middle,
        );
        self.text(
            &line,
            Vec2::new(middle, at.y + 69.0 * s),
            16.0,
            INK,
            Side::Middle,
        );
        let line = Vec2::new(middle, at.y + 93.0 * s);
        // On a march it says who of them lives, and what the castle leaves.
        let account = shown.march.and_then(|march| march.campaign.past().last());
        if let Some(account) = account {
            let (people, leaves) = map::told(account);
            self.text(&people, line, 13.0, INK, Side::Middle);
            let line = line + Vec2::Y * 18.0 * s;
            self.text(&leaves, line, 13.0, INK, Side::Middle);
            let button = Vec2::new(260.0 * s, 44.0 * s);
            let place = Vec2::new(middle - button.x / 2.0, at.y + 128.0 * s);
            let label = "MARCH ON  ·  SPACE";
            self.go(label, place, button, shown.pointer, Button::MarchOn);
            return;
        }
        self.text(&reckoning(siege), line, 13.0, FADED, Side::Middle);
        if self.split {
            return;
        }
        let button = Vec2::new(188.0 * s, 44.0 * s);
        for (label, what, side) in [
            ("AGAIN  ·  R", Button::Restart, -1.0),
            ("NEW CASTLE  ·  N", Button::NewCastle, 1.0),
        ] {
            let place = Vec2::new(middle + side * 100.0 * s - button.x / 2.0, at.y + 118.0 * s);
            self.go(label, place, button, shown.pointer, what);
        }
    }
}

/// Whether nothing has been thrown and nobody sent yet.
fn is_untouched(siege: &Siege) -> bool {
    let waits = |engine: &Engine| {
        matches!(engine, Engine::Trebuchet(_)) || engine.state() == EngineState::Camped
    };
    siege.shots().is_empty() && siege.blows().is_empty() && siege.engines().iter().all(waits)
}

/// What an engine meets on its way up, to go before something else; nothing if the way is good.
/// How a way in looks, as a word and its colour.
fn judged(ease: Ease) -> (&'static str, Vec4) {
    let color = match ease {
        Ease::Inviting => GOLD,
        Ease::Fair => INK,
        Ease::Doubtful => EMBER_LIT,
        Ease::Hard => EMBER,
        Ease::Hopeless => FADED,
    };
    (ease.name(), color)
}

fn way(water: bool, planks: bool, steepest: f32) -> String {
    let steep = steepest.to_degrees();
    if water && planks {
        "planks, ".to_owned()
    } else if water {
        "water, ".to_owned()
    } else if steep >= 1.0 {
        format!("{steep:.0}° up, ")
    } else {
        String::new()
    }
}

/// Minutes and seconds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clock(seconds: f32) -> String {
    let whole = seconds.ceil() as u32;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// What it took, in words: "after 3 stones and 7 blows".
fn spent(siege: &Siege) -> String {
    let some = |count: usize, one: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        _ => Some(format!("{count} {one}s")),
    };
    let blows = siege.blows().iter().filter(|blow| blow.rammed).count();
    let parts = [some(siege.shots().len(), "stone"), some(blows, "blow")];
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    if parts.is_empty() {
        "without a stone thrown".to_owned()
    } else {
        format!("after {}", parts.join(" and "))
    }
}

/// What a siege has cost, and for a lost one which way in the scout had thought the easiest.
fn reckoning(siege: &Siege) -> String {
    let (up, whole) = siege.besiegers().strength(siege.people());
    #[allow(clippy::cast_precision_loss)]
    let took = clock(siege.ticks() as f32 * siege_sim::TICK);
    let cost = format!("It cost {} of {whole} people and {took}.", whole - up);
    let easiest = siege.scout().easiest();
    match (siege.outcome(), easiest) {
        (Outcome::Lost, Some(way)) => {
            let way = match way {
                WayIn::Wall => "through a wall",
                WayIn::Gate => "through the gate",
                WayIn::Over => "over a wall",
            };
            format!("{cost} The scout thought it easiest {way}.")
        }
        _ => cost,
    }
}

/// What ended a siege that was lost.
fn why_lost(siege: &Siege) -> &'static str {
    let gone = |engine| siege.besiegers().is_lost(siege.people(), engine);
    if siege.daylight() == Some(0.0) {
        return "Night falls, and relief is on its way to them.";
    }
    if let Some((_, tower)) = siege.tower()
        && let Some(loss) = tower.loss()
    {
        return match loss {
            Loss::Burnt => "The tower burnt down, and nothing else is left.",
            Loss::Toppled => "The tower fell, and nothing else is left.",
            Loss::Broken => "The tower was broken, and nothing else is left.",
        };
    }
    match (gone(0), siege.ram().is_some_and(|(engine, _)| gone(engine))) {
        (true, true) => "Nobody is left to work the engines.",
        (true, false) => "The trebuchet's crew is gone, and the ram can do no more.",
        (false, true) => "The last stone is spent, and the ram's crew is gone.",
        _ => "The last stone is spent, and the ram can do no more.",
    }
}

/// The bows of the garrison that reach a place.
fn bows_on(siege: &Siege, at: Vector) -> usize {
    siege.garrison().archers_on(siege.people(), at)
}

/// What an engine is doing, what its button says, and whether that does anything now.
fn work(siege: &Siege, number: usize) -> (String, String, bool) {
    let engine = &siege.engines()[number];
    let said = |doing: &str, label: &str, ready| (doing.to_owned(), label.to_owned(), ready);
    let both = |text: &str| said(text, text, false);
    if siege.outcome() != Outcome::Playing {
        return both("The siege is over");
    }
    let muster = siege.besiegers().muster(siege.people(), number);
    let hands = siege.besiegers().hands(siege.people(), number);
    let camped = engine.state() == EngineState::Camped;
    let resting = siege.besiegers().is_stood_down(number);
    if (camped || resting) && !engine.is_spent() && !siege.can_be_worked(number) {
        let doing = format!("It takes {} to work it", muster.least);
        return (doing, "Too few in camp".to_owned(), false);
    }
    if resting && !engine.is_spent() {
        return said("Its crew rests in camp", "CALL ITS CREW  ·  SPACE", true);
    }
    if siege.besiegers().is_lost(siege.people(), number) && !engine.is_spent() {
        return both("The crew is gone");
    }
    let at_work = |doing: &str| {
        if hands < 0.95 {
            format!("{doing}, {:.0} %", hands * 100.0)
        } else {
            doing.to_owned()
        }
    };
    if let Engine::Tower(tower) = engine {
        return match tower.state() {
            EngineState::Camped => said("In camp, out of reach", "ROLL OUT  ·  SPACE", true),
            EngineState::Rolling if tower.is_laying() => laying(siege, number),
            EngineState::Rolling if tower.is_clearing() => both("Clearing the way"),
            EngineState::Rolling if tower.is_going_back() => {
                said("Going back", "TURN ROUND  ·  SPACE", true)
            }
            EngineState::Rolling if hands <= 0.0 => {
                said("Its people are coming up", "On its way", false)
            }
            EngineState::Rolling => {
                let left = tower.way().0 - siege_sim::engine::tower::DOCK;
                let label = format!("{:.0} m to the wall", left.max(0.0));
                (at_work("On its way"), label, false)
            }
            EngineState::Ready => said("At the wall", "BRIDGE DOWN  ·  SPACE", true),
            EngineState::Throwing => both("Letting the bridge down"),
            EngineState::Winding => both("Hauling the bridge up"),
            EngineState::Bridged => said("The bridge is down", "They go over", false),
            _ => match tower.loss() {
                Some(Loss::Toppled) => both("Toppled"),
                Some(Loss::Burnt) => both("Burnt down"),
                _ => both("Broken"),
            },
        };
    }
    let Some(ram) = engine.as_ram() else {
        let left = match engine {
            Engine::Trebuchet(engine) => engine.setting_up(),
            _ => 0.0,
        };
        return match engine.state() {
            EngineState::Ready => said("Ready", "LOOSE  ·  SPACE", true),
            EngineState::Throwing => both("Throwing"),
            EngineState::Empty => both("No stones left"),
            EngineState::Moving => (
                at_work("Setting up"),
                format!("{left:.0} s to set up"),
                false,
            ),
            _ => (at_work("Winding down"), "Winding down".to_owned(), false),
        };
    };
    match ram.state() {
        EngineState::Camped => said("In camp, out of reach", "ROLL UP  ·  SPACE", true),
        EngineState::Rolling if ram.is_laying() => laying(siege, number),
        EngineState::Rolling if ram.is_clearing() => both("Clearing the way"),
        EngineState::Rolling if ram.is_going_back() => {
            said("Going back", "TURN ROUND  ·  SPACE", true)
        }
        EngineState::Rolling if hands <= 0.0 => said("Its crew is coming up", "On its way", false),
        EngineState::Rolling => (at_work("On its way"), "On its way".to_owned(), false),
        EngineState::Winding => (at_work("Drawing back"), "Drawing back".to_owned(), false),
        EngineState::Ready => said("Drawn back", "LET GO  ·  SPACE", true),
        EngineState::Throwing if ram.has_heaved() => said("Swinging", "Heaved", false),
        EngineState::Throwing => said("Swinging", "HEAVE  ·  SPACE", true),
        EngineState::Wrecked => both("Wrecked"),
        EngineState::Empty | EngineState::Moving | EngineState::Bridged => {
            match siege.gate().and_then(|gate| gate.barrier()) {
                Some(_) => said("The crew is worn out", "Worn out", false),
                None => both("The gate is open"),
            }
        }
    }
}

/// An engine at the water, its people laying a causeway.
fn laying(siege: &Siege, number: usize) -> (String, String, bool) {
    let hands = siege.besiegers().hands(siege.people(), number).max(0.05);
    let left = siege.to_cross(number).unwrap_or(0.0) / hands;
    let doing = "Laying a way over the water".to_owned();
    (doing, format!("{left:.0} s to cross"), false)
}

/// How the last blow went: how hard it was, and how the heave was timed.
fn verdict(blow: &Blow, ram: &Ram) -> String {
    let timed = match ram.rhythm().1 {
        Timing::None => "no heave",
        Timing::Early => "too early",
        Timing::Good => "in time",
        Timing::Late => "too late",
    };
    if ram.state() == EngineState::Throwing {
        return String::new();
    }
    format!("{:.1} kN·s, {timed}", blow.impulse / 1000.0)
}

/// What a castle is built of, in a line.
fn built_of(scenario: &Scenario) -> String {
    let structure = &scenario.structure;
    let of = |kind: PassageKind| {
        let section = structure.passages.iter().position(|p| p.kind == kind)?;
        // Every passage is a section's; both are listed in the order they were built.
        let blocks = structure.sections.get(section)?.blocks.clone();
        Some(structure.blocks[blocks.start].material.name())
    };
    let walls = of(PassageKind::Wall).unwrap_or("stone");
    let towers = of(PassageKind::Tower).unwrap_or(walls);
    if walls == towers {
        format!("Built of {walls}")
    } else {
        format!("{walls} walls, {towers} towers")
    }
}

/// A setting's value and unit, with as many decimals as its step needs.
fn reading(engine: &Engine, setting: &Setting) -> String {
    if let (Engine::Tower(tower), "Stretch") = (engine, setting.name) {
        return tower.stretch().name.to_owned();
    }
    let decimals = [1.0, 10.0, 100.0]
        .iter()
        .position(|scale| {
            let steps = setting.step * scale;
            (steps - steps.round()).abs() < 1e-3
        })
        .unwrap_or(2);
    let sign = if setting.value < -0.001 { "−" } else { "" };
    let value = setting.value.abs();
    let space = if setting.unit == "°" { "" } else { " " };
    format!("{sign}{value:.decimals$}{space}{}", setting.unit)
}

/// What a setting does; for one that shelters the crew, what the next step is worth and costs.
fn advice(siege: &Siege, engine: &Engine, setting: &Setting) -> String {
    let (foot, heading) = engine.stand();
    match setting.name {
        "Stand back" if setting.value < setting.max => {
            let back = siege_sim::math::forward(heading) * -setting.step;
            let (here, there) = (bows_on(siege, foot), bows_on(siege, foot + back));
            format!("{here} bows reach here, {there} from 4 m farther back.")
        }
        _ => hint(engine, setting).to_owned(),
    }
}

fn hint(engine: &Engine, setting: &Setting) -> &'static str {
    match setting.name {
        "Hides" if engine.as_tower().is_some() => "Keep fire and arrows off; heavy, and high up.",
        "Stretch" => "Which wall it goes to; chosen in camp.",
        "Bridge" => "Over the battlements is best; higher tips sooner.",
        "Party" => "Go over the wall; the rest of the 16 push.",
        "Heading" => "Turns the engine: more is to the right.",
        "Counterweight" => "Heavier throws faster and farther.",
        "Draw" => "Farther back strikes harder and takes longer.",
        "Trunk" => "Heavier strikes harder; hung only in camp.",
        "Release" => "Higher lets go later: a lower, flatter flight.",
        "Stand back" => "Fewer bows reach far out; moving takes a while.",
        "Hides" => "Stop arrows and slow the ram; hung only in camp.",
        _ => "",
    }
}

/// Where a stone came down, seen from the engine.
fn whereabouts(siege: &Siege, shot: &Shot) -> String {
    let Some(&at) = shot.path.last() else {
        return "lost".to_owned();
    };
    let structure = &siege.scenario().structure;
    let station = siege.scenario().stations[siege.station()];
    let Some(passage) = structure.passages.get(station.passage) else {
        return "down".to_owned();
    };
    let off = turn(-passage.yaw).rotate(at - passage.centre);
    let near = passage.half_depth + 1.5;
    let aside = if off.0.abs() < 0.5 {
        "in the middle".to_owned()
    } else {
        let side = if off.0 > 0.0 { "right" } else { "left" };
        format!("{:.0} m {side} of the middle", off.0.abs())
    };
    if off.2 > near && off.1 < 1.0 {
        format!("fell {:.0} m short, {aside}", off.2 - passage.half_depth)
    } else if off.2 < -near {
        format!("flew {:.0} m past the wall, {aside}", -off.2)
    } else {
        format!("struck {:.1} m up, {aside}", off.1.max(0.0))
    }
}

/// The size of the castle's panel.
const CASTLE: Vec2 = Vec2::new(250.0, 177.0);

/// The rows of the engine that needs most: a siege tower says as much again about its way.
fn most_rows(siege: &Siege) -> usize {
    let rows = |engine: &Engine| engine.settings().len() + usize::from(engine.as_tower().is_some());
    siege.engines().iter().map(rows).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::campaign::Report;
    use siege_sim::{Campaign, Scenario};

    #[test]
    fn every_setting_can_be_turned_at_every_size() {
        let siege = Siege::new(Scenario::castle(1, Difficulty::Hard));
        let whole = vec![5.0; siege.breaches().len()];
        for (size, density) in [
            (Vec2::new(1280.0, 720.0), 1.0),
            (Vec2::new(3840.0, 2160.0), 2.0),
            (Vec2::new(844.0 * 3.0, 390.0 * 3.0), 3.0),
        ] {
            for engine in 0..siege.engines().len() {
                let mut hud = Hud::default();
                hud.lay_out(
                    &Shown {
                        siege: &siege,
                        engine,
                        selected: 0,
                        pointer: Vec2::ZERO,
                        view: None,
                        sound: true,
                        paused: false,
                        reach: true,
                        whole: &whole,
                        typed: None,
                        march: None,
                    },
                    size,
                    density,
                );
                for button in (0..siege.engines()[engine].settings().len())
                    .flat_map(|i| [Button::Turn(i, 1), Button::Turn(i, -1)])
                    .chain([
                        Button::Act,
                        Button::Withdraw,
                        Button::Engine((engine + 1) % siege.engines().len()),
                        Button::Level(Difficulty::Easy),
                        Button::Restart,
                        Button::NewCastle,
                        Button::Seed,
                        Button::Campaign,
                    ])
                    .chain(match engine {
                        0 => vec![Button::Side(1), Button::Side(-1)],
                        _ => vec![],
                    })
                {
                    let region = hud.regions.iter().find(|r| r.button == button).unwrap();
                    let middle = (region.from + region.to) / 2.0;
                    assert!(region.from.cmpge(Vec2::ZERO).all() && region.to.cmple(size).all());
                    assert_eq!(hud.button(middle), Some(button), "{size}");
                }
            }
        }
    }

    /// Every button of `hud` lies in the frame and can be pressed.
    fn can_be_pressed(hud: &Hud, buttons: &[Button], size: Vec2) {
        for &button in buttons {
            let region = hud.regions.iter().find(|r| r.button == button);
            let region = region.unwrap_or_else(|| panic!("no {button:?} at {size}"));
            let inside = region.from.cmpge(Vec2::ZERO).all() && region.to.cmple(size).all();
            assert!(inside, "{button:?} at {size}");
            let middle = (region.from + region.to) / 2.0;
            assert_eq!(hud.button(middle), Some(button), "{size}");
        }
    }

    #[test]
    fn a_march_can_be_gone_on_at_every_size() {
        let taken = Report {
            taken: true,
            fell: 7,
            stones: 2,
            early: true,
            ..Report::default()
        };
        let campaign = Campaign::after(4, Difficulty::Hard, &[taken]).unwrap();
        let siege = Siege::new(campaign.scenario(1).unwrap());
        let whole = vec![5.0; siege.breaches().len()];
        let mut march = March {
            campaign,
            mapped: true,
            raising: false,
            note: None,
        };
        for mapped in [true, false] {
            if !mapped {
                march.mapped = false;
                march.campaign.choose(1).unwrap();
            }
            for (size, density) in [
                (Vec2::new(1280.0, 720.0), 1.0),
                (Vec2::new(844.0 * 3.0, 390.0 * 3.0), 3.0),
                (Vec2::new(390.0 * 3.0, 844.0 * 3.0), 3.0),
            ] {
                let mut hud = Hud::default();
                hud.lay_out(
                    &Shown {
                        siege: &siege,
                        engine: 0,
                        selected: 0,
                        pointer: Vec2::ZERO,
                        view: None,
                        sound: true,
                        paused: false,
                        reach: true,
                        whole: &whole,
                        typed: None,
                        march: Some(&march),
                    },
                    size,
                    density,
                );
                let buttons: &[Button] = if mapped {
                    &[
                        Button::March(0),
                        Button::March(1),
                        Button::NewCastle,
                        Button::Campaign,
                    ]
                } else {
                    &[Button::Raise, Button::Campaign]
                };
                // An upright phone has no room for the panels of a siege side by side.
                if mapped || size.x > size.y {
                    can_be_pressed(&hud, buttons, size);
                }
                let again = [Button::Restart, Button::Seed];
                assert!(!hud.regions.iter().any(|r| again.contains(&r.button)));
            }
        }
    }

    #[test]
    fn the_font_has_every_character_the_hud_uses() {
        for character in "−+·°×‹›ö".chars() {
            assert!(ui::FONT.lookup_glyph_index(character) != 0, "{character}");
        }
    }
}
