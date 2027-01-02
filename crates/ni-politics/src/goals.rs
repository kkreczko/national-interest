use crate::{agenda, government, laws, mandate, parliament, tenure};
use ni_core::prelude::*;

pub const FIGURES: [&str; 12] = ["unemployment", "inflation", "growth", "balance_gdp", "debt_gdp", "gini", "trust", "capacity", "collection", "shadow_share", "energy_security", "prison_crowding"];

pub fn figure(w: &World, ctx: &Ctx, c: CountryId, topic: &str) -> Option<f64> {
    let (concept, _, item) = ctx.data.concepts.find(topic)?;
    let ask = CardAsk { viewer: Viewer { country: Some(c), omniscient: false }, concept, item: &item, subject: EntityRef::Country(c), country: c, sees: true, lang: "en" };
    ctx.systems.iter().find_map(|s| s.card(w, ctx, &ask)).and_then(|x| x.value).filter(|v| v.is_finite())
}
pub fn falls(data: &GameData, topic: &str) -> bool { data.concepts.find(topic).is_some_and(|x| x.1.good < 0) }
pub fn met(data: &GameData, topic: &str, now: f64, value: f64) -> bool { if falls(data, topic) { now <= value } else { now >= value } }
pub fn spread(w: &World, ctx: &Ctx, topic: &str) -> f64 {
    let mut v: Vec<f64> = w.countries.iter().filter(|x| x.alive() && x.full()).filter_map(|x| figure(w, ctx, x.id, topic)).collect();
    if v.is_empty() { return 0.0; }
    v.sort_by(f64::total_cmp);
    let usual = v[v.len() / 2];
    v.iter().map(|x| (x - usual).abs()).sum::<f64>() / v.len() as f64
}

pub fn ends(p: &Politics, date: Date) -> Date { p.next_election.filter(|n| n.months_since(date) > 6).unwrap_or(date.plus(p.term_months.max(24))) }
pub fn due(data: &GameData, p: &Politics, date: Date, to: Option<u8>) -> Date { if to.is_some() { date.plus(tenure::book(data).w.promise_months) } else { ends(p, date) } }

pub fn offers(w: &World, data: &GameData, c: CountryId, party: u8) -> Vec<Vec<LawOp>> {
    let co = w.country(c);
    let p = &co.politics;
    let lead = government::lead(p) == Some(party);
    let free = |ops: &[LawOp]| !p.pledges.iter().any(|y| y.kept.is_none() && matches!(&y.what, PledgeKind::Law { ops: old } if mandate::bearing(co, data, old, ops).is_some()));
    if lead { return government::points(co, data, w.date, party).into_iter().map(|op| vec![op]).filter(|x| free(x)).collect(); }
    if !p.governing(party) && !p.tenure.backers.contains_key(&party) { return vec![]; }
    agenda::wishes(w, data, c, party).into_iter().map(|x| x.ops).filter(|x| free(x)).collect()
}
pub fn same(data: &GameData, a: &[LawOp], b: &[LawOp]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|x| match x {
        (LawOp::SetPolicy { policy: p, value: v }, LawOp::SetPolicy { policy: q, value: u }) => p == q && data.find_policy(p).is_some_and(|i| parliament::near(data, i, *v, *u)),
        (x, y) => x == y,
    })
}

pub fn waiting(p: &Politics, to: Option<u8>) -> usize { p.pledges.iter().filter(|x| x.to == to && x.who.is_none() && x.kept.is_none()).count() }
fn room(data: &GameData, p: &Politics, to: Option<u8>) -> Result<(), String> {
    let (open, most) = (waiting(p, to), government::Vow::nation(data).open);
    if open < most { Ok(()) } else if to.is_none() { Err(format!("the nation is still waiting for {open} of your promises; it takes {most} at once")) } else { Err(format!("this party is still waiting for {open} of your promises; it takes {most} at once")) }
}

pub fn set(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Pledge, String> {
    let (data, c) = (ctx.data, cmd.actor);
    let p = &w.country(c).politics;
    let topic = cmd.str("figure")?;
    if !FIGURES.contains(&topic) { return Err("no goal can be set for this figure".into()); }
    let value = cmd.num("value")?;
    if p.pledges.iter().any(|x| x.kept.is_none() && matches!(&x.what, PledgeKind::Figure { figure, .. } if figure == topic)) { return Err("there is already a goal for this figure".into()); }
    room(data, p, None)?;
    let from = figure(w, ctx, c, topic).ok_or("this figure is not known yet")?;
    if met(data, topic, from, value) { return Err("the goal has to ask for more than there is today".into()); }
    let usual = spread(w, ctx, topic);
    if usual <= 0.0 { return Err("this figure is not known yet".into()); }
    let months = cmd.opt_num("months", 0.0).round() as i32;
    let due = if months > 0 { w.date.plus(months) } else { ends(p, w.date) };
    Ok(Pledge { to: None, who: None, what: PledgeKind::Figure { figure: topic.into(), value: laws::round(value, 4), from, weight: ((value - from).abs() / usual).min(1.0) }, made: w.date, due, kept: None })
}
pub fn adopt(w: &World, data: &GameData, c: CountryId, party: u8, ops: Vec<LawOp>) -> Result<Pledge, String> {
    let p = &w.country(c).politics;
    let to = Some(party).filter(|i| government::lead(p) != Some(*i));
    if to.is_some_and(|i| !p.governing(i) && !p.tenure.backers.contains_key(&i)) { return Err("this party neither governs with you nor keeps you in office".into()); }
    room(data, p, to)?;
    let ops = offers(w, data, c, party).into_iter().find(|x| same(data, x, &ops)).ok_or("this is not in the programme of the party, or the government already works on it")?;
    Ok(Pledge { to, who: None, what: PledgeKind::Law { ops }, made: w.date, due: due(data, p, w.date, to), kept: None })
}
pub fn open<'a>(p: &'a Politics, cmd: &Command) -> Result<(usize, &'a Pledge), String> {
    let k = cmd.num("goal")? as usize;
    p.pledges.get(k).filter(|x| x.kept.is_none() && x.who.is_none()).map(|x| (k, x)).ok_or("there is no such goal open".into())
}
pub fn start(c: &Country, data: &GameData, made: Date, policy: &str) -> Option<f64> {
    let old = c.politics.laws.iter().filter(|l| l.date >= made).flat_map(|l| &l.previous).find_map(|o| match o { LawOp::SetPolicy { policy: p, value } if p == policy => Some(*value), _ => None });
    old.or_else(|| Some(c.enacted(data, data.find_policy(policy)?)))
}
