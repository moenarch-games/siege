//! Shots given in advance (`--shots`, `?shots=`), for captures and checks: each is
//! `HEADING:WEIGHT:RELEASE` in the settings' units, loosed as soon as the engine is ready.

use siege_sim::gunner::{Captain, Crew, Heeds, Plan, Practice, shot_at};
use siege_sim::{Command, EngineState, Outcome, Setting, Siege};
use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Script {
    shots: VecDeque<Vec<f32>>,
    crew: Option<Crew>,
    /// How the siege tower goes, if by itself.
    tower: Option<Vec<f32>>,
    /// The gunner of the checks, playing by a plan.
    captain: Option<Box<(Captain, Practice)>>,
    planned: Option<Plan>,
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
        Ok(Self {
            shots,
            ..Self::default()
        })
    }

    /// Gives the ram a crew that works by itself: `DRAW:TRUNK`, and after another colon how
    /// many seconds before the strike it heaves.
    ///
    /// # Errors
    ///
    /// If it is not two or three numbers.
    pub fn man_the_ram(&mut self, text: &str) -> Result<(), String> {
        let numbers: Vec<f32> = text
            .split(':')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| format!("not numbers for the ram: {text}"))?;
        let (&[draw, trunk], heave) = numbers
            .split_first_chunk()
            .ok_or("the ram wants DRAW:TRUNK")?;
        self.crew = Some(Crew {
            ram: [draw, trunk, Crew::GOOD.ram[2]],
            heave: heave.first().copied(),
        });
        Ok(())
    }

    /// Sends the siege tower at once, its settings in order, and lets its bridge down when it is
    /// there: `STRETCH:BRIDGE:PARTY:HIDES`.
    ///
    /// # Errors
    ///
    /// If a value is no number.
    pub fn send_the_tower(&mut self, text: &str) -> Result<(), String> {
        let numbers = text.split(':').map(str::parse).collect::<Result<_, _>>();
        self.tower = Some(numbers.map_err(|_| format!("not numbers for the tower: {text}"))?);
        Ok(())
    }

    /// Leaves the siege to the gunner of the checks: `both`, `ram`, `stones`, `tower`, `cover`,
    /// `press`, `all` or, as the scout advises, `read`.
    ///
    /// # Errors
    ///
    /// If there is no such plan.
    pub fn plan(&mut self, name: &str) -> Result<(), String> {
        let plan = match name {
            "both" => Plan::Both,
            "ram" => Plan::Ram,
            "stones" => Plan::Stones(1),
            "tower" => Plan::Tower,
            "cover" => Plan::Cover,
            "press" => Plan::Press,
            "read" => Plan::Read,
            "all" => Plan::All,
            _ => return Err(format!("no such plan: {name}")),
        };
        let captain = Captain::new(plan, Crew::GOOD, Heeds::ALL);
        self.captain = Some(Box::new((captain, Practice::new())));
        self.planned = Some(plan);
        Ok(())
    }

    /// The gunner begins his plan anew, before another castle.
    pub fn renew(&mut self) {
        if let Some((captain, plan)) = self.captain.as_deref_mut().zip(self.planned) {
            captain.0 = Captain::new(plan, Crew::GOOD, Heeds::ALL);
        }
    }

    /// The commands for the next tick.
    pub fn next(&mut self, siege: &Siege) -> Vec<Command> {
        if siege.outcome() != Outcome::Playing {
            return Vec::new();
        }
        if let Some((captain, practice)) = self.captain.as_deref_mut() {
            let mut lay = |siege: &Siege, mark| shot_at(siege, practice, Heeds::ALL, mark);
            return captain.commands(siege, &mut lay).unwrap_or_default();
        }
        let mut commands = self.crew.map_or_else(Vec::new, |crew| crew.work(siege));
        if let Some((values, (number, tower))) = self.tower.as_ref().zip(siege.tower()) {
            match tower.state() {
                EngineState::Camped if siege.ticks() == 0 => {
                    commands.extend(turns(number, values, tower.settings()));
                    commands.push(Command::Act { engine: number });
                }
                EngineState::Ready => commands.push(Command::Act { engine: number }),
                _ => {}
            }
        }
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
