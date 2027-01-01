use ni_core::prelude::*;
use ni_economy::{act, expo, stat::Stat, view, week, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { let mut e = Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap(); e.paranoid = true; e }
const WATCHED: [&str; 3] = ["DEU", "POL", "GBR"];
struct Calm { tracks: Vec<Track>, snaps: Vec<Vec<u8>> }
fn calm() -> &'static Calm {
    static C: OnceLock<Calm> = OnceLock::new();
    C.get_or_init(|| {
        let mut e = engine();
        let mut c = Calm { tracks: vec![vec![]; 3], snaps: vec![] };
        for n in 1..=36 {
            grow(&mut e);
            months(&mut e, 1);
            sane(&e);
            for (t, k) in c.tracks.iter_mut().zip(WATCHED) { t.push(sample(&e, k)); }
            c.snaps.push(if [6, 8, 9, 12, 18, 24, 30, 36].contains(&n) { e.save().unwrap() } else { vec![] });
        }
        c
    })
}
fn grow(e: &mut Engine) {
    for c in &mut e.world.countries {
        let def = &data().countries[c.id.i()];
        let k = 1.0 + (def.ind("birth_rate") - def.ind("death_rate") + def.ind("net_migration") / def.ind("population").max(1.0)).clamp(-0.01, 0.03) / 12.0;
        for r in &mut c.regions {
            for a in r.pop.ages.iter_mut().flatten() { *a *= k; }
            for g in &mut r.groups { g.size *= k; }
        }
    }
}
fn sane(e: &Engine) {
    for c in &e.world.countries {
        let y = c.econ.m.gdp;
        assert!(y.is_finite() && y > 0.0, "{} GDP {y}", c.iso3);
        for r in &c.regions { for (k, g) in r.groups.iter().enumerate() { let v = c.econ.ledger.balance(g.acc); assert!(v.is_finite() && v >= -1e-3 && v < 20.0 * y, "{} group {k}: {v} with GDP {y}", c.iso3); } }
    }
}
fn calm_after(n: usize) -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), &calm().snaps[n - 1]).unwrap() }
fn quiet(who: &str, n: usize) -> Track { calm().tracks[WATCHED.iter().position(|k| *k == who).unwrap()][..n].to_vec() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn enact(e: &mut Engine, who: &str, op: LawOp) -> CauseId {
    let d = data();
    let c = id(who);
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &d, c, std::slice::from_ref(&op), cause);
    let date = e.world.date;
    e.world.country_mut(c).politics.laws.push(Law { title: "attempt".into(), ops: vec![op], date, cause, previous: vec![], decree: true, repealed: false });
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
    println!("out of range {}/{full}: {far:#?}", far.len());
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
    let (a, mut b) = (calm_after(6), engine());
    let inside = [id("DEU"), id("POL")];
    let loc = b.world.region_loc.clone();
    let regions = b.world.network.regions;
    let mut cut = 0;
    for x in b.world.network.edges.iter_mut().filter(|x| x.mode == Mode::PipelineGas && x.a < regions && x.b < regions) {
        let ends = [loc[x.a as usize].0, loc[x.b as usize].0].map(|c| inside.contains(&c));
        if ends[0] != ends[1] { x.closed = true; cut += 1; }
    }
    assert!(cut > 0);
    months(&mut b, 6);
    let g = data().good("natural_gas").i();
    let look = |e: &Engine, k: &str| { let c = e.world.country(id(k)); (c.econ.price[g], c.econ.x.fill[g], c.econ.m.gdp_real) };
    let (x, y) = (look(&a, "DEU"), look(&b, "DEU"));
    println!("Germany price, availability, GDP: {x:?} -> {y:?}");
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
    println!("firms hit by the tax: {hit}");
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
fn accounts_stay_sane_for_three_years() { assert_eq!(calm().tracks[0].len(), 36); }

#[test]
fn player_builds_and_cancels() {
    let mut e = engine();
    let r = e.world.country(id("POL")).regions[0].id;
    let name = data().regions[r.i()].id.clone();
    run(&mut e, "POL", "economy.project", json!({"kind": "housing", "region": name, "size": 2.0})).unwrap();
    run(&mut e, "POL", "economy.project", json!({"kind": "hospital", "region": name, "size": 300.0})).unwrap();
    assert!(run(&mut e, "POL", "economy.project", json!({"kind": "nonsense", "region": name})).is_err());
    let hospital = e.world.network.projects.len() - 1;
    run(&mut e, "POL", "economy.cancel_project", json!({"project": hospital})).unwrap();
    let mut n = 0;
    while !e.world.network.projects[hospital - 1].done && n < 60 { months(&mut e, 1); n += 1; }
    println!("housing estate after {n} months, spent {:.0}", e.world.network.projects[hospital - 1].spent);
    assert!(n < 60 && e.world.network.projects[hospital - 1].spent > 0.0);
    assert!(e.world.events.iter().any(|x| x.key == "project_done"));
}

#[test]
fn panels_answer_for_player_and_spectator() {
    let mut e = engine();
    months(&mut e, 1);
    let firm = e.world.country(id("DEU")).firms[0].id;
    let region = data().regions[e.world.country(id("DEU")).regions[0].id.i()].id.clone();
    let asks = [("overview", json!({})), ("budget", json!({})), ("market", json!({})), ("good", json!({"good": "steel"})), ("industries", json!({})), ("industry", json!({"industry": "steelmaking"})), ("firms", json!({})), ("firm", json!({"firm": EntityRef::Firm(firm)})), ("trade", json!({})), ("finance", json!({})), ("monetary", json!({})), ("housing", json!({})), ("shadow", json!({})), ("crypto", json!({})), ("projects", json!({})), ("project_kinds", json!({"region": region})), ("energy", json!({})), ("regions", json!({})), ("network", json!({})), ("arms", json!({}))];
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
    let sources = ["act", "arms", "bank", "credit", "housing", "fiscal", "money", "effects", "expo", "firms", "month", "shadow", "state", "view", "week"].map(|f| std::fs::read_to_string(format!("{}/src/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap());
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
    println!("dinar rate: without reserves {:.3}, with reserves {:.3}", after(&thin), after(&rich));
    assert!(regime(&thin, "JOR") == FxRegime::Peg && after(&thin) > 1.07);
    assert!(regime(&rich, "JOR") == FxRegime::Peg && (after(&rich) - 1.0).abs() < 0.02);
    assert!(thin.world.events.iter().any(|x| x.key == "peg_moved" && x.countries.contains(&id("JOR"))));
}

#[test]
fn weaker_currency_lifts_exports_and_import_prices() {
    let (a, mut b) = (calm_after(9), engine());
    set(&mut b, "POL", |c| { c.econ.x.ext_value *= 1.25; c.econ.m.fx *= 1.25; });
    months(&mut b, 9);
    let look = |e: &Engine| { let c = e.world.country(id("POL")); let x = &c.econ.x; let st = Stat::new(&data()); let q: f64 = (0..st.ng).map(|g| c.econ.exports[g] * x.price0[g]).sum(); (q, x.landed[data().good("crude_oil").i()], c.econ.m.cpi) };
    let (x, y) = (look(&a), look(&b));
    println!("export, oil, prices: {x:?} -> {y:?}");
    assert!(y.0 > x.0 * 1.01 && y.1 > x.1 * 1.03 && y.2 > x.2);
}

#[test]
fn pressure_on_the_governor_weakens_the_currency() {
    let (a, mut b) = (calm_after(9), engine());
    for _ in 0..3 { run(&mut b, "GBR", "economy.pressure_bank", json!({"direction": "lower", "public": true})).unwrap(); months(&mut b, 2); }
    months(&mut b, 3);
    let look = |e: &Engine| { let c = e.world.country(id("GBR")); (c.econ.m.fx, c.econ.m.policy_rate, c.econ.x.cur.credibility) };
    let (x, y) = (look(&a), look(&b));
    println!("rate, interest, credibility: {x:?} -> {y:?}");
    assert!(y.0 > x.0 * 1.01 && y.1 < x.1 && y.2 < x.2);
}

#[test]
fn shared_currency_ties_hands_and_leaving_hurts() {
    let mut e = engine();
    set(&mut e, "ITA", |c| { let p = data().policy("cb_independence"); c.policies[p.i()] = 0.1; });
    for (a, p) in [("set_rate", json!({"rate": 0.01})), ("intervene", json!({"side": "buy", "amount": 0.1})), ("redenominate", json!({"zeros": 1})), ("print_money", json!({"amount": 0.01})), ("pressure_bank", json!({"direction": "lower"})), ("rate_promise", json!({"direction": "lower", "months": 6}))] {
        for who in ["ITA", "MNE"] { assert!(run(&mut e, who, &format!("economy.{a}"), p.clone()).is_err(), "{who} {a}"); }
    }
    assert!(run(&mut e, "POL", "economy.set_rate", json!({"rate": 0.01})).is_err());
    let debt = e.world.country(id("ITA")).econ.x.bonds.foreign;
    assert!(run(&mut e, "ITA", "economy.currency_regime", json!({"regime": "float"})).is_err());
    set(&mut e, "ITA", |c| c.controller = Controller::Player { player: 0 });
    run(&mut e, "ITA", "economy.currency_regime", json!({"regime": "float"})).unwrap();
    let panic = e.world.country(id("ITA")).econ.x.panic;
    months(&mut e, 14);
    let (it, de) = (e.world.country(id("ITA")), e.world.country(id("DEU")));
    println!("Italy {} {:.3}, Germany {} {:.3}, foreign debt {:.0} -> {:.0}, panic {panic:.2}", it.currency.code, it.econ.m.fx, de.currency.code, de.econ.m.fx, debt, it.econ.x.bonds.foreign);
    assert!(it.econ.x.cur.regime == FxRegime::Float && it.currency.code != "EUR" && de.currency.code == "EUR");
    assert!(it.econ.m.fx > de.econ.m.fx * 1.08 && panic > 0.1);
    assert!(run(&mut e, "ITA", "economy.intervene", json!({"side": "buy", "amount": 0.2, "months": 2})).is_ok());
}

#[test]
fn a_new_currency_unit_changes_nothing_real() {
    let mut e = engine();
    let who = id("LBN");
    let expected = e.world.country(who).econ.x.expected;
    ni_economy::money::redenominate(&mut e.world, who, 4, None);
    e.world.country_mut(who).econ.x.expected = expected;
    months(&mut e, 6);
    let c = calm_after(6);
    let real = |e: &Engine| { let c = e.world.country(who); [c.econ.x.freight_abroad, c.econ.m.gdp_real, c.econ.m.unemployment, c.econ.m.gdp / c.econ.m.fx, c.econ.m.imports / c.econ.m.fx] };
    let (a, b) = (real(&c), real(&e));
    println!("old unit {a:?} new unit {b:?}");
    for (x, y) in a.iter().zip(&b) { assert!((y / x - 1.0).abs() < 0.03, "{a:?} {b:?}"); }
}

#[test]
fn every_monetary_tool_keeps_the_books() {
    let mut e = engine();
    set(&mut e, "TUR", |c| { let p = data().policy("cb_independence"); c.policies[p.i()] = 0.2; });
    set(&mut e, "EGY", |c| c.econ.x.panic = 0.6);
    let list = [("TUR", "set_rate", json!({"rate": 0.1})), ("TUR", "intervene", json!({"side": "sell", "amount": 0.1, "months": 2, "quiet": true})), ("POL", "bond_program", json!({"side": "buy", "amount": 0.04, "months": 6})), ("GBR", "rate_promise", json!({"direction": "lower", "months": 6})), ("POL", "reserve_mix", json!({"asset": "gold", "share": 0.5})), ("CAN", "swap_line", json!({"country": "USA", "amount": 0.002})), ("EGY", "deposit_freeze", json!({"months": 3})), ("CZE", "currency_regime", json!({"regime": "managed", "band": 0.05})), ("BGD", "currency_regime", json!({"regime": "peg", "anchor": "USD"}))];
    for (who, a, p) in list { run(&mut e, who, &format!("economy.{a}"), p).unwrap_or_else(|x| panic!("{who} {a}: {x}")); }
    for (p, v) in [("reserve_requirement", 0.2), ("export_conversion", 1.0), ("digital_currency", 1.0)] { enact(&mut e, "EGY", LawOp::SetPolicy { policy: p.into(), value: v }); }
    let usd = e.world.country(id("EGY")).econ.m.gdp / e.world.country(id("EGY")).econ.m.fx * 0.05;
    let got = e.world.lend(id("EGY"), usd, &[(id("USA"), 0.6), (id("DEU"), 0.4)], Lender::Fund, 1, Terms::fund(), None);
    assert!(got > 0.99 * usd && (e.world.owed_on(id("EGY"), Lender::Fund, 1) - got).abs() < 1e-6 * usd);
    let gold = e.world.country(id("POL")).econ.x.cur.assets[3] / e.world.country(id("POL")).econ.m.reserves;
    assert!((gold - 0.5).abs() < 1e-6);
    months(&mut e, 14);
    for c in &e.world.countries { c.econ.ledger.check().unwrap(); let a: f64 = c.econ.x.cur.assets.iter().sum(); assert!((a - c.econ.m.reserves).abs() < 1e-6 * (1.0 + a) && c.econ.m.reserves >= -1e-6, "{} {a} {}", c.iso3, c.econ.m.reserves); }
    assert!(regime(&e, "CZE") == FxRegime::Managed && regime(&e, "BGD") != FxRegime::Managed);
    assert!(e.world.country(id("CAN")).econ.x.cur.swaps.is_empty());
}

type Track = Vec<Vec<f64>>;
fn sample(e: &Engine, who: &str) -> Vec<f64> {
    let d = data();
    let c = e.world.country(id(who));
    let x = &c.econ.x;
    let p = |k: &str| c.econ.price[d.good(k).i()];
    let out = |k: &str| x.output[d.industry(k).i()];
    let real = x.real_years.last().map_or(0.0, |v| *v as f64);
    let workers = |k: &str| c.econ.plants.iter().filter(|q| q.industry == d.industry(k)).map(|q| q.workers).sum::<f64>();
    vec![p("crude_oil"), p("motor_fuels"), p("freight"), c.econ.m.cpi, c.econ.m.policy_rate, real, ni_economy::housing::mortgages(c), ni_economy::housing::price(c), x.output[d.industry("construction_ind").i()], out("cement_works"), out("steelmaking"), workers("construction_ind"), c.econ.m.inflation, c.econ.m.unemployment, x.homes.lent, c.regions.iter().map(|r| r.econ.home.started).sum()]
}
fn follow(e: &mut Engine, who: &str, n: usize, mut each: impl FnMut(&mut Engine, usize)) -> Track { (0..n).map(|k| { each(e, k); months(e, 1); sample(e, who) }).collect() }
fn gap(a: &Track, b: &Track, k: usize) -> Vec<f64> { a.iter().zip(b).map(|(a, b)| if matches!(k, 4 | 12 | 13) { b[k] - a[k] } else { b[k] / a[k].max(1e-12) - 1.0 }).collect() }
fn show(name: &str, v: &[f64]) { println!("{name:<22} {}", v.iter().enumerate().filter(|(k, _)| k % 3 == 2).map(|(_, v)| format!("{:+.2}", v * 100.0)).collect::<Vec<_>>().join(" ")); }
fn mean(v: &[f64]) -> f64 { v.iter().sum::<f64>() / v.len().max(1) as f64 }
fn half(v: &[f64]) -> usize { let top = v.iter().copied().fold(0.0, f64::max); v.iter().position(|q| *q >= 0.5 * top).unwrap_or(v.len()) }

#[test]
fn dear_oil_climbs_the_chain() {
    let mut b = engine();
    let well = data().industry("oil_extraction");
    let quiet = quiet("DEU", 24);
    let shock = follow(&mut b, "DEU", 24, |e, k| if k == 0 { for who in ["SAU", "IRQ", "ARE", "KWT"] { set(e, who, |c| for p in c.econ.plants.iter_mut().filter(|p| p.industry == well) { p.capacity *= 0.5; }); } });
    for (k, n) in ["oil", "fuels", "freight", "prices", "rate", "GDP"].iter().enumerate() { show(n, &gap(&quiet, &shock, k)); }
    let g = |k| gap(&quiet, &shock, k);
    assert!(mean(&g(0)[6..]) > 0.15 && mean(&g(1)[12..]) > 0.04 && mean(&g(2)[12..]) > 0.003 && mean(&g(3)[12..]) > 0.002);
    assert!(mean(&g(0)[12..]) > mean(&g(1)[12..]) && mean(&g(1)[12..]) > mean(&g(2)[12..]));
    assert!(half(&g(0)) <= half(&g(1)) && half(&g(1)) <= half(&g(3)));
    assert!(mean(&g(4)[12..21]) > 0.0 && mean(&g(5)[18..]) < 0.0);
}

#[test]
fn cheap_mortgages_build_houses_and_lift_prices() {
    let (a, mut b) = (calm_after(36), engine());
    let quiet = quiet("POL", 36);
    enact(&mut b, "POL", LawOp::SetPolicy { policy: "mortgage_subsidy".into(), value: 0.03 });
    let cheap = follow(&mut b, "POL", 36, |_, _| ());
    for (k, n) in [(14, "new mortgages"), (6, "mortgages"), (7, "housing price"), (15, "started"), (8, "construction"), (9, "cement"), (10, "steel"), (11, "construction jobs"), (3, "prices"), (4, "rate"), (5, "GDP")] { show(n, &gap(&quiet, &cheap, k)); }
    let g = |k| gap(&quiet, &cheap, k);
    assert!(mean(&g(14)[2..12]) > 0.05 && mean(&g(7)[12..]) > 0.02 && mean(&g(15)[12..]) > 0.02);
    assert!(mean(&g(8)[12..]) > 0.003 && mean(&g(9)[12..]) > 0.0 && mean(&g(11)[18..]) > 0.0 && mean(&g(3)[18..]) > 0.0);
    let count = |e: &Engine| e.world.country(id("POL")).regions.iter().map(|r| r.econ.home.count).sum::<f64>();
    println!("housing stock {:.0} -> {:.0}", count(&a), count(&b));
    assert!(count(&b) > count(&a));
}

#[test]
fn dear_credit_bursts_the_bubble_and_banks_pay() {
    let (a, mut b) = (calm_after(30), engine());
    let quiet = quiet("GBR", 30);
    let burst = follow(&mut b, "GBR", 30, |e, k| if k < 18 { set(e, "GBR", |c| { c.econ.x.cur.forced = Some(0.09); c.econ.x.cur.forced_left = 2; }); } else { set(e, "GBR", |c| c.econ.x.cur.forced = None); });
    for (k, n) in [(4, "rate"), (14, "new mortgages"), (7, "housing price"), (15, "started"), (13, "unemployment"), (5, "GDP"), (3, "prices")] { show(n, &gap(&quiet, &burst, k)); }
    let bad = |e: &Engine| { let c = e.world.country(id("GBR")); (c.econ.x.homes.lost, c.regions.iter().map(|r| r.econ.home.distress).fold(0.0, f64::max)) };
    println!("bank losses and bad loans: {:?} -> {:?}", bad(&a), bad(&b));
    let g = |k| gap(&quiet, &burst, k);
    assert!(mean(&g(14)[4..18]) < -0.1 && mean(&g(7)[12..]) < -0.05 && mean(&g(15)[12..]) < -0.03);
    assert!(mean(&g(5)[12..]) < 0.0 && bad(&b).0 > bad(&a).0 && bad(&b).1 > bad(&a).1);
}

#[test]
fn capped_rent_slows_building_and_empty_flats_tax_adds_room() {
    let (mut b, mut z) = (engine(), engine());
    enact(&mut b, "DEU", LawOp::PriceControl { good: "housing".into(), max_price: Some(0.85) });
    enact(&mut z, "DEU", LawOp::SetPolicy { policy: "vacancy_tax".into(), value: 0.03 });
    let (x, y, v) = (quiet("DEU", 24), follow(&mut b, "DEU", 24, |_, _| ()), follow(&mut z, "DEU", 24, |_, _| ()));
    show("rent cap: construction", &gap(&x, &y, 15));
    show("vacancies: price", &gap(&x, &v, 7));
    assert!(mean(&gap(&x, &y, 15)[12..]) < -0.02 && mean(&gap(&x, &v, 7)[12..]) < -0.01);
}

#[test]
fn building_programme_finds_places_by_itself() {
    let mut e = engine();
    let o = run(&mut e, "POL", "economy.project", json!({"kind": "hospital", "count": 12, "size": 300})).unwrap();
    let list: Vec<usize> = serde_json::from_value(o.data["projects"].clone()).unwrap();
    let places: std::collections::BTreeSet<RegionId> = list.iter().map(|i| e.world.network.projects[*i].region).collect();
    let beds: f64 = list.iter().map(|i| e.world.network.projects[*i].size).sum();
    assert!(places.len() > 3 && (beds - 3600.0).abs() < 1.0, "{} {beds}", places.len());
    run(&mut e, "POL", "economy.project", json!({"kind": "housing"})).unwrap();
    assert!(run(&mut e, "CZE", "economy.project", json!({"kind": "port"})).is_err());
}

#[test]
fn balanced_budget_law_forces_cuts() {
    let (a, mut b) = (calm_after(36), engine());
    enact(&mut b, "POL", LawOp::Limit { matter: "deficit".into(), label: String::new(), who: String::new(), min: None, max: Some(0.0), on: true, months: 0 });
    let quiet = quiet("POL", 36);
    let tight = follow(&mut b, "POL", 36, |_, _| ());
    let see = |e: &Engine| { let c = e.world.country(id("POL")); let m = &c.econ.m; ((m.spending - m.revenue) / m.gdp, m.debt / m.gdp, c.econ.x.fiscal.cut, m.gini) };
    println!("deficit, debt, cuts, inequality: {:?} -> {:?}", see(&a), see(&b));
    show("GDP after the cuts", &gap(&quiet, &tight, 5));
    assert!(see(&b).0 < 0.02 && see(&b).0 < see(&a).0 && see(&b).2 > 0.01);
    assert!(b.world.events.iter().any(|x| x.key == "spending_cuts" && x.countries.contains(&id("POL"))));
}

#[test]
fn leaving_the_union_costs_trade_and_funds() {
    let (a, mut b) = (calm_after(24), engine());
    set(&mut b, "POL", |c| c.blocs.retain(|x| x != "EU"));
    let see = |e: &Engine| { let c = e.world.country(id("POL")); let q: f64 = (0..data().goods.len()).map(|g| c.econ.exports[g] * c.econ.x.price0[g]).sum(); (q, c.econ.x.access, c.econ.x.union, c.econ.m.revenue / c.econ.m.gdp) };
    let quiet = quiet("POL", 24);
    let out = follow(&mut b, "POL", 24, |_, _| ());
    println!("export, barriers, funds, income: {:?} -> {:?}", see(&a), see(&b));
    show("GDP after leaving", &gap(&quiet, &out, 5));
    assert!(see(&b).0 < see(&a).0 * 0.95 && see(&b).2 < -0.003 && mean(&gap(&quiet, &out, 5)[12..]) < -0.005);
}

#[test]
fn inequality_follows_policy() {
    let (a, mut b) = (calm_after(18), engine());
    for (p, v) in [("income_tax_high", 0.7), ("income_tax_low", 0.0), ("wealth_tax", 0.03), ("social_assistance", 1.0)] { enact(&mut b, "USA", LawOp::SetPolicy { policy: p.into(), value: v }); }
    months(&mut b, 18);
    let g = |e: &Engine| e.world.country(id("USA")).econ.m.gini;
    println!("inequality: {:.4} -> {:.4}", g(&a), g(&b));
    assert!(g(&b) < g(&a) - 0.005);
}

fn weather(e: &mut Engine, who: &str, f: impl Fn(&mut ni_core::model::climate::Effects)) {
    let n = e.world.countries.iter().flat_map(|c| c.regions.iter()).map(|r| r.id.i() + 1).max().unwrap_or(0);
    if e.world.climate.effects.len() < n { e.world.climate.effects.resize(n, Default::default()); }
    let ids: Vec<RegionId> = e.world.country(id(who)).regions.iter().map(|r| r.id).collect();
    for r in ids { f(&mut e.world.climate.effects[r.i()]); }
}

#[test]
fn bad_harvest_lifts_bread_and_cold_winter_burns_gas() {
    let (mut a, mut b) = (engine(), engine());
    let (grain, gas, power) = (data().good("cereals").i(), data().good("natural_gas").i(), data().good("electricity").i());
    let mut burned = [0.0; 2];
    let mut dear = [0.0; 2];
    for _ in 0..9 {
        weather(&mut b, "IND", |x| { x.crops = 0.55; x.pasture = 0.8; });
        weather(&mut b, "DEU", |x| x.heating = 1.6);
        weather(&mut b, "FRA", |x| { x.cooling = 0.6; x.hydro = 0.5; });
        months(&mut a, 1);
        months(&mut b, 1);
        for (k, e) in [&a, &b].into_iter().enumerate() { burned[k] += e.world.country(id("DEU")).econ.x.book.used[gas]; dear[k] += e.world.country(id("FRA")).econ.price[power]; }
    }
    let bread = |e: &Engine| e.world.country(id("IND")).econ.price[grain];
    let stock = |e: &Engine| e.world.country(id("IND")).regions.iter().map(|r| r.econ.stock[grain]).sum::<f64>();
    println!("grain price {:+.1}% stock {:+.1}% | gas {:+.1}% | electricity {:+.1}%", (bread(&b) / bread(&a) - 1.0) * 100.0, (stock(&b) / stock(&a) - 1.0) * 100.0, (burned[1] / burned[0] - 1.0) * 100.0, (dear[1] / dear[0] - 1.0) * 100.0);
    assert!(bread(&b) > 1.04 * bread(&a) && stock(&b) < 0.9 * stock(&a));
    assert!(burned[1] > 1.04 * burned[0]);
    assert!(dear[1] > 1.02 * dear[0]);
}

#[test]
fn start_budget_matches_the_data() {
    let e = engine();
    let mut off: Vec<(f64, String)> = vec![];
    for c in &e.world.countries {
        let def = &data().countries[c.id.i()];
        let m = &c.econ.m;
        let lent = c.econ.x.budget.revenue.iter().find(|i| i.key == "support_received").map_or(0.0, |i| i.year);
        let (r, x) = ((m.revenue - lent) / m.gdp - def.ind("gov_rev_gdp"), m.spending / m.gdp - def.ind("gov_exp_gdp"));
        off.push((r.abs().max(x.abs()), format!("{} {:+.3} {:+.3}", c.iso3, r, x)));
    }
    off.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("budget mismatch: {:?}", &off[..20]);
    assert!(off[off.len() / 2].0 < 0.005 && off[off.len() / 10].0 < 0.02);
    for who in ["POL", "DEU", "USA", "CHN", "JPN", "FRA", "GBR", "ITA", "ESP", "IRN", "SGP", "KOR", "BRA", "IND", "TUR", "UKR", "NGA"] { let v = off.iter().find(|v| v.1.starts_with(who)).expect("country"); assert!(v.0 < 0.017, "{}", v.1); }
}

fn spread(v: &[f64]) -> (f64, f64, f64) {
    let m = mean(v);
    ((v.iter().map(|q| (q - m).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt(), v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max))
}

#[test]
#[ignore]
fn float_currency_does_not_oscillate() {
    let mut e = engine();
    e.paranoid = false;
    let who = ["POL", "JPN", "DEU", "USA", "CHN", "FRA", "BRA", "TUR", "IRN", "IND", "GBR", "CZE"];
    let world = |e: &Engine| { let (mut a, mut b) = (0.0, 0.0); for c in &e.world.countries { let y = c.econ.m.gdp / c.econ.m.fx; a += y * (c.econ.m.cpi / c.econ.x.ext_value).ln(); b += y; } (a / b).exp() };
    let take = |e: &Engine| who.map(|k| { let c = &e.world.country(id(k)).econ; [c.m.inflation, c.m.cpi / c.x.ext_value / world(e), c.m.unemployment, c.m.policy_rate, c.x.u_natural, c.m.gdp_real, c.x.tfp_index, c.x.labor_force, c.x.expected] });
    let mut log = vec![take(&e)];
    for _ in 0..180 { months(&mut e, 1); log.push(take(&e)); }
    let mut bad = vec![];
    for (n, k) in who.iter().enumerate() {
        let line = |i: usize, from: usize, to: usize| log[from..=to].iter().map(|r| r[n][i]).collect::<Vec<f64>>();
        let (sd, lo, hi) = spread(&line(0, 12, 180));
        let (_, a, b) = spread(&line(0, 12, 84));
        let (_, c, d) = spread(&line(0, 108, 180));
        let fx = line(1, 0, 180);
        let (_, f0, f1) = spread(&fx.iter().map(|v| v / fx[0]).collect::<Vec<_>>());
        let gaps: Vec<f64> = log.iter().map(|r| r[n][2] - r[n][4]).collect();
        let (_, u0, u1) = spread(&gaps);
        let (_, r0, r1) = spread(&line(3, 0, 180));
        let growth: Vec<f64> = (0..3).map(|p| { let (x, y) = (&log[(p * 60).max(12)][n], &log[p * 60 + 60][n]); ((y[5] / x[5]).ln() - (y[6] / x[6]).ln() - (y[7] / x[7]).ln()) / 5.0 }).collect();
        let jump = (24..=180).map(|m| (log[m][n][0] - log[m - 12][n][0]).abs()).fold(0.0, f64::max);
        let turn = (12..=180).map(|m| (log[m][n][3] - log[m - 12][n][3]).abs()).fold(0.0, f64::max);
        println!("{k} infl sd {:.1} {:.1}..{:.1} (years 1-7 {:.1}, 8-15 {:.1}) jump {:.1} | real rate {f0:.2}..{f1:.2} | unempl-nat {:+.1}..{:+.1} | interest {:.1}..{:.1} jump {:.1} | growth-potential {:?}", sd * 100.0, lo * 100.0, hi * 100.0, (b - a) * 100.0, (d - c) * 100.0, jump * 100.0, u0 * 100.0, u1 * 100.0, r0 * 100.0, r1 * 100.0, turn * 100.0, growth.iter().map(|v| (v * 1000.0).round() / 10.0).collect::<Vec<_>>());
        println!("   {}", (0..=15).map(|y| { let r = &log[y * 12][n]; format!("{:.1}/{:.1}/{:.1}/{:.2}", r[0] * 100.0, r[3] * 100.0, r[2] * 100.0, r[1] / fx[0]) }).collect::<Vec<_>>().join(" "));
        if n < 2 {
            if sd > 0.015 { bad.push(format!("{k} inflation sd {sd:.4}")); }
            if d - c > 1.15 * (b - a) { bad.push(format!("{k} amplitude grows {:.4} -> {:.4}", b - a, d - c)); }
            if f0 < 0.88 || f1 > 1.12 { bad.push(format!("{k} real rate {f0:.2}..{f1:.2}")); }
            if u0 < -0.035 || u1 > 0.035 { bad.push(format!("{k} unemployment {u0:+.3}..{u1:+.3}")); }
            if r0 < -0.0025 { bad.push(format!("{k} interest {r0:.4}")); }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn nobody_starts_by_ordering_where_no_route_leads() {
    let mut bad = vec![];
    for start in [2000, 2008, 2014, 2022, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
        let st = Stat::new(&d);
        let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl");
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let used: f64 = c.econ.x.dem.iter().sum();
            for g in (0..st.ng).filter(|g| st.storable[*g] && !st.illegal[*g] && c.econ.x.order[*g] > 1e-3 * used) {
                let lost: f64 = e.world.trade.shares[c.id.i()][g].iter().map(|(from, q)| f64::from(*q) * (1.0 - ni_economy::trade::way(&st, &e.world, *from, c.id, g).open.min(1.0))).sum();
                let need = c.econ.x.order[g] / c.econ.x.dem[g].max(1e-9);
                if lost > 0.1 { println!("{start} {} {}: {lost:.2} of the orders have no way, imports are {need:.2} of use", c.iso3, d.goods[g].id); }
                if lost * need.min(1.0) > 0.25 { bad.push(format!("{start} {} {} {lost:.2}", c.iso3, d.goods[g].id)); }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn mines_and_wells_start_near_their_record() {
    let mut bad = vec![];
    for start in [2000, 2008, 2014, 2022, 2027] {
        let d = GameData::load_start(&GameData::locate(), start).unwrap();
        let st = Stat::new(&d);
        let mut pol: Vec<Vec<f64>> = ni_core::genesis::new_world(&d, 1, "pl").countries.iter().map(|c| c.policies.clone()).collect();
        for (i, p) in pol.iter_mut().enumerate() { ni_economy::calib::fit_government(&st, &d, CountryId(i as u16), &d.countries[i], p); }
        let s = ni_economy::calib::solve(&st, &d, &pol);
        let record = ni_economy::calib::recorded(&st, &d).0;
        for n in ["crude_oil", "natural_gas", "coal", "iron_ore", "copper_ore"] {
            let g = d.good(n).i();
            let made: f64 = s.iter().map(|c| c.q[g]).sum();
            let (most, who) = s.iter().enumerate().filter(|(i, _)| record[*i][g] > 1e-3).map(|(i, c)| (c.q[g] / made / record[i][g], &d.countries[i].iso3)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            let astray = 0.5 * s.iter().enumerate().map(|(i, c)| (c.q[g] / made - record[i][g]).abs()).sum::<f64>();
            println!("{start} {n}: most above its recorded share {who} {most:.2}, in the wrong state {astray:.2} of the world output");
            if most > 3.0 || astray > 0.4 { bad.push(format!("{start} {n} {who} {most:.2} astray {astray:.2}")); }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn oil_price_moves_the_budget_of_oil_states() {
    let (a, mut b) = (calm_after(12), engine());
    let line = |e: &Engine, k: &str| { let c = e.world.country(id(k)); c.econ.x.budget.revenue.iter().filter(|i| matches!(i.key.as_str(), "resource_income" | "royalties")).map(|i| i.month).sum::<f64>() * 12.0 / c.econ.x.gdp0 };
    let who = ["NOR", "KWT", "IRQ"];
    let before = who.map(|k| line(&b, k));
    for _ in 0..12 {
        let oil = data().good("crude_oil").i();
        for c in &mut b.world.countries { if let Some(p) = c.econ.x.pd.get_mut(oil) { *p *= 0.85; } if let Some(p) = c.econ.x.landed.get_mut(oil) { *p *= 0.85; } }
        months(&mut b, 1);
    }
    for (n, k) in who.iter().enumerate() {
        let (x, y) = (line(&a, k), line(&b, k));
        println!("{k} start {:.3} calm {x:.3} cheap oil {y:.3}", before[n]);
        assert!(before[n] > 0.03 && y < 0.93 * x, "{k} {x} {y} price {}", b.world.country(id(k)).econ.x.pd[data().good("crude_oil").i()] / a.world.country(id(k)).econ.x.pd[data().good("crude_oil").i()]);
    }
    assert!(line(&a, "POL") < 0.01);
}

fn ban(what: &str, enforcement: f64) -> LawOp { LawOp::Ban { subject: what.into(), label: String::new(), on: true, penalty: Penalty::Prison, enforcement, months: 0 } }
fn limit(what: &str, max: f64) -> LawOp { LawOp::Limit { matter: what.into(), label: String::new(), who: String::new(), min: None, max: Some(max), on: true, months: 0 } }

#[test]
fn banned_alcohol_moves_to_the_street() {
    let (mut calm, mut hard, mut soft) = (engine(), engine(), engine());
    for e in [&mut calm, &mut hard, &mut soft] {
        enact(e, "POL", ban("cigarettes", 0.9));
        enact(e, "POL", LawOp::SetPolicy { policy: "excise_fuel".into(), value: 0.0 });
    }
    enact(&mut hard, "POL", ban("alcohol", 0.9));
    enact(&mut soft, "POL", ban("alcohol", 0.1));
    for e in [&mut calm, &mut hard, &mut soft] { months(e, 8); }
    let look = |e: &Engine| { let x = &e.world.country(id("POL")).econ; let g = data().good("alcohol").i(); (x.x.dem[g], x.x.budget.revenue.iter().find(|i| i.key == "excise").map_or(0.0, |i| i.month), x.x.shadow.banned, x.x.shadow.undeclared) };
    let (a, b, c) = (look(&calm), look(&hard), look(&soft));
    println!("alcohol: calm {a:.4?} hard {b:.4?} soft {c:.4?}");
    assert!(b.0 < 0.01 * a.0, "legal sales go on");
    assert!(a.1 > 0.0 && b.1 < 0.02 * a.1, "the excise has not vanished");
    assert!(b.2 > a.2 && b.2 > 0.0 && c.2 > 1.15 * b.2, "weaker police should give a larger black market");
    assert!(b.3 > a.3);
}

#[test]
fn industry_rules_change_output_and_prices() {
    let (mut calm, mut shut, mut mono) = (engine(), engine(), engine());
    let rule = |industry: &str, rule: Rule| LawOp::IndustryRule { industry: industry.into(), rule, compensation: 1.0, months: 0 };
    enact(&mut shut, "POL", rule("coal_mining", Rule::Closed));
    enact(&mut mono, "POL", rule("retail_ind", Rule::Monopoly));
    for e in [&mut calm, &mut shut, &mut mono] { months(e, 10); }
    let (coal, shop) = (data().industry("coal_mining").i(), data().good("retail").i());
    let out = |e: &Engine| e.world.country(id("POL")).econ.x.output[coal];
    let price = |e: &Engine| { let c = &e.world.country(id("POL")).econ; c.price[shop] };
    println!("coal {:.4} -> {:.4}, retail margin {:.4} -> {:.4}", out(&calm), out(&shut), price(&calm), price(&mono));
    assert!(out(&shut) < 0.01 * out(&calm));
    assert!(price(&mono) > 1.02 * price(&calm));
}

#[test]
fn levies_and_benefits_reach_wallets() {
    let (mut calm, mut paid, mut taxed) = (engine(), engine(), engine());
    enact(&mut taxed, "POL", LawOp::Levy { base: "sugar".into(), label: String::new(), who: String::new(), rate: 0.4, amount: 0.0, above: 0.0 });
    for _ in 0..6 {
        let c = paid.world.country_mut(id("POL"));
        let gov = c.econ.gov;
        for r in &mut c.regions { let v = 0.2 * r.econ.steady[8].max(0.0); let q = c.econ.ledger.pay(gov, r.groups[8].acc, v, Flow::SocialAid); r.econ.other_income[8] += q; }
        for e in [&mut calm, &mut paid, &mut taxed] { months(e, 1); }
    }
    let drink = data().good("beverages").i();
    let q = |e: &Engine| e.world.country(id("POL")).econ.demand[drink];
    println!("drinks {:.4} -> {:.4}", q(&calm), q(&taxed));
    assert!(q(&taxed) < 0.93 * q(&calm));
    let old = |e: &Engine| { let c = e.world.country(id("POL")); let (a, b) = c.regions.iter().map(|r| (r.groups[8].income * r.groups[8].size, r.groups[8].size)).fold((0.0, 0.0), |s, v| (s.0 + v.0, s.1 + v.1)); a / b };
    println!("pensioner income {:.4} -> {:.4}", old(&calm), old(&paid));
    assert!(old(&paid) > 1.04 * old(&calm));
}

#[test]
fn work_and_margin_laws_act_through_the_market() {
    let ops: [(&str, LawOp); 7] = [
        ("paid_leave", LawOp::Limit { matter: "paid_leave".into(), label: String::new(), who: String::new(), min: Some(40.0), max: None, on: true, months: 0 }),
        ("margins", limit("margins", 0.02)), ("max_income", limit("max_income", 1.0)), ("homes", limit("homes", 1.0)),
        ("private_cars", ban("private_cars", 0.9)), ("coal_heating", ban("coal_heating", 0.9)), ("sunday_trade", ban("sunday_trade", 0.9)),
    ];
    let calm = calm_after(8);
    let look = |e: &Engine| { let c = e.world.country(id("POL")); let d = data(); let home: f64 = c.regions.iter().map(|r| r.econ.home.price * r.pop.total()).sum::<f64>() / c.population(); let rich: f64 = c.regions.iter().map(|r| r.groups[4].income * r.groups[4].size).sum(); [c.econ.price[d.good("retail").i()], rich, home, c.econ.x.dem[d.good("cars").i()], c.econ.x.dem[d.good("coal").i()], c.econ.m.gdp_real, c.econ.plants.iter().map(|p| p.workers).sum::<f64>()] };
    let base = look(&calm);
    for (name, op) in ops {
        let mut e = engine();
        enact(&mut e, "POL", op);
        months(&mut e, 8);
        e.world.country(id("POL")).econ.ledger.check().unwrap();
        let now = look(&e);
        let r: Vec<f64> = now.iter().zip(&base).map(|(a, b)| ((a / b - 1.0) * 1000.0).round() / 10.0).collect();
        println!("{name:<14} retail {} wealthy {} housing {} cars {} coal {} GDP {} jobs {}", r[0], r[1], r[2], r[3], r[4], r[5], r[6]);
        match name { "margins" => assert!(r[0] < -1.0), "max_income" => assert!(r[1] < -1.0), "homes" => assert!(r[2] < -0.5), "private_cars" => assert!(r[3] < -20.0), "coal_heating" => assert!(r[4] < -3.0), "paid_leave" => assert!(r[6] > 0.0 || r[5] < 0.0), _ => assert!(r[5].abs() < 3.0) }
    }
}

#[test]
fn closed_sundays_cut_shop_work_and_sales() {
    let (mut calm, mut shut) = (engine(), engine());
    enact(&mut shut, "POL", ban("sunday_trade", 0.9));
    for e in [&mut calm, &mut shut] { months(e, 10); }
    let look = |e: &Engine| { let c = &e.world.country(id("POL")).econ; let d = data(); let shops = d.industry("retail_ind"); let q = |k: &str| c.x.dem[d.good(k).i()]; [c.plants.iter().filter(|p| p.industry == shops).map(|p| p.workers).sum::<f64>(), q("retail"), q("clothing"), q("furniture")] };
    let (a, b) = (look(&calm), look(&shut));
    let r: Vec<f64> = a.iter().zip(&b).map(|(x, y)| y / x - 1.0).collect();
    println!("Sunday: retail jobs {:+.4} turnover {:+.4} clothing {:+.4} furniture {:+.4}", r[0], r[1], r[2], r[3]);
    assert!(r[0] < -0.01 && r[0] > -0.1);
    assert!(r[2] < -0.01 && r[2] < r[1] - 0.01);
}

#[test]
fn every_law_called_working_changes_the_economy() {
    let d = data();
    let st = Stat::new(&d);
    let mut dead = vec![];
    for m in d.book.matters.iter().filter(|m| m.economy == "works" && (m.kind == "ban" || m.kind == "limit") && m.id != "deficit") {
        let mut e = engine();
        let v = Some(m.strict);
        let op = if m.kind == "ban" { ban(&m.id, 0.9) } else { LawOp::Limit { matter: m.id.clone(), label: String::new(), who: String::new(), min: v.filter(|_| m.side == "min"), max: v.filter(|_| m.side != "min"), on: true, months: 0 } };
        enact(&mut e, "USA", op);
        if !ni_economy::laws::read(&st, &d, e.world.country(id("USA")), e.world.date).active { dead.push(format!("{}.{}", m.kind, m.id)); }
    }
    println!("no trace in the economy: {dead:?}");
    let linked = ["limit.rent", "limit.food_price", "limit.fuel_price", "limit.energy_price", "limit.medicine_price", "limit.immigrants", "limit.military_training", "limit.market_share"];
    assert!(dead.iter().all(|k| linked.contains(&k.as_str())), "{dead:?}");
}

struct Pace { real: f64, hands: f64, work: f64, load: f64, wage: f64, tfp: f64, jobless: f64, natural: f64, inflation: f64, balance: f64 }

fn pace(e: &Engine, k: &str) -> Pace {
    let c = &e.world.country(id(k)).econ;
    let (x, m) = (&c.x, &c.m);
    let (used, all) = c.plants.iter().fold((0.0, 0.0), |a, p| { let v = p.capacity * data().industries[p.industry.i()].labor; (a.0 + v * p.utilization, a.1 + v) });
    let hands = e.world.country(id(k)).regions.iter().flat_map(|r| r.pop.ages.iter().skip(4).take(9).flatten()).sum();
    Pace { real: x.gdp_real_months.last().copied().unwrap_or(1.0), hands, work: c.plants.iter().map(|p| p.workers).sum(), load: used / all, wage: m.wage / m.cpi, tfp: if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 }, jobless: m.unemployment, natural: x.u_natural, inflation: m.inflation, balance: (m.revenue - m.spending) / m.gdp }
}

const BIG: [&str; 10] = ["POL", "CHN", "IND", "DEU", "USA", "JPN", "FRA", "GBR", "BRA", "KOR"];

#[test]
fn big_economies_start_near_potential() {
    let e = engine();
    let first = BIG.map(|k| pace(&e, k));
    let e = calm_after(36);
    let (mut bad, mut strict) = (vec![], vec![]);
    for (k, a) in BIG.iter().zip(&first) {
        let b = pace(&e, k);
        let hands = b.hands / a.hands;
        let growth = (b.real / a.real / hands).powf(1.0 / 3.0) - 1.0;
        let trend = (b.tfp / a.tfp).powf(1.0 / 3.0) - 1.0;
        let (work, load) = (b.work / a.work / hands, b.load - a.load);
        println!("{k} per person of working age: growth {:.1} trend {:.1} jobs {work:.3} capacity {load:+.3}", growth * 100.0, trend * 100.0);
        if (growth - trend).abs() > 0.009 || work < 0.975 || load.abs() > 0.02 { bad.push(k); }
        if (growth - trend).abs() > 0.008 || work < 0.985 || load.abs() > 0.02 { strict.push(k); }
    }
    println!("outside the strict threshold: {strict:?}");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn the_first_month_earns_what_the_opening_was_set_on() {
    let mut e = engine();
    let share = |e: &Engine| BIG.map(|k| { let x = &e.world.country(id(k)).econ.x; x.profits * 12.0 / x.gdp0 });
    let first = share(&e);
    months(&mut e, 1);
    let bad: Vec<String> = BIG.iter().zip(first.iter().zip(share(&e))).map(|(k, (a, b))| (k, b - a)).inspect(|(k, v)| println!("{k} profits {:+.2} of output", v * 100.0)).filter(|v| v.1 < -0.005).map(|(k, v)| format!("{k} {v:.4}")).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn states_of_the_union_open_on_their_recorded_deficits() {
    let (d, e) = (data(), engine());
    let bad: Vec<String> = e.world.countries.iter().filter(|c| c.in_bloc("EU")).filter_map(|c| {
        let [revenue, spending] = ni_economy::calib::budget(&d.countries[c.id.i()]);
        let off = (c.econ.m.spending - c.econ.m.revenue) / c.econ.m.gdp - (spending - revenue);
        (off.abs() > 0.004).then(|| format!("{} {off:+.4}", c.iso3))
    }).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn works_under_way_at_the_opening_finish_at_the_pace_of_growth() {
    for (lag, long) in [(8.0, false), (24.0, true), (36.0, true), (42.0, true)] {
        for grow in [0.0, 0.002, 0.005] {
            let stage = if long { lag / 2.0 } else { lag };
            let (mut building, mut fitting) = ni_economy::firms::standing(1.0, lag, long, grow);
            let (mut add, mut last): (f64, Option<f64>) = (1.0, None);
            for month in 1..=60 {
                building += add;
                let raised = building / stage;
                building -= raised;
                let done = if long { let v = fitting / stage; fitting += raised - v; v } else { raised };
                if let Some(was) = last { assert!((done / was - 1.0 - grow).abs() < 1e-9, "{lag} months, growth {grow}, month {month}: {was} then {done}"); }
                last = Some(done);
                add *= 1.0 + grow;
            }
        }
    }
}

#[test]
fn a_land_that_imports_its_fruit_and_fish_sees_no_shortage_of_them() {
    let price = |e: &Engine, k: &str, g: &str| { let c = &e.world.country(id(k)).econ; c.x.pd[data().good(g).i()] / c.m.cpi };
    let (first, last) = (engine(), calm_after(36));
    let mut bad = vec![];
    for k in ["POL", "DEU", "USA", "FRA", "GBR", "JPN"] {
        for g in ["fruit_veg", "fish"] {
            let rise = price(&last, k, g) / price(&first, k, g);
            println!("{k} {g} growers' price against the price level {rise:.3}");
            if (rise - 1.0).abs() > 0.15 { bad.push(format!("{k} {g} {rise:.3}")); }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
#[ignore]
fn ten_quiet_years_keep_wages_and_jobs() {
    let mut e = engine();
    e.paranoid = false;
    let hot = ["TUR", "ARG", "IRN", "IND"];
    let first = BIG.map(|k| pace(&e, k));
    let mut log: Vec<Vec<Pace>> = vec![];
    for _ in 0..10 { months(&mut e, 12); log.push(hot.iter().map(|k| pace(&e, k)).collect()); }
    let mut bad = vec![];
    for (k, a) in BIG.iter().zip(&first) {
        let b = pace(&e, k);
        let share = (b.wage / a.wage) / ((b.real / b.work) / (a.real / a.work));
        println!("{k} real wage {:.3} productivity {:.3} ratio {share:.3}", b.wage / a.wage, (b.real / b.work) / (a.real / a.work));
        if (share - 1.0).abs() > 0.08 { bad.push(format!("{k} wage share {share:.3}")); }
    }
    for (n, k) in hot.iter().enumerate() {
        let gap = log.iter().map(|y| y[n].jobless - y[n].natural).fold(0.0, f64::max);
        let falling = log.windows(2).filter(|w| w[0][n].inflation < 0.0 && w[1][n].inflation < 0.0).count();
        let hoard = log.iter().filter(|y| y[n].jobless > y[n].natural + 0.03).map(|y| y[n].balance).fold(-1.0, f64::max);
        println!("{k} unemployment above natural {:.1} years of deflation {falling} highest balance while unemployed {:.1} | {}", gap * 100.0, hoard * 100.0, log.iter().map(|y| format!("{:.1}/{:.1}/{:.1}", y[n].jobless * 100.0, y[n].inflation * 100.0, y[n].balance * 100.0)).collect::<Vec<_>>().join(" "));
        if gap > 0.1 { bad.push(format!("{k} unemployment {gap:.3}")); }
        if falling > 0 { bad.push(format!("{k} deflation")); }
        if hoard > 0.02 { bad.push(format!("{k} surplus {hoard:.3}")); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

fn prices_stay_calm(years: usize) {
    let mut e = engine();
    e.paranoid = false;
    let first = e.world.trade.world_price.clone();
    let mut log = vec![first.clone()];
    for _ in 0..years { months(&mut e, 12); log.push(e.world.trade.world_price.clone()); }
    let sd = |v: &[f64]| { let m = v.iter().sum::<f64>() / v.len() as f64; (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt() };
    let (mut bad, mut worst) = (vec![], vec![]);
    for g in 0..first.len() {
        if first[g] <= 0.0 { continue; }
        let step: Vec<f64> = log.windows(2).map(|w| (w[1][g] / w[0][g]).ln()).collect();
        let (low, high) = step.iter().fold((0.0f64, 0.0f64), |a, x| (a.0.min(*x), a.1.max(*x)));
        let (a, b) = step.split_at(years / 2);
        let (a, b) = (sd(a), sd(b));
        let line = format!("{} {:.2}..{:.2} sd {a:.3} -> {b:.3}", data().goods[g].id, low.exp(), high.exp());
        if low < 0.75f64.ln() || high > 1.4f64.ln() || b > (1.3 * a).max(0.06) { bad.push(line.clone()); }
        worst.push((high - low, line));
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, l) in worst.iter().take(8) { println!("{l}"); }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn world_prices_stay_calm_for_a_dozen_years() { prices_stay_calm(12); }

#[test]
#[ignore]
fn world_prices_stay_calm_for_a_generation() { prices_stay_calm(25); }

#[test]
fn old_starts_have_the_money_of_their_time() {
    let data = Arc::new(GameData::load_start(&GameData::locate(), 2000).unwrap());
    let mut e = Engine::new(data.clone(), vec![Box::new(Economy)], Box::new(Idle), 3, "pl");
    assert!(e.world.crypto.is_empty(), "cryptocurrency in 2000");
    let regime = |e: &Engine, iso: &str| e.world.country(data.find_country(iso).unwrap()).econ.x.cur.regime;
    for (iso, want) in [("BGR", FxRegime::Board), ("ARG", FxRegime::Board), ("CHN", FxRegime::Peg), ("POL", FxRegime::Float)] { assert_eq!(regime(&e, iso), want, "{iso}"); }
    for _ in 0..3 { e.step_month(&[]); }
    assert!(e.world.crypto.is_empty());
}

#[test]
fn ruined_and_occupied_countries_keep_finite_numbers() {
    let mut e = engine();
    let foe = id("RUS");
    let hurt = ["UKR", "LUX", "IRN", "KIR"];
    let sound = |e: &Engine, when: &str| for c in &e.world.countries {
        let x = &c.econ.x;
        for (k, v) in [("demand", &x.dem), ("prices", &x.pd), ("import", &x.mu), ("load", &x.load), ("occupancy", &x.busy), ("output", &x.output), ("investment", &x.capex_plan), ("government", &x.gov_plan)] { assert!(v.iter().all(|q| q.is_finite()), "{when}: {} {k}", c.iso3); }
        for (k, v) in [("GDP", c.econ.m.gdp), ("fx", c.econ.m.fx), ("cpi", c.econ.m.cpi), ("rate", c.econ.m.policy_rate), ("unemployment", c.econ.m.unemployment), ("idleness", x.idle)] { assert!(v.is_finite(), "{when}: {} {k}", c.iso3); }
    };
    for k in hurt { for r in &mut e.world.country_mut(id(k)).regions { r.occupied_by = Some(foe); r.damage = 1.0; } }
    for _ in 0..6 { e.step_month(&[]); sound(&e, "occupation"); }
    for k in hurt { for r in &mut e.world.country_mut(id(k)).regions { r.occupied_by = None; } }
    for _ in 0..4 { e.step_month(&[]); sound(&e, "liberation"); }
    for k in hurt { let c = e.world.country_mut(id(k)); c.econ.plants.clear(); for r in &mut c.regions { r.damage = 0.0; for g in &mut r.groups { g.size *= 1e-3; } } }
    for _ in 0..4 { e.step_month(&[]); sound(&e, "ruin"); }
}

#[test]
fn incomes_by_tenths_give_the_gini_of_the_state_and_nobody_less_than_nothing() {
    let people: Vec<(f64, f64)> = (1..=200).map(|i| (f64::from(i), 1.0)).collect();
    for gini in [0.2, 0.33, 0.6] {
        let t = ni_economy::view::tenths(&people, gini);
        assert!((t.iter().sum::<f64>() - 1.0).abs() < 1e-9 && t[0] > 0.0 && t.windows(2).all(|x| x[0] < x[1]), "{t:?}");
        let mut below = 0.0;
        let area: f64 = t.iter().map(|x| { let a = (2.0 * below + x) * 0.1; below += x; a }).sum();
        assert!((1.0 - area - gini).abs() < 0.02, "{gini}: {}", 1.0 - area);
    }
    assert!(ni_economy::view::tenths(&[], 0.3).is_empty());
}

#[test]
fn a_state_that_lives_on_other_revenue_does_not_take_it_from_those_without_wages() {
    let mut e = engine();
    months(&mut e, 2);
    for k in ["VAT", "TLS", "KIR", "MHL"] {
        let c = e.world.country(id(k));
        assert!(c.econ.x.other_rev > 0.1, "{k}: {}", c.econ.x.other_rev);
        for r in &c.regions {
            let old = &r.groups[GroupKind::Retirees as usize];
            let all: f64 = r.groups.iter().map(|g| g.size).sum();
            let mean = r.groups.iter().map(|g| g.size * g.income).sum::<f64>() / all;
            println!("{k} pensioner {:.0} mean {mean:.0}", old.income);
            assert!(old.income > 0.0, "{k}: a pensioner has {} a month where people have {mean}", old.income);
        }
    }
}

#[test]
fn support_for_a_budget_is_paid_by_the_donors_and_stops_with_them() {
    let mut e = engine();
    let setup = data().extra("nations/setup.json").unwrap();
    let want: f64 = setup["support"].as_array().unwrap().iter().map(|x| x["musd"].as_f64().unwrap()).sum::<f64>() / 12.0;
    let (ukr, deu) = (id("UKR"), id("DEU"));
    let month = |e: &Engine, c: CountryId, key: &str| { let x = &e.world.country(c).econ; x.x.month_budget.iter().filter(|v| v.0 == key).map(|v| v.1).sum::<f64>() / x.m.fx };
    let given = |e: &Engine| e.world.countries.iter().map(|c| month(e, c.id, "support_given")).sum::<f64>();
    let rest = e.world.country(ukr).econ.x.cur.transfers;
    println!("recorded {want:.0} received {:.0} given {:.0} rest {rest:?}", month(&e, ukr, "support_received"), given(&e));
    assert!((month(&e, ukr, "support_received") / want - 1.0).abs() < 0.01 && (given(&e) / want + 1.0).abs() < 0.01);
    let line = data().policy("spend_foreign_aid").i();
    e.world.country_mut(deu).policies[line] = 0.0;
    months(&mut e, 1);
    let (all, left) = (month(&e, ukr, "support_received"), setup["support"].as_array().unwrap().iter().find(|x| x["from"] == "DEU").unwrap()["musd"].as_f64().unwrap() / 12.0);
    assert_eq!(month(&e, deu, "support_given"), 0.0);
    assert!((all / (want - left) - 1.0).abs() < 0.03, "{all:.0} of {:.0}", want - left);
    e.world.diplomacy.treaties.retain(|t| t.pays.is_none());
    months(&mut e, 1);
    assert!(month(&e, ukr, "support_received") == 0.0 && given(&e) == 0.0);
}
