//! The campaign a player is on: [`siege_sim::Campaign`], whether its map is shown, and how it is kept
//! between visits, in the browser's storage or a file. What is kept is the seed, the difficulty and
//! what happened at each castle; the rest follows from it, and what follows otherwise since the rules
//! changed is refused instead of going on as another march.

use serde_json::{Value, json};
use siege_sim::campaign::{RULES, Report, Stage};
use siege_sim::{Campaign, Difficulty, Siege, WayIn};

/// See the module.
pub struct March {
    pub campaign: Campaign,
    /// The map is before the siege: the castles ahead, or how the march ended.
    pub mapped: bool,
    /// The player has asked to raise the siege and is asked back.
    pub raising: bool,
    /// Something to tell on the map: why a kept march is gone, or that setting out replaces one.
    pub note: Option<&'static str>,
}

fn is_going_on(campaign: &Campaign) -> bool {
    !matches!(campaign.stage(), Stage::Won | Stage::Lost)
}

/// What is kept, if it can still be gone on with.
pub enum Kept {
    Nothing,
    March(Box<Campaign>),
    /// It was made under other rules, or is no campaign at all.
    Refused,
}

const REFUSED: &str = "The march kept here is from before the rules changed: it cannot go on.";
const REPLACES: &str = "Another march is kept here: setting out on this one replaces it.";

impl March {
    /// Goes on with the march that is kept, or shows a new one: that of `seed` if one is asked for,
    /// else of `any`.
    pub fn open(kept: Kept, asked: Option<(u32, Difficulty)>, any: (u32, Difficulty)) -> Self {
        let is = |campaign: &Campaign| {
            asked.is_none_or(|asked| asked == (campaign.seed(), campaign.difficulty()))
        };
        let (campaign, note) = match kept {
            Kept::March(kept) if is(&kept) => (Some(*kept), None),
            Kept::March(kept) => (None, is_going_on(&kept).then_some(REPLACES)),
            Kept::Refused => (None, Some(REFUSED)),
            Kept::Nothing => (None, None),
        };
        let (seed, difficulty) = asked.unwrap_or(any);
        let campaign = campaign.unwrap_or_else(|| Campaign::new(seed, difficulty));
        Self {
            mapped: !matches!(campaign.stage(), Stage::Besieging(_)),
            campaign,
            raising: false,
            note,
        }
    }

    /// The siege has come to its end, or the besiegers leave it as it stands.
    pub fn conclude(&mut self, siege: &Siege) {
        if let Stage::Besieging(castle) = self.campaign.stage() {
            self.campaign.conclude(Report::of(castle, siege));
            self.raising = false;
            self.keep();
        }
    }

    pub fn keep(&mut self) {
        self.note = None;
        let text = written(&self.campaign);
        store::write(&text);
        LAST.set(Some(text));
    }
}

thread_local! {
    /// What was kept last, for where nothing can be written.
    static LAST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// What is kept, from this visit or the last.
pub fn kept() -> Kept {
    match LAST.with_borrow(Clone::clone).or_else(store::read) {
        None => Kept::Nothing,
        Some(text) => read(&text).map_or(Kept::Refused, |it| Kept::March(Box::new(it))),
    }
}

/// A way in, as it is kept.
fn name(way: WayIn) -> &'static str {
    match way {
        WayIn::Wall => "wall",
        WayIn::Gate => "gate",
        WayIn::Over => "over",
    }
}

fn written(campaign: &Campaign) -> String {
    let castles: Vec<Value> = campaign
        .past()
        .iter()
        .map(|account| {
            let report = account.report;
            json!({
                "castle": report.castle,
                "name": account.name,
                "taken": report.taken,
                "raised": report.raised,
                "fell": report.fell,
                "stones": report.stones,
                "early": report.early,
                "broken": report.broken,
                "through": report.through.map(name),
                "learned": report.learned,
                "fell_of": report.fell_of,
            })
        })
        .collect();
    let at = match campaign.stage() {
        Stage::Besieging(castle) => Some(castle),
        _ => None,
    };
    json!({
        "rules": RULES,
        "seed": campaign.seed(),
        "difficulty": campaign.difficulty().name(),
        "castles": castles,
        "besieging": at,
    })
    .to_string()
}

fn read(text: &str) -> Option<Campaign> {
    let kept: Value = serde_json::from_str(text).ok()?;
    if kept["rules"].as_u64()? != u64::from(RULES) {
        return None;
    }
    let seed = u32::try_from(kept["seed"].as_u64()?).ok()?;
    let difficulty = Difficulty::named(kept["difficulty"].as_str()?)?;
    let castles = kept["castles"].as_array()?;
    let small = |value: &Value| u16::try_from(value.as_u64()?).ok();
    let reports = castles
        .iter()
        .map(|castle| {
            Some(Report {
                castle: usize::from(small(&castle["castle"])?),
                taken: castle["taken"].as_bool()?,
                raised: castle["raised"].as_bool()?,
                fell: small(&castle["fell"])?,
                stones: small(&castle["stones"])?,
                early: castle["early"].as_bool()?,
                broken: castle["broken"].as_bool()?,
                through: match &castle["through"] {
                    Value::Null => None,
                    way => Some(WayIn::ALL.into_iter().find(|&it| way == name(it))?),
                },
                learned: small(&castle["learned"])?,
                fell_of: {
                    let fell = castle["fell_of"].as_array()?;
                    let fell: Option<Vec<u16>> = fell.iter().map(small).collect();
                    fell?.try_into().ok()?
                },
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let mut campaign = Campaign::after(seed, difficulty, &reports)?;
    // The castles were these: whoever changes how they are drawn may forget to raise the rules.
    let names = castles.iter().map(|castle| castle["name"].as_str());
    let same = names.eq(campaign.past().iter().map(|a| Some(a.name.as_str())));
    if !same {
        return None;
    }
    if let Some(castle) = kept["besieging"].as_u64() {
        campaign.choose(usize::try_from(castle).ok()?)?;
    }
    Some(campaign)
}

/// The browser's storage. It may be switched off: then a march lasts as long as the page.
#[cfg(target_arch = "wasm32")]
mod store {
    const KEY: &str = "siege.campaign";

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read() -> Option<String> {
        storage()?.get_item(KEY).ok()?
    }

    pub fn write(text: &str) {
        let written = storage().map(|storage| storage.set_item(KEY, text));
        if !matches!(written, Some(Ok(()))) {
            crate::log("the campaign cannot be kept: no storage");
        }
    }
}

/// A file: `$SIEGE_CAMPAIGN`, or `siege/campaign.json` where the system has a user's data. Pictures
/// are taken without it, unless one is named.
#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::path::PathBuf;

    fn path() -> Option<PathBuf> {
        let named = |name: &str| std::env::var_os(name).map(PathBuf::from);
        if let Some(path) = named("SIEGE_CAMPAIGN") {
            return Some(path);
        }
        if cfg!(test) || std::env::args().any(|arg| arg == "--frames") {
            return None;
        }
        let data = named("XDG_DATA_HOME")
            .or_else(|| named("APPDATA"))
            .or_else(|| Some(named("HOME")?.join(".local/share")))?;
        Some(data.join("siege/campaign.json"))
    }

    pub fn read() -> Option<String> {
        std::fs::read_to_string(path()?).ok()
    }

    pub fn write(text: &str) {
        let Some(path) = path() else {
            return;
        };
        // Written beside it first: whoever is interrupted keeps the older one.
        let beside = path.with_extension("new");
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&beside, text))
            .and_then(|()| std::fs::rename(&beside, &path));
        if let Err(error) = written {
            crate::log(&format!(
                "the campaign cannot be kept: {}: {error}",
                path.display()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_way_in() -> Campaign {
        let reports = [
            Report {
                taken: true,
                fell: 4,
                stones: 3,
                early: true,
                through: Some(WayIn::Gate),
                learned: 6,
                ..Report::default()
            },
            Report {
                castle: 1,
                raised: true,
                fell: 2,
                stones: 1,
                ..Report::default()
            },
        ];
        Campaign::after(7, Difficulty::Normal, &reports).expect("it can have come to that")
    }

    #[test]
    fn a_kept_march_goes_on_where_it_was() {
        let mut campaign = some_way_in();
        assert_eq!(read(&written(&campaign)).as_ref(), Some(&campaign));
        campaign.choose(1).expect("there are two");
        assert_eq!(read(&written(&campaign)), Some(campaign));
    }

    #[test]
    fn what_cannot_have_come_from_these_rules_is_refused() {
        let kept = written(&some_way_in());
        let rules = format!("\"rules\":{RULES}");
        assert!(kept.contains(&rules));
        for broken in [
            kept.replace(&rules, "\"rules\":0"),
            kept.replace("\"name\":\"", "\"name\":\"Another "),
            kept.replace("\"fell\":4", "\"fell\":400"),
            kept.replace("\"castle\":1", "\"castle\":2"),
            kept[1..].to_owned(),
            "{}".to_owned(),
        ] {
            assert_ne!(broken, kept);
            assert!(read(&broken).is_none(), "{broken}");
        }
    }
}
