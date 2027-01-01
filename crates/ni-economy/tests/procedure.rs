use ni_core::laws::{LawOp, Measure};
use ni_core::prelude::*;
use ni_economy::{Economy, procedure};
use std::sync::Arc;

fn engine(months: usize) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    for _ in 0..months { e.step_month(&[]); }
    (d, e)
}
fn seen(e: &Engine, id: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key && x.countries.contains(&id)).count() }
fn session(e: &mut Engine, d: &GameData, month: u32) { let y = e.world.date.year(); e.world.date = Date::new(if e.world.date.month() < month { y } else { y + 1 }, month); procedure::month(d, &mut e.world); }
fn path(e: &mut Engine, id: CountryId) -> &mut Procedure { e.world.country_mut(id).econ.x.fiscal.procedure.as_mut().unwrap() }
fn stray(e: &mut Engine, id: CountryId, by: f64) { let p = path(e, id); p.from -= by; p.path -= by * p.base; }
fn balance(e: &mut Engine, id: CountryId, deficit: f64) { let m = &mut e.world.country_mut(id).econ.m; m.revenue = m.spending - deficit * m.gdp; e.world.country_mut(id).econ.x.fiscal.now = deficit; }

#[test]
fn the_states_on_record_start_under_the_procedure() {
    let (d, e) = engine(2);
    let r = procedure::rules(&d);
    let listed = &r.open["2027"];
    for c in &e.world.countries {
        let p = c.econ.x.fiscal.procedure.as_ref();
        assert_eq!(p.is_some(), listed.contains_key(&c.iso3), "{}", c.iso3);
        if let Some(p) = p { assert!(p.due == Date::new(listed[&c.iso3].due, 12) && p.pace >= r.step, "{} {p:?}", c.iso3); }
    }
}

#[test]
fn a_state_with_its_own_currency_loses_funds_and_is_never_fined() {
    let (d, mut e) = engine(2);
    let r = procedure::rules(&d);
    let id = d.find_country("POL").unwrap();
    balance(&mut e, id, 0.09);
    stray(&mut e, id, 0.05);
    session(&mut e, &d, 7);
    assert_eq!(seen(&e, id, "procedure_failed"), 1);
    assert_eq!(seen(&e, id, "procedure_held"), 1);
    let p = path(&mut e, id).clone();
    assert!(p.failures == 1 && !p.notice && !p.fined && p.holds == Some(Date::new(2028, 1)) && p.paying == [0.0; 2], "{p:?}");
    assert!((p.held - (r.held[0] * r.funds["POL"]).min(r.held[1])).abs() < 1e-12 && p.stake == p.held);
    stray(&mut e, id, 0.05);
    session(&mut e, &d, 1);
    let p = path(&mut e, id).clone();
    assert!(p.failures == 2 && !p.fined && p.paying[1] == p.held, "{p:?}");
    e.step_month(&[]);
    let c = e.world.country(id);
    let paid = c.econ.x.budget.spending.iter().find(|b| b.key == "union_held").map_or(0.0, |b| 12.0 * b.month / c.econ.m.gdp);
    assert!((paid - p.held).abs() < 0.1 * p.held, "{paid} {}", p.held);
}

#[test]
fn a_euro_state_is_fined_only_when_the_ministers_have_no_deficits_of_their_own() {
    let (d, mut e) = engine(2);
    let id = d.find_country("FRA").unwrap();
    for month in [7, 1] {
        balance(&mut e, id, 0.09);
        stray(&mut e, id, 0.05);
        session(&mut e, &d, month);
    }
    assert_eq!((seen(&e, id, "procedure_notice"), seen(&e, id, "procedure_spared"), seen(&e, id, "procedure_fine")), (1, 1, 0));
    let others: Vec<CountryId> = e.world.countries.iter().filter(|c| c.id != id && c.in_bloc("EU")).map(|c| c.id).collect();
    for o in others { balance(&mut e, o, 0.01); e.world.country_mut(o).econ.x.fiscal.procedure = None; }
    stray(&mut e, id, 0.05);
    session(&mut e, &d, 7);
    assert_eq!(seen(&e, id, "procedure_fine"), 1);
    let p = path(&mut e, id).clone();
    assert!(p.fined && (p.paying[0] - 2.0 * procedure::rules(&d).fine).abs() < 1e-12);
    stray(&mut e, id, -0.2);
    session(&mut e, &d, 1);
    assert!(!path(&mut e, id).fined && seen(&e, id, "procedure_back") == 1);
}

#[test]
fn a_law_that_limits_the_deficit_counts_as_action() {
    let (d, mut e) = engine(2);
    let id = d.find_country("POL").unwrap();
    balance(&mut e, id, 0.09);
    stray(&mut e, id, 0.05);
    let since = e.world.date;
    let op = LawOp::Limit { matter: "deficit".into(), label: String::new(), who: String::new(), min: None, max: Some(0.03), on: true, months: 24 };
    let cause = e.world.cause(Some(id), "cause.procedure", Default::default(), false);
    e.world.country_mut(id).measures.push(Measure { op, since, until: None, cause });
    session(&mut e, &d, 7);
    assert_eq!(seen(&e, id, "procedure_failed"), 0);
}

#[test]
fn it_closes_under_the_limit_and_opens_above_it() {
    let (d, mut e) = engine(2);
    let (pol, nld, gbr) = (d.find_country("POL").unwrap(), d.find_country("NLD").unwrap(), d.find_country("GBR").unwrap());
    balance(&mut e, pol, 0.025);
    balance(&mut e, nld, 0.06);
    balance(&mut e, gbr, 0.09);
    session(&mut e, &d, 7);
    assert!(e.world.country(pol).econ.x.fiscal.procedure.is_none() && seen(&e, pol, "procedure_closed") == 1);
    assert_eq!(seen(&e, nld, "procedure_open"), 1);
    let p = path(&mut e, nld).clone();
    assert!((p.pace * f64::from(p.due.months_since(p.set)) / 12.0 - 0.03).abs() < 1e-9, "{p:?}");
    assert!(e.world.country(gbr).econ.x.fiscal.procedure.is_none(), "a state outside the Union is not judged by it");
}

fn months_of(e: &mut Engine, d: &GameData, id: CountryId, n: usize, change: impl Fn(&mut Country)) -> f64 {
    for _ in 0..n { change(e.world.country_mut(id)); e.world.date = e.world.date.plus(1); procedure::month(d, &mut e.world); }
    path(e, id).gap
}

#[test]
fn a_better_year_does_not_make_a_state_stray_and_a_higher_tax_buys_room() {
    let (d, mut e) = engine(2);
    let r = procedure::rules(&d);
    let id = d.find_country("POL").unwrap();
    let save = e.save().unwrap();
    let mut again = || Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &save).unwrap();
    let plain = months_of(&mut e, &d, id, 4, |_| {});
    let boom = months_of(&mut again(), &d, id, 4, |c| { c.econ.m.unemployment *= 0.97; c.econ.m.revenue *= 1.01; let k = c.econ.x.budget.spending.iter_mut().find(|i| i.key == "unemployment").unwrap(); k.year *= 0.97; });
    assert!((boom - plain).abs() < 1e-3, "{boom} {plain}");
    let vat = d.policy("vat").i();
    let taxed = months_of(&mut again(), &d, id, 4, |c| c.policies[vat] = 0.28);
    assert!(taxed < plain - 0.003, "{taxed} {plain}");
    let mut e = again();
    let y = e.world.country(id).econ.m.gdp;
    let spends = months_of(&mut e, &d, id, 1, |c| c.econ.x.budget.spending.iter_mut().find(|i| i.key == "administration").unwrap().year += 0.01 * y);
    let one = months_of(&mut again(), &d, id, 1, |_| {});
    assert!((spends - one - 0.01).abs() < 1e-6 && r.over < 0.01, "{spends} {one}");
}

#[test]
fn what_one_member_loses_the_others_get() {
    let (d, mut e) = engine(2);
    let (pol, fra) = (d.find_country("POL").unwrap(), d.find_country("FRA").unwrap());
    let now = e.world.date;
    let p = path(&mut e, pol);
    (p.holds, p.held) = (Some(now), 0.002);
    path(&mut e, fra).fined = true;
    e.step_month(&[]);
    let line = |c: CountryId, key: &str| { let c = e.world.country(c); c.econ.x.budget.spending.iter().find(|b| b.key == key).map_or(0.0, |b| b.month / c.econ.m.fx) };
    let (held, fine) = (line(pol, "union_held"), line(fra, "union_fine"));
    let got = |c: &Country| c.econ.x.month_budget.iter().filter(|x| x.0 == "eu_funds").map(|x| x.1 / c.econ.m.fx).sum::<f64>();
    let all: f64 = e.world.countries.iter().map(got).sum();
    println!("funds held from Poland {held:.1}, fine of France {fine:.1}, the others got {all:.1} million dollars in the month");
    assert!(held > 0.0 && fine > 0.0 && (all / (held + fine) - 1.0).abs() < 0.02);
    for c in &e.world.countries {
        let due = (procedure::member(c) && c.id != pol || procedure::euro(c) && c.id != fra) && c.alive();
        assert_eq!(got(c) > 0.0, due, "{}", c.iso3);
        c.econ.ledger.check().unwrap();
    }
}
