//! The siege's sounds through game-audio's director: kira natively, Web Audio in the browser.
//! The clips are generated tones and noise.

use game_audio::{CueEvent, Director, DirectorConfig, SoundManifest};
use render_engine::glam::Vec3;
use siege_sim::{Event, Vector};

const MANIFEST: &str = r#"{
  "attenuation": { "min_distance": 25, "max_distance": 260 },
  "clips": [
    { "id": "creak", "source": { "tone": { "frequency_hz": 58, "duration_ms": 700, "waveform": "saw", "amplitude": 0.28 } } },
    { "id": "whoosh", "source": { "tone": { "frequency_hz": 260, "duration_ms": 420, "waveform": "noise", "amplitude": 0.3 } } },
    { "id": "thud", "source": { "tone": { "frequency_hz": 62, "duration_ms": 260, "waveform": "noise", "amplitude": 0.8 } } },
    { "id": "boom", "source": { "tone": { "frequency_hz": 44, "duration_ms": 620, "waveform": "noise", "amplitude": 0.95 } } },
    { "id": "crack", "source": { "tone": { "frequency_hz": 900, "duration_ms": 90, "waveform": "noise", "amplitude": 0.55 } } },
    { "id": "click", "source": { "tone": { "frequency_hz": 420, "duration_ms": 22, "waveform": "square", "amplitude": 0.16 } } },
    { "id": "twang", "source": { "tone": { "frequency_hz": 330, "duration_ms": 70, "waveform": "saw", "amplitude": 0.2 } } },
    { "id": "snap", "source": { "tone": { "frequency_hz": 118, "duration_ms": 190, "waveform": "saw", "amplitude": 0.5 } } },
    { "id": "cry", "source": { "tone": { "frequency_hz": 236, "duration_ms": 130, "waveform": "saw", "amplitude": 0.24 } } },
    { "id": "mallet", "source": { "tone": { "frequency_hz": 150, "duration_ms": 80, "waveform": "square", "amplitude": 0.3 } } },
    { "id": "horn", "source": { "tone": { "frequency_hz": 294, "duration_ms": 900, "waveform": "saw", "amplitude": 0.3 } } },
    { "id": "drum", "source": { "tone": { "frequency_hz": 73, "duration_ms": 800, "waveform": "sine", "amplitude": 0.7 } } },
    { "id": "knock", "source": { "tone": { "frequency_hz": 96, "duration_ms": 340, "waveform": "square", "amplitude": 0.42 } } },
    { "id": "shout", "source": { "tone": { "frequency_hz": 172, "duration_ms": 170, "waveform": "saw", "amplitude": 0.3 } } }
  ],
  "cues": [
    { "kind": "engine.loosed", "clips": ["creak"], "max_voices": 1, "gain_db": -6, "spatial": true },
    { "kind": "engine.released", "clips": ["whoosh"], "max_voices": 1, "gain_db": -4, "spatial": true },
    { "kind": "engine.adjusted", "clips": ["click"], "max_voices": 2, "gain_db": -10, "cooldown_ms": 40, "pitch_jitter": 0.06 },
    { "kind": "stone.fell", "clips": ["thud"], "max_voices": 4, "gain_db": -7, "cooldown_ms": 45, "pitch_jitter": 0.2, "spatial": true },
    { "kind": "stone.struck", "clips": ["boom"], "priority": 70, "max_voices": 2, "cooldown_ms": 180, "pitch_jitter": 0.08, "spatial": true },
    { "kind": "block.broke", "clips": ["crack"], "max_voices": 4, "gain_db": -6, "cooldown_ms": 50, "pitch_jitter": 0.3, "spatial": true },
    { "kind": "gate.rammed", "clips": ["knock"], "priority": 80, "max_voices": 2, "gain_db": -3, "pitch_jitter": 0.1, "spatial": true },
    { "kind": "gate.opened", "clips": ["boom"], "priority": 85, "max_voices": 1, "gain_db": 0, "spatial": true },
    { "kind": "crew.heaved", "clips": ["shout"], "max_voices": 1, "gain_db": -5, "pitch_jitter": 0.08, "spatial": true },
    { "kind": "bow.shot", "clips": ["twang"], "max_voices": 4, "gain_db": -13, "cooldown_ms": 60, "pitch_jitter": 0.15, "spatial": true },
    { "kind": "tower.shot", "clips": ["snap"], "priority": 60, "max_voices": 2, "gain_db": -4, "pitch_jitter": 0.06, "spatial": true },
    { "kind": "person.hurt", "clips": ["cry"], "max_voices": 3, "gain_db": -9, "cooldown_ms": 120, "pitch_jitter": 0.25, "spatial": true },
    { "kind": "garrison.mended", "clips": ["mallet"], "max_voices": 1, "gain_db": -5, "spatial": true },
    { "kind": "siege.won", "clips": ["horn"], "priority": 90, "max_voices": 1, "gain_db": -6 },
    { "kind": "siege.lost", "clips": ["drum"], "priority": 90, "max_voices": 1, "gain_db": -4 }
  ]
}"#;

/// Blows this hard (N·s) boom; softer ones thud.
const BOOM: f32 = 6000.0;

#[cfg(not(target_arch = "wasm32"))]
type Output = Option<game_audio::KiraBackend>;
#[cfg(target_arch = "wasm32")]
type Output = game_audio::WebAudioBackend;

pub struct Sounds {
    director: Director,
    output: Output,
    on: bool,
    cues: u64,
}

impl Sounds {
    pub fn new() -> Self {
        let manifest = SoundManifest::from_json(MANIFEST).expect("the sound manifest parses");
        #[cfg(not(target_arch = "wasm32"))]
        let output = game_audio::KiraBackend::new()
            .inspect_err(|error| eprintln!("audio unavailable: {error}"))
            .ok();
        #[cfg(target_arch = "wasm32")]
        let output = game_audio::WebAudioBackend::new("");
        Self {
            director: Director::new(manifest, DirectorConfig::default()),
            output,
            on: true,
            cues: 0,
        }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    pub fn toggle(&mut self) {
        self.on = !self.on;
    }

    /// Call from a user gesture: the browser starts audio only after one.
    pub fn unlock(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.output.unlock();
    }

    pub fn cue(&mut self, kind: &str, at: Option<Vector>, now_ms: f64) {
        if !self.on {
            return;
        }
        self.cues += 1;
        let mut event = CueEvent::new(format!("{kind}:{}", self.cues), kind);
        if let Some(at) = at {
            event = event.at([at.0, at.1, at.2]);
        }
        self.director.trigger(&event, now_ms);
    }

    pub fn tick(&mut self, events: &[Event], now_ms: f64) {
        for event in events {
            match *event {
                Event::Loosed { at } => self.cue("engine.loosed", Some(at), now_ms),
                Event::Released { at } => self.cue("engine.released", Some(at), now_ms),
                Event::Struck { at, impulse } if impulse > BOOM => {
                    self.cue("stone.struck", Some(at), now_ms);
                }
                Event::Struck { at, .. } => self.cue("stone.fell", Some(at), now_ms),
                Event::Broke { at, .. } => self.cue("block.broke", Some(at), now_ms),
                Event::Rammed { at, .. } => self.cue("gate.rammed", Some(at), now_ms),
                Event::Opened { at } => self.cue("gate.opened", Some(at), now_ms),
                Event::Heaved { at } => self.cue("crew.heaved", Some(at), now_ms),
                Event::Shot { at, bolt } => {
                    let kind = if bolt { "tower.shot" } else { "bow.shot" };
                    self.cue(kind, Some(at), now_ms);
                }
                Event::Hurt { at, .. } => self.cue("person.hurt", Some(at), now_ms),
                Event::Mended { at } => self.cue("garrison.mended", Some(at), now_ms),
                // The end of the siege has its own.
                Event::Crushed { .. } | Event::Yielded { .. } => {}
            }
        }
    }

    /// Plays what is due, heard from the camera.
    pub fn pump(&mut self, eye: Vec3, right: Vec3) {
        self.director.set_listener(eye.to_array(), right.to_array());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(output) = &mut self.output {
            self.director.pump(output);
        } else {
            self.director.drain();
        }
        #[cfg(target_arch = "wasm32")]
        self.director.pump(&mut self.output);
    }
}
