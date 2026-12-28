use ni_core::prelude::*;

fn price(w: &World, seller: CountryId, g: usize) -> f64 { let c = w.country(seller); c.econ.x.pd.get(g).copied().unwrap_or(0.0) / c.econ.m.fx.max(1e-9) * WEEKS_PER_YEAR }
fn rows(w: &World, buyer: CountryId, g: usize) -> impl Iterator<Item = (CountryId, f64)> + '_ {
    let i = buyer.i();
    let list = w.trade.shares.get(i).and_then(|s| s.get(g)).map_or(&[][..], |v| &v[..]);
    let plan = w.trade.plan.get(i).and_then(|s| s.get(g)).map_or(&[][..], |v| &v[..]);
    list.iter().zip(plan).map(move |(s, q)| (s.0, f64::from(*q)))
}
pub fn goods(w: &World) -> usize { w.trade.world_price.len() }
pub fn sale(w: &World, buyer: CountryId, seller: CountryId, g: usize) -> f64 { rows(w, buyer, g).find(|r| r.0 == seller).map_or(0.0, |r| r.1 * price(w, seller, g)) }
pub fn bought(w: &World, buyer: CountryId, g: usize) -> f64 { rows(w, buyer, g).filter(|r| r.1 > 0.0).map(|(s, q)| q * price(w, s, g)).sum() }
pub fn sold(w: &World, seller: CountryId, g: usize) -> f64 { w.country_ids().filter(|b| *b != seller).map(|b| sale(w, b, seller, g)).sum() }
pub fn would(w: &World, buyer: CountryId, seller: CountryId, g: usize) -> f64 {
    let list = w.trade.pref.get(buyer.i()).and_then(|s| s.get(g)).map_or(&[][..], |v| &v[..]);
    let all: f64 = list.iter().map(|p| f64::from(p.1)).sum();
    let ours = list.iter().find(|p| p.0 == seller).map_or(0.0, |p| f64::from(p.1));
    if ours > 0.0 { bought(w, buyer, g) * ours / all } else { 0.0 }
}
pub fn turnover(w: &World, c: CountryId) -> f64 { let m = &w.country(c).econ.m; ((m.exports + m.imports) / m.fx.max(1e-9)).max(1e-9) }
pub fn gdp(w: &World, c: CountryId) -> f64 { let m = &w.country(c).econ.m; (m.gdp / m.fx.max(1e-9)).max(1e-9) }

pub fn barred(w: &World, d: &GameData, by: CountryId, on: CountryId) -> f64 {
    let k = &w.country(on).iso3;
    let ops: Vec<&Option<String>> = w.country(by).measures.iter().filter_map(|m| match &m.op { LawOp::Embargo { country, good, on: true } if country == k => Some(good), _ => None }).collect();
    if ops.is_empty() { return 0.0; }
    let list: Vec<usize> = if ops.iter().any(|g| g.is_none()) { (0..goods(w)).collect() } else { ops.iter().filter_map(|g| g.as_deref().and_then(|g| d.find_good(g))).map(|g| g.i()).collect() };
    list.into_iter().map(|g| (would(w, by, on, g) - sale(w, by, on, g)).max(0.0) + (would(w, on, by, g) - sale(w, on, by, g)).max(0.0)).sum()
}
pub fn duties(w: &World, d: &GameData, by: CountryId, on: CountryId) -> f64 {
    let k = &w.country(on).iso3;
    let special: Vec<(Option<usize>, f64)> = w.country(by).measures.iter().filter_map(|m| match &m.op { LawOp::Tariff { country, good, rate } if country.as_ref().is_none_or(|c| c == k) => Some((good.as_deref().and_then(|g| d.find_good(g)).map(|g| g.i()), *rate)), _ => None }).collect();
    let free = w.diplomacy.treaty(by, on, TreatyKind::FreeTrade) || w.diplomacy.treaty(by, on, TreatyKind::CustomsUnion);
    let general = if free { 0.0 } else { w.country(by).policies[d.policy("tariff_general").i()] };
    (0..goods(w)).map(|g| { let rate = special.iter().filter(|s| s.0.is_none_or(|x| x == g)).map(|s| s.1).fold(general, f64::max); if rate > 0.0 { rate * sale(w, by, on, g) } else { 0.0 } }).sum()
}
