use ni_core::prelude::*;
use std::sync::Arc;

type Row = Vec<(&'static str, f64)>;
fn look(e: &Engine, c: CountryId) -> Row {
    let x = e.world.country(c);
    let m = &x.econ.m;
    let g = m.gdp.max(1e-9);
    let rel = |k: &str| e.data.find_country(k).map_or(0.0, |t| e.world.diplomacy.score(c, t));
    vec![("real_gdp", m.gdp_real), ("prices", m.cpi), ("unemployment", m.unemployment * 100.0), ("real_wage", m.wage / m.cpi.max(1e-9)), ("debt_to_gdp", m.debt / g * 100.0), ("balance_to_gdp", (m.revenue - m.spending) / g * 100.0),
        ("revenue_to_gdp", m.revenue / g * 100.0), ("export_to_gdp", m.exports / g * 100.0), ("fx", m.fx), ("inequality", m.gini * 100.0), ("shadow_economy", m.shadow_share * 100.0),
        ("population", x.population()), ("health", x.society.health * 100.0), ("education", x.society.education * 100.0), ("crime", x.society.crime * 100.0), ("mood", x.society.mood * 100.0),
        ("approval", x.politics.approval * 100.0), ("stability", x.politics.stability * 100.0), ("legitimacy", x.politics.legitimacy * 100.0), ("unrest", x.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / x.population().max(1e-9) * 100.0),
        ("Germany", rel("DEU")), ("USA", rel("USA")), ("Russia", rel("RUS")), ("Ukraine", rel("UKR"))]
}
fn start(data: &Arc<GameData>, seed: u64, iso: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    let c = data.find_country(iso).expect("country");
    for _ in 0..3 { e.step_month(&[]); }
    (e, c)
}
fn run(data: Arc<GameData>, seed: u64, iso: &str, months: i32, text: Option<String>) -> Value {
    let (mut e, c) = start(&data, seed, iso);
    let t = std::time::Instant::now();
    let (points, later) = text.map_or((vec![], vec![]), |x| ni_server::programme::enact(&mut e, c, &x).expect("plan"));
    let begin = e.world.date;
    let mut rows = vec![look(&e, c)];
    let mut after = vec![];
    for i in 1..=months {
        e.step_month(&[]);
        if i == ni_server::programme::PATIENCE && !later.is_empty() { after = ni_server::programme::follow(&mut e, c, &later); }
        if i % 12 == 0 { rows.push(look(&e, c)); }
    }
    let mut events: Vec<(f64, String)> = e.world.events.iter().filter(|x| x.date >= begin && x.countries.contains(&c)).map(|x| (x.importance, format!("{}-{:02} {}", x.date.year(), x.date.month(), e.world.render(&data, "pl", &format!("event.{}.title", x.key), &x.args)))).collect();
    events.sort_by(|a, b| b.0.total_cmp(&a.0));
    events.truncate(30);
    let mut line: Vec<String> = events.into_iter().map(|x| x.1).collect();
    line.sort();
    let p = &e.world.country(c).politics;
    json!({"seed": seed, "seconds": t.elapsed().as_secs(), "points": points, "after": after, "years": rows.iter().map(|r| r.iter().map(|(k, v)| (k.to_string(), json!((v * 1000.0).round() / 1000.0))).collect::<serde_json::Map<_, _>>()).collect::<Vec<_>>(), "events": line, "blocs": e.world.country(c).blocs, "governments": p.past.len(), "wars": e.world.wars.iter().filter(|w| w.attackers.contains(&c) || w.defenders.contains(&c)).count()})
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (file, id, months, seed) = (&a[0], &a[1], a[2].parse::<i32>().expect("months"), a[3].parse::<u64>().expect("seed"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let all: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("programmes")).expect("json");
    let text = all.as_array().and_then(|v| v.iter().find(|p| p["id"] == id.as_str())).map(ni_server::programme::text);
    println!("{}", run(data, seed, "POL", months, text));
}
