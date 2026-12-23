use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let data = Arc::new(GameData::load(&GameData::locate()).expect("dane"));
    for all in [false, true] {
        let mut e = ni_server::new_engine(data.clone(), 4, "pl");
        if all { for c in e.world.country_ids().collect::<Vec<_>>() { for to in [Controller::Player { player: 0 }, Controller::Algorithm] { e.execute(ni_server::game::control(&data, c, &to)).expect("sterowanie"); } } }
        e.step_month(&[]);
        let t = std::time::Instant::now();
        for _ in 0..6 { e.step_month(&[]); }
        println!("wszyscy {all}: {} osób, {:.0} ms na miesiąc", e.world.people.len(), t.elapsed().as_secs_f64() * 1000.0 / 6.0);
        let t = std::time::Instant::now();
        let raw = e.raw().expect("zapis");
        let a = t.elapsed().as_millis();
        let packed = Engine::pack(&raw).expect("pakowanie").len();
        println!("  zapis: {a} ms, {} MB, pakowanie {} ms, {} MB", raw.len() >> 20, t.elapsed().as_millis() - a, packed >> 20);
        let mut parts: std::collections::BTreeMap<String, usize> = Default::default();
        let mut add = |at: &str, v: &serde_json::Value| for (k, x) in v.as_object().into_iter().flatten() { *parts.entry(format!("{at}{k}")).or_default() += x.to_string().len(); };
        let v = serde_json::to_value(&e.world).expect("json");
        add("", &v);
        for c in v["countries"].as_array().into_iter().flatten() { add("kraj.", c); add("kraj.econ.", &c["econ"]); add("kraj.econ.ledger.", &c["econ"]["ledger"]); for r in c["regions"].as_array().into_iter().flatten() { add("region.", r); add("region.econ.", &r["econ"]); } }
        for p in v["people"].as_array().into_iter().flatten() { add("osoba.", p); }
        let mut parts: Vec<_> = parts.into_iter().collect();
        parts.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (k, n) in parts.iter().take(26) { println!("  {k}: {} kB", n >> 10); }
        for (k, v) in e.spent() { println!("  {k}: {:.0} ms", v / 7.0); }
    }
}
