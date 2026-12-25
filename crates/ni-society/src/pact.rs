use ni_core::prelude::*;
use EntityRef as E;

const USUAL: f64 = 0.0005;
const HEAD: f64 = 25.0;

fn income(c: &Country) -> f64 { (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0).max(200.0) }
fn usd(c: &Country) -> f64 { c.econ.m.gdp / c.econ.m.fx.max(1e-9) }
pub fn needy(c: &Country) -> f64 { (1.0 - (income(c) / 4500.0).ln().max(0.0) / 0.8).clamp(0.0, 1.0) }
fn giver(c: &Country) -> f64 { ((income(c) / 12_000.0).ln() / 1.2).clamp(0.0, 1.0) }

pub fn init(w: &mut World) {
    let now = w.date;
    let raised = w.countries.iter().map(|c| usd(c) * giver(c) * USUAL).sum::<f64>();
    let a = &mut w.plagues.accord;
    *a = HealthPact { members: w.countries.iter().filter(|c| c.alive()).map(|c| c.id).collect(), teeth: 0.25, fund: raised, raised, since: now, ..Default::default() };
}
pub fn doses(w: &World) -> f64 { let a = &w.plagues.accord; (0.02 + 0.35 * a.teeth * a.teeth + 0.12 * ((a.fund - a.raised) / a.raised.max(1.0)).clamp(-0.1, 2.0)).clamp(0.0, 0.7) }
pub fn gifts(w: &World) -> Vec<f64> {
    let a = &w.plagues.accord;
    let people: f64 = w.countries.iter().filter(|c| a.members.contains(&c.id)).map(|c| c.population() * needy(c)).sum::<f64>().max(1.0);
    let each = (a.fund - a.raised) * 1000.0 / people / HEAD;
    w.countries.iter().map(|c| if a.members.contains(&c.id) { (needy(c) * each).clamp(-0.35, 0.8) } else { -0.1 * needy(c) }).collect()
}
pub fn help(w: &World) -> Vec<crate::hunger::Help> {
    let a = &w.plagues.accord;
    let power = crate::hunger::world_table(w) * (a.fund / a.raised.max(1e-9)).clamp(0.0, 1.5);
    w.countries.iter().map(|c| { let needy = needy(c); crate::hunger::Help { needy, aid: if a.members.contains(&c.id) { power * (0.3 + 0.7 * needy) } else { 0.0 } } }).collect()
}
pub fn month(w: &mut World) {
    if !w.plagues.ready || w.plagues.accord.raised <= 0.0 { init(w); return; }
    let mut a = w.plagues.accord.clone();
    a.members.retain(|c| w.country(*c).alive());
    let weight = |c: CountryId| { let o = w.country(c); usd(o).max(1.0).powf(0.5) + o.population().powf(0.4) };
    let all: f64 = a.members.iter().map(|c| weight(*c)).sum::<f64>().max(1e-9);
    let wish: f64 = a.members.iter().map(|c| weight(*c) * (0.25 + a.wish.get(c).copied().unwrap_or(0.0)).clamp(0.0, 1.0)).sum::<f64>() / all;
    let joined = all / w.country_ids().filter(|c| w.country(*c).alive()).map(weight).sum::<f64>().max(1e-9);
    a.teeth += (wish * joined - a.teeth) / 9.0;
    let mut fund = 0.0;
    let gives: Vec<(CountryId, f64)> = a.members.iter().map(|c| (*c, a.give.get(c).copied().unwrap_or(0.0))).collect();
    for (c, extra) in gives {
        let o = w.country(c);
        fund += usd(o) * (giver(o) * USUAL).max(0.0);
        if extra <= 0.0 { continue; }
        let sum = extra * o.econ.m.gdp / 12.0;
        let paid = send(w, c, sum);
        fund += paid * 12.0;
    }
    let growth = w.countries.iter().map(|c| usd(c) * giver(c) * USUAL).sum::<f64>();
    a.raised += (growth - a.raised) / 24.0;
    a.fund += (fund - a.fund) / 6.0;
    w.plagues.accord = a;
}
pub fn hand(w: &mut World, from: CountryId, to: CountryId, usd: f64) -> f64 {
    let a = w.country_mut(from);
    let (gov, dealer, rate) = (a.econ.gov, a.econ.fx_dealer, a.econ.m.fx.max(1e-9));
    let sent = a.econ.ledger.pay(gov, dealer, usd * rate, Flow::ForeignAid) / rate;
    let b = w.country_mut(to);
    let (gov, dealer, rate) = (b.econ.gov, b.econ.fx_dealer, b.econ.m.fx.max(1e-9));
    let got = b.econ.ledger.pay(dealer, gov, sent * rate, Flow::ForeignAid);
    let people = b.population().max(1e-9);
    for r in &b.regions { if let Some(x) = r.econ.small_acc { b.econ.ledger.pay(gov, x, got * r.pop.total() / people, Flow::Program); } }
    sent
}
fn send(w: &mut World, from: CountryId, sum: f64) -> f64 {
    let fx = w.country(from).econ.m.fx.max(1e-9);
    let need: Vec<(CountryId, f64)> = w.countries.iter().filter(|c| c.id != from && c.alive() && needy(c) > 0.0 && w.plagues.accord.members.contains(&c.id)).map(|c| (c.id, c.population() * needy(c))).collect();
    let all: f64 = need.iter().map(|x| x.1).sum::<f64>().max(1e-9);
    let mut sent = 0.0;
    for (to, n) in need { sent += hand(w, from, to, sum / fx * n / all); }
    w.country_mut(from).econ.x.month_budget.push(("health_pact".into(), -sent * fx));
    sent
}

pub fn act(w: &mut World, c: CountryId, how: &str, budget: f64) {
    let a = &mut w.plagues.accord;
    match how {
        "join" => { a.members.insert(c); }
        "leave" => { a.members.remove(&c); a.give.remove(&c); a.wish.remove(&c); }
        "strengthen" => { let x = a.wish.entry(c).or_default(); *x = (*x + 0.35).min(0.75); }
        "weaken" => { let x = a.wish.entry(c).or_default(); *x = (*x - 0.2).max(-0.25); }
        _ => { if budget > 0.0 { a.give.insert(c, budget); } else { a.give.remove(&c); } }
    }
    let mut e = Event::new(&format!("pact.{how}"), if how == "leave" { 56.0 } else { 40.0 }).country(c).entity(E::Country(c)).args(args! {"country" => E::Country(c)});
    e.countries.extend(w.country_ids().filter(|o| *o != c && how == "leave"));
    w.emit(e);
}
pub fn view(w: &World, c: &Country, lang: &str, d: &GameData) -> Value {
    let a = &w.plagues.accord;
    let mut out: Vec<&Country> = w.countries.iter().filter(|o| o.alive() && !a.members.contains(&o.id)).collect();
    out.sort_by(|x, y| usd(y).total_cmp(&usd(x)));
    json!({"member": a.members.contains(&c.id), "members": a.members.len(), "teeth": a.teeth, "fund": a.fund, "fund_usual": a.raised, "doses_poor": doses(w), "our_wish": a.wish.get(&c.id).copied().unwrap_or(0.0), "our_money": a.give.get(&c.id).copied().unwrap_or(0.0), "outside": out.iter().take(12).map(|o| json!({"country": E::Country(o.id), "name": w.name(d, E::Country(o.id), lang)})).collect::<Vec<_>>()})
}
