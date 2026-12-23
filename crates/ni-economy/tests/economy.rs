use ni_core::prelude::*;
use ni_economy::{act, expo, stat::Stat, view, week, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { let mut e = Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap(); e.paranoid = true; e }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn enact(e: &mut Engine, who: &str, op: LawOp) -> CauseId {
    let d = data();
    let c = id(who);
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &d, c, std::slice::from_ref(&op), cause);
    let date = e.world.date;
    e.world.country_mut(c).politics.laws.push(Law { title: "próba".into(), ops: vec![op], date, cause, previous: vec![], decree: true, repealed: false });
    cause
}
fn run(e: &mut Engine, who: &str, action: &str, p: Value) -> Result<Outcome, String> { e.world.country_mut(id(who)).politics.capital = 100.0; e.execute(Command::new(id(who), Source::Player, action, p)) }

#[test]
fn quiet_year_stays_near_data_and_books_balance() {
    let mut e = engine();
    let base: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.gdp_real).collect();
    let st = Stat::new(&data());
    for _ in 0..48 {
        e.step_week();
        for c in &e.world.countries { week::check_goods(&st, c).unwrap(); c.econ.ledger.check().unwrap(); }
    }
    let d = data();
    let (mut far, mut full) = (vec![], 0);
    for c in e.world.countries.iter().filter(|c| c.full()) {
        full += 1;
        let (f, m) = (&d.countries[c.id.i()], &c.econ.m);
        let v = [m.gdp_real / base[c.id.i()] - 1.0, m.inflation - f.ind("inflation"), m.unemployment - f.ind("unemployment"), m.exports / m.gdp - f.ind("exports_gdp")];
        if v[0].abs() > 0.08 || v[1].abs() > 0.06 || v[2].abs() > 0.04 { far.push(format!("{} {v:.3?}", c.iso3)); }
    }
    println!("poza zakresem {}/{full}: {far:#?}", far.len());
    assert!(far.len() * 5 <= full, "{far:#?}");
}

#[test]
fn same_seed_gives_same_world() {
    let (mut a, mut b) = (engine(), engine());
    months(&mut a, 3);
    months(&mut b, 3);
    assert_eq!(a.fingerprint(), b.fingerprint());
}

#[test]
fn gas_cut_hurts_dependents() {
    let (mut a, mut b) = (engine(), engine());
    let inside = [id("DEU"), id("POL")];
    let loc = b.world.region_loc.clone();
    let regions = b.world.network.regions;
    let mut cut = 0;
    for x in b.world.network.edges.iter_mut().filter(|x| x.mode == Mode::PipelineGas && x.a < regions && x.b < regions) {
        let ends = [loc[x.a as usize].0, loc[x.b as usize].0].map(|c| inside.contains(&c));
        if ends[0] != ends[1] { x.closed = true; cut += 1; }
    }
    assert!(cut > 0);
    months(&mut a, 6);
    months(&mut b, 6);
    let g = data().good("natural_gas").i();
    let look = |e: &Engine, k: &str| { let c = e.world.country(id(k)); (c.econ.price[g], c.econ.x.fill[g], c.econ.m.gdp_real) };
    let (x, y) = (look(&a, "DEU"), look(&b, "DEU"));
    println!("Niemcy cena, dostępność, PKB: {x:?} -> {y:?}");
    assert!(y.0 > x.0 * 1.15 && y.2 < x.2);
}

#[test]
fn dear_carbon_and_taxes_reach_firms_with_the_right_cause() {
    let mut e = engine();
    months(&mut e, 2);
    let cause = enact(&mut e, "POL", LawOp::SetPolicy { policy: "corporate_tax".into(), value: 0.6 });
    e.world.impacts.clear();
    months(&mut e, 2);
    let hit = e.world.impacts.iter().filter(|x| x.cause == cause && matches!(x.target, EntityRef::Firm(f) if f.country() == id("POL")) && x.magnitude < 0.0).count();
    println!("firmy uderzone podatkiem: {hit}");
    assert!(hit >= 5);
}

#[test]
fn exposure_points_at_the_right_people() {
    let e = engine();
    let ask = |op: LawOp| e.ctx().exposure(&e.world, id("POL"), &[op]);
    let audit = ask(LawOp::SetPolicy { policy: "audit_large".into(), value: 1.0 });
    assert!(audit.iter().filter(|x| matches!(x.target, EntityRef::Firm(_)) && x.magnitude < 0.0).count() > 3);
    let mines = ask(LawOp::SetPolicy { policy: "carbon_tax".into(), value: 0.25 });
    let coal = data().find_industry("coal_mining").unwrap();
    println!("{:?}", mines.iter().take(8).map(|x| (x.target, x.magnitude, &x.key)).collect::<Vec<_>>());
    assert!(mines.iter().any(|x| matches!(x.target, EntityRef::Industry(_, i) if i == coal) && x.magnitude < 0.0) || mines.iter().any(|x| matches!(x.target, EntityRef::Firm(f) if e.world.firm(f).industry == coal) && x.magnitude < 0.0));
    let ban = ask(LawOp::Embargo { country: "DEU".into(), good: None, on: true });
    assert!(!ban.is_empty());
    for x in audit.iter().chain(&mines).chain(&ban) { assert!(x.magnitude.is_finite() && x.magnitude.abs() <= 1.0 && data().has_text(&x.key), "{} {}", x.key, x.magnitude); }
}

#[test]
fn reasons_follow_the_sign() {
    let e = engine();
    let now = e.world.country(id("POL")).policies[data().policy("vat").i()];
    let ask = |v: f64| e.ctx().exposure(&e.world, id("POL"), &[LawOp::SetPolicy { policy: "vat".into(), value: v }]);
    let (cut, rise) = (ask(now - 0.11), ask(now + 0.05));
    assert!(cut.iter().any(|x| x.key == "why.cheaper_shopping" && x.magnitude > 0.0) && cut.iter().all(|x| x.key != "why.dearer_shopping"));
    assert!(rise.iter().any(|x| x.key == "why.dearer_shopping" && x.magnitude < 0.0) && rise.iter().all(|x| x.key != "why.cheaper_shopping"));
    for lang in ["pl", "en"] {
        let texts: std::collections::BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(format!("{}/../../data/i18n/{lang}/economy.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        for (a, b) in expo::SIDES { assert!(texts.contains_key(a) && texts.contains_key(b) && texts[a] != texts[b], "{lang} {a} {b}"); }
    }
}

#[test]
fn accounts_stay_sane_for_five_years() {
    let mut e = engine();
    for _ in 0..60 {
        e.step_month(&[]);
        for c in &e.world.countries {
            let y = c.econ.m.gdp;
            assert!(y.is_finite() && y > 0.0, "{} PKB {y}", c.iso3);
            for r in &c.regions { for (k, g) in r.groups.iter().enumerate() { let v = c.econ.ledger.balance(g.acc); assert!(v.is_finite() && v >= -1e-3 && v < 20.0 * y, "{} grupa {k}: {v} przy PKB {y}", c.iso3); } }
        }
    }
}

#[test]
fn player_builds_and_cancels() {
    let mut e = engine();
    let r = e.world.country(id("POL")).regions[0].id;
    let name = data().regions[r.i()].id.clone();
    run(&mut e, "POL", "economy.project", json!({"kind": "housing", "region": name, "size": 2.0})).unwrap();
    run(&mut e, "POL", "economy.project", json!({"kind": "hospital", "region": name, "size": 300.0})).unwrap();
    assert!(run(&mut e, "POL", "economy.project", json!({"kind": "nonsens", "region": name})).is_err());
    let hospital = e.world.network.projects.len() - 1;
    run(&mut e, "POL", "economy.cancel_project", json!({"project": hospital})).unwrap();
    let mut n = 0;
    while !e.world.network.projects[hospital - 1].done && n < 60 { months(&mut e, 1); n += 1; }
    println!("osiedle po {n} miesiącach, wydane {:.0}", e.world.network.projects[hospital - 1].spent);
    assert!(n < 60 && e.world.network.projects[hospital - 1].spent > 0.0);
    assert!(e.world.events.iter().any(|x| x.key == "project_done"));
}

#[test]
fn panels_answer_for_player_and_spectator() {
    let mut e = engine();
    months(&mut e, 1);
    let firm = e.world.country(id("DEU")).firms[0].id;
    let region = data().regions[e.world.country(id("DEU")).regions[0].id.i()].id.clone();
    let asks = [("overview", json!({})), ("budget", json!({})), ("market", json!({})), ("good", json!({"good": "steel"})), ("industries", json!({})), ("industry", json!({"industry": "steelmaking"})), ("firms", json!({})), ("firm", json!({"firm": EntityRef::Firm(firm)})), ("trade", json!({})), ("finance", json!({})), ("monetary", json!({})), ("shadow", json!({})), ("crypto", json!({})), ("projects", json!({})), ("project_kinds", json!({"region": region})), ("energy", json!({})), ("regions", json!({})), ("network", json!({}))];
    for (name, p) in asks {
        for v in [Viewer { country: Some(id("DEU")), omniscient: false }, Viewer { country: None, omniscient: true }] {
            let mut p = p.clone();
            p["country"] = json!("DEU");
            let out = e.query(v, &format!("economy.{name}"), &p).unwrap_or_else(|x| panic!("{name}: {x}"));
            let text = out.to_string();
            assert!(text.len() > 10, "{name}");
            assert!(!text.contains("null,null,null"), "{name}: {}", &text[..text.len().min(300)]);
        }
    }
}

#[test]
fn every_used_text_exists() {
    let d = data();
    let mut keys = view::used_texts(&d);
    for a in act::defs() { keys.push(format!("action.{}", a.id)); keys.push(format!("action.{}.desc", a.id)); }
    let sources = ["act", "bank", "money", "effects", "expo", "firms", "month", "shadow", "state", "view", "week"].map(|f| std::fs::read_to_string(format!("{}/src/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap());
    for s in &sources {
        for part in s.split('"').skip(1).step_by(2) {
            if ["cause.", "why.", "warn.", "blocked.", "result.", "budget.", "use.", "owner."].iter().any(|p| part.starts_with(p)) && !part.contains('{') && part.len() > part.find('.').unwrap() + 1 { keys.push(part.to_string()); }
        }
        for part in s.split("Event::new(\"").skip(1) { let k = part.split('"').next().unwrap(); keys.push(format!("event.{k}.title")); keys.push(format!("event.{k}.body")); }
    }
    let mut e = engine();
    months(&mut e, 2);
    for c in &e.world.countries {
        for x in e.candidates(c.id) { if x.action.starts_with("economy.") { keys.push(x.key); } }
        for i in c.econ.x.budget.revenue.iter().chain(&c.econ.x.budget.spending) { keys.push(format!("budget.{}", i.key)); }
        for k in ["gdp", "inflation", "unemployment", "debt", "fx"] { for p in c.explain.sum(k, 12) { keys.push(p.key.clone()); } }
    }
    keys.sort();
    keys.dedup();
    let missing: Vec<&String> = keys.iter().filter(|k| !d.has_text(k)).collect();
    assert!(missing.is_empty(), "{} z {}: {missing:?}", missing.len(), keys.len());
}

fn set(e: &mut Engine, who: &str, f: impl Fn(&mut Country)) { f(e.world.country_mut(id(who))); }
fn regime(e: &Engine, who: &str) -> FxRegime { e.world.country(id(who)).econ.x.cur.regime }
fn overvalue(e: &mut Engine, who: &str, imports: f64) {
    set(e, who, |c| {
        c.econ.x.cur.gap = 0.2;
        let goal = c.econ.m.imports / c.econ.m.fx / 12.0 * imports;
        let k = goal / c.econ.m.reserves.max(1e-9);
        c.econ.m.reserves = goal;
        c.econ.x.cur.assets.iter_mut().for_each(|v| *v *= k);
    });
}

#[test]
fn peg_breaks_without_reserves_and_holds_with_them() {
    let (mut thin, mut rich) = (engine(), engine());
    overvalue(&mut thin, "JOR", 1.5);
    overvalue(&mut rich, "JOR", 30.0);
    let fx = thin.world.country(id("JOR")).econ.m.fx;
    months(&mut thin, 8);
    months(&mut rich, 8);
    let after = |e: &Engine| e.world.country(id("JOR")).econ.m.fx / fx;
    println!("kurs dinara: bez rezerw {:.3}, z rezerwami {:.3}", after(&thin), after(&rich));
    assert!(regime(&thin, "JOR") == FxRegime::Float && after(&thin) > 1.07);
    assert!(regime(&rich, "JOR") == FxRegime::Peg && (after(&rich) - 1.0).abs() < 0.02);
    assert!(thin.world.events.iter().any(|x| x.key == "peg_broken" && x.countries.contains(&id("JOR"))));
}

#[test]
fn weaker_currency_lifts_exports_and_import_prices() {
    let (mut a, mut b) = (engine(), engine());
    set(&mut b, "POL", |c| { c.econ.x.ext_value *= 1.25; c.econ.m.fx *= 1.25; });
    months(&mut a, 9);
    months(&mut b, 9);
    let look = |e: &Engine| { let c = e.world.country(id("POL")); let x = &c.econ.x; let st = Stat::new(&data()); let q: f64 = (0..st.ng).map(|g| c.econ.exports[g] * x.price0[g]).sum(); (q, x.landed[data().good("crude_oil").i()], c.econ.m.cpi) };
    let (x, y) = (look(&a), look(&b));
    println!("eksport, ropa, ceny: {x:?} -> {y:?}");
    assert!(y.0 > x.0 * 1.01 && y.1 > x.1 * 1.03 && y.2 > x.2);
}

#[test]
fn pressure_on_the_governor_weakens_the_currency() {
    let (mut a, mut b) = (engine(), engine());
    for _ in 0..3 { run(&mut b, "GBR", "economy.pressure_bank", json!({"direction": "lower", "public": true})).unwrap(); months(&mut b, 2); months(&mut a, 2); }
    months(&mut a, 3);
    months(&mut b, 3);
    let look = |e: &Engine| { let c = e.world.country(id("GBR")); (c.econ.m.fx, c.econ.m.policy_rate, c.econ.x.cur.credibility) };
    let (x, y) = (look(&a), look(&b));
    println!("kurs, stopa, wiarygodność: {x:?} -> {y:?}");
    assert!(y.0 > x.0 * 1.01 && y.1 < x.1 && y.2 < x.2);
}

#[test]
fn shared_currency_ties_hands_and_leaving_hurts() {
    let mut e = engine();
    set(&mut e, "ITA", |c| { let p = data().policy("cb_independence"); c.policies[p.i()] = 0.1; });
    for (a, p) in [("set_rate", json!({"rate": 0.01})), ("intervene", json!({"side": "buy", "amount": 0.1})), ("redenominate", json!({"zeros": 1}))] { assert!(run(&mut e, "ITA", &format!("economy.{a}"), p).is_err(), "{a}"); }
    assert!(run(&mut e, "POL", "economy.set_rate", json!({"rate": 0.01})).is_err());
    let debt = e.world.country(id("ITA")).econ.x.bonds.foreign;
    run(&mut e, "ITA", "economy.currency_regime", json!({"regime": "float"})).unwrap();
    let panic = e.world.country(id("ITA")).econ.x.panic;
    months(&mut e, 14);
    let (it, de) = (e.world.country(id("ITA")), e.world.country(id("DEU")));
    println!("Włochy {} {:.3}, Niemcy {} {:.3}, dług zagraniczny {:.0} -> {:.0}, panika {panic:.2}", it.currency.code, it.econ.m.fx, de.currency.code, de.econ.m.fx, debt, it.econ.x.bonds.foreign);
    assert!(it.econ.x.cur.regime == FxRegime::Float && it.currency.code != "EUR" && de.currency.code == "EUR");
    assert!(it.econ.m.fx > de.econ.m.fx * 1.08 && panic > 0.1);
    assert!(run(&mut e, "ITA", "economy.intervene", json!({"side": "buy", "amount": 0.2, "months": 2})).is_ok());
}

#[test]
fn every_monetary_tool_keeps_the_books() {
    let mut e = engine();
    set(&mut e, "TUR", |c| { let p = data().policy("cb_independence"); c.policies[p.i()] = 0.2; });
    set(&mut e, "EGY", |c| c.econ.x.panic = 0.6);
    let list = [("TUR", "set_rate", json!({"rate": 0.1})), ("TUR", "intervene", json!({"side": "sell", "amount": 0.1, "months": 2, "quiet": true})), ("POL", "bond_program", json!({"side": "buy", "amount": 0.04, "months": 6})), ("GBR", "rate_promise", json!({"direction": "lower", "months": 6})), ("POL", "reserve_mix", json!({"asset": "gold", "share": 0.5})), ("CAN", "swap_line", json!({"country": "USA", "amount": 0.002})), ("EGY", "imf_loan", json!({"amount": 0.05})), ("EGY", "deposit_freeze", json!({"months": 3})), ("CZE", "currency_regime", json!({"regime": "managed", "band": 0.05})), ("BGD", "currency_regime", json!({"regime": "peg", "anchor": "USD"}))];
    for (who, a, p) in list { run(&mut e, who, &format!("economy.{a}"), p).unwrap_or_else(|x| panic!("{who} {a}: {x}")); }
    for (p, v) in [("reserve_requirement", 0.2), ("export_conversion", 1.0), ("digital_currency", 1.0)] { enact(&mut e, "EGY", LawOp::SetPolicy { policy: p.into(), value: v }); }
    let gold = e.world.country(id("POL")).econ.x.cur.assets[3] / e.world.country(id("POL")).econ.m.reserves;
    assert!((gold - 0.5).abs() < 1e-6);
    months(&mut e, 14);
    for c in &e.world.countries { c.econ.ledger.check().unwrap(); let a: f64 = c.econ.x.cur.assets.iter().sum(); assert!((a - c.econ.m.reserves).abs() < 1e-6 * (1.0 + a) && c.econ.m.reserves >= -1e-6, "{} {a} {}", c.iso3, c.econ.m.reserves); }
    assert!(regime(&e, "CZE") == FxRegime::Managed && regime(&e, "BGD") != FxRegime::Managed);
    assert!(e.world.country(id("CAN")).econ.x.cur.swaps.is_empty());
}
