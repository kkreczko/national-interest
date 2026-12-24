use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    for all in [false, true] {
        let mut e = ni_server::new_engine(data.clone(), 4, "pl");
        if all { for c in e.world.country_ids().collect::<Vec<_>>() { for to in [Controller::Player { player: 0 }, Controller::Algorithm] { e.execute(ni_server::game::control(&data, c, &to)).expect("control"); } } }
        e.step_month(&[]);
        let t = std::time::Instant::now();
        for _ in 0..6 { e.step_month(&[]); }
        println!("everyone {all}: {} people, {:.0} ms per month", e.world.people.len(), t.elapsed().as_secs_f64() * 1000.0 / 6.0);
        let t = std::time::Instant::now();
        let raw = e.raw().expect("save");
        let a = t.elapsed().as_millis();
        let packed = Engine::pack(&raw).expect("packing").len();
        println!("  save: {a} ms, {} MB, packing {} ms, {} MB", raw.len() >> 20, t.elapsed().as_millis() - a, packed >> 20);
        let mut parts: std::collections::BTreeMap<String, usize> = Default::default();
        let mut add = |at: &str, v: &serde_json::Value| for (k, x) in v.as_object().into_iter().flatten() { *parts.entry(format!("{at}{k}")).or_default() += x.to_string().len(); };
        let v = serde_json::to_value(&e.world).expect("json");
        add("", &v);
        for c in v["countries"].as_array().into_iter().flatten() { add("country.", c); add("country.econ.", &c["econ"]); add("country.econ.ledger.", &c["econ"]["ledger"]); for r in c["regions"].as_array().into_iter().flatten() { add("region.", r); add("region.econ.", &r["econ"]); } }
        for p in v["people"].as_array().into_iter().flatten() { add("person.", p); }
        let mut parts: Vec<_> = parts.into_iter().collect();
        parts.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (k, n) in parts.iter().take(26) { println!("  {k}: {} kB", n >> 10); }
        for (k, v) in e.spent() { println!("  {k}: {:.0} ms", v / 7.0); }
    }
}
