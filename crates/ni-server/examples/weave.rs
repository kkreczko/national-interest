use ni_core::prelude::*;
use std::{collections::BTreeMap, io::Write, sync::Arc};

const STOPS: [i32; 4] = [1, 6, 12, 24];
const SKIP: [&str; 22] = ["history", "explain", "ledger", "trace", "hist", "known", "face", "seed", "since", "until", "date", "measures", "laws", "past", "log", "intel", "seen", "wear", "va_year", "final_year", "quiet", "told"];
const WORLD_GOODS: [&str; 10] = ["crude_oil", "natural_gas", "cereals", "rice", "coal", "electricity", "semiconductors", "advanced_chips", "steel", "fertilizers"];

type Figures = BTreeMap<String, f64>;

struct Case { id: String, law: Option<String>, steps: Vec<(String, Value)>, treat: Vec<String>, watch: Vec<String>, maps: Value }

fn strings(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
fn cases(path: &str) -> Vec<Case> {
    let v: Value = serde_json::from_slice(&std::fs::read(path).expect("cases")).expect("cases");
    v.as_array().expect("a list").iter().map(|x| {
        let treat = strings(&x["treat"]);
        let watch = if x["watch"].is_array() { strings(&x["watch"]) } else { treat.clone() };
        let steps = x["do"].as_array().into_iter().flatten().map(|s| (s[0].as_str().unwrap_or_default().to_string(), s[1].clone())).collect();
        Case { id: x["id"].as_str().expect("id").into(), law: x["law"].as_str().map(String::from), steps, treat, watch, maps: x["maps"].clone() }
    }).collect()
}

fn walk(path: &str, v: &Value, d: &GameData, out: &mut Figures) {
    match v {
        Value::Number(n) => if let Some(x) = n.as_f64().filter(|x| x.is_finite()) { *out.entry(path.to_string()).or_default() += x; },
        Value::Bool(b) => *out.entry(path.to_string()).or_default() += f64::from(u8::from(*b)),
        Value::Object(m) => for (k, x) in m { if !SKIP.contains(&k.as_str()) { walk(&format!("{path}.{k}"), x, d, out); } },
        Value::Array(a) => {
            let flat = a.iter().all(|x| x.is_number());
            if flat && a.len() == d.goods.len() { for (g, x) in d.goods.iter().zip(a) { walk(&format!("{path}[{}]", g.id), x, d, out); } }
            else if flat && a.len() == d.policies.len() { for (g, x) in d.policies.iter().zip(a) { walk(&format!("{path}[{}]", g.id), x, d, out); } }
            else if flat && a.len() == d.industries.len() { for (g, x) in d.industries.iter().zip(a) { walk(&format!("{path}[{}]", g.id), x, d, out); } }
            else if flat && a.len() <= 24 { for (i, x) in a.iter().enumerate() { walk(&format!("{path}[{i}]"), x, d, out); } }
            else if path.ends_with(".groups") { for (i, x) in a.iter().enumerate().take(10) { walk(&format!("{path}[{}]", GroupKind::ALL[i].id()), x, d, out); } }
            else { *out.entry(format!("{path}.len")).or_default() += a.len() as f64; if a.iter().any(Value::is_object) { for x in a { walk(&format!("{path}[*]"), x, d, out); } } }
        }
        _ => {}
    }
}

fn read(e: &Engine, c: CountryId) -> Figures {
    let w = &e.world;
    let x = w.country(c);
    let mut out = ni_server::probe::figures(e, c);
    walk("state", &serde_json::to_value(x).expect("a state"), &e.data, &mut out);
    let all: Vec<CountryId> = w.country_ids().filter(|k| *k != c).collect();
    let mean = |f: &dyn Fn(CountryId) -> f64| all.iter().map(|k| f(*k)).sum::<f64>() / all.len().max(1) as f64;
    let more = [
        ("abroad.relations", mean(&|k| w.diplomacy.score(c, k))), ("abroad.trust_in_us", mean(&|k| w.diplomacy.trust(k, c))), ("abroad.threat_we_feel", mean(&|k| w.diplomacy.threat(c, k))), ("abroad.threat_we_pose", mean(&|k| w.diplomacy.threat(k, c))),
        ("abroad.treaties", w.diplomacy.treaties.iter().filter(|t| t.members.contains(&c)).count() as f64), ("abroad.isolation", w.orgs.isolated(c)), ("abroad.strength", x.military.strength()),
        ("abroad.wars", w.wars.iter().filter(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))).count() as f64),
        ("abroad.rebels", w.conflict.of(c).filter(|m| m.phase.armed()).map(|m| m.fighters).sum()), ("abroad.rebel_dead", w.conflict.of(c).map(|m| m.killed()).sum()),
        ("abroad.freight", w.trade.routes.iter().filter(|r| r.to == c || r.from == c).map(|r| r.cost).sum()), ("abroad.sent", w.trade.routes.iter().filter(|r| r.from == c).map(|r| r.value).sum()), ("abroad.brought", w.trade.routes.iter().filter(|r| r.to == c).map(|r| r.value).sum()),
        ("abroad.gang_power", w.gangs.iter().flat_map(|g| g.presence.iter().filter(|p| p.0 == c).map(move |p| p.1 * g.power)).sum()),
        ("world.emissions", w.climate.emissions), ("world.warming", w.climate.warming), ("world.output", w.countries.iter().map(|k| k.econ.m.gdp / k.econ.m.fx.max(1e-9)).sum()), ("world.dead_by_plague", w.plagues.list.iter().map(|p| p.dead).sum()), ("world.coin", w.crypto.iter().map(|k| k.price).sum()),
        ("people.opinion_of_state", { let v: Vec<f64> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.opinion_of(EntityRef::Country(c))).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 }),
        ("people.wealth", w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.wealth).sum()), ("people.arrested", w.people.iter().filter(|p| p.country == c && p.status == LifeStatus::Arrested).count() as f64),
        ("people.governments", x.politics.past.len() as f64), ("people.laws", x.politics.laws.len() as f64), ("people.measures", x.measures.len() as f64), ("people.leader", x.politics.government.leader.0 as f64),
    ];
    out.extend(more.into_iter().map(|(k, v)| (k.to_string(), v)));
    for g in WORLD_GOODS { if let Some(p) = e.data.find_good(g).and_then(|g| w.trade.world_price.get(g.i())) { out.insert(format!("world.price.{g}"), *p); } }
    out
}

fn fill(v: &Value, iso: &str, maps: &Value) -> Value {
    let mut t = v.to_string().replace("{iso}", iso);
    for (k, x) in maps[iso].as_object().into_iter().flatten() { t = t.replace(&format!("{{{k}}}"), x.as_str().unwrap_or_default()); }
    serde_json::from_str(&t).expect("params")
}

struct Seen { at: BTreeMap<(i32, String), Figures>, said: Vec<String>, events: BTreeMap<String, BTreeMap<String, u32>> }

fn play(data: &Arc<GameData>, seed: u64, case: &Case) -> Seen {
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    let mut said = vec![];
    for iso in &case.treat {
        let c = data.find_country(iso).expect("country");
        if let Some(t) = &case.law { said.push(match ni_server::programme::enact(&mut e, c, t) { Ok((p, l)) => format!("{iso}: {} | later {}", serde_json::to_string(&p).unwrap_or_default(), l.len()), Err(x) => format!("{iso}: NOT READ {x}") }); }
        for (a, p) in &case.steps {
            e.world.country_mut(c).politics.capital = e.world.country(c).politics.capital.max(100.0);
            let r = e.execute(Command::new(c, Source::Editor, a, fill(p, iso, &case.maps)));
            said.push(match r { Ok(o) => format!("{iso}: {a} done {} {}", o.key, o.data.to_string().chars().take(200).collect::<String>()), Err(x) => format!("{iso}: {a} REFUSED {x}") });
        }
    }
    let (mut at, mut events): (BTreeMap<_, _>, BTreeMap<String, BTreeMap<String, u32>>) = Default::default();
    let ids: Vec<(String, CountryId)> = case.watch.iter().map(|k| (k.clone(), data.find_country(k).expect("country"))).collect();
    let mut last = e.world.events.iter().map(|x| x.id).max().unwrap_or(0);
    for m in 1..=STOPS[STOPS.len() - 1] {
        e.step_month(&[]);
        for x in e.world.events.iter().filter(|x| x.id > last) { for (k, c) in &ids { if x.countries.contains(c) { *events.entry(k.clone()).or_default().entry(x.key.clone()).or_default() += 1; } } }
        last = e.world.events.iter().map(|x| x.id).max().unwrap_or(last);
        if STOPS.contains(&m) { for (k, c) in &ids { at.insert((m, k.clone()), read(&e, *c)); } }
    }
    Seen { at, said, events }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (path, folder) = (a.first().expect("weave <cases.json> <folder> [seeds] [cases]"), a.get(1).expect("a folder"));
    let seeds: Vec<u64> = a.get(2).map_or(vec![1, 2], |x| x.split(',').filter_map(|s| s.parse().ok()).collect());
    let only: Option<Vec<&str>> = a.get(3).map(|x| x.split(',').collect());
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    std::fs::create_dir_all(folder).expect("folder");
    let began = std::time::Instant::now();
    for case in cases(path) {
        if only.as_ref().is_some_and(|o| !o.contains(&case.id.as_str())) { continue; }
        let file = std::path::Path::new(folder).join(format!("{}.jsonl", case.id));
        if file.exists() { continue; }
        let got: Vec<(u64, Seen)> = std::thread::scope(|s| seeds.iter().map(|seed| { let (d, k) = (&data, &case); s.spawn(move || (*seed, play(d, *seed, k))) }).collect::<Vec<_>>().into_iter().map(|t| t.join().expect("a run")).collect());
        let part = file.with_extension("part");
        let mut out = std::io::BufWriter::new(std::fs::File::create(&part).expect("file"));
        for (seed, s) in &got {
            writeln!(out, "{}", json!({"seed": seed, "said": s.said, "events": s.events})).expect("write");
            for ((m, k), f) in &s.at { writeln!(out, "{}", json!({"seed": seed, "month": m, "state": k, "figures": f})).expect("write"); }
        }
        out.flush().expect("write");
        drop(out);
        std::fs::rename(&part, &file).expect("rename");
        println!("{:.0} s: {} {}", began.elapsed().as_secs_f64(), case.id, got.first().map(|x| x.1.said.join(" ; ").chars().take(500).collect::<String>()).unwrap_or_default());
    }
}
