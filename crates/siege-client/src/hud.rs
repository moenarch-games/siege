//! The HUD: the engine's settings as buttons and bars, the stones left, how far the wall is
//! down, where the last stone went, and how the siege ended. It is laid out anew every frame
//! from the siege; the engine panel shows whatever [`siege_sim::Engine::settings`] lists.

use crate::camera::View;
use crate::ui::{self, CAP_HEIGHT, Item, advance};
use render_engine::glam::{Vec2, Vec4};
use siege_sim::breach::{Breach, CLIMBABLE};
use siege_sim::math::turn;
use siege_sim::structure::PassageKind;
use siege_sim::{EngineState, Outcome, Scenario, Setting, Shot, Siege, WonBy};

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Turn a setting down or up, for as long as it is held.
    Turn(usize, i16),
    Select(usize),
    /// Haul the engine this many sides on.
    Side(isize),
    Loose,
    Restart,
    NewCastle,
    /// Type the castle's seed.
    Seed,
    Look(View),
    Sound,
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
    /// The setting the keys turn.
    pub selected: usize,
    pub pointer: Vec2,
    pub view: Option<View>,
    pub sound: bool,
    /// The top of every passage before the first shot (metres).
    pub whole: &'a [f32],
    /// The seed being typed.
    pub typed: Option<&'a str>,
}

#[derive(Default)]
pub struct Hud {
    items: Vec<Item>,
    regions: Vec<Region>,
    scale: f32,
}

const INK: Vec4 = Vec4::new(0.90, 0.87, 0.80, 1.0);
const FADED: Vec4 = Vec4::new(0.50, 0.47, 0.41, 1.0);
const PANEL: Vec4 = Vec4::new(0.012, 0.011, 0.010, 0.78);
const RAISED: Vec4 = Vec4::new(0.09, 0.08, 0.07, 0.95);
const LIT: Vec4 = Vec4::new(0.20, 0.17, 0.13, 0.98);
const EMBER: Vec4 = Vec4::new(0.86, 0.25, 0.035, 1.0);
const EMBER_LIT: Vec4 = Vec4::new(1.0, 0.38, 0.08, 1.0);
const GOLD: Vec4 = Vec4::new(0.93, 0.62, 0.16, 1.0);

#[derive(Clone, Copy)]
enum Side {
    Left,
    Middle,
    Right,
}

impl Hud {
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
        self.castle_panel(shown);
        self.engine_panel(shown, size);
        self.siege_panel(shown, size);
        self.view_buttons(shown, size);
        self.last_shot(shown, size);
        if shown.siege.outcome() != Outcome::Playing {
            self.ending(shown, size);
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn engine_panel(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let settings = shown.siege.engine().settings();
        let (width, row) = (322.0 * s, 46.0 * s);
        let height = 84.0 * s + row * settings.len() as f32 + 96.0 * s;
        let at = Vec2::new(16.0 * s, size.y - height - 16.0 * s);
        self.rect(at, Vec2::new(width, height), 8.0, PANEL);
        self.click(at, Vec2::new(width, height), Button::Select(usize::MAX));
        let state = shown.siege.engine().state();
        let ready = state == EngineState::Ready && shown.siege.outcome() == Outcome::Playing;
        let doing = match state {
            _ if shown.siege.outcome() != Outcome::Playing => "The siege is over",
            EngineState::Ready => "Ready",
            EngineState::Throwing => "Throwing",
            EngineState::Winding => "Winding down",
            EngineState::Empty => "No stones left",
        };
        let left = at.x + 16.0 * s;
        let right = at.x + width - 16.0 * s;
        let title = at.y + 24.0 * s;
        self.text("TREBUCHET", Vec2::new(left, title), 17.0, INK, Side::Left);
        let color = if ready { GOLD } else { FADED };
        self.text(doing, Vec2::new(right, title), 14.0, color, Side::Right);

        self.side(shown, Vec2::new(left, at.y + 42.0 * s), right);
        let mut y = at.y + 84.0 * s;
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
            self.text(&reading(setting), value, 16.0, INK, Side::Middle);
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
        let hint = settings.get(shown.selected).map_or("", hint);
        self.text(hint, Vec2::new(left, y + 13.0 * s), 13.0, FADED, Side::Left);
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
        let label = if ready { "LOOSE  ·  SPACE" } else { doing };
        let color = if ready { Vec4::ONE } else { FADED };
        self.text(label, button + button_size / 2.0, 19.0, color, Side::Middle);
        self.click(button, button_size, Button::Loose);
    }

    /// Which side the engine stands at, with a button to either hand.
    fn side(&mut self, shown: &Shown, at: Vec2, right: f32) {
        let s = self.scale;
        let siege = shown.siege;
        let station = siege.scenario().stations[siege.station()];
        let middle = at.y + 17.0 * s;
        self.text("Side", Vec2::new(at.x, middle), 15.0, FADED, Side::Left);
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
        let at = Vec2::splat(16.0 * s);
        let panel = Vec2::new(250.0 * s, 104.0 * s);
        self.rect(at, panel, 8.0, PANEL);
        self.click(at, panel, Button::Select(usize::MAX));
        let left = at.x + 14.0 * s;
        let title = Vec2::new(left, at.y + 21.0 * s);
        self.text(&scenario.name, title, 20.0, INK, Side::Left);
        let built = Vec2::new(left, at.y + 45.0 * s);
        self.text(&built_of(scenario), built, 13.0, FADED, Side::Left);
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
    }

    fn siege_panel(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let siege = shown.siege;
        let panel = Vec2::new(420.0 * s, 74.0 * s);
        let at = Vec2::new(((size.x - panel.x) / 2.0).round(), 14.0 * s);
        self.rect(at, panel, 8.0, PANEL);
        let left = at.x + 16.0 * s;
        let line = at.y + 21.0 * s;
        self.text("STONES", Vec2::new(left, line), 14.0, FADED, Side::Left);
        let dot = 13.0 * s;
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
        let text = if breach.is_open() {
            "breached".to_owned()
        } else {
            format!("{:.1} m, breach at {CLIMBABLE:.1} m", breach.height)
        };
        let right = Vec2::new(at.x + panel.x - 14.0 * s, line);
        self.text(&text, right, 13.0, INK, Side::Right);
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
        for (label, what) in [(sound, Button::Sound), ("R Restart", Button::Restart)] {
            self.push(label, Vec2::new(x, y), button, false, shown.pointer, what);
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
            None => [
                "Open a way in anywhere, or bring the banner down.".to_owned(),
                "Drag to turn, right-drag to move, wheel to zoom".to_owned(),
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
        let used = siege.shots().len();
        let stones = if used == 1 { "stone" } else { "stones" };
        let (title, line, color) = match siege.outcome() {
            Outcome::Won(WonBy::Breach) => (
                "THE CASTLE IS BREACHED",
                format!("The way in is open after {used} {stones}."),
                GOLD,
            ),
            Outcome::Won(WonBy::Standard) => (
                "THE BANNER IS DOWN",
                format!("The garrison gives up after {used} {stones}."),
                GOLD,
            ),
            _ => (
                "THE CASTLE HOLDS",
                "The last stone is spent.".to_owned(),
                INK,
            ),
        };
        let panel = Vec2::new(430.0 * s, 158.0 * s);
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
        let button = Vec2::new(188.0 * s, 44.0 * s);
        for (label, what, side) in [
            ("AGAIN  ·  R", Button::Restart, -1.0),
            ("NEW CASTLE  ·  N", Button::NewCastle, 1.0),
        ] {
            let place = Vec2::new(middle + side * 100.0 * s - button.x / 2.0, at.y + 96.0 * s);
            let over =
                shown.pointer.cmpge(place).all() && shown.pointer.cmplt(place + button).all();
            self.rect(place, button, 6.0, if over { EMBER_LIT } else { EMBER });
            let centre = place + button / 2.0;
            self.text(label, centre, 17.0, Vec4::ONE, Side::Middle);
            self.click(place, button, what);
        }
    }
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
fn reading(setting: &Setting) -> String {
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

fn hint(setting: &Setting) -> &'static str {
    match setting.name {
        "Heading" => "Turns the engine: more is to the right.",
        "Counterweight" => "Heavier throws faster and farther.",
        "Sling" => "Longer throws faster and lets go later.",
        "Release" => "Higher lets go later: a lower, flatter flight.",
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

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::Scenario;

    #[test]
    fn every_setting_can_be_turned_at_every_size() {
        let siege = Siege::new(Scenario::castle(1));
        let whole = vec![5.0; siege.breaches().len()];
        for (size, density) in [
            (Vec2::new(1280.0, 720.0), 1.0),
            (Vec2::new(3840.0, 2160.0), 2.0),
            (Vec2::new(844.0 * 3.0, 390.0 * 3.0), 3.0),
        ] {
            let mut hud = Hud::default();
            hud.lay_out(
                &Shown {
                    siege: &siege,
                    selected: 0,
                    pointer: Vec2::ZERO,
                    view: None,
                    sound: true,
                    whole: &whole,
                    typed: None,
                },
                size,
                density,
            );
            for button in (0..siege.engine().settings().len())
                .flat_map(|i| [Button::Turn(i, 1), Button::Turn(i, -1)])
                .chain([
                    Button::Loose,
                    Button::Restart,
                    Button::NewCastle,
                    Button::Seed,
                ])
                .chain([Button::Side(1), Button::Side(-1)])
            {
                let region = hud.regions.iter().find(|r| r.button == button).unwrap();
                let middle = (region.from + region.to) / 2.0;
                assert!(region.from.cmpge(Vec2::ZERO).all() && region.to.cmple(size).all());
                assert_eq!(hud.button(middle), Some(button), "{size}");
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
