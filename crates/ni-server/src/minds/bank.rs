use super::Seat;
use ni_core::prelude::*;
use ni_economy::money::{CODES, fixed, governor, leader};
use ni_llm::{Request, prompts};

pub fn seats(w: &World, covers: impl Fn(&Country) -> bool) -> Vec<CountryId> {
    let mut codes: Vec<&str> = w.countries.iter().filter(|c| c.alive() && covers(c)).map(|c| c.currency.code.as_str()).collect();
    codes.sort_unstable();
    codes.dedup();
    let mut out: Vec<CountryId> = codes.into_iter().filter_map(|k| leader(w, k)).filter(|c| free(w, *c)).collect();
    out.sort_unstable();
    out
}
fn free(w: &World, c: CountryId) -> bool {
    let (k, x) = (w.country(c), &w.country(c).econ.x);
    !fixed(x.cur.regime) && !x.pd.is_empty() && x.cur.forced.is_none() && (x.cur.regime != FxRegime::Union || CODES.contains(&k.currency.code.as_str()))
}

fn tidy(r: f64) -> f64 { (r.max(0.0) * 1e4).round() / 1e4 }
fn at(action: &str, key: &str, rate: f64) -> Candidate { Candidate { action: action.into(), params: json!({"rate": rate}), value: Default::default(), key: key.into(), args: args! {"rate" => (rate * 1e4).round() / 1e2} } }

pub fn options(e: &Engine, c: CountryId) -> Vec<Candidate> {
    let rules = &MindRules::of(&e.data).bank;
    let k = &e.world.country(c).econ;
    let (now, staff) = (tidy(k.m.policy_rate), tidy(k.x.cur.next));
    let mut out = vec![at(STAFF, "minds.rate.staff", staff)];
    let moved = staff - now;
    let mut rates: Vec<f64> = rules.steps.iter().flat_map(|s| [now - s, now + s]).chain([now]).collect();
    if moved.abs() > rules.wide { rates.extend(rules.shares.iter().map(|s| now + s * moved)); }
    let mut rates: Vec<f64> = rates.into_iter().map(tidy).collect();
    rates.sort_by(f64::total_cmp);
    rates.dedup();
    out.extend(rates.into_iter().map(|r| at(RATE, if r == now { "minds.rate.hold" } else if r > now { "minds.rate.raise" } else { "minds.rate.cut" }, r)));
    out
}

pub fn briefing(e: &Engine, c: CountryId) -> Value {
    let (w, d, lang) = (&e.world, &e.data, &e.world.settings.lang);
    let me = Viewer { country: Some(c), omniscient: false };
    let k = w.country(c);
    let round = |x: f64| (x * 1e4).round() / 1e4;
    let v = e.query(me, "economy.monetary", &json!({})).unwrap_or_default();
    let (b, m) = (&v["bank"], &k.econ.m);
    let mut zone: Vec<&Country> = w.countries.iter().filter(|o| o.alive() && o.id != c && o.currency.code == k.currency.code && o.econ.x.cur.regime != FxRegime::Adopted).collect();
    zone.sort_by(|a, b| (b.econ.m.gdp / b.econ.m.fx).total_cmp(&(a.econ.m.gdp / a.econ.m.fx)));
    zone.truncate(MindRules::of(d).bank.zone);
    let name = |x: CountryId| w.name(d, EntityRef::Country(x), lang);
    let who = governor(w, c).map(|p| { let t = &w.person(p).traits; json!({"name": w.name(d, EntityRef::Person(p), lang), "stance": b["governor"]["stance_name"], "integrity": round(t.integrity), "courage": round(t.courage), "loyalty_to_the_government": b["governor"]["loyalty"]}) });
    json!({
        "date": format!("{}-{:02}", w.date.year(), w.date.month()), "currency": v["currency"]["name"], "governor": who,
        "inflation_target": b["target"], "inflation": b["inflation"], "expected_inflation": b["expected_inflation"], "policy_rate_now": round(m.policy_rate), "rate_proposed_by_staff": b["next_rate"], "how_staff_arrives_at_it": b["reasons"],
        "unemployment": round(m.unemployment), "growth": round(m.growth), "loan_rate": round(m.loan_rate), "bond_yield": round(m.bond_yield), "public_debt_to_gdp": round(m.debt / m.gdp.max(1e-9)), "months_in_government": w.date.months_since(k.politics.government.since),
        "independence_in_law": b["independence"], "credibility": b["credibility"], "pressure_from_the_government": b["pressure"], "promise_made": b["promise"], "exchange_rate_regime": v["regime"]["name"], "overvalued": v["regime"]["overvalued"], "attack_on_the_currency": v["regime"]["pressure"], "reserves_in_months_of_imports": v["reserves"]["months"],
        "last_months": {"policy_rate": v["history"]["policy_rate"], "inflation": v["history"]["inflation"], "exchange_rate": v["history"]["fx"]},
        "other_members_of_the_currency": zone.iter().map(|o| json!({"name": name(o.id), "inflation": round(o.econ.m.inflation), "unemployment": round(o.econ.m.unemployment)})).collect::<Vec<_>>(),
        "other_central_banks": CODES.iter().filter(|x| **x != k.currency.code).filter_map(|x| leader(w, x).map(|l| json!({"currency": x, "policy_rate": round(w.country(l).econ.m.policy_rate), "inflation": round(w.country(l).econ.m.inflation)}))).collect::<Vec<_>>(),
        "recent_events": ni_cabinet::public_news(w, &e.ctx(), c),
    })
}

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let (w, c, lang) = (&e.world, seat.country, &e.world.settings.lang);
    if !free(w, c) { return None; }
    let options = options(e, c);
    let staff = options[0].params["rate"].as_f64().unwrap_or_default();
    let round = |x: f64| (x * 1e4).round() / 1e2;
    let list = json!(options.iter().enumerate().map(|(i, o)| { let r = o.params["rate"].as_f64().unwrap_or_default(); json!({"option": i, "move": w.render(&e.data, lang, &o.key, &o.args), "rate_percent": round(r), "points_from_staff": round(r - staff)}) }).collect::<Vec<_>>());
    let k = w.country(c);
    let coin = if lang == "pl" { &k.currency.name_pl } else { &k.currency.name_en };
    let rules = MindRules::of(&e.data);
    let every = w.settings.minds.every(&e.data, MindKind::Bank);
    let q = prompts::bank(lang, coin, &w.name(&e.data, EntityRef::Country(c), lang), every, &briefing(e, c), &list, rules.answer_limit[&MindKind::Bank]);
    Some((governor(w, c).map_or(EntityRef::Country(c), EntityRef::Person), options, q))
}

pub fn rules(e: &Engine, c: CountryId) -> Vec<Candidate> { options(e, c).into_iter().take(1).collect() }
pub fn carry(e: &Engine, c: CountryId) -> Result<(), String> { if e.world.country(c).econ.x.cur.forced.is_some() { Err("a government order stands".into()) } else { Ok(()) } }
