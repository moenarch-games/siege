use siege_sim::*;
fn main() {
    for w in [6.2f32, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8] {
        let mut s = Siege::new(Scenario::castle(3, Difficulty::Normal));
        let st: Vec<f32> = s.engine().settings().iter().map(|x| x.value).collect();
        let mut c = vec![]; for (i, x) in s.engine().settings().iter().enumerate() { if i == 1 { c.push(Command::Adjust { engine: 0, setting: 1, steps: ((w - x.value) / x.step).round() as i16 }); } }
        c.push(Command::Act { engine: 0 }); s.tick(&c);
        let moat = s.scenario().structure.moat.clone().unwrap();
        for t in 0..900 { s.tick(&[]); if let Some(shot) = s.shots().last() { if let Some(p) = s.field().pose(shot.stone) { if p.position.1 < 0.8 && t > 60 && moat.within(p.position) > 0.0 { println!("w {w} {st:?} wet at tick {} {:?}", t, p.position); break; } if shot.landed { println!("w {w} landed {t} {:?}", p.position); break; } } } }
    }
}
