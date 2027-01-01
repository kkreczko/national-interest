use ni_core::prelude::*;
use ni_server::{game::Shared, guide::{did, past::{WITH, WITHOUT}}, lab, views::handle};
use std::{path::Path, sync::{Arc, atomic::Ordering}, time::Duration};

const IDLE: &str = "POL";

fn turn(s: &Arc<Shared>) {
    handle(s, 0, "game.end_turn", &json!({})).unwrap();
    while s.pending.load(Ordering::SeqCst) > 0 || s.running.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(20)); }
}
fn ops(e: &Engine, c: CountryId, kind: &str) -> Value {
    let now = |k: &str| e.world.country(c).policy(e.data.policy(k));
    let set = |k: &str, v: f64| json!([{"op": "set_policy", "policy": k, "value": v}]);
    match kind {
        "tax" => set("social_contributions", now("social_contributions") + 0.03),
        "benefit" => set("child_benefit", now("child_benefit") * 1.5),
        "rule" => set("drink_driving", 1.0),
        "holiday" => json!([{"op": "declaration", "matter": "holiday", "label": "", "on": true}]),
        "same_tax" => set("vat", now("vat")),
        _ => set("drink_driving", now("drink_driving")),
    }
}
fn reckoned(e: &Engine, c: CountryId, kind: &str, r: &lab::Report, iso: &str) -> Option<f64> {
    let seed = r.runs.iter().find(|x| x.branch == WITH)?.seed;
    let line = |b: usize, k: &str| r.runs.iter().find(|x| x.branch == b && x.seed == seed)?.series.get(iso)?.get(k).cloned();
    let share = |policy: &str, flow: &str| {
        let (on, off, base) = (line(WITH, policy)?, line(WITHOUT, policy)?, line(WITHOUT, flow)?);
        Some((1..base.len()).map(|i| base[i] * (on[i] / off[i] - 1.0)).sum::<f64>() / (base.len() - 1) as f64)
    };
    match kind {
        "tax" => share("policy.social_contributions", "line.social_contributions"),
        "benefit" => share("policy.child_benefit", "line.children"),
        "rule" => {
            let d: Value = serde_json::from_str(&std::fs::read_to_string("data/society/road_rules.json").ok()?).ok()?;
            let (on, off) = (*line(WITH, "policy.drink_driving")?.last()?, *line(WITHOUT, "policy.drink_driving")?.last()?);
            let x = &e.world.country(c).society.roads.start;
            let (risk, sober) = (*x.get("risk_drink")?, *x.get("sober")?);
            let law = |p: f64| Some(d["law"][0].as_f64()? + d["law"][1].as_f64()? * p);
            let drink = (risk - 1.0) / (1.0 - sober);
            Some((1.0 + drink * (1.0 - sober * law(on)? / law(off)?)) / risk - 1.0)
        }
        _ => None,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let months: u32 = a[0].parse().unwrap();
    let copies: u32 = a[1].parse().unwrap();
    let seeds: Vec<u64> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let data = Arc::new(GameData::load(Path::new("data")).unwrap());
    for seed in seeds { for kind in a[3].split(',') {
        let dir = std::env::temp_dir().join(format!("ni-lawdid-{}-{seed}-{kind}", std::process::id()));
        let s = Shared::new(data.clone(), dir.join("saves"), dir.join("config"));
        handle(&s, 0, "game.new", &json!({"mode": "play", "country": IDLE, "lang": "en", "turn_months": 1, "seed": seed, "name": kind})).unwrap();
        std::thread::spawn({ let s = s.clone(); move || s.clock() });
        turn(&s);
        let id = s.with_idle(|g| {
            let c = g.engine.data.find_country(IDLE).unwrap();
            let o = ops(&g.engine, c, kind);
            g.engine.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": "The law weighed", "ops": o}))).map(|x| x.cause.unwrap().0)
        }).unwrap();
        for _ in 0..months { turn(&s); }
        let (c, job) = s.with_idle(|g| { let c = g.engine.data.find_country(IDLE).unwrap(); Ok((c, did::job(&s, g, c, &json!(id), None, Some(copies))?)) }).unwrap();
        let iso = job.iso.clone();
        let (r, x) = did::measure(data.clone(), job, &|| true, &|_, _, _| {}).unwrap();
        let x = x.unwrap();
        let real = x.rows.iter().filter(|r| r.real).count();
        println!("seed {seed} {kind}: {:.0} s, the copy is the game: {}, orders {} lost {}, {} figures, {real} real", x.seconds, x.same, x.orders, x.lost, x.rows.len());
        if let Some(v) = s.with(|g| Ok(reckoned(&g.engine, c, kind, &r, &iso))).unwrap() { println!("  reckoned {:+.5}", v); }
        for r in x.rows.iter().filter(|r| r.own || r.real) { println!("  {}{:34} {:+.5} +- {:.5} now {:.5} {}{}", if r.own { "* " } else { "  " }, r.topic, r.value, r.wide, r.now, if r.points { "points" } else { "ratio" }, if r.real { " REAL" } else { "" }); }
        let _ = std::fs::remove_dir_all(&dir);
    } }
}
