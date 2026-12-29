use siege_sim::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed = a[1].parse().unwrap();
    let ticks: u32 = a[2].parse().unwrap();
    let plan = &a[3];
    let mut siege = Siege::new(Scenario::castle(seed, if std::env::var_os("EASY").is_some() { Difficulty::Easy } else { Difficulty::Normal }));
    let mut practice = gunner::Practice::new();
    let p = match plan.as_str() {
        "ram" => gunner::Plan::Ram,
        "both" => gunner::Plan::Both,
        "tower" => gunner::Plan::Tower,
        _ => gunner::Plan::All,
    };
    let mut captain = gunner::Captain::new(p, gunner::Crew::GOOD, gunner::Heeds::ALL);
    let mut last: Vec<String> = vec![];
    for t in 0..ticks {
        let mut lay = |s: &Siege, m| gunner::shot_at(s, &mut practice, gunner::Heeds::ALL, m);
        let c = captain.commands(&siege, &mut lay).unwrap_or_default();
        siege.tick(&c);
        if a.len() > 4 {
            let now: Vec<String> = siege
                .people()
                .all()
                .iter()
                .map(|p| format!("{:?}", p.doing))
                .collect();
            for (i, (x, y)) in now.iter().zip(last.iter()).enumerate() {
                if x != y && a[4].contains(x.as_str()) {
                    let p = &siege.people().all()[i];
                    println!(
                        "{t} {i} {:?} {y}->{x} at {:.1} {:.1} {:.1}",
                        p.trade, p.at.0, p.at.1, p.at.2
                    );
                }
            }
            last = now;
        }
    }
    if a.len() <= 4 {
        for (i, p) in siege.people().all().iter().enumerate() {
            println!(
                "{i} {:?} {:?} {:?} {:.1} {:.1} {:.1} f{:.2}",
                p.trade, p.doing, p.health, p.at.0, p.at.1, p.at.2, p.facing
            );
        }
    }
}
