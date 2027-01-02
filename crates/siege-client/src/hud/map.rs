//! The map between two castles of a campaign: what the last one came to, the company, the castles
//! ahead as the scout sees them with what taking them gives, and the seat at the end of the road. And
//! what the panels of a siege say of the march it is part of.

use super::{Button, EMBER, EMBER_LIT, FADED, GOLD, Hud, INK, PANEL, RAISED, Shown, Side, judged};
use crate::march::March;
use render_engine::glam::{Vec2, Vec4};
use siege_sim::campaign::{
    Account, Company, FROM_BEHIND, Gives, Halt, LEGS, MOST_STONES, More, Stage,
};
use siege_sim::{Difficulty, Ease, Means, Scout, Skill, WayIn};

/// The room the scout's three ways take.
const WAYS: f32 = 72.0;
const CARD: f32 = WAYS + 150.0;
const SEAT: f32 = WAYS + 88.0;
const HEAD: f32 = 176.0;
/// A line that says what the scout's words stand for.
const WORDS: f32 = 20.0;
const MEANT: &str =
    "Of ten such ways in fall: inviting 9, fair 8, doubtful 5, hard 2, hopeless hardly one.";
/// As wide as a card has to be for what the scout says.
const NARROWEST: f32 = 440.0;

impl Hud {
    /// The map, over everything else.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn map(&mut self, shown: &Shown, march: &March, size: Vec2) {
        let s = self.scale;
        self.click(Vec2::ZERO, size, Button::Select(usize::MAX));
        self.rect(Vec2::ZERO, size, 0.0, Vec4::new(0.0, 0.0, 0.0, 0.45));
        let campaign = &march.campaign;
        let cards = campaign.ahead().len();
        let room = size.x / s - 24.0;
        let beside = room >= 2.0 * NARROWEST + 42.0;
        let width = if beside {
            room.min(1000.0)
        } else {
            room.min(NARROWEST + 60.0)
        };
        let rows = if beside { cards.min(1) } else { cards };
        let over = matches!(campaign.stage(), Stage::Won | Stage::Lost);
        let seat = if over || campaign.is_at_the_seat() {
            0.0
        } else {
            SEAT + 10.0
        };
        // Beside the buttons where there is room for it.
        let words = if over || beside { 0.0 } else { WORDS };
        let height = HEAD + rows as f32 * (CARD + 10.0) + seat + words + 52.0;
        let panel = Vec2::new(width, height) * s;
        let at = ((size - panel) / 2.0).max(Vec2::splat(8.0 * s)).round();
        self.rect(at, panel, 10.0, Vec4::new(0.012, 0.011, 0.010, 0.93));
        let (left, right) = (at.x + 16.0 * s, at.x + panel.x - 16.0 * s);
        self.head(shown, march, at, (left, right));
        let mut y = at.y + HEAD * s;
        let gap = 10.0 * s;
        let across = if beside && cards > 1 { 2.0 } else { 1.0 };
        let card = Vec2::new((right - left - gap * (across - 1.0)) / across, CARD * s);
        for (index, halt) in campaign.ahead().iter().enumerate() {
            let place = if across > 1.0 {
                Vec2::new(left + index as f32 * (card.x + gap), y)
            } else {
                Vec2::new(left, y + index as f32 * (card.y + gap))
            };
            self.card(shown, march, (index, halt), place, card);
        }
        y += rows as f32 * (card.y + gap);
        if seat > 0.0 {
            self.seat(march, Vec2::new(left, y), right - left);
            y += seat * s;
        }
        if beside && !over {
            let buttons = if campaign.past().is_empty() {
                360.0
            } else {
                118.0
            };
            let line = Vec2::new(left + (buttons + 14.0) * s, y + 21.0 * s);
            self.text(MEANT, line, 12.0, FADED, Side::Left);
        } else if !over {
            let line = Vec2::new(left, y + 6.0 * s);
            self.text(MEANT, line, 12.0, FADED, Side::Left);
            y += words * s;
        }
        self.choices(shown, march, Vec2::new(left, y + 6.0 * s));
    }

    /// Which march it is, how far it has come, who marches, and what the last castle came to.
    #[allow(clippy::cast_precision_loss)]
    fn head(&mut self, shown: &Shown, march: &March, at: Vec2, (left, right): (f32, f32)) {
        let s = self.scale;
        let campaign = &march.campaign;
        let past = campaign.past();
        let line = |y: f32| Vec2::new(left, at.y + y * s);
        let (title, color) = match campaign.stage() {
            Stage::Won => ("THE MARCH IS WON", GOLD),
            Stage::Lost => ("THE MARCH IS OVER", EMBER_LIT),
            _ if past.is_empty() => ("A MARCH OF FIVE CASTLES", INK),
            _ => ("ON THE MARCH", INK),
        };
        self.text(title, line(24.0), 24.0, color, Side::Left);
        let which = format!(
            "March {}, {}",
            campaign.seed(),
            campaign.difficulty().name()
        );
        let leave = Vec2::new(82.0 * s, 28.0 * s);
        let place = Vec2::new(right - leave.x, at.y + 10.0 * s);
        self.push(
            "C Leave",
            place,
            leave,
            false,
            shown.pointer,
            Button::Campaign,
        );
        let beside = Vec2::new(place.x - 12.0 * s, at.y + 24.0 * s);
        self.text(&which, beside, 13.0, FADED, Side::Right);
        // One mark a castle: taken, left behind, to come.
        let step = (right - left) / LEGS as f32;
        for leg in 0..LEGS {
            let x = left + step * leg as f32;
            let (name, color) = match past.get(leg) {
                Some(it) if it.report.taken => (it.name.as_str(), GOLD),
                Some(it) => (it.name.as_str(), EMBER),
                None if leg + 1 == LEGS => (campaign.seat().name.as_str(), RAISED),
                None if leg == past.len() => ("next", INK),
                None => ("", RAISED),
            };
            let bar = Vec2::new(step - 6.0 * s, 5.0 * s);
            self.rect(Vec2::new(x, at.y + 46.0 * s), bar, 2.0, color);
            let ink = if leg < past.len() { INK } else { FADED };
            self.text(name, Vec2::new(x, at.y + 63.0 * s), 12.0, ink, Side::Left);
        }
        let (first, second) = match past.last() {
            _ if matches!(campaign.stage(), Stage::Won | Stage::Lost) => verdict(march),
            Some(account) => told(account),
            None => (
                "One company, five castles. Who is lost stays lost; so are stones thrown."
                    .to_owned(),
                match campaign.asked() {
                    Some(way) => format!(
                        "A crew that brings you in learns. The seat is weak only {}: train the {} crew.",
                        through(way),
                        engine(way)
                    ),
                    None => "A crew that brings you in learns.".to_owned(),
                },
            ),
        };
        self.text(&first, line(92.0), 14.0, INK, Side::Left);
        self.text(&second, line(113.0), 14.0, INK, Side::Left);
        let company = campaign.company();
        self.text("COMPANY", line(142.0), 14.0, FADED, Side::Left);
        let there = Vec2::new(left + 78.0 * s, at.y + 142.0 * s);
        self.text(&people(company), there, 16.0, GOLD, Side::Left);
        if let Some(note) = march.note {
            self.text(note, line(166.0), 13.0, EMBER_LIT, Side::Left);
        } else if let Some(crews) = crews(company) {
            self.text(&crews, line(166.0), 12.0, GOLD, Side::Left);
        } else {
            let hurt = "Of the fallen two in three live, after half the day one in three; if beaten, none.";
            self.text(hurt, line(166.0), 12.0, FADED, Side::Left);
        }
    }

    fn card(
        &mut self,
        shown: &Shown,
        march: &March,
        (index, halt): (usize, &Halt),
        at: Vec2,
        size: Vec2,
    ) {
        let s = self.scale;
        self.rect(at, size, 8.0, PANEL);
        let left = at.x + 14.0 * s;
        let name = Vec2::new(left, at.y + 18.0 * s);
        self.text(&halt.name, name, 19.0, INK, Side::Left);
        self.scout(&halt.scout, at + Vec2::Y * 32.0 * s, size.x);
        let gives = match halt.gives {
            Some(gives) => gain(gives),
            None => garrison(march),
        };
        let line = at.y + (32.0 + WAYS + 18.0) * s;
        self.text(&gives, Vec2::new(left, line), 14.0, GOLD, Side::Left);
        let line = match reason(march, halt) {
            Some((said, color)) => {
                let line = line + 16.0 * s;
                self.text(&said, Vec2::new(left, line), 13.0, color, Side::Left);
                line
            }
            None => line + 6.0 * s,
        };
        // What it comes to at the end of the road.
        let (first, (second, color)) = match &halt.then {
            Some(then) => {
                let costs = halt.scout.costs(then.way);
                let way = through(then.way);
                let looks = halt.scout.ease_of(then.way).unwrap_or(Ease::Hopeless);
                let best = if looks >= Ease::Hard {
                    let learns = learns(&halt.scout, then.way);
                    format!("No good way in, {} even {way}{learns}", looks.name())
                } else {
                    let (folk, rocks) = (costs.people, costs.stones);
                    let learns = learns(&halt.scout, then.way);
                    let fall = match folk {
                        0 => "nobody falls".to_owned(),
                        some => format!("{some} fall"),
                    };
                    let best = if looks == Ease::Doubtful {
                        "Doubtful, best"
                    } else {
                        "Best"
                    };
                    format!("{best} {way}: {fall}, {rocks} stones go{learns}")
                };
                let Means { people, stones, .. } = then.means;
                let (said, color) = chance(&then.seat, then.means);
                let said = format!("Then the seat, {people} people, {stones} stones: {said}");
                (best, (said, color))
            }
            None => {
                let have = march.campaign.company().means();
                (asked(&halt.scout, false), chance(&halt.scout, have))
            }
        };
        let line = Vec2::new(left, line + 16.0 * s);
        self.text(&first, line, 13.0, FADED, Side::Left);
        self.text(&second, line + Vec2::Y * 16.0 * s, 13.0, color, Side::Left);
        let button = Vec2::new(size.x - 28.0 * s, 34.0 * s);
        let place = Vec2::new(left, at.y + size.y - button.y - 10.0 * s);
        let label = if march.campaign.ahead().len() > 1 {
            format!("MARCH THERE  ·  {}", index + 1)
        } else {
            "MARCH THERE  ·  SPACE".to_owned()
        };
        self.go(&label, place, button, shown.pointer, Button::March(index));
    }

    /// The seat, from the first day on: what the march has to bring.
    fn seat(&mut self, march: &March, at: Vec2, width: f32) {
        let s = self.scale;
        let seat = march.campaign.seat();
        self.rect(at, Vec2::new(width, SEAT * s), 8.0, PANEL);
        let name = at + Vec2::new(14.0, 17.0) * s;
        let title = match march.campaign.asked() {
            Some(way) => format!(
                "At the end: {}, the seat, weak only {}",
                seat.name,
                through(way)
            ),
            None => format!("At the end: {}, the seat", seat.name),
        };
        self.text(&title, name, 16.0, INK, Side::Left);
        self.scout(&seat.scout, at + Vec2::Y * 28.0 * s, width);
        let line = at + Vec2::new(14.0, 28.0 + WAYS + 12.0) * s;
        let means = march.campaign.for_the_seat();
        let Means { people, stones, .. } = means;
        let (said, color) = chance(&seat.scout, means);
        let said = format!("Now ({people} people, {stones} stones): {said}");
        // What the crews there are lack is said below: then this tells what others would need.
        let further = !seat.scout.ease().is_some_and(Ease::is_good);
        self.text(&asked(&seat.scout, further), line, 13.0, INK, Side::Left);
        self.text(&said, line + Vec2::Y * 18.0 * s, 13.0, color, Side::Left);
        let line = line + Vec2::Y * 35.0 * s;
        self.text(&garrison(march), line, 12.0, FADED, Side::Left);
    }

    /// Another march or another difficulty; nothing is given up before one sets out.
    fn choices(&mut self, shown: &Shown, march: &March, at: Vec2) {
        let s = self.scale;
        let button = Vec2::new(118.0 * s, 30.0 * s);
        let begun = !march.campaign.past().is_empty();
        // On the left: the page has a button of its own in the other corner.
        let place = at + Vec2::X * if begun { 0.0 } else { 242.0 * s };
        self.push(
            "N New march",
            place,
            button,
            false,
            shown.pointer,
            Button::NewCastle,
        );
        if begun {
            return;
        }
        let button = Vec2::new(71.0 * s, 30.0 * s);
        for (level, x) in Difficulty::ALL.into_iter().zip([0.0, 75.5, 151.0]) {
            let on = march.campaign.difficulty() == level;
            let place = at + Vec2::new(x * s, 0.0);
            self.push(
                level.name(),
                place,
                button,
                on,
                shown.pointer,
                Button::Level(level),
            );
        }
    }

    /// A button that goes on.
    pub(super) fn go(&mut self, label: &str, at: Vec2, size: Vec2, pointer: Vec2, what: Button) {
        let over = pointer.cmpge(at).all() && pointer.cmplt(at + size).all();
        self.rect(at, size, 6.0, if over { EMBER_LIT } else { EMBER });
        self.text(label, at + size / 2.0, 17.0, Vec4::ONE, Side::Middle);
        self.click(at, size, what);
    }

    /// In the castle's panel, instead of the ways to another castle: where on the march this is, what
    /// it is for, and the ways out of it.
    pub(super) fn on_the_march(&mut self, shown: &Shown, march: &March, at: Vec2) {
        let s = self.scale;
        let campaign = &march.campaign;
        // The report of this siege is in as soon as it is over.
        let over = !matches!(campaign.stage(), Stage::Besieging(_));
        let leg = campaign.past().len() + usize::from(!over);
        let halt = match campaign.stage() {
            Stage::Besieging(castle) => campaign.ahead().get(castle),
            _ => None,
        };
        let gives = halt.and_then(|halt| halt.gives);
        let gives = gives.map_or("the seat".to_owned(), |gives| short(gives).to_owned());
        let said = if over {
            format!("Castle {leg} of {LEGS}")
        } else {
            format!("Castle {leg} of {LEGS}: {gives}")
        };
        self.text(&said, at + Vec2::Y * 14.0 * s, 13.0, GOLD, Side::Left);
        let button = Vec2::new(107.0 * s, 30.0 * s);
        let place = at + Vec2::Y * 32.0 * s;
        self.push(
            "C Leave",
            place,
            button,
            false,
            shown.pointer,
            Button::Campaign,
        );
        if !over {
            let label = if march.raising {
                "Sure? Raise"
            } else {
                "Raise siege"
            };
            let place = place + Vec2::X * (button.x + 8.0 * s);
            self.push(
                label,
                place,
                button,
                march.raising,
                shown.pointer,
                Button::Raise,
            );
        }
    }
}

/// The ways in by what they are called in a sentence.
fn through(way: WayIn) -> &'static str {
    match way {
        WayIn::Wall => "through a wall",
        WayIn::Gate => "through the gate",
        WayIn::Over => "over a wall",
    }
}

/// What a way in leads through or over.
fn what(way: WayIn) -> &'static str {
    match way {
        WayIn::Wall => "a wall",
        WayIn::Gate => "the gate",
        WayIn::Over => "a tower's way",
    }
}

/// The engine of a way in, as its crew is called by.
fn engine(way: WayIn) -> &'static str {
    match way {
        WayIn::Wall => "trebuchet",
        WayIn::Gate => "ram",
        WayIn::Over => "tower",
    }
}

/// What taking a castle by this way teaches; nothing to those who know it all.
fn learns(scout: &Scout, way: WayIn) -> String {
    match scout.means.skills[way as usize] {
        Skill::Veteran => String::new(),
        skill => format!("; {} crew {}", engine(way), skill.next().name()),
    }
}

/// What a castle on the way is to the crew the seat asks for: why it may be the right one now, or not.
fn reason(march: &March, halt: &Halt) -> Option<(String, Vec4)> {
    let way = march.campaign.asked()?;
    let skill = march.campaign.company().skills()[way as usize];
    let crew = engine(way);
    let looks = |halt: &Halt| halt.scout.ease_of(way).unwrap_or(Ease::Hopeless);
    let is_hard = |halt: &Halt| looks(halt) >= Ease::Hard;
    let mut ahead = march.campaign.ahead().iter();
    let work = ahead.find(|halt| halt.suits == Some(true));
    let later = march.campaign.has_light_work_later();
    // What a crew that has learned nothing can learn at.
    let light = match way {
        WayIn::Wall => "weaker wall",
        WayIn::Gate => "lighter gate",
        WayIn::Over => "gentler slope",
    };
    let ready = march.campaign.knows_enough();
    Some(match (halt.suits?, skill) {
        (true, _) if ready => {
            let said = format!("The {crew} crew knows all the seat asks of it already");
            (said, FADED)
        }
        (true, Skill::Green) if is_hard(halt) && later => {
            let said = format!("Too much for the green {crew} crew. A {light} comes later");
            (said, EMBER_LIT)
        }
        (true, _) if !looks(halt).is_good() => {
            let short = match halt.scout.asks(way, skill) {
                Some(asks) => {
                    let have = halt.scout.means;
                    let folk = asks.people.saturating_sub(have.people);
                    let rocks = asks.stones.saturating_sub(have.stones);
                    format!("{} short", counted(folk, rocks))
                }
                None => "it has to learn more first".to_owned(),
            };
            let said = if is_hard(halt) {
                format!("Too much for the seat's {crew} crew: {short}")
            } else {
                format!("Doubtful work for the seat's {crew} crew: {short}")
            };
            (said, EMBER_LIT)
        }
        (true, _) => {
            let easier = halt.scout.easiest().filter(|&easiest| easiest != way);
            let low = halt.scout.chance(WayIn::Wall) >= Ease::Doubtful.from();
            let though = match easier {
                // Who opens a castle first is who learns.
                _ if way != WayIn::Wall && low => ", if no stone opens the wall first".to_owned(),
                Some(easiest) => format!(", though {} looks easier", what(easiest)),
                None => String::new(),
            };
            let said = format!("Work for the seat's {crew} crew{though}");
            (said, GOLD)
        }
        (false, _) if ready => {
            let said = format!("No work for the {crew} crew, which is ready for the seat");
            (said, FADED)
        }
        (false, _) if halt.scout.ease().is_some_and(Ease::is_good) && work.is_some_and(is_hard) => {
            let said = format!("No work for the seat's {crew} crew, but one you can take now");
            (said, GOLD)
        }
        (false, Skill::Green) if !later && work.is_some_and(|halt| !is_hard(halt)) => {
            let said = format!("No work for the seat's {crew} crew, and no {light} comes after");
            (said, EMBER_LIT)
        }
        (false, _) => {
            let said = format!("No work for the seat's {crew} crew");
            (said, EMBER_LIT)
        }
    })
}

/// The crews that have learned something, and what they can do for it.
fn crews(company: Company) -> Option<String> {
    let skills = company.skills();
    let known = WayIn::ALL.into_iter().filter_map(|way| {
        let skill = skills[way as usize];
        let gives = skill.gives(way)?;
        let people = company.crews[way as usize].fit;
        Some(format!(
            "{} {} ({people}): {gives}",
            engine(way),
            skill.name()
        ))
    });
    let known: Vec<_> = known.collect();
    (!known.is_empty()).then(|| format!("Crews: {}.", known.join("; ")))
}

/// What makes each way into the seat fair, with the crews there are or with those a step further.
fn asked(seat: &Scout, further: bool) -> String {
    let mut said = String::new();
    for way in WayIn::ALL {
        let skill = seat.means.skills[way as usize];
        let better = skill.next();
        if further && better == skill {
            continue;
        }
        let Some(asks) = seat.asks(way, if further { better } else { skill }) else {
            continue;
        };
        // Nothing to say where the step changes nothing.
        if further && seat.asks(way, skill) == Some(asks) {
            continue;
        }
        let needs = counted(asks.people, asks.stones);
        let with = match (further, way) {
            (true, _) => format!("{} {}", better.name(), engine(way)),
            (_, WayIn::Wall) => "wall".to_owned(),
            (_, WayIn::Gate) => "gate".to_owned(),
            (_, WayIn::Over) => "tower".to_owned(),
        };
        let and = if said.is_empty() { "" } else { "; " };
        said += &format!("{and}{needs} ({with})");
    }
    match (said.is_empty(), further) {
        (true, true) => "No crew can learn anything more for it.".to_owned(),
        (true, false) => "No company makes this fair with the crews you have.".to_owned(),
        (_, true) => format!("Fair from {said}"),
        _ => format!("Fair from {said}"),
    }
}

/// How the seat looks to a company, and what it lacks.
fn chance(seat: &Scout, means: Means) -> (String, Vec4) {
    if let Some(way) = seat.easiest()
        && let Some(ease) = seat.ease()
        && ease.is_good()
    {
        let (word, _) = judged(ease);
        return (format!("{word} {}", through(way)), GOLD);
    }
    let lacks = |skill: fn(Skill) -> Skill| {
        let lacks = WayIn::ALL.into_iter().filter_map(|way| {
            let asks = seat.asks(way, skill(means.skills[way as usize]))?;
            let folk = asks.people.saturating_sub(means.people);
            let rocks = asks.stones.saturating_sub(means.stones);
            Some((folk + rocks, folk, rocks, way))
        });
        lacks.min_by_key(|lack| lack.0)
    };
    let word = |way| seat.ease_of(way).unwrap_or(Ease::Hopeless).name();
    // A crew that knows more may be all it takes.
    if let Some((0, _, _, way)) = lacks(Skill::next) {
        let skill = means.skills[way as usize].next();
        let (word, crew) = (word(way), engine(way));
        let said = format!("{word} without a {} {crew} crew", skill.name());
        return (said, EMBER_LIT);
    }
    if let Some((_, folk, rocks, way)) = lacks(|skill| skill) {
        let said = format!(
            "{}, {} short {}",
            word(way),
            counted(folk, rocks),
            through(way)
        );
        return (said, EMBER_LIT);
    }
    let Some((_, folk, rocks, way)) = lacks(Skill::next) else {
        let word = seat.ease().unwrap_or(Ease::Hopeless).name();
        return (format!("{word}, and never fair"), EMBER_LIT);
    };
    let skill = means.skills[way as usize].next();
    let crew = format!("without a {} {} crew", skill.name(), engine(way));
    let said = format!("{} {crew}, and {} short", word(way), counted(folk, rocks));
    (said, EMBER_LIT)
}

/// So many people and stones, those there are.
fn counted(folk: u16, rocks: u16) -> String {
    let folk = (folk > 0).then(|| match folk {
        1 => "1 person".to_owned(),
        some => format!("{some} people"),
    });
    let rocks = (rocks > 0).then(|| match rocks {
        1 => "1 stone".to_owned(),
        some => format!("{some} stones"),
    });
    let both: Vec<_> = folk.into_iter().chain(rocks).collect();
    both.join(", ")
}

/// Who marches and what they carry.
pub(super) fn people(company: Company) -> String {
    let Company {
        fit, hurt, stones, ..
    } = company;
    let mut said = format!("{fit} people");
    match hurt {
        [0, 0] => {}
        [soon, 0] => said += &format!(", {soon} hurt (back after the next)"),
        [0, later] => said += &format!(", {later} hurt (back after two)"),
        [soon, later] => {
            said += &format!(
                ", {} hurt ({soon} back after the next, {later} after two)",
                soon + later
            );
        }
    }
    format!("{said}, {stones} of {MOST_STONES} stones")
}

fn gain(gives: Gives) -> String {
    match gives {
        Gives::People(some) => format!("Taking it: {some} people join you"),
        Gives::Stones(some) => format!("Taking it: {some} stones from its quarry"),
        Gives::Abbey => {
            "Taking it: an abbey. Nobody who falls is lost, all the hurt get well".to_owned()
        }
    }
}

fn short(gives: Gives) -> String {
    match gives {
        Gives::People(some) => format!("{some} people"),
        Gives::Stones(some) => format!("{some} stones"),
        Gives::Abbey => "an abbey".to_owned(),
    }
}

fn garrison(march: &March) -> String {
    let More {
        archers,
        guards,
        ironbound,
        marksmen,
        ..
    } = march.campaign.at_the_seat();
    let gate = if ironbound { "An ironbound gate, " } else { "" };
    let guards = match guards {
        1 => "a man-at-arms".to_owned(),
        some => format!("{some} men-at-arms"),
    };
    let shots = if marksmen { ", all marksmen," } else { "" };
    let more = format!("{gate}{archers} archers{shots} and {guards} more than elsewhere");
    match march.campaign.left_behind() {
        0 => format!("{more}; each castle left untaken sends {FROM_BEHIND} archers"),
        1 => format!("{more}, with those of the castle you left"),
        some => format!("{more}, with those of the {some} castles you left"),
    }
}

/// What a castle came to: the people first, then what it leaves.
pub(super) fn told(account: &Account) -> (String, String) {
    let Account {
        name,
        report,
        found,
        back,
        cut,
        gives,
    } = account;
    let how = match (report.taken, report.raised) {
        (true, _) => format!("{name} is taken"),
        (_, true) => format!("You left {name} untaken"),
        _ => format!("{name} holds"),
    };
    let people = match (report.fell, *found) {
        (0, _) => "nobody fell".to_owned(),
        (fell, 0) => format!("{fell} fell, all of them are lost"),
        (fell, found) if fell == found => format!("{fell} fell, all of them live"),
        (fell, found) => format!("{fell} fell, {found} live, {} are lost", fell - found),
    };
    let first = format!("{how}: {people}.");
    let mut parts = Vec::new();
    if report.taken {
        let abbey = *gives == Some(Gives::Abbey);
        parts.push(match (report.broken, abbey) {
            (false, false) => format!("Its walls stand: a roof for the hurt, {cut} stones"),
            (true, false) => format!("Its walls are rubble: {cut} stones, no roof for the hurt"),
            (_, true) => format!("The abbey's monks have made everyone well; {cut} stones"),
        });
        match gives {
            Some(Gives::People(some)) => parts.push(format!("{some} people join")),
            Some(Gives::Stones(some)) => parts.push(format!("{some} more from the quarry")),
            _ => {}
        }
    } else {
        let cut = counted(0, *cut);
        parts.push(format!("Its people go to the seat; {cut} from its fields"));
    }
    if *back > 0 {
        parts.push(format!("{back} who were hurt are back"));
    }
    (first, format!("{}.", parts.join(". ")))
}

/// How a march ended.
fn verdict(march: &March) -> (String, String) {
    let campaign = &march.campaign;
    let past = campaign.past();
    let taken = past.iter().filter(|account| account.report.taken).count();
    let lost: u16 = past.iter().map(|a| a.report.fell - a.found).sum();
    let seat = &campaign.seat().name;
    let first = match campaign.stage() {
        Stage::Won => format!("{seat}, the seat, is yours."),
        _ if past.len() == LEGS => format!("{seat}, the seat, holds."),
        _ => "Too few are left to work an engine.".to_owned(),
    };
    let second = format!("{taken} of {LEGS} castles taken, {lost} people lost on the way.");
    (first, second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use siege_sim::campaign::Campaign;

    #[test]
    fn a_card_says_what_makes_a_castle_the_right_one() {
        let first = siege_sim::campaign::Report {
            taken: true,
            stones: 3,
            early: true,
            learned: 8,
            ..Default::default()
        };
        let (mut astray, mut beyond, mut instead, mut later) = (0, 0, 0, 0);
        for seed in 6107..6119 {
            let mut campaign = Campaign::new(seed, Difficulty::Normal);
            let through = campaign.ahead()[0].scout.easiest();
            campaign.choose(0).unwrap();
            campaign.conclude(siege_sim::campaign::Report { through, ..first });
            let march = March {
                campaign,
                mapped: true,
                raising: false,
                note: None,
            };
            let said = march.campaign.ahead().iter().map(|halt| {
                let (said, _) = reason(&march, halt).expect("the seat asks for a crew");
                assert_eq!(
                    !said.starts_with("No work"),
                    halt.suits == Some(true),
                    "{said}"
                );
                said
            });
            let said: Vec<_> = said.collect();
            let count = |what: &str| said.iter().filter(|said| said.contains(what)).count();
            astray += count("if no stone");
            beyond += count("Too much for");
            instead += count("one you can take now");
            later += count("comes later");
            assert!(
                count("one you can take now") <= count("Too much for"),
                "{said:?}"
            );
        }
        assert!(astray > 0, "a low wall beside the gate that is asked for");
        assert!(later > 0, "that it can wait");
        assert!(
            beyond > 0 && instead > 0,
            "work that is too much, and what to do instead"
        );
    }

    #[test]
    fn the_map_says_what_the_words_stand_for() {
        for (word, of_ten) in Ease::ALL
            .into_iter()
            .zip(["9", "8", "5", "2", "hardly one"])
        {
            let said = format!("{} {of_ten}", word.name());
            assert!(MEANT.contains(&said), "{said}");
            let chance = of_ten.parse().unwrap_or(0.5) / 10.0;
            assert_eq!(Ease::of(chance), word, "{said}");
        }
    }

    #[test]
    fn the_first_day_tells_what_the_seat_lacks() {
        for (seed, said) in [
            (6107, "hopeless without a seasoned ram crew"),
            (
                6148,
                "hard without a seasoned trebuchet crew, and 4 stones short",
            ),
        ] {
            let march = Campaign::new(seed, Difficulty::Normal);
            let means = march.for_the_seat();
            assert_eq!(chance(&march.seat().scout, means).0, said, "{seed}");
        }
    }
}
