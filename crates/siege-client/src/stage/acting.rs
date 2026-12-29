//! Which movement shows what somebody is doing. The simulation says only that they walk, work or wait;
//! here everybody gets a way of their own to do it, from the movements the field's kit brings
//! ([`crate::kit::land`]). What it does not bring is shown by the garrison kit's own clip.

use crate::kit::folk::{Clip, Folk, Pose};
use siege_sim::people::WALK;
use siege_sim::{Doing, Health, Person, Trade};

/// What of a siege shows in how people hold themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    /// They have won.
    pub glad: bool,
    /// They rest in the camp.
    pub resting: bool,
    /// What they push is heavy and slow: a siege tower.
    pub heavy: bool,
}

/// One movement at a share of its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Act {
    pub clip: &'static str,
    share: f32,
    /// Blended with another so much, of the same rhythm.
    with: Option<(&'static str, f32)>,
    /// The arms do what they do in a clip of the garrison's.
    arms: Option<Doing>,
}

/// Whoever is asked for a movement: which of them, and how long they have been at it (seconds).
pub struct Actor<'a> {
    pub who: usize,
    pub person: &'a Person,
    pub doing: Doing,
    pub since: f32,
    pub now: f32,
    pub mood: Mood,
    /// They lie where they fell to.
    pub fell: bool,
}

/// How long one who was knocked down takes to be up again: the simulation's time for it (seconds).
const DOWN: f32 = 5.0;
/// Metres one goes up a ladder in a loop of climbing it.
const RUNG: f32 = 0.56;
/// Every movement asked for here, for the check that the kit has them.
#[cfg(test)]
pub const MOVEMENTS: [&str; 32] = [
    "cheer",
    "cheer-jump",
    "chop",
    "climb",
    "crank",
    "crouch",
    "die-a",
    "die-b",
    "die-c",
    "die-d",
    "drink",
    "flinch",
    "get-up",
    "guard",
    "hammer",
    "haul",
    "jog",
    "knocked-down",
    "lift",
    "limp",
    "push",
    "push-heavy",
    "sit",
    "slash",
    "stand",
    "stand-arms",
    "stand-shift",
    "swing-a",
    "swing-b",
    "talk",
    "walk",
    "walk-brisk",
];

/// A number of 0..1 that is always the same for the same person and purpose.
fn draw(who: usize, purpose: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let turn = (who * 31 + purpose * 17 + 5) as f32 * 0.618_034;
    turn.fract()
}

fn one_of(names: &[&'static str], draw: f32) -> &'static str {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let index = (draw * names.len() as f32) as usize;
    names[index.min(names.len() - 1)]
}

/// How much bigger or smaller than others somebody is.
pub fn size(who: usize) -> f32 {
    0.955 + 0.09 * draw(who, 3)
}

impl Actor<'_> {
    /// Something that goes on and on, each in their own time.
    fn round(&self, folk: &Folk, clip: &'static str) -> Option<Act> {
        let seconds = folk.movement(clip)?.seconds;
        let pace = 0.92 + 0.16 * draw(self.who, 1);
        Some(Act {
            clip,
            share: (self.now * pace / seconds + draw(self.who, 2)).fract(),
            with: None,
            arms: None,
        })
    }

    /// Something that is done once, from `after` seconds into what they do; it ends as it ends.
    fn once(&self, folk: &Folk, clip: &'static str, after: f32, pace: f32) -> Option<Act> {
        let seconds = folk.movement(clip)?.seconds;
        Some(Act {
            clip,
            share: ((self.since - after) * pace / seconds).clamp(0.0, 1.0),
            with: None,
            arms: None,
        })
    }

    /// Standing about, now so and now so.
    fn idle(&self, folk: &Folk) -> Option<Act> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let turn = (self.now / (9.0 + 8.0 * draw(self.who, 4)) + 10.0 * draw(self.who, 5)) as usize;
        let draw = draw(self.who * 7 + turn, 6);
        let clip = if self.mood.resting {
            // Some sit the whole time.
            if self.who.is_multiple_of(4) {
                "sit"
            } else {
                one_of(
                    &["talk", "stand-arms", "drink", "stand-shift", "talk"],
                    draw,
                )
            }
        } else if self.person.trade == Trade::Archer {
            one_of(&["stand", "stand-shift"], draw)
        } else {
            one_of(&["stand", "stand-shift", "stand-arms"], draw)
        };
        self.round(folk, clip)
    }

    /// Whichever movement shows it, if the kit's movements do; with those that go somewhere, how
    /// far one goes in it.
    pub fn act(&self, folk: &Folk) -> Option<(Act, f32)> {
        let known = |name| folk.movement(name);
        let hurt = self.person.health == Health::Wounded;
        // Two gaits in step, so much of the second.
        let gait = |clip, other, share: f32| {
            let stride = known(clip)?.stride;
            let (with, stride) = match known(other) {
                Some(faster) if share > 0.0 => {
                    let stride = stride + (faster.stride - stride) * share;
                    (Some((other, share)), stride)
                }
                _ => (None, stride),
            };
            let act = Act {
                clip,
                share: 0.0,
                with,
                arms: None,
            };
            Some((act, stride))
        };
        // Everybody has a stride of their own, about what their pace asks for.
        let own = 0.36 * (draw(self.who, 7) - 0.5);
        let still = |act: Option<Act>| Some((act?, 0.0));
        match self.doing {
            Doing::Watch if self.mood.glad => {
                still(self.round(folk, one_of(&["cheer", "cheer-jump"], draw(self.who, 8))))
            }
            Doing::Watch => still(self.idle(folk)),
            Doing::Walk | Doing::Carry => {
                let (act, stride) = if hurt {
                    gait("limp", "walk", 0.0)?
                } else {
                    let (slow, brisk) = (known("walk")?, known("walk-brisk")?);
                    let speed = |clip: &Clip| clip.stride / clip.seconds;
                    let share = (WALK - speed(slow)) / (speed(brisk) - speed(slow));
                    gait("walk", "walk-brisk", (share + own).clamp(0.0, 1.0))?
                };
                let arms = (self.doing == Doing::Carry).then_some(Doing::Carry);
                Some((Act { arms, ..act }, stride))
            }
            Doing::Run | Doing::Cross => {
                gait("jog", "jog", 0.0).map(|(act, stride)| (act, stride * (1.0 + 0.3 * own)))
            }
            Doing::Push if self.mood.heavy => gait("push-heavy", "push", 0.0),
            Doing::Push => gait("push", "push-heavy", 0.0),
            Doing::Climb => gait("climb", "climb", 0.0).map(|(act, _)| (act, RUNG)),
            Doing::Duck if !self.who.is_multiple_of(3) => still(self.round(folk, "crouch")),
            Doing::Work | Doing::Loose => {
                let ways: &[&str] = match self.person.trade {
                    Trade::Guard | Trade::Gunner => &["hammer", "chop"],
                    _ => &["chop", "lift", "lift", "haul"],
                };
                still(self.round(folk, one_of(ways, draw(self.who, 9))))
            }
            Doing::Wind => still(self.round(folk, one_of(&["crank", "haul"], draw(self.who, 9)))),
            Doing::Fight => {
                // Blow upon blow, with a breath between.
                let ways = ["swing-a", "swing-b", "slash", "guard"];
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let blow = (self.since / 1.1) as usize;
                let clip = one_of(&ways, draw(self.who * 5 + blow, 10));
                #[allow(clippy::cast_precision_loss)]
                still(self.once(folk, clip, blow as f32 * 1.1, 1.0))
            }
            Doing::Reel => {
                // One who fell lies there already.
                let fall = if self.fell {
                    0.0
                } else {
                    known("knocked-down")?.seconds
                };
                still(if self.since < fall {
                    self.once(folk, "knocked-down", 0.0, 1.0)
                } else {
                    let rise = known("get-up")?.seconds;
                    self.once(folk, "get-up", fall, rise / (DOWN - fall))
                })
            }
            Doing::Lie => {
                let clip = if self.fell {
                    one_of(&["die-a", "die-b"], draw(self.who, 11))
                } else {
                    one_of(&["die-a", "die-b", "die-c", "die-d"], draw(self.who, 11))
                };
                // One who has fallen lies there already.
                let after = if self.fell { -60.0 } else { 0.0 };
                still(self.once(folk, clip, after, 1.0))
            }
            _ => None,
        }
    }
}

impl Act {
    /// The same, `strides` into it.
    pub fn after(mut self, strides: f32) -> Self {
        self.share += strides;
        self
    }

    pub fn pose(&self, folk: &Folk) -> Pose {
        let at = |name| folk.movement(name).map(|clip| clip.at(self.share));
        let mut pose = at(self.clip).unwrap_or(Pose::STILL);
        if let Some((other, share)) = self.with
            && let Some(other) = at(other)
        {
            pose = pose.towards(&other, share);
        }
        match self.arms {
            Some(doing) => pose.with_the_arms_of(&folk.clip(doing).at(self.share)),
            None => pose,
        }
    }
}

/// How somebody who has just been hit doubles up, over whatever they do.
pub fn flinch(folk: &Folk, pose: Pose, since: f32) -> Pose {
    let Some(clip) = folk.movement("flinch").filter(|clip| since < clip.seconds) else {
        return pose;
    };
    let share = since / clip.seconds;
    let much = (share * std::f32::consts::PI).sin().max(0.0);
    pose.towards(&clip.at(share), 0.85 * much)
}
