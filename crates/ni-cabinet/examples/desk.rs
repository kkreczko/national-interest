use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args.first().and_then(|x| x.parse().ok()).unwrap_or(1);
    let iso = args.get(1).cloned().unwrap_or("FRA".into());
    let rein = args.get(2).cloned().unwrap_or("ask".into());
    let months: usize = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(24);
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let c = data.find_country(&iso).expect("country");
    e.execute(ni_server::game::control(&data, c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
    let brain = ni_server::brain();
    for _ in 0..months {
        let systems = ni_server::every_system();
        let ctx = Ctx { data: &e.data, seed, tick: e.tick(), systems: &systems };
        let options = e.candidates(c);
        println!("{:?} capital {:.0} options {}", e.world.date, e.world.country(c).politics.capital, options.len());
        for o in &options { println!("    option {} {} worth {:.3}", o.action, ni_cabinet::fields::of(&data, &o.action, &o.params).unwrap_or("-"), ni_nations::worth(e.world.country(c), o)); }
        for x in brain.choose(&e.world, &ctx, c, options) { println!("  {} {} {}", x.action, x.params["action"].as_str().unwrap_or(""), e.preview(&x).err().unwrap_or_default()); }
        e.step_month(&[]);
    }
    let b = &e.world.country(c).politics.cabinet;
    for d in &b.deeds { println!("{:?} {} {} {} capital {:.0}", d.date, d.field, d.action, w(&e, &d.key, &d.args), d.cost.capital); }
    for m in &b.matters { println!("{:?} {:?} {} {} {} {:?} go {}", m.made, m.state, m.field, m.action, w(&e, &m.key, &m.args), m.why, m.go); }
    for p in &b.protests { println!("{:?} {} {} {}", p.date, p.field, p.kind, p.lever); }
}
fn w(e: &Engine, key: &str, args: &Args) -> String { e.world.render(&e.data, "en", key, args) }
