use ni_core::prelude::*;
use std::sync::Arc;

type Row = Vec<(&'static str, f64)>;
fn look(e: &Engine, c: CountryId) -> Row {
    let x = e.world.country(c);
    let m = &x.econ.m;
    let g = m.gdp.max(1e-9);
    let rel = |k: &str| e.data.find_country(k).map_or(0.0, |t| e.world.diplomacy.score(c, t));
    vec![("pkb_realny", m.gdp_real), ("ceny", m.cpi), ("bezrobocie", m.unemployment * 100.0), ("płaca_realna", m.wage / m.cpi.max(1e-9)), ("dług_do_pkb", m.debt / g * 100.0), ("saldo_do_pkb", (m.revenue - m.spending) / g * 100.0),
        ("dochody_do_pkb", m.revenue / g * 100.0), ("eksport_do_pkb", m.exports / g * 100.0), ("kurs", m.fx), ("nierówności", m.gini * 100.0), ("szara_strefa", m.shadow_share * 100.0),
        ("ludność", x.population()), ("zdrowie", x.society.health * 100.0), ("edukacja", x.society.education * 100.0), ("przestępczość", x.society.crime * 100.0), ("nastroje", x.society.mood * 100.0),
        ("poparcie", x.politics.approval * 100.0), ("stabilność", x.politics.stability * 100.0), ("legitymacja", x.politics.legitimacy * 100.0), ("niepokoje", x.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / x.population().max(1e-9) * 100.0),
        ("Niemcy", rel("DEU")), ("USA", rel("USA")), ("Rosja", rel("RUS")), ("Ukraina", rel("UKR"))]
}
fn start(data: &Arc<GameData>, seed: u64, iso: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    let c = data.find_country(iso).expect("państwo");
    for _ in 0..3 { e.step_month(&[]); }
    (e, c)
}
fn enact(e: &mut Engine, c: CountryId, text: &str) -> (Vec<Value>, Vec<Value>) {
    let plan = e.query(Viewer { country: Some(c), omniscient: true }, "politics.plan", &json!({"text": text})).expect("plan");
    let (mut out, mut later) = (vec![], vec![]);
    for p in plan["points"].as_array().cloned().unwrap_or_default() {
        let mut done: Vec<String> = vec![];
        if p["laws"].as_array().is_some_and(|l| !l.is_empty()) {
            let r = e.execute(Command::new(c, Source::Editor, "politics.decree", json!({"title": p["title"], "ops": p["laws"]})));
            done.push(match r { Ok(_) => format!("ustawa: {}", p["changes"].as_array().map_or(String::new(), |a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("; "))), Err(x) => format!("USTAWA ODRZUCONA: {x}") });
        }
        for a in p["actions"].as_array().cloned().unwrap_or_default() {
            if a["when"] == "refused" { later.push(a); continue; }
            let id = a["action"].as_str().unwrap_or_default().to_string();
            let r = e.execute(Command::new(c, Source::Editor, &id, a["params"].clone()));
            done.push(match r { Ok(o) => format!("{id} {}: {}", a["params"], o.key), Err(x) => format!("{id} {} BŁĄD: {x}", a["params"]) });
        }
        out.push(json!({"text": p["text"], "done": done, "lost": p["unsupported"], "problem": p["problem"]}));
    }
    (out, later)
}
fn run(data: Arc<GameData>, seed: u64, iso: &str, months: i32, text: Option<String>) -> Value {
    let (mut e, c) = start(&data, seed, iso);
    let t = std::time::Instant::now();
    let (points, later) = text.map_or((vec![], vec![]), |x| enact(&mut e, c, &x));
    let begin = e.world.date;
    let mut rows = vec![look(&e, c)];
    let mut after = vec![];
    for i in 1..=months {
        e.step_month(&[]);
        if i == 7 && !later.is_empty() && e.world.diplomacy.returned.iter().all(|r| r.2 != c) { for a in &later { let r = e.execute(Command::new(c, Source::Editor, a["action"].as_str().unwrap_or_default(), a["params"].clone())); after.push(format!("{} {}: {}", a["action"], a["params"], r.map_or_else(|x| x, |o| o.key))); } }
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
    let (file, id, months, seed) = (&a[0], &a[1], a[2].parse::<i32>().expect("miesiące"), a[3].parse::<u64>().expect("ziarno"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("dane"));
    let all: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("programy")).expect("json");
    let text = all.as_array().and_then(|v| v.iter().find(|p| p["id"] == id.as_str())).map(|p| p["points"].as_array().map_or(String::new(), |v| v.iter().enumerate().map(|(i, x)| format!("{}. {}", i + 1, x["text"].as_str().unwrap_or_default())).collect::<Vec<_>>().join("\n")));
    println!("{}", run(data, seed, "POL", months, text));
}
