//! Shots given in advance (`--shots`, `?shots=`), for captures and checks: each is
//! `HEADING:WEIGHT:SLING:RELEASE` in the settings' units, loosed as soon as the engine is ready.

use siege_sim::gunner::Crew;
use siege_sim::{Command, EngineState, Outcome, Setting, Siege};
use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Script {
    shots: VecDeque<Vec<f32>>,
    crew: Option<Crew>,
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
        Ok(Self { shots, crew: None })
    }

    /// Gives the ram a crew that works by itself: `DRAW:TRUNK:STRIKE`, and after another colon how
    /// many seconds before the strike it heaves.
    ///
    /// # Errors
    ///
    /// If it is not three or four numbers.
    pub fn man_the_ram(&mut self, text: &str) -> Result<(), String> {
        let numbers: Vec<f32> = text
            .split(':')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| format!("not numbers for the ram: {text}"))?;
        let (&[draw, trunk, strike], heave) = numbers
            .split_first_chunk()
            .ok_or("the ram wants DRAW:TRUNK:STRIKE")?;
        self.crew = Some(Crew {
            ram: [draw, trunk, strike, 0.0],
            heave: heave.first().copied(),
        });
        Ok(())
    }

    /// The commands for the next tick.
    pub fn next(&mut self, siege: &Siege) -> Vec<Command> {
        if siege.outcome() != Outcome::Playing {
            return Vec::new();
        }
        let mut commands = self.crew.map_or_else(Vec::new, |crew| crew.work(siege));
        let engine = siege.engine();
        if engine.state() == EngineState::Ready
            && let Some(shot) = self.shots.pop_front()
        {
            commands.extend(turns(0, &shot, engine.settings()));
            commands.push(Command::Act { engine: 0 });
        }
        commands
    }
}

/// The commands that turn the engine numbered `engine`, now at `settings`, to `values`.
pub fn turns<'a>(
    engine: usize,
    values: &'a [f32],
    settings: &'a [Setting],
) -> impl Iterator<Item = Command> + 'a {
    let turn = move |(setting, (value, known)): (usize, (&f32, &Setting))| {
        #[allow(clippy::cast_possible_truncation)]
        let steps = ((value - known.value) / known.step).round() as i16;
        Command::Adjust {
            engine,
            setting,
            steps,
        }
    };
    values.iter().zip(settings).enumerate().map(turn)
}
