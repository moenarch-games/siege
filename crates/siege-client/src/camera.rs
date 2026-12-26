//! The elevated free camera: it looks down at a point on the field, turns around it, comes
//! closer and moves over the ground.

use render_engine::glam::{Vec2, Vec3};
use siege_sim::mound::Mound;
use siege_sim::{EngineState, Siege, Tower};

use crate::stage::vec3;

/// Vertical field of view (radians).
pub const FOV_Y: f32 = 0.72;
/// How steeply the camera may look down.
const PITCH: (f32, f32) = (0.12, 1.45);
const DISTANCE: (f32, f32) = (9.0, 190.0);
/// How far from the middle of the field the camera may look.
const LEASH: f32 = 150.0;
/// How quickly the camera catches up with where it is sent (per second).
const EASE: f32 = 9.0;

/// Places to look from, by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Over the engine to the castle.
    Field,
    Engine,
    Castle,
    /// With the stone.
    Stone,
}

impl View {
    pub const ALL: [Self; 4] = [Self::Field, Self::Engine, Self::Castle, Self::Stone];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Field => "Field",
            Self::Engine => "Engine",
            Self::Castle => "Castle",
            Self::Stone => "Stone",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|view| view.name().eq_ignore_ascii_case(name))
    }
}

/// What the camera looks at and from where: `yaw` 0 looks along −Z, more turns right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    focus: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Aim {
    fn forward(&self) -> Vec3 {
        let (sin, cos) = self.pitch.sin_cos();
        Vec3::new(self.yaw.sin() * cos, -sin, -self.yaw.cos() * cos)
    }
}

pub struct Camera {
    aim: Aim,
    /// Where it is, on its way to `aim`.
    shown: Aim,
    /// The view it follows until the player takes over.
    view: Option<View>,
}

impl Camera {
    pub fn new(siege: &Siege) -> Self {
        let aim = preset(View::Field, siege, 0);
        Self {
            aim,
            shown: aim,
            view: Some(View::Field),
        }
    }

    pub fn view(&self) -> Option<View> {
        self.view
    }

    /// Looks from `view`; [`View::Engine`] at the engine numbered `engine`.
    pub fn look(&mut self, view: View, siege: &Siege, engine: usize) {
        self.aim = preset(view, siege, engine);
        // The short way round.
        let turn = std::f32::consts::TAU;
        self.shown.yaw -= ((self.shown.yaw - self.aim.yaw) / turn).round() * turn;
        self.view = Some(view);
    }

    /// Looks from anywhere at `focus` at once, without a preset: for pictures.
    pub fn place(&mut self, focus: Vec3, yaw: f32, pitch: f32, distance: f32) {
        self.aim = Aim {
            focus,
            yaw,
            pitch,
            distance,
        };
        self.shown = self.aim;
        self.view = None;
    }

    /// Turns around the point it looks at (radians); a positive `yaw` turns right.
    pub fn orbit(&mut self, yaw: f32, pitch: f32) {
        self.aim.yaw += yaw;
        self.aim.pitch = (self.aim.pitch + pitch).clamp(PITCH.0, PITCH.1);
        if self.view != Some(View::Stone) {
            self.view = None;
        }
    }

    /// Moves over the ground: `right` and `ahead` in metres as the camera sees them.
    pub fn pan(&mut self, right: f32, ahead: f32) {
        let (sin, cos) = self.aim.yaw.sin_cos();
        let by = Vec3::new(right * cos + ahead * sin, 0.0, right * sin - ahead * cos);
        let to = self.aim.focus + by;
        let flat = Vec2::new(to.x, to.z).clamp_length_max(LEASH);
        self.aim.focus = Vec3::new(flat.x, self.aim.focus.y, flat.y);
        self.view = None;
    }

    /// Comes closer by `factor` below 1 or backs away.
    pub fn zoom(&mut self, factor: f32) {
        self.aim.distance = (self.aim.distance * factor).clamp(DISTANCE.0, DISTANCE.1);
    }

    /// Metres on the ground under a pixel, in a frame `height` pixels high.
    pub fn metres_per_pixel(&self, height: f32) -> f32 {
        2.0 * self.aim.distance * (FOV_Y / 2.0).tan() / height.max(1.0)
    }

    pub fn distance(&self) -> f32 {
        self.aim.distance
    }

    /// Follows `watched`, a stone or an engine on its way, where the view asks for it, and eases
    /// towards its aim.
    pub fn tick(&mut self, seconds: f32, watched: Option<Vec3>) {
        if matches!(self.view, Some(View::Stone | View::Engine))
            && let Some(at) = watched
        {
            self.aim.focus = at.max(Vec3::new(f32::MIN, 0.5, f32::MIN));
        }
        let share = 1.0 - (-EASE * seconds).exp();
        let (from, to) = (&mut self.shown, &self.aim);
        from.focus = from.focus.lerp(to.focus, share);
        from.yaw += (to.yaw - from.yaw) * share;
        from.pitch += (to.pitch - from.pitch) * share;
        from.distance += (to.distance - from.distance) * share;
    }

    /// The eye and the way it looks; never under the ground or in the castle's `mound`.
    pub fn eye(&self, mound: Option<&Mound>) -> (Vec3, Vec3) {
        let forward = self.shown.forward();
        let mut eye = self.shown.focus - forward * self.shown.distance;
        let ground = mound.map_or(0.0, |m| m.height_at(eye.x, eye.z));
        eye.y = eye.y.max(ground + 0.8);
        (eye, forward)
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.shown.yaw.cos(), 0.0, self.shown.yaw.sin())
    }
}

/// Whether the tower stands at its wall, its bridge falling or down.
pub fn has_come_up(tower: &Tower) -> bool {
    matches!(tower.state(), EngineState::Throwing | EngineState::Bridged)
}

/// What a view of a siege tower is about: its middle, and once it has come up its bridge.
pub fn watched_tower(tower: &Tower) -> Vec3 {
    let stand = vec3(tower.stand().0);
    if has_come_up(tower) {
        let yaw = tower.stretch().route.to.yaw;
        let ahead = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        stand + Vec3::Y * tower.height() + ahead * 3.0
    } else {
        stand + Vec3::Y * 4.0
    }
}

fn preset(view: View, siege: &Siege, chosen: usize) -> Aim {
    let scenario = siege.scenario();
    let station = scenario.stations[siege.station()];
    let engine = vec3(station.foot);
    let foot = scenario.structure.mound.as_ref().map_or(0.0, |m| m.height);
    let castle = Vec3::Y * foot;
    // Everything is seen from the engine's side.
    let towards = station.towards;
    let right = Vec3::new(towards.cos(), 0.0, towards.sin());
    let far = castle.distance(engine);
    let ram = siege.engines().get(chosen).and_then(|e| e.as_ram());
    let tower = siege.engines().get(chosen).and_then(|e| e.as_tower());
    match view {
        // Beside the siege tower and behind it, so that the wall it is bound for shows; once it
        // has come up, along the wall, so that the bridge and those on it do.
        View::Engine if let Some(tower) = tower => {
            let up = has_come_up(tower);
            Aim {
                focus: watched_tower(tower),
                yaw: -tower.stretch().route.to.yaw - if up { 1.1 } else { 0.75 },
                pitch: if up { 0.68 } else { 0.3 },
                distance: if up { 17.0 } else { 27.0 },
            }
        }
        // Beside the ram and a little behind it, so that the gate and the beam's swing show.
        View::Engine if let Some(ram) = ram => Aim {
            focus: vec3(ram.stand().0) + Vec3::Y * 2.0,
            yaw: -siege.gate().map_or(0.0, |gate| gate.gate().frame.yaw) - 0.55,
            pitch: 0.26,
            distance: 17.0,
        },
        View::Field => Aim {
            // The engine and its crew stand clear of the panel on the left.
            focus: engine.lerp(castle, 0.4) - right * 9.0,
            yaw: towards - 0.18,
            pitch: 0.42,
            distance: far * 1.1,
        },
        View::Engine => Aim {
            focus: engine + Vec3::Y * 3.0,
            yaw: towards - 0.95,
            pitch: 0.3,
            distance: 27.0,
        },
        View::Castle => Aim {
            focus: castle + Vec3::Y * 2.0,
            yaw: towards - 0.45,
            pitch: 0.55,
            distance: 58.0,
        },
        View::Stone => Aim {
            focus: engine + Vec3::Y * 2.0,
            yaw: towards - 0.5,
            pitch: 0.32,
            distance: 26.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::Scenario;

    #[test]
    fn panning_goes_the_way_the_camera_looks() {
        let mut camera = Camera::new(&Siege::new(Scenario::practice()));
        for _ in 0..4 {
            camera.orbit(0.7, 0.0);
            let before = camera.aim.focus;
            camera.pan(0.0, 5.0);
            let moved = camera.aim.focus - before;
            let ahead = camera.aim.forward().with_y(0.0).normalize();
            assert!((moved - ahead * 5.0).length() < 1e-3);
        }
    }
}
