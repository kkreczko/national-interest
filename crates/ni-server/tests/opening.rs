use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, sync::Arc};

const STATES: [&str; 3] = ["POL", "UKR", "SWE"];

const LATER: [(&str, &[&str]); 8] = [
    ("an order, a call, a letter or a report comes from a month that has been played", &["ai.options ", "record.game ", "cabinet.inbox ", "cabinet.matters ", "cabinet.overview ", "cabinet.report ", "nations.ai .log[]", "nations.offers ", "world.country .ai.log[]", "world.country .ai.recent[]", "press.issue ", "world.events ", "climate.region .disasters[]", "climate.region .past[]", "people.person .memories[]", "people.findings ", "people.purse .probes[]", "nations.treaties ", "guide.turn .waits[]", "guide.tasks .done", "guide.tasks .tasks[].done"]),
    ("something that happened in the month: a fight, a strike, a disaster, a split, a case, a contract, a law passed, a bill tabled, a pledge kept, a draft resolution tabled, a story that began, a peacekeeper killed, talks on a treaty that two other states opened, a newspaper looking into a person, sanctions named as the cause of what somebody thinks, a person who no longer wants a post, the first sign of a plot, of unrest or of an attack, a mortgage nobody pays since work was lost", &["nations.warnings .list[].level", "economy.finance .banks.bad_loans", "economy.finance .banks.bad_share", "economy.housing .caution", "economy.housing .mortgages.default_rate", "economy.housing .mortgages.losses_year", "economy.housing .regions[].default_rate", "nations.orgs .missions[].dead", "climate.disasters ", "people.narratives ", "people.operations []", "people.defence ", "people.media [].inquiries[]", "people.person .reasons[].cause", "politics.candidates .list[].problem", "politics.laws ", "office.laws ", "politics.rollouts ", "politics.bills ", "politics.parliament .bills[]", "politics.government .pledges[].kept", "politics.mandate .voters[].kept", "conflict.country ", "conflict.world ", "economy.overview .war.lost_usd", "economy.trade .contracts[]", "military.air .air_defense.stopped", "military.air .total.", "military.air .wings[].lost", "military.battles ", "military.forces ", "military.fronts ", "military.navy ", "military.occupation ", "military.overview .detail.dead", "military.overview .detail.wounded", "military.strikes .defense.", "military.strikes .theirs[]", "military.strikes .wrecks[]", "nations.deals .world[]", "nations.orgs .atom[].reported", "nations.orgs .cases[].suspects[]", "nations.orgs .drafts[]", "nations.orgs .programmes[]", "people.services .pressure.", "politics.parliament .parties[].origin.from[]", "politics.parties [].origin.from[]", "politics.parliament .parties[].former[]", "politics.parties [].former[]", "politics.pressure .value", "society.overview .strikes", "world.country .society.strikes"]),
    ("money that has moved since the start of the game, and none has yet", &["economy.budget .debt_window.", "economy.finance .balances.", "economy.budget .restraint.cut_gdp", "economy.budget .restraint.held", "economy.finance .central_bank.printed", "economy.monetary .balance_sheet.printed", "economy.finance .currency.foreign_assets_usd", "market.exchange .margin", "market.exchange .year_count.", "people.purse .flow[]"]),
    ("a change counted from the start of the game", &["economy.budget .procedure.gap", "guide.briefing .problems[].changes[]", "guide.goals .goals[].time", "economy.energy .electricity.price_change", "economy.energy .electricity.sources[].cost_change", "economy.energy .gas.price_change", "economy.energy .oil.price_change", "economy.finance .currency.change", "economy.good_flow .inputs[].price_change", "economy.good_flow .makers[].cost_change", "economy.good_flow .price_change", "economy.good_flow .price_real", "economy.good_flow .users[].goods[].price_change", "economy.good_flow .usual", "economy.good_flow 1 .inputs[].price_change", "economy.good_flow 1 .makers[].cost_change", "economy.good_flow 1 .price_change", "economy.good_flow 1 .price_real", "economy.good_flow 1 .users[].goods[].price_change", "economy.good_flow 1 .usual", "economy.goods .goods[].next[].push", "economy.goods .goods[].price_change", "economy.goods .goods[].price_real", "economy.goods .usual", "economy.chain .links[].push", "economy.chain .nodes[].price_change", "economy.chain .usual", "economy.industries .industries[].cost_change", "economy.industries .industries[].output_change", "economy.industry .cost_change", "economy.industry .output_change", "economy.industry .inputs[].price_change", "economy.industry .outputs[].price_change", "economy.industry 1 .cost_change", "economy.industry 1 .output_change", "economy.industry 1 .inputs[].price_change", "economy.industry 1 .outputs[].price_change", "economy.market .goods[].price_change", "economy.market .goods[].price_real", "economy.monetary .currency.change", "market.exchange .from_peak", "market.exchange .peaked", "politics.candidates .holder.months", "people.person .basis.posts[]", "society.population .towns.why.homes", "society.population .towns.why.jobs", "society.population .towns.why.wage", "politics.parliament .parties[].split_risk", "politics.parties [].split_risk", "society.faith .solidarity"]),
    ("a series with its first point at the end of a month", &["economy.housing .history.", "economy.monetary .history.", "market.exchange .history[]", "market.exchange .up[]", "market.exchange .down[]", "market.exchange .weeks[]", "market.world .history[]", "politics.parliament .parties[].trend[]", "politics.parties [].trend[]"]),
    ("people driven from home inside their country, and who left or came back, are counted from the start of the game", &["society.refuge .displaced", "society.refuge .left_year", "society.refuge .back_year", "society.refuge .strain", "society.refuge .danger", "society.refuge .abroad", "society.refuge .ours[]"]),
    ("told as known after the first month", &["economy.crypto .coins[].month_change", "economy.crypto .coins[].year_change", "economy.overview .vacancies", "market.company .volume", "market.company .month", "market.company .year", "market.exchange .month", "market.exchange .year", "market.exchange .sectors[].month", "market.exchange .top[].month", "market.exchange .top[].year", "market.exchange .top[].volume", "market.exchange .turnover", "market.screen .firms[].volume", "market.screen .firms[].month", "market.screen .firms[].year", "market.world .exchanges[].month", "market.world .exchanges[].year"]),
    ("filled by the work on prisons, hospitals and the bodies of the state", &["society.prisons ", "society.hospitals ", "society.health .body", "state.bodies "]),
];
const TOLD: usize = 6;

fn waits(field: &str) -> Option<usize> { LATER.iter().position(|(_, list)| list.iter().any(|p| field.starts_with(p))) }

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }

fn sources(dir: &Path, out: &mut String) {
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let p = f.path();
        if p.is_dir() { sources(&p, out); } else if p.extension().is_some_and(|x| x == "gd") { out.push_str(&std::fs::read_to_string(&p).unwrap()); }
    }
}

fn at<'a>(v: &'a Value, path: &str) -> Vec<&'a Value> {
    path.split('.').filter(|k| !k.is_empty()).fold(vec![v], |now, k| {
        let list = k.ends_with("[]");
        now.into_iter().filter_map(|x| x.get(k.trim_end_matches("[]"))).flat_map(|x| if list { x.as_array().into_iter().flatten().collect() } else { vec![x] }).collect()
    })
}

fn queries() -> BTreeSet<String> {
    let mut all = String::new();
    sources(&root().join("client/ui"), &mut all);
    all.split("get_data(\"").skip(1).filter_map(|x| x.split('"').next()).filter(|x| x.contains('.')).map(String::from).collect()
}

fn flat(v: &Value, path: &str, out: &mut BTreeMap<String, bool>) {
    let mut mark = |p: String, x: bool| { let e = out.entry(p).or_default(); *e |= x; };
    match v {
        Value::Object(m) => { for (k, x) in m { flat(x, &format!("{path}.{}", if k.parse::<f64>().is_ok() { "#" } else { k }), out); } }
        Value::Array(a) => { mark(format!("{path}[]"), !a.is_empty()); for x in a { flat(x, &format!("{path}[]"), out); } }
        Value::Null => mark(path.into(), false),
        Value::Bool(_) => mark(path.into(), true),
        Value::Number(n) => mark(path.into(), n.as_f64() != Some(0.0)),
        Value::String(s) => mark(path.into(), !s.is_empty()),
    }
}

type Look = BTreeMap<String, (Value, BTreeMap<String, bool>)>;

fn look(s: &Arc<Shared>, me: CountryId) -> Look {
    let own = |m: &str, p: Value| handle(s, 0, m, &p).unwrap_or(Value::Null);
    let firm = own("economy.firms", json!({"country": me, "limit": 1}))["firms"][0]["id"].clone();
    let firm = match firm.as_str() { Some(x) => x.to_string(), None => format!("firm:{firm}") };
    let region = s.with(|g| Ok(g.engine.world.country(me).regions[0].id)).unwrap();
    let person = s.with(|g| Ok(g.engine.world.country(me).politics.leader())).unwrap();
    let mut out = Look::new();
    for m in queries() {
        let asks: Vec<Value> = match m.as_str() {
            "economy.good_flow" => ["steel", "crude_oil"].map(|x| json!({"good": x})).into(),
            "economy.chain" => vec![json!({"good": "crude_oil"})],
            "economy.industry" => ["steelmaking", "power_coal"].map(|x| json!({"industry": x})).into(),
            "economy.firm" | "market.company" => vec![json!({"firm": firm})],
            "world.region" | "nations.land" => vec![json!({"region": region})],
            "climate.region" => vec![json!({"region": format!("region:{}", region.i())})],
            "politics.candidates" => vec![json!({"office": "finance"})],
            "people.person" => vec![json!({"person": format!("person:{}", person.i())})],
            "people.network" => vec![json!({"entity": format!("person:{}", person.i()), "depth": 2, "limit": 34})],
            _ => vec![json!({})],
        };
        for (i, mut p) in asks.into_iter().enumerate() {
            p["country"] = json!(me);
            let Ok(v) = handle(s, 0, &m, &p) else { continue };
            let mut seen = BTreeMap::from([(String::new(), !v.is_null())]);
            flat(&v, "", &mut seen);
            out.insert(if i == 0 { m.clone() } else { format!("{m} {i}") }, (v, seen));
        }
    }
    out
}

fn blanks() -> BTreeMap<String, Vec<&'static str>> {
    let data = Arc::new(GameData::load(&root().join("data")).unwrap());
    let dir = std::env::temp_dir().join(format!("ni-opening-{}", std::process::id()));
    let mut out: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for iso in STATES {
        let s = Shared::new(data.clone(), dir.join("saves"), dir.join("config"));
        s.new_game(&json!({"mode": "play", "country": iso, "lang": "en", "turn_months": 1, "seed": 7, "name": "opening"})).unwrap();
        let me = data.find_country(iso).unwrap();
        let before = look(&s, me);
        s.with_idle(|g| { g.engine.step_month(&[me]); Ok(()) }).unwrap();
        for (m, (_, after)) in look(&s, me) {
            let Some((then, was)) = before.get(&m) else { out.entry(format!("{m} (no answer)")).or_default().push(iso); continue };
            let bare = |p: &str| after.contains_key(p) && !was.get(p).copied().unwrap_or(false);
            for (p, _) in after.iter().filter(|(p, x)| **x && bare(p)) {
                let above = after.keys().any(|q| q != p && (q.is_empty() || q.ends_with("[]") && p.starts_with(q.as_str())) && bare(q));
                if waits(&format!("{m} {p}")) == Some(TOLD) && at(then, p).iter().any(|x| !x.is_null()) { out.entry(format!("a nought in place of an open answer: {m} {p}")).or_default().push(iso); }
                if !above { out.entry(format!("{m} {p}")).or_default().push(iso); }
            }
        }
    }
    std::fs::remove_dir_all(&dir).ok();
    out
}

#[test]
fn a_game_opens_with_its_figures_known() {
    let all = blanks();
    for (n, (why, _)) in LATER.iter().enumerate() {
        println!("{why}:");
        for (k, v) in all.iter().filter(|(k, _)| waits(k) == Some(n)) { println!("  {k}: {}", v.join(" ")); }
    }
    let bad: Vec<String> = all.iter().filter(|(k, _)| waits(k).is_none()).map(|(k, v)| format!("{k}: {}", v.join(" "))).collect();
    assert!(bad.is_empty(), "{} fields are blank before the first turn and known after it:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_opening_figures_are_not_a_month_of_the_game() {
    let data = Arc::new(GameData::load(&root().join("data")).unwrap());
    let (mut plain, mut shown) = (ni_server::new_engine(data.clone(), 7, "en"), ni_server::new_engine(data, 7, "en"));
    let before = shown.fingerprint();
    let t = std::time::Instant::now();
    shown.open();
    println!("the opening figures took {} ms", t.elapsed().as_millis());
    assert!(shown.world.opening.is_some());
    assert_eq!(before, shown.fingerprint(), "looking at the opening figures changed the game");
    for m in 1..=2 {
        plain.step_month(&[]);
        shown.step_month(&[]);
        assert!(shown.world.opening.is_none(), "the opening figures outlived the first month");
        assert_eq!(plain.fingerprint(), shown.fingerprint(), "month {m} differs");
    }
}
