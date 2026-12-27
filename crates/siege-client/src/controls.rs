//! The keys, over the shared `input-bindings` runtime: the action catalog with its default
//! strokes, physical keys in, held actions and presses out. Dragging and the wheel are analog
//! and go to the camera directly ([`crate::game`]).

use input_bindings_core::{
    ActionDefinition, ActionRegistry, Binding, DeviceClass, InputRuntime, InputRuntimeOptions,
    InputStroke, KeyMatch, KeyStroke, Modifiers, RepeatPolicy, RuntimeActionPhase, RuntimeDecision,
    SemanticControlState, WhenExpr,
};
use winit::keyboard::KeyCode;

/// The chosen engine's next piece of work: loose, roll up, let go, heave.
pub const ACT: &str = "engine.act";
pub const NEXT_ENGINE: &str = "engine.next";
pub const WITHDRAW: &str = "engine.withdraw";
pub const NEXT_SETTING: &str = "engine.nextSetting";
pub const PREVIOUS_SETTING: &str = "engine.previousSetting";
pub const MORE: &str = "engine.more";
pub const LESS: &str = "engine.less";
pub const PAN_AHEAD: &str = "camera.panAhead";
pub const PAN_BACK: &str = "camera.panBack";
pub const PAN_LEFT: &str = "camera.panLeft";
pub const PAN_RIGHT: &str = "camera.panRight";
pub const TURN_LEFT: &str = "camera.turnLeft";
pub const TURN_RIGHT: &str = "camera.turnRight";
pub const ZOOM_IN: &str = "camera.zoomIn";
pub const ZOOM_OUT: &str = "camera.zoomOut";
/// The camera's [`crate::camera::View::ALL`], in order.
pub const VIEWS: [&str; 4] = [
    "camera.viewField",
    "camera.viewEngine",
    "camera.viewCastle",
    "camera.viewStone",
];
/// Haul the engine to the next side.
pub const NEXT_SIDE: &str = "engine.nextSide";
pub const RESTART: &str = "siege.restart";
pub const NEW_CASTLE: &str = "siege.newCastle";
pub const SOUND: &str = "sound.toggle";
pub const PAUSE: &str = "siege.pause";
pub const REACH: &str = "siege.reach";

/// On a campaign and off it; and leaving a castle of it untaken has a button only.
pub const CAMPAIGN: &str = "campaign.open";

const CATALOG: [(&str, &str, &[&str]); 26] = [
    (ACT, "Work the engine", &["Space", "Enter"]),
    (NEXT_ENGINE, "The other engine", &["KeyT"]),
    (WITHDRAW, "Send the engine's people to rest", &["KeyB"]),
    (NEXT_SETTING, "Next setting", &["ArrowDown"]),
    (PREVIOUS_SETTING, "Previous setting", &["ArrowUp"]),
    (MORE, "Turn the setting up", &["ArrowRight"]),
    (LESS, "Turn the setting down", &["ArrowLeft"]),
    (PAN_AHEAD, "Move the camera ahead", &["KeyW"]),
    (PAN_BACK, "Move the camera back", &["KeyS"]),
    (PAN_LEFT, "Move the camera left", &["KeyA"]),
    (PAN_RIGHT, "Move the camera right", &["KeyD"]),
    (TURN_LEFT, "Turn the camera left", &["KeyQ"]),
    (TURN_RIGHT, "Turn the camera right", &["KeyE"]),
    (ZOOM_IN, "Closer", &["Equal", "NumpadAdd"]),
    (ZOOM_OUT, "Farther", &["Minus", "NumpadSubtract"]),
    (VIEWS[0], "Look at the field", &["Digit1"]),
    (VIEWS[1], "Look at the engine", &["Digit2"]),
    (VIEWS[2], "Look at the castle", &["Digit3"]),
    (VIEWS[3], "Follow the stone", &["Digit4"]),
    (
        NEXT_SIDE,
        "Haul the engine to the next side",
        &["KeyG", "Tab"],
    ),
    (RESTART, "Start over", &["KeyR"]),
    (NEW_CASTLE, "Another castle", &["KeyN"]),
    (SOUND, "Sound on or off", &["KeyM"]),
    (PAUSE, "Stop time or let it go on", &["KeyP"]),
    (REACH, "Show how far the bows reach", &["KeyV"]),
    (CAMPAIGN, "Go on a march, or leave it", &["KeyC"]),
];

/// Keys resolve at once; nothing in the catalog waits for a second stroke.
const NO_CLOCK_MS: u64 = 0;

fn key(code: &str) -> InputStroke {
    InputStroke::Keyboard(KeyStroke {
        key: KeyMatch::Physical {
            value: code.to_owned(),
        },
        modifiers: Modifiers::default(),
    })
}

fn registry() -> ActionRegistry {
    ActionRegistry {
        actions: CATALOG
            .iter()
            .map(|&(id, title, keys)| ActionDefinition {
                id: id.to_owned(),
                title: title.to_owned(),
                description: None,
                category_path: vec![id.split('.').next().unwrap_or(id).to_owned()],
                repeat_policy: RepeatPolicy::Never,
                allowed_devices: vec![DeviceClass::Keyboard],
                defaults: keys
                    .iter()
                    .map(|code| Binding {
                        id: format!("{id}.{code}"),
                        action: id.to_owned(),
                        sequence: vec![key(code)],
                        when: WhenExpr::Always,
                        priority: 0,
                    })
                    .collect(),
                provenance: None,
            })
            .collect(),
    }
}

pub struct Controls {
    runtime: InputRuntime,
    held: SemanticControlState,
    pressed: Vec<String>,
}

impl Controls {
    pub fn new() -> Self {
        let runtime = InputRuntime::new(registry(), None, InputRuntimeOptions::default());
        let report = runtime.validation_report();
        assert!(
            report.valid && report.diagnostics.is_empty(),
            "the control catalog is invalid: {:?}",
            report.diagnostics
        );
        Self {
            runtime,
            held: SemanticControlState::new(),
            pressed: Vec::new(),
        }
    }

    pub fn key(&mut self, code: KeyCode, down: bool, repeat: bool) {
        let stroke = key(&format!("{code:?}"));
        let decisions = if down {
            self.runtime.input_down(stroke, repeat, NO_CLOCK_MS)
        } else {
            self.runtime.input_up(&stroke, NO_CLOCK_MS)
        };
        self.apply(&decisions);
    }

    /// Lets every key go, when the window loses the keyboard.
    pub fn release_all(&mut self) {
        let decision = self.runtime.reset("focusLost");
        self.apply(&[decision]);
    }

    fn apply(&mut self, decisions: &[RuntimeDecision]) {
        self.held.apply_decisions(decisions);
        for dispatch in decisions.iter().flat_map(|decision| &decision.dispatches) {
            if dispatch.phase == RuntimeActionPhase::Press && !dispatch.repeat {
                self.pressed.push(dispatch.action.clone());
            }
        }
    }

    /// The actions pressed since the last call.
    pub fn take_pressed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pressed)
    }

    /// +1, 0 or −1 by which of the two are held.
    pub fn axis(&self, less: &str, more: &str) -> f32 {
        let held = |action| f32::from(u8::from(self.held.is_held(action)));
        held(more) - held(less)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_press_and_hold_actions() {
        let mut controls = Controls::new();
        controls.key(KeyCode::Space, true, false);
        controls.key(KeyCode::Space, true, true);
        controls.key(KeyCode::ArrowRight, true, false);
        assert_eq!(controls.take_pressed(), [ACT, MORE]);
        assert!((controls.axis(LESS, MORE) - 1.0).abs() < f32::EPSILON);
        controls.release_all();
        assert!(controls.axis(LESS, MORE).abs() < f32::EPSILON);
    }
}
