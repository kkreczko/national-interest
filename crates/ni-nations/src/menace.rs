use crate::power::*;
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Book {
    pub parity: f64, pub horizon: f64, pub decay: f64, pub road: f64, pub inland: f64, pub friendly: f64,
    pub hostility: f64, pub habit: f64, pub claim: f64, pub answer: f64, pub record: f64, pub memory: f64,
    pub demand: [f64; 2], pub calm: [f64; 2], pub ready: [f64; 2], pub war: f64,
    pub hated: f64, pub cool_claim: f64, pub dead: f64, pub far: f64, pub arrives: [f64; 2], pub shown: [f64; 3],
}
pub fn book(d: &GameData) -> &'static Book { d.table(|d| serde_json::from_value(d.extra("nations/menace.json").expect("nations/menace.json")).expect("nations/menace.json")) }

pub struct Field { pub pride: [f64; 2], n: usize, pub near: Vec<BTreeSet<CountryId>>, at: Vec<Vec<Spot>>, coast: Vec<bool>, power: Vec<f64>, temper: Vec<f64>, habit: Vec<f64>, lent: Vec<bool>, claim: BTreeMap<(CountryId, CountryId), f64>, past: BTreeMap<(CountryId, CountryId), f64>, told: BTreeMap<(CountryId, CountryId), f64> }

#[derive(Clone, Copy, Debug, Default)]
pub struct Menace { pub land: bool, pub gap: f64, pub arrives: f64, pub ratio: f64, pub means: f64, pub nearness: f64, pub temper: f64, pub hostility: f64, pub habit: f64, pub claim: f64, pub record: f64, pub war: f64, pub total: f64 }

fn pair(a: CountryId, b: CountryId) -> (CountryId, CountryId) { (a.min(b), a.max(b)) }
type Spot = [f32; 3];
fn spots(c: &Country) -> Vec<Spot> { c.regions.iter().map(|r| { let (a, o) = (r.lat.to_radians(), r.lon.to_radians()); [(a.cos() * o.cos()) as f32, (a.cos() * o.sin()) as f32, a.sin() as f32] }).collect() }
impl Field {
    pub fn new(w: &World, d: &GameData) -> Field {
        let k = book(d);
        let n = w.countries.len();
        let fades = |since: Date| (-f64::from(w.date.months_since(since).max(0)) / 12.0 / k.memory).exp();
        let mut lent = vec![false; n * n];
        for t in w.diplomacy.treaties.iter().filter(|t| matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::BasingRights)) { for a in &t.members { for b in &t.members { if a != b { lent[a.i() * n + b.i()] = true; } } } }
        let mut claim: BTreeMap<(CountryId, CountryId), f64> = BTreeMap::new();
        let mut lay = |by: CountryId, on: CountryId, x: f64| if by != on { let v = claim.entry((by, on)).or_default(); *v = v.max(x); };
        for q in w.conflict.disputes.iter().filter(|q| q.kind != "backing") { lay(q.by, q.holder, q.weight); lay(q.holder, q.by, k.answer * q.weight); }
        for c in &w.territory.claims { let on = w.owner(c.region); lay(c.by, on, c.weight); lay(on, c.by, k.answer * c.weight); }
        let mut past: BTreeMap<(CountryId, CountryId), f64> = BTreeMap::new();
        let mut habit = vec![0.0f64; n];
        for x in &w.wars {
            let left = x.until.map_or(1.0, fades);
            for a in &x.attackers { for b in &x.defenders { let v = past.entry(pair(*a, *b)).or_default(); *v += left; } }
            if let Some(a) = x.attackers.first() { habit[a.i()] = 1.0 - (1.0 - habit[a.i()]) * (1.0 - left); }
        }
        for q in &w.conflict.disputes { *past.entry(pair(q.by, q.holder)).or_default() += (q.dead / k.dead).min(1.0) * q.last.map_or(0.0, fades); }
        let mut told: BTreeMap<(CountryId, CountryId), f64> = BTreeMap::new();
        for t in &w.diplomacy.threats { *told.entry((t.from, t.to)).or_default() += k.demand[usize::from(!matches!(t.action.as_str(), "war" | "nuclear"))] * fades(t.made); }
        Field { pride: spread(w, d), n, near: neighbors(w), at: w.countries.iter().map(spots).collect(), coast: w.countries.iter().map(|c| c.regions.iter().any(|r| r.coastal)).collect(), power: w.countries.iter().map(strength).collect(), temper: w.slots().map(|c| k.calm[0] + k.calm[1] * aggression(w, c)).collect(), habit, lent, claim, past, told }
    }
    pub fn gap(&self, a: CountryId, b: CountryId) -> f64 {
        let best = self.at[a.i()].iter().flat_map(|p| self.at[b.i()].iter().map(move |q| p[0] * q[0] + p[1] * q[1] + p[2] * q[2])).fold(-1.0f32, f32::max);
        f64::from(best.clamp(-1.0, 1.0).acos()) * 6371.0
    }
    pub fn claim(&self, by: CountryId, on: CountryId) -> f64 { self.claim.get(&(by, on)).copied().unwrap_or(0.0) }
    pub fn nearness(&self, w: &World, k: &Book, of: CountryId, to: CountryId) -> f64 {
        if self.near[of.i()].contains(&to) { return 1.0; }
        let p = w.country(of).military.projection;
        let alone = (-self.gap(of, to) * (1.0 - p).max(k.far) / k.horizon).exp();
        if self.near[to.i()].iter().any(|h| self.lent[of.i() * self.n + h.i()]) { alone.max(p) } else { alone }
    }
    pub fn power(&self, c: CountryId) -> f64 { self.power[c.i()] }
    pub fn arrival(&self, w: &World, k: &Book, from: CountryId, to: CountryId) -> f64 {
        if self.near[from.i()].contains(&to) { return 1.0; }
        let (gap, p) = (self.gap(from, to), w.country(from).military.projection);
        let coast = if self.coast[to.i()] { 1.0 } else { k.inland };
        let far = p * coast * (-gap / k.decay).exp();
        let hosts = self.near[to.i()].iter().filter(|h| self.lent[from.i() * self.n + h.i()]);
        let road = hosts.map(|h| if self.near[from.i()].contains(h) { (-gap / k.road).exp() } else { p }).fold(0.0, f64::max);
        far.max(road).clamp(k.arrives[0], k.arrives[1])
    }
    pub fn menace(&self, w: &World, d: &GameData, a: CountryId, b: CountryId) -> Menace {
        let k = book(d);
        let s = w.diplomacy.score(a, b);
        let mut m = Menace { land: self.near[a.i()].contains(&b), ..Default::default() };
        if a == b || s > k.friendly || !w.country(a).alive() || !w.country(b).alive() { return m; }
        m.gap = if m.land { 0.0 } else { self.gap(a, b) };
        let hostile = k.dislike(s);
        m.arrives = self.arrival(w, k, b, a);
        m.ratio = self.power[b.i()] * m.arrives / self.power[a.i()].max(1e-6);
        m.means = m.ratio / (k.parity + m.ratio) * (k.ready[0] + k.ready[1] * f64::from(w.country(b).military.mobilization));
        m.nearness = self.nearness(w, k, b, a);
        m.temper = self.temper[b.i()];
        m.hostility = k.hostility * hostile * m.nearness;
        m.habit = k.habit * hostile * m.nearness * self.habit[b.i()];
        m.claim = k.claim * self.claim(b, a) * (k.cool_claim + (1.0 - k.cool_claim) * hostile);
        m.record = k.record * (self.past.get(&pair(a, b)).copied().unwrap_or(0.0) + self.told.get(&(b, a)).copied().unwrap_or(0.0)).min(1.0);
        m.war = if at_war(w, a, b) { k.war } else { 0.0 };
        m.total = ((m.hostility + m.habit + m.claim + m.record).min(1.0) * m.means * m.temper + m.war).clamp(0.0, 1.0);
        m
    }
}
impl Book { pub fn dislike(&self, s: f64) -> f64 { ((self.friendly - s) / (self.friendly - self.hated)).clamp(0.0, 1.0) } }
impl Menace { pub fn before(&self) -> f64 { ((self.hostility + self.habit + self.claim).min(1.0) * self.means * self.temper).clamp(0.0, 1.0) } pub fn armed(&self) -> f64 { ((self.hostility + self.habit + self.claim + self.record).min(1.0) * self.temper + self.war).clamp(self.total, 1.0) } }
pub fn reached(w: &World, d: &GameData, f: &Field, a: CountryId, b: CountryId) -> f64 {
    let k = book(d);
    let ratio = f.power(b) * f.arrival(w, k, b, a) / f.power(a).max(1e-6);
    ratio / (k.parity + ratio)
}
fn spread(w: &World, d: &GameData) -> [f64; 2] {
    let all: Vec<f64> = w.country_ids().map(|c| crate::diplomacy::pride(w, d, c)).collect();
    let n = all.len().max(1) as f64;
    let mean = all.iter().sum::<f64>() / n;
    [mean, (all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt()]
}
pub fn settle(w: &mut World, d: &GameData) {
    let f = Field::new(w, d);
    for a in w.country_ids().collect::<Vec<_>>() { for b in w.country_ids().collect::<Vec<_>>() { if a != b { let t = f.menace(w, d, a, b).total; *w.diplomacy.threat_mut(a, b) = t; } } }
    crate::designs::settle(w, d);
}
pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    if ask.concept != "threat_from" { return None; }
    let (me, shown) = (ask.country, book(ctx.data).shown);
    let of = ask.item.parse::<u16>().ok().map(CountryId).filter(|c| c.i() < w.countries.len());
    let Some(b) = of else {
        let mut list: Vec<(f64, CountryId)> = w.country_ids().filter(|x| *x != me).map(|x| (w.diplomacy.threat(me, x), x)).filter(|x| x.0 > shown[0]).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut card = Card::of(list.first().map_or(0.0, |x| x.0));
        for (x, c) in list.into_iter().take(10) { card.facts.push(CardPart::new(w.name(ctx.data, EntityRef::Country(c), ask.lang), x).unit("percent0").topic(format!("threat_from/{}", c.0))); }
        if let Some(g) = w.diplomacy.guards.get(me.i()) { card = card.fact("#card.guard_now", w.country(me).policies[ctx.data.policy("spend_military").i()], "percent", "policy.spend_military").fact("#card.guard_want", g.want, "percent", "policy.spend_military"); }
        return Some(card.note("card.threat_top"));
    };
    if b == me { return None; }
    let f = Field::new(w, ctx.data);
    let m = f.menace(w, ctx.data, me, b);
    let intent = m.hostility + m.habit + m.claim + m.record;
    let k = m.means * m.temper * if intent > 1.0 { 1.0 / intent } else { 1.0 };
    let now = w.diplomacy.threat(me, b);
    let mut card = Card::of(now);
    for (name, x) in [("hostility", m.hostility * k), ("habit", m.habit * k), ("claim", m.claim * k), ("record", m.record * k), ("war", m.war)] { if x > shown[1] { card = card.part(&format!("#card.threat_{name}"), x, ""); } }
    if (now - m.total).abs() > shown[1] { card = card.part("#card.threat_lag", now - m.total, ""); }
    let guess = known_strength(w, ctx.data, ask.viewer.country.unwrap_or(me), b) / strength(w.country(me)).max(1e-6);
    card = card.fact("#card.army_ratio", guess, "percent0", "").fact("#card.threat_arrives", f.arrival(w, book(ctx.data), b, me), "percent0", "");
    card = if f.near[me.i()].contains(&b) { card.told("#card.threat_way", ctx.data.text(ask.lang, "card.threat_border").to_string(), "") } else { card.fact("#card.threat_km", (f.gap(me, b) / 10.0).round() * 10.0, "number", "") };
    card = card.fact("#card.threat_credibility", w.diplomacy.resolve[b.i()], "percent0", "").fact("#card.intel_quality", intel(w, me, b), "percent0", "");
    let guard: f64 = w.country_ids().filter(|x| *x != b && allied(w, me, *x)).map(|x| strength(w.country(x)) * reach(w, &f.near, x, me)).sum::<f64>() / strength(w.country(me)).max(1e-6);
    if guard > shown[2] { card = card.fact("#card.threat_allies", guard, "percent0", ""); }
    if w.diplomacy.score(me, b) > book(ctx.data).friendly { card = card.note("card.threat_friend"); }
    Some(card)
}
