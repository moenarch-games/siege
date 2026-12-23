//! Shots given in advance (`--shots`, `?shots=`), for captures and checks: each is
//! `HEADING:WEIGHT:SLING:RELEASE` in the settings' units, loosed as soon as the engine is ready.

use siege_sim::{Command, EngineState, Outcome, Siege};
use std::collections::VecDeque;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    shots: VecDeque<Vec<f32>>,
}

impl Script {
    /// # Errors
    ///
    /// If a value is no number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let number = |value: &str| {
            value
                .parse::<f32>()
                .map_err(|_| format!("not a number in the shots: {value}"))
        };
        let shots = text
            .split(',')
            .filter(|shot| !shot.is_empty())
            .map(|shot| shot.split(':').map(number).collect())
            .collect::<Result<_, _>>()?;
        Ok(Self { shots })
    }

    /// The commands for the next tick.
    pub fn next(&mut self, siege: &Siege) -> Vec<Command> {
        let engine = siege.engine();
        if engine.state() != EngineState::Ready || siege.outcome() != Outcome::Playing {
            return Vec::new();
        }
        let Some(shot) = self.shots.pop_front() else {
            return Vec::new();
        };
        let turn = |(index, (value, setting)): (usize, (&f32, &siege_sim::Setting))| {
            #[allow(clippy::cast_possible_truncation)]
            let steps = ((value - setting.value) / setting.step).round() as i16;
            Command::Adjust {
                setting: index,
                steps,
            }
        };
        let turns = shot.iter().zip(engine.settings()).enumerate().map(turn);
        turns.chain([Command::Loose]).collect()
    }
}
