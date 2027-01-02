use crate::{agenda, government, parliament};
use EntityRef as E;
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
pub struct Rules { pub investiture: String, pub motion: String, pub absolute: bool, pub signatures: f64, pub pause: i32, pub dissolve: String, pub share: f64, pub guard: i32, pub talks: i32, pub budget: String, pub wartime: String }
#[derive(Clone, Debug, Deserialize)]
pub struct Bring { pub petition: f64, pub bring: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Veto { pub moot: f64, pub unsure: f64, pub spent: f64, pub memory: i32, pub routine: f64, pub popular: f64, pub guess: f64, pub standing: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Weights {
    pub court: Bring, pub office: f64, pub horizon: f64, pub policy: f64, pub near: f64, pub votes: f64, pub bare: BTreeMap<String, f64>, pub calm: f64, pub share_out: f64, pub settle: f64, pub slump: f64, pub fear: f64, pub rival: f64, pub credit: f64, pub sore: f64, pub taint: f64, pub liking: f64, pub ease: f64, pub bond: f64, pub rupture: f64, pub spare: f64, pub truce: f64, pub temper: f64,
    pub walk: f64, pub wound: f64, pub fade: f64, pub kept: f64, pub broken: f64, pub word: [f64; 2], pub promise_months: i32,
    pub oppose: BTreeMap<String, f64>, pub far: f64, pub oppose_far: f64, pub oppose_liking: f64, pub oppose_mood: f64, pub oppose_fear: f64, pub oppose_gain: f64, pub accord: f64, pub leak: f64, pub vote_no: f64, pub vote_yes: f64,
    pub honeymoon: i32, pub close: i32, pub gesture: [f64; 3], pub deal: f64, pub bargain: f64,
    pub talk: f64, pub patience: f64, pub viable: f64, pub repeat: i32, pub refusals: u32, pub president_lead: f64, pub president_rest: i32, pub snap_gain: f64,
    pub accord_step: f64, pub terms: u32, pub hurt: f64, pub union: i32, pub veto: Veto, pub renew: i32, pub aid: f64, pub martial: i32, pub campaign: i32, pub stray: [f64; 2],
}
#[derive(Clone, Debug, Deserialize)]
struct Raw { rules: BTreeMap<String, Value>, weights: Weights }
pub struct Book { rules: BTreeMap<String, Rules>, usual: Rules, pub w: Weights }

pub fn book(d: &GameData) -> &Book {
    d.table(|d| {
        let raw: Raw = serde_json::from_value(d.extra("politics/cabinets.json").expect("missing data/politics/cabinets.json")).unwrap_or_else(|e| panic!("data/politics/cabinets.json: {e}"));
        let base = raw.rules["default"].clone();
        let of = |v: &Value| { let mut x = base.clone(); if let (Some(a), Some(b)) = (x.as_object_mut(), v.as_object()) { a.extend(b.clone()); } serde_json::from_value::<Rules>(x).unwrap_or_else(|e| panic!("data/politics/cabinets.json: {e}")) };
        Book { usual: of(&base), rules: raw.rules.iter().filter(|x| x.0 != "default").map(|(k, v)| (k.clone(), of(v))).collect(), w: raw.weights }
    })
}
pub fn rules<'a>(d: &'a GameData, c: &Country) -> &'a Rules { let b = book(d); b.rules.get(&c.iso3).unwrap_or(&b.usual) }

pub fn runs(p: &Politics) -> bool { p.regime.needs_majority() && !p.parties.is_empty() && p.seats_total > 0 }
pub fn left(p: &Politics, now: Date) -> i32 { p.next_election.map_or(48, |d| d.months_since(now)).max(0) }
pub fn line(p: &Politics, set: &[u8]) -> Views {
    let Some(l) = set.first().map(|i| p.parties[*i as usize].views) else { return p.center };
    let n: f64 = set.iter().map(|i| p.parties[*i as usize].seats as f64).sum::<f64>().max(1.0);
    std::array::from_fn(|k| 0.5 * l[k] + 0.5 * set.iter().map(|i| { let q = &p.parties[*i as usize]; q.views[k] * q.seats as f64 }).sum::<f64>() / n)
}
pub fn gain(p: &Politics, i: u8) -> f64 {
    let q = &p.parties[i as usize];
    let s = q.seats as f64 / p.seats_total.max(1) as f64;
    ((q.polls - s) / s.max(0.02)).clamp(-1.0, 1.0)
}
fn swing(co: &Country, i: u8) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in co.regions.iter().flat_map(|r| &r.groups) { let x = g.party_support.get(i as usize).copied().unwrap_or(0.0); n += g.size * x; s += g.size * x * (1.0 - x) * 2.4 * 0.7 * (0.5 - g.approval); }
    s / n.max(1e-9)
}

pub const BOTH: [&str; 11] = ["accord", "credit", "election", "leaders", "mood", "partner", "policy", "relation", "rival", "temper", "votes"];
pub fn word(part: &(&'static str, f64)) -> String { if part.1 < 0.0 && BOTH.contains(&part.0) { format!("why.tenure.stay.{}", part.0) } else { format!("why.tenure.{}", part.0) } }
pub struct Case { pub value: f64, pub parts: Vec<(&'static str, f64)> }
impl Case { pub fn top(&self) -> &'static str { self.parts.iter().filter(|x| !matches!(x.0, "rupture" | "office" | "truce")).max_by(|a, b| a.1.total_cmp(&b.1)).map_or("policy", |x| x.0) }
    pub fn main(&self) -> String { let k = self.top(); word(self.parts.iter().find(|x| x.0 == k).unwrap_or(&("policy", 0.0))) }
}

pub fn case(w: &World, data: &GameData, c: CountryId, i: u8, rival: Option<&[u8]>) -> Case {
    let co = w.country(c);
    let p = &co.politics;
    let k = &book(data).w;
    let q = &p.parties[i as usize];
    let set = &p.government.coalition;
    let need = government::majority(p) as f64;
    let seats = (p.coalition_seats() + if p.governing(i) { 0 } else { q.seats }) as f64;
    let time = left(p, w.date) as f64;
    let pivotal = seats >= need && seats - (q.seats as f64) < need;
    let far = view_distance(&q.views, &line(p, set));
    let books = p.tenure.books.get(&i);
    let bold = government::valid(w, c, q.leader).map_or(0.0, |h| { let t = &w.person(h).traits; 0.5 * (t.courage + t.ambition) - t.loyalty.max(0.0) * 0.5 - 0.25 });
    let slump = ((q.vote - q.polls) / q.vote.max(0.02)).clamp(-0.5, 1.0);
    let head = set.first().map(|l| &p.parties[*l as usize]);
    let near = 1.0 - (time / k.near).min(1.0);
    let mut parts = vec![
        ("office", -k.office * (need / seats.max(1.0)).min(1.5) * (0.25 + 0.75 * (time / k.horizon).min(1.0))),
        ("policy", k.policy * (far - 0.12)),
        ("votes", k.votes * swing(co, i) * (0.5 + 0.5 * near) * (w.date.months_since(p.government.since) as f64 / k.settle).clamp(0.0, 1.0) + k.slump * slump),
        ("credit", -held(k, books.map_or(0.0, |b| b.credit))),
        ("pledges", k.sore * books.map_or(0.0, |b| b.sore)),
        ("scandal", k.taint * (head.map_or(0.0, |l| l.taint) + 0.5 * co.services.pressure.scandal)),
        ("relation", -k.liking * (q.relation - k.ease)),
        ("rupture", -k.rupture * if pivotal { 1.0 } else { k.spare }),
        ("temper", k.temper * bold),
    ];
    if let Some(l) = set.first() { parts.push(("leaders", -k.bond * crate::parties::bond(w, data, q.leader, p.parties[*l as usize].leader))); }
    match rival { Some(r) if r.contains(&i) => parts.push(("rival", k.rival * (0.25 + far - view_distance(&q.views, &line(p, r))).max(0.0))), _ if pivotal => parts.push(("election", k.fear * gain(p, i) * 0.5)), _ => {} }
    if p.pledges.iter().any(|x| x.to == Some(i) && x.kept.is_none()) { parts.push(("truce", -k.truce)); }
    if let Some(a) = p.tenure.accords.get(&i).filter(|a| a.abs() > 0.01) { parts.push(("accord", k.accord * a)); }
    let value = parts.iter().map(|x| x.1).sum();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    Case { value, parts }
}

pub fn rival(p: &Politics, k: &Weights) -> Option<(f64, Vec<u8>)> {
    let now = p.government.coalition.first().copied()?;
    let mut ids: Vec<u8> = (0..p.parties.len() as u8).filter(|i| *i != now && { let q = &p.parties[*i as usize]; q.seats > 0 && !q.banned }).collect();
    ids.sort_by_key(|i| (std::cmp::Reverse(p.parties[*i as usize].seats), *i));
    ids.truncate(9);
    let need = government::majority(p);
    let seat = |i: u8| p.parties[i as usize].seats;
    if ids.iter().map(|i| seat(*i)).sum::<u32>() < need { return None; }
    let mine = line(p, &p.government.coalition);
    let mut best: Option<(f64, Vec<u8>)> = None;
    for mask in 1u32..(1 << ids.len()) {
        let mut sum = 0;
        for (b, i) in ids.iter().enumerate() { if mask >> b & 1 == 1 { sum += seat(*i); } }
        if sum < need { continue; }
        let set: Vec<u8> = ids.iter().enumerate().filter(|(b, _)| mask >> b & 1 == 1).map(|x| *x.1).collect();
        if set.iter().any(|i| sum - seat(*i) >= need) { continue; }
        let to = line(p, &set);
        let mut score = 0.75 - 0.05 * (set.len() as f64 - 1.0);
        let mut spread: f64 = 0.0;
        for a in &set { for b in &set { spread = spread.max(view_distance(&p.parties[*a as usize].views, &p.parties[*b as usize].views)); } }
        score -= 1.35 * spread;
        let outcasts = set.iter().filter(|i| p.parties[**i as usize].outcast).count();
        if outcasts > 0 && outcasts < set.len() { score -= 0.7; }
        for i in &set {
            let q = &p.parties[*i as usize];
            let better = view_distance(&q.views, &mine) - view_distance(&q.views, &to);
            score += (if p.governing(*i) { better - 0.1 - 0.3 * q.relation.max(0.0) } else { 0.1 + better + k.accord * p.tenure.accords.get(i).copied().unwrap_or(0.0) }) / set.len() as f64;
        }
        if best.as_ref().is_none_or(|b| score > b.0 + 1e-12) { best = Some((score, set)); }
    }
    best.filter(|b| b.0 > k.viable)
}

pub fn stance(p: &Politics, k: &Weights, i: u8, mine: &Views) -> f64 {
    let q = &p.parties[i as usize];
    k.oppose.get("trust").copied().unwrap_or(0.0) + k.oppose_far * (view_distance(&q.views, mine) - k.far) - k.oppose_liking * q.relation + k.oppose_mood * (0.45 - p.approval) + k.oppose_fear * gain(p, i).min(0.4) + k.accord * p.tenure.accords.get(&i).copied().unwrap_or(0.0)
}
pub struct Cost { pub why: &'static str, pub of: Option<u8>, pub value: f64 }
pub struct Wish { pub ops: Vec<LawOp>, pub worth: Vec<f64> }
pub struct Answer { pub laws: Vec<usize>, pub open: Vec<usize>, pub price: usize, pub refusal: Option<Cost>, pub short: f64 }
pub struct Round<'a> { pub wishes: &'a [Vec<Wish>], pub terms: u32, pub patience: f64 }
pub fn round<'a>(p: &Politics, k: &Weights, wishes: &'a [Vec<Wish>], months: i32) -> Round<'a> { Round { wishes, terms: k.terms.min(1 + months.max(0) as u32), patience: (months as f64 + 1.5 * p.tenure.failed as f64) * k.patience } }
pub fn wishes(w: &World, data: &GameData, c: CountryId) -> Vec<Vec<Wish>> {
    let p = &w.country(c).politics;
    (0..p.parties.len() as u8).map(|i| {
        let q = &p.parties[i as usize];
        if q.seats == 0 || q.banned { return vec![]; }
        agenda::wishes(w, data, c, i).into_iter().map(|x| x.ops).filter(|o| !o.iter().all(|y| parliament::in_force(w.country(c), data, y)))
            .map(|ops| { let worth = p.parties.iter().enumerate().map(|(j, x)| parliament::ideology(w, data, c, &ops, &x.views, Some(j as u8))).collect(); Wish { ops, worth } }).collect()
    }).collect()
}
pub fn costs(p: &Politics, k: &Weights, set: &[u8], i: u8, mine: &Views) -> Vec<Cost> {
    let q = &p.parties[i as usize];
    let others: Vec<u8> = set.iter().copied().filter(|x| *x != i).collect();
    let cost = |why, value| Cost { why, of: None, value };
    let again = government::lead(p).is_some_and(|l| others.first() == Some(&l));
    let mut list = vec![cost("policy", k.policy * (view_distance(&q.views, mine) - 0.12)), cost("relation", if again { -k.liking * (q.relation - k.ease).min(0.0) } else { 0.0 }), cost("election", k.fear * gain(p, i))];
    let head = others.first().map_or(0.0, |l| p.parties[*l as usize].polls);
    if contender(p, &others) == Some(i) { list.push(cost("claim", k.office * q.polls / (q.polls + head).max(1e-9))); }
    let shame: Vec<(u8, f64)> = others.iter().map(|j| (*j, strayed(k, &q.core, &p.parties[*j as usize].views))).collect();
    let all: f64 = shame.iter().map(|x| x.1).sum();
    if all > 0.0 { list.extend(shame.iter().map(|(j, x)| Cost { why: "with", of: Some(*j), value: k.oppose_fear * (1.0 - (-all).exp()) * x / all })); }
    list
}
pub fn answer(p: &Politics, k: &Weights, x: &Round, set: &[u8], i: u8, mine: &Views) -> Answer {
    let list = costs(p, k, set, i, mine);
    let will = k.office - list.iter().map(|x| x.value).sum::<f64>() + x.patience;
    let step = k.accord * k.accord_step;
    let price = (-will / step).ceil().max(0.0) as usize;
    let open: Vec<usize> = x.wishes.get(i as usize).into_iter().flatten().enumerate().filter(|(_, y)| set.iter().all(|j| *j == i || -y.worth[*j as usize] <= y.worth[i as usize])).map(|y| y.0).collect();
    let paid = open.len().min(x.terms as usize);
    let refusal = if price > x.terms as usize { list.into_iter().max_by(|a, b| a.value.total_cmp(&b.value)) } else if price > open.len() { Some(Cost { why: "laws", of: None, value: 0.0 }) } else { None };
    let laws = open[..price.min(open.len())].to_vec();
    Answer { laws, open, price, refusal, short: (-will - step * paid as f64).max(0.0) }
}
pub fn agree(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, laws: Vec<Vec<LawOp>>) {
    if laws.is_empty() { return; }
    let count = laws.len();
    promise(w, &book(ctx.data).w, c, i, laws);
    let f = government::weight(w.country(c));
    let (me, leader) = (E::Party(c, i), government::leader_name(w, c));
    w.emit(Event::new("politics.partner_terms", 50.0 * f).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "leader" => leader, "count" => count}));
}
fn promise(w: &mut World, k: &Weights, c: CountryId, i: u8, laws: Vec<Vec<LawOp>>) {
    let now = w.date;
    for (n, ops) in laws.into_iter().enumerate() { w.country_mut(c).politics.pledges.push(Pledge { to: Some(i), who: None, what: PledgeKind::Law { ops }, made: now, due: now.plus(k.promise_months * (n as i32 + 1)), kept: None }); }
}
pub fn strayed(k: &Weights, core: &Views, to: &Views) -> f64 { k.stray[0] * (view_distance(core, to) - k.stray[1]).max(0.0) }
fn contender(p: &Politics, set: &[u8]) -> Option<u8> {
    (0..p.parties.len() as u8).filter(|i| !set.contains(i)).filter(|i| { let q = &p.parties[*i as usize]; q.seats > 0 && !q.banned && !q.outcast }).max_by(|a, b| p.parties[*a as usize].polls.total_cmp(&p.parties[*b as usize].polls).then(b.cmp(a)))
}
pub fn price_of_backing(p: &Politics, k: &Weights, set: &[u8], i: u8, mine: &Views) -> [(&'static str, f64); 2] {
    let q = &p.parties[i as usize];
    let lost = 1.0 - (-strayed(k, &q.core, mine)).exp();
    let head = set.first().map_or(0.0, |l| p.parties[*l as usize].polls);
    let claim = if contender(p, set) == Some(i) { q.polls / (q.polls + head).max(1e-9) } else { 0.0 };
    [("desert", k.oppose_fear * lost), ("claim", k.office * claim)]
}
pub struct Backers { pub list: Vec<(u8, u32)>, pub holds: bool }
pub fn backers(p: &Politics, r: &Rules, k: &Weights, set: &[u8], signed: &[u8], terms: u32) -> Backers {
    let mine = line(p, set);
    let own: u32 = set.iter().map(|i| p.parties[*i as usize].seats).sum();
    let step = k.accord * k.accord_step;
    let (mut against, mut open) = (0u32, vec![]);
    let given: u32 = signed.iter().map(|i| p.parties[*i as usize].seats).sum();
    for (i, q) in p.parties.iter().enumerate().filter(|(i, q)| q.seats > 0 && !q.banned && !set.contains(&(*i as u8)) && !signed.contains(&(*i as u8))) {
        let lean = stance(p, k, i as u8, &mine);
        let whole = lean + price_of_backing(p, k, set, i as u8, &mine).iter().map(|x| x.1).sum::<f64>();
        let price = ((whole + k.vote_yes) / step).ceil().max(1.0) as u32;
        if lean > k.vote_no { against += q.seats; }
        if !q.outcast && price <= terms { open.push((whole, lean, price, q.seats, i as u8)); }
    }
    open.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.4.cmp(&b.4)));
    let (mut support, mut list) = (own + given, vec![]);
    let holds = |against: u32, support: u32| match r.investiture.as_str() { "positive" => support > against, "negative" => against < government::majority(p), _ => support >= against };
    let need = government::majority(p);
    for (_, lean, price, seats, i) in open {
        if support >= need { break; }
        support += seats;
        list.push((i, price, seats, lean));
    }
    for n in (0..list.len()).rev() { if support - list[n].2 >= need { support -= list.remove(n).2; } }
    against -= list.iter().filter(|x| x.3 > k.vote_no).map(|x| x.2).sum::<u32>();
    Backers { holds: holds(against, support), list: list.into_iter().map(|x| (x.0, x.1)).collect() }
}
pub fn sign(w: &mut World, ctx: &Ctx, c: CountryId, list: &[(u8, u32)], chosen: &BTreeMap<u8, Vec<Vec<LawOp>>>) {
    let now = w.date;
    let k = &book(ctx.data).w;
    for (i, price) in list {
        let wishes: Vec<Vec<LawOp>> = chosen.get(i).cloned().unwrap_or_else(|| agenda::wishes(w, ctx.data, c, *i).into_iter().map(|x| x.ops).filter(|o| !o.iter().all(|y| parliament::in_force(w.country(c), ctx.data, y))).take(*price as usize).collect());
        let price = *price;
        if wishes.is_empty() || wishes.len() < price as usize { continue; }
        promise(w, k, c, *i, wishes);
        let p = &mut w.country_mut(c).politics;
        p.tenure.backers.insert(*i, Compact { since: now, price, notice: None });
        let f = government::weight(w.country(c));
        let (me, leader) = (E::Party(c, *i), government::leader_name(w, c));
        w.emit(Event::new("politics.support_agreed", 50.0 * f).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "leader" => leader, "count" => price}));
    }
}
pub fn drop_backer(w: &mut World, c: CountryId, i: u8, reason: &str) {
    let p = &mut w.country_mut(c).politics;
    if p.tenure.backers.remove(&i).is_none() { return; }
    for x in p.pledges.iter_mut().filter(|x| x.to == Some(i) && x.kept.is_none()) { x.kept = Some(false); }
    let f = government::weight(w.country(c));
    let (me, leader) = (E::Party(c, i), government::leader_name(w, c));
    w.emit(Event::new("politics.support_withdrawn", 60.0 * f).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "leader" => leader, "reason" => format!("#why.tenure.{reason}")}));
}
pub fn covered(p: &Politics) -> bool { p.coalition_seats() + p.tenure.backers.keys().map(|i| p.parties[*i as usize].seats).sum::<u32>() >= government::majority(p) }
fn seek(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let p = &co.politics;
    let k = &book(ctx.data).w;
    if co.played() || covered(p) || left(p, w.date) <= k.close || w.date.months_since(p.government.since) % k.repeat != 0 { return; }
    let signed: Vec<u8> = p.tenure.backers.keys().copied().collect();
    let list = backers(p, rules(ctx.data, co), k, &p.government.coalition, &signed, k.terms).list;
    sign(w, ctx, c, &list, &BTreeMap::new());
}
fn support(w: &mut World, ctx: &Ctx, c: CountryId) {
    seek(w, ctx, c);
    let now = w.date;
    let k = &book(ctx.data).w;
    let p = &w.country(c).politics;
    if p.tenure.backers.is_empty() { return; }
    let t = tally(w, ctx.data, c, MotionKind::Trust, None);
    let views: BTreeMap<u8, (f64, &'static str)> = t.voters.iter().filter(|v| p.tenure.backers.contains_key(&v.party)).map(|v| (v.party, (v.lean, v.parts.iter().filter(|x| x.0 != "hostile").max_by(|a, b| a.1.total_cmp(&b.1)).map_or("policy", |x| x.0)))).collect();
    for i in p.tenure.backers.keys().copied().collect::<Vec<_>>() {
        let Some((lean, why)) = views.get(&i).copied() else { w.country_mut(c).politics.tenure.backers.remove(&i); continue };
        let p = &mut w.country_mut(c).politics;
        let open = p.pledges.iter().any(|x| x.to == Some(i) && x.kept.is_none());
        let Some(b) = p.tenure.backers.get_mut(&i) else { continue };
        b.notice = (lean > k.vote_no).then(|| b.notice.unwrap_or(now));
        let (since, notice) = (b.since, b.notice);
        if notice.is_some_and(|d| now.months_since(d) >= 2) { drop_backer(w, c, i, why); continue; }
        if !open && now.months_since(since) > 0 && now.months_since(since) % k.renew == 0 {
            if let Some(ops) = wish(w, ctx.data, c, i) { w.country_mut(c).politics.pledges.push(Pledge { to: Some(i), who: None, what: PledgeKind::Law { ops }, made: now, due: now.plus(k.promise_months), kept: None }); }
        }
    }
}

pub struct Voter { pub party: u8, pub seats: u32, pub lean: f64, pub side: i8, pub parts: Vec<(&'static str, f64)> }
pub struct Tally { pub against: u32, pub support: u32, pub away: u32, pub needed: u32, pub voters: Vec<Voter>, pub falls: bool }

pub fn tally(w: &World, data: &GameData, c: CountryId, kind: MotionKind, next: Option<&[u8]>) -> Tally {
    let co = w.country(c);
    let p = &co.politics;
    let (k, r) = (&book(data).w, rules(data, co));
    let set = &p.government.coalition;
    let mine = line(p, set);
    let censure = kind == MotionKind::Censure;
    let heir = next.map(|n| line(p, n));
    let lead = set.first().copied();
    let mut voters = vec![];
    for (i, q) in p.parties.iter().enumerate().filter(|(_, q)| q.seats > 0 && !q.banned) {
        let me = i as u8;
        let mut parts: Vec<(&'static str, f64)> = vec![];
        if Some(me) == lead { parts.push(("own", -1.0)); }
        else if p.governing(me) { parts.push(("partner", case(w, data, c, me, next).value - if censure { 0.1 } else { 0.05 })); }
        else {
            parts.push(("hostile", k.oppose.get(kind.id()).copied().unwrap_or(0.1)));
            parts.push(("policy", k.oppose_far * (view_distance(&q.views, &mine) - k.far)));
            parts.push(("relation", -k.oppose_liking * q.relation));
            parts.push(("mood", k.oppose_mood * (0.45 - p.approval)));
            if let Some(h) = &heir { parts.push(("rival", if next.is_some_and(|n| n.contains(&me)) { k.oppose_gain } else { view_distance(&q.views, &mine) - view_distance(&q.views, h) })); }
            else { parts.push(("election", k.oppose_fear * gain(p, me).min(0.4))); }
            if let Some(a) = p.tenure.accords.get(&me).filter(|a| a.abs() > 0.01) { parts.push(("accord", k.accord * a)); }
            if let Some(b) = p.tenure.backers.get(&me) {
                parts.push(("backing", -k.accord * k.accord_step * b.price as f64));
                parts.push(("rupture", -k.rupture));
                parts.extend(price_of_backing(p, k, set, me, &mine).into_iter().filter(|x| x.1 > 0.0));
                if let Some(x) = p.tenure.books.get(&me) { parts.push(("pledges", k.sore * x.sore)); }
            }
        }
        let lean: f64 = parts.iter().map(|x| x.1).sum();
        let side = if lean > k.vote_no { -1 } else if lean < -k.vote_yes { 1 } else { 0 };
        parts.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        voters.push(Voter { party: me, seats: q.seats, lean, side, parts });
    }
    let (mut against, mut support, mut away) = (0, 0, 0);
    for v in &voters {
        let q = &p.parties[v.party as usize];
        let lost = ((1.0 - q.cohesion).clamp(0.0, 1.0) * k.leak * v.seats as f64).floor() as u32;
        match v.side { -1 => { against += v.seats - lost; away += lost; } 1 => { support += v.seats - lost; away += lost; } _ => away += v.seats }
    }
    let need = government::majority(p);
    let falls = if censure { if r.absolute { against >= need } else { against > support } } else { against > support };
    Tally { against, support, away, needed: if censure && r.absolute { need } else { support + 1 }, voters, falls }
}
pub fn constructive(r: &Rules) -> bool { r.motion == "constructive" }

pub fn dissolves(w: &World, data: &GameData, c: CountryId) -> Result<(), String> {
    let co = w.country(c);
    let p = &co.politics;
    let r = rules(data, co);
    let k = &book(data).w;
    let since = p.elections.iter().rev().find(|e| e.kind == ElectionKind::Parliament).map_or(99, |e| w.date.months_since(e.date));
    if since < r.guard { return Err(format!("the constitution forbids dissolving parliament for {} months after an election", r.guard)); }
    let stuck = || p.forming.is_some_and(|f| w.date.months_since(f) >= 2);
    match r.dissolve.as_str() {
        "premier" => Ok(()),
        "none" => Err("the constitution does not allow parliament to be dissolved early".into()),
        "lost" => if stuck() || p.forming.is_none() && tally(w, data, c, MotionKind::Trust, None).falls { Ok(()) } else { Err("parliament can be dissolved only when the government has lost its confidence".into()) },
        "chamber" => {
            let ready: u32 = p.parties.iter().enumerate().filter(|(i, q)| q.seats > 0 && (government::lead(p) == Some(*i as u8) || gain(p, *i as u8) > k.snap_gain)).map(|x| x.1.seats).sum();
            if ready as f64 >= r.share * p.seats_total as f64 { Ok(()) } else { Err(format!("parliament must dissolve itself: {} votes are ready, {} needed", ready, (r.share * p.seats_total as f64).ceil())) }
        }
        _ => if stuck() || p.presidency.is_none() || crate::powers::president::own_camp(p) || p.forming.is_none() && p.coalition_seats() < government::majority(p) || camp(p).is_some_and(|i| gain(p, i) > k.president_lead) { Ok(()) } else { Err("the head of state refuses to dissolve parliament while there is a majority".into()) },
    }
}
fn camp(p: &Politics) -> Option<u8> { p.presidency.as_ref().and_then(|x| x.party).filter(|i| (*i as usize) < p.parties.len()) }

fn credited(credit: f64, hurt: f64, gain: f64) -> f64 { (credit + if gain < 0.0 { hurt * gain } else { gain }).clamp(-2.0, 2.0) }
fn vexed(k: &Weights, sore: f64, kept: bool) -> f64 { if kept { (sore - k.kept).max(0.0) } else { (sore + k.broken).min(2.0) } }
fn held(k: &Weights, credit: f64) -> f64 { k.credit * credit.clamp(-2.0, 1.0) }
pub fn law(p: &mut Politics, hurt: f64, gains: &[f64]) { for (i, g) in gains.iter().enumerate() { if p.governing(i as u8) { let b = p.tenure.books.entry(i as u8).or_default(); b.credit = credited(b.credit, hurt, *g); } } }
pub fn after_law(p: &Politics, data: &GameData, i: u8, gain: f64) -> f64 {
    let (k, warm) = (&book(data).w, &crate::rules::rules(data).passage.relation);
    let credit = p.tenure.books.get(&i).map_or(0.0, |b| b.credit);
    let old = p.parties[i as usize].relation;
    let new = (old + (gain * warm[0]).clamp(warm[1], warm[2])).clamp(-1.0, 1.0);
    held(k, credit) - held(k, credited(credit, k.hurt, gain)) - k.liking * (new - old)
}
pub fn after_word(p: &Politics, k: &Weights, i: u8, kept: bool, n: usize) -> f64 {
    let sore = p.tenure.books.get(&i).map_or(0.0, |b| b.sore);
    let old = p.parties[i as usize].relation;
    let (mut hurt, mut warm) = (sore, old);
    for _ in 0..n { hurt = vexed(k, hurt, kept); warm = (warm + k.word[usize::from(!kept)]).clamp(-1.0, 1.0); }
    let open = p.pledges.iter().filter(|x| x.to == Some(i) && x.kept.is_none()).count();
    k.sore * (hurt - sore) - k.liking * (warm - old) + if open > 0 && open <= n { k.truce } else { 0.0 }
}
pub fn pledge(p: &mut Politics, k: &Weights, i: u8, kept: bool) {
    let b = p.tenure.books.entry(i).or_default();
    if kept { b.kept += 1; } else { b.broken += 1; }
    b.sore = vexed(k, b.sore, kept);
}

pub fn enter(w: &mut World, c: CountryId, i: u8) {
    let p = &mut w.country_mut(c).politics;
    if p.governing(i) { return; }
    p.government.coalition.push(i);
    p.tenure.backers.remove(&i);
    p.parties[i as usize].relation = p.parties[i as usize].relation.max(0.35);
    government::share_portfolio(p);
    government::staff(w, c);
    let k = government::weight(w.country(c));
    let leader = government::leader_name(w, c);
    let me = E::Party(c, i);
    w.emit(Event::new("politics.coalition_join", 55.0 * k).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "leader" => leader}));
}
pub fn leave(w: &mut World, c: CountryId, i: u8, reason: &str) {
    let p = &mut w.country_mut(c).politics;
    if !p.governing(i) || government::lead(p) == Some(i) { return; }
    p.government.coalition.retain(|x| *x != i);
    p.portfolio.retain(|x| x.1 != i);
    for x in p.pledges.iter_mut().filter(|x| x.to == Some(i) && x.kept.is_none()) { x.kept = Some(false); }
    p.parties[i as usize].relation = p.parties[i as usize].relation.min(-0.15);
    let k = government::weight(w.country(c));
    let me = E::Party(c, i);
    let leader = government::leader_name(w, c);
    w.emit(Event::new("politics.coalition_exit", 62.0 * k).country(c).entity(me).args(args! {"country" => E::Country(c), "party" => me, "leader" => leader, "reason" => format!("#why.tenure.{reason}")}));
    government::share_portfolio(&mut w.country_mut(c).politics);
    government::clear_out(w, c, |_, x| x == i);
    government::staff(w, c);
}
pub fn call_vote(w: &mut World, c: CountryId, months: i32) {
    let now = w.date;
    let p = &mut w.country_mut(c).politics;
    p.next_election = Some(now.plus(months));
    p.tenure.motion = None;
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let now = w.date;
    let k = &book(ctx.data).w;
    let p = &mut w.country_mut(c).politics;
    for a in p.tenure.accords.values_mut() { *a *= 0.94; }
    p.tenure.accords.retain(|_, a| a.abs() > 0.01);
    if !p.regime.democratic() { p.tenure.motion = None; p.tenure.rolled = false; return; }
    for b in p.tenure.books.values_mut() { b.credit *= k.fade; b.sore *= k.fade; }
    if !runs(p) || p.forming.is_some() || rules(ctx.data, w.country(c)).motion == "none" { w.country_mut(c).politics.tenure.motion = None; return; }
    let p = &w.country(c).politics;
    let hard = p.government.coalition.iter().skip(1).copied().collect::<Vec<_>>();
    let vote = left(p, now);
    let shaky = p.coalition_seats() < government::majority(p) || p.approval < 0.5 || p.tenure.motion.is_some();
    let other = if shaky && vote > k.close { rival(&w.country(c).politics, k) } else { None };
    let mut out = vec![];
    for i in hard {
        let x = case(w, ctx.data, c, i, other.as_ref().map(|r| r.1.as_slice()));
        let p = &w.country(c).politics;
        let (open, asks) = (p.pledges.iter().any(|y| y.to == Some(i) && y.kept.is_none()), p.audience.waits("coalition", Some(E::Party(c, i))));
        let told = !w.country(c).full() || p.audience.heard("coalition", Some(E::Party(c, i)), now.plus(-12).max(p.government.since)) || p.tenure.books.get(&i).and_then(|b| b.notice).is_some_and(|d| now.months_since(d) >= 2);
        let sick = p.parties[i as usize].relation < -k.wound;
        let words = x.parts.iter().map(|y| (y.0.to_string(), y.1)).collect();
        if vote > 1 && (sick || x.value > 0.0 && told && !asks && (!open || x.value > k.walk)) { out.push((i, if sick { "relation" } else { x.top() })); }
        let b = w.country_mut(c).politics.tenure.books.entry(i).or_default();
        b.words = words;
        b.notice = (x.value > 0.0).then(|| b.notice.unwrap_or(now));
    }
    for (i, why) in out { leave(w, c, i, why); }
    support(w, ctx, c);
    presides(w, ctx, c);
    oppose(w, ctx, c, other.map(|r| r.1));
}

fn presides(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let p = &co.politics;
    let (k, r) = (&book(ctx.data).w, rules(ctx.data, co));
    let Some(i) = camp(p) else { return };
    if r.dissolve != "president" || p.governing(i) || left(p, w.date) < k.president_rest || p.emergency.is_some_and(|e| e >= w.date) { return; }
    let since = p.elections.iter().rev().find(|e| e.kind == ElectionKind::Parliament).map_or(w.date.months_since(p.government.since), |e| w.date.months_since(e.date));
    let weak = p.coalition_seats() < government::majority(p);
    if since < r.guard.max(k.president_rest) || gain(p, i) < k.president_lead * if weak { 0.5 } else { 1.0 } || p.approval > 0.5 { return; }
    let who = crate::powers::president::holder(w, c).map_or(E::Party(c, i), E::Person);
    let gov = government::leader_name(w, c);
    let f = government::weight(w.country(c));
    call_vote(w, c, 2);
    w.emit(Event::new("politics.dissolved_by_president", 66.0 * f).country(c).entity(who).args(args! {"country" => E::Country(c), "who" => who, "leader" => gov}));
}

pub fn movers(p: &Politics, t: &Tally) -> Option<u8> { t.voters.iter().filter(|v| v.side < 0 && !p.governing(v.party)).max_by_key(|v| (v.seats, std::cmp::Reverse(v.party))).map(|v| v.party) }
pub fn signed(p: &Politics, r: &Rules, t: &Tally) -> bool { t.voters.iter().filter(|v| v.side < 0).map(|v| v.seats).sum::<u32>() as f64 >= r.signatures * p.seats_total as f64 }

pub fn peril(w: &World, data: &GameData, c: CountryId) -> bool {
    let p = &w.country(c).politics;
    if p.tenure.motion.as_ref().is_some_and(|m| !m.hopeless) { return true; }
    if barred(w, data, c).is_err() { return false; }
    let next = rival(p, &book(data).w).map(|x| x.1);
    (next.is_some() || !constructive(rules(data, w.country(c)))) && tally(w, data, c, MotionKind::Censure, next.as_deref()).falls
}
pub fn barred(w: &World, data: &GameData, c: CountryId) -> Result<(), String> {
    let co = w.country(c);
    let p = &co.politics;
    let (k, r) = (&book(data).w, rules(data, co));
    if !runs(p) || r.motion == "none" { return Err("this constitution knows no vote of no confidence".into()); }
    if p.forming.is_some() { return Err("the government has already fallen".into()); }
    if p.tenure.motion.is_some() { return Err("a motion of no confidence is already before parliament".into()); }
    if left(p, w.date) <= k.close { return Err("an election is just around the corner anyway".into()); }
    if w.date.months_since(p.government.since) < k.honeymoon { return Err("the government has only just taken office".into()); }
    if p.tenure.quiet.is_some_and(|q| q > w.date) { return Err("the constitution makes the opposition wait before the next motion".into()); }
    Ok(())
}
fn oppose(w: &mut World, ctx: &Ctx, c: CountryId, other: Option<Vec<u8>>) {
    if barred(w, ctx.data, c).is_err() || w.country(c).politics.next_election.is_none() { return; }
    let k = &book(ctx.data).w;
    let r = rules(ctx.data, w.country(c)).clone();
    let p = &w.country(c).politics;
    let heat = (p.anchors.get("censure").copied().unwrap_or(0.0) + (k.gesture[0] - p.approval) * k.gesture[1] + w.country(c).services.pressure.scandal * k.gesture[2]).max(0.0);
    let need = government::majority(p);
    if p.coalition_seats() >= need && p.tenure.books.values().all(|b| b.notice.is_none()) && heat < 1.0 { w.country_mut(c).politics.anchors.insert("censure".into(), heat); return; }
    let hopeful = !constructive(&r) || other.is_some();
    let t = tally(w, ctx.data, c, MotionKind::Censure, other.as_deref());
    let p = &w.country(c).politics;
    let real = hopeful && t.falls;
    let Some(by) = movers(p, &t).filter(|_| signed(p, &r, &t)) else { w.country_mut(c).politics.anchors.insert("censure".into(), heat.min(1.0)); return };
    if !real && heat < 1.0 { w.country_mut(c).politics.anchors.insert("censure".into(), heat); return; }
    w.country_mut(c).politics.anchors.insert("censure".into(), 0.0);
    lay(w, ctx, c, MotionKind::Censure, Some(by), other, &t);
}
pub fn lay(w: &mut World, ctx: &Ctx, c: CountryId, kind: MotionKind, by: Option<u8>, next: Option<Vec<u8>>, t: &Tally) {
    let now = w.date;
    let due = now.plus(crate::audience::wait(w.country(c)));
    let r = rules(ctx.data, w.country(c)).clone();
    let f = government::weight(w.country(c));
    let home = E::Country(c);
    let asks = by.map_or(home, |i| E::Party(c, i));
    let p = &mut w.country_mut(c).politics;
    p.tenure.motion = Some(Motion { kind, by, since: now, due, next: next.clone().unwrap_or_default(), hopeless: !t.falls });
    if kind == MotionKind::Censure { p.tenure.quiet = Some(now.plus(r.pause.max(1))); }
    let who = by.and_then(|i| p.parties[i as usize].leader);
    let who = government::valid(w, c, who);
    let heir = next.as_ref().and_then(|n| n.first()).map_or(json!("#politics.nobody"), |i| json!(E::Party(c, *i)));
    let a = args! {"country" => home, "party" => asks, "votes" => t.against, "needed" => t.needed, "support" => t.support, "heir" => heir, "motion" => format!("#motion.{}", kind.id())};
    if w.country(c).full() {
        let mut x = Petition::new("motion", asks, who, a.clone()).because(if t.falls { "call.why.motion_lost" } else { "call.why.motion_safe" }, args! {"votes" => t.against, "needed" => t.needed});
        if let Some(v) = t.voters.iter().filter(|v| v.side < 0 && w.country(c).politics.governing(v.party)).max_by_key(|v| v.seats) { x = x.because("call.why.motion_partner", args! {"party" => E::Party(c, v.party)}); }
        if next.is_some() { x = x.because("call.why.motion_heir", args! {"party" => a["heir"].clone()}); }
        crate::audience::call_in(w, ctx, c, x);
    }
    let key = match kind { MotionKind::Censure => "politics.motion_tabled", MotionKind::Trust => "politics.trust_asked", MotionKind::Budget => "politics.budget_at_risk" };
    let mut e = Event::new(key, if t.falls { 58.0 } else { 40.0 } * f).country(c).args(a);
    if by.is_some() { e = e.entity(asks); }
    w.emit(e);
}

pub fn count(w: &mut World, ctx: &Ctx, c: CountryId) {
    let now = w.date;
    let p = &w.country(c).politics;
    if !runs(p) || p.forming.is_some() { return; }
    purse(w, ctx, c);
    let Some(m) = w.country(c).politics.tenure.motion.clone().filter(|m| m.due <= now) else { return };
    resolve(w, ctx, c, &m);
}
pub fn resolve(w: &mut World, ctx: &Ctx, c: CountryId, m: &Motion) -> Count {
    let now = w.date;
    let r = rules(ctx.data, w.country(c)).clone();
    let k = &book(ctx.data).w;
    let next = if m.kind == MotionKind::Censure { rival(&w.country(c).politics, k).map(|x| x.1) } else { None };
    let t = tally(w, ctx.data, c, m.kind, next.as_deref());
    let falls = t.falls && (m.kind != MotionKind::Censure || !constructive(&r) || next.is_some());
    let out = Count { kind: m.kind, date: now, against: t.against, support: t.support, needed: t.needed, fell: falls, by: m.by };
    let f = government::weight(w.country(c));
    let leader = government::leader_name(w, c);
    let asks = m.by.map_or(E::Country(c), |i| E::Party(c, i));
    let a = args! {"country" => E::Country(c), "leader" => leader, "party" => asks, "votes" => t.against, "needed" => t.needed, "support" => t.support};
    let p = &mut w.country_mut(c).politics;
    p.tenure.motion = None;
    p.tenure.counts.push(out.clone());
    if p.tenure.counts.len() > 24 { p.tenure.counts.remove(0); }
    match m.kind {
        MotionKind::Budget => {
            p.tenure.rolled = falls;
            if !falls { p.tenure.refused = 0; p.tenure.budget = Some(Date::new(now.year() + i32::from(now.month() > 10), 12)); w.emit(Event::new("politics.budget_passed", 30.0 * f).country(c).args(a)); return out; }
            p.tenure.refused += 1;
            p.tenure.budget = Some(now.plus(k.repeat));
            p.capital = (p.capital - 10.0).max(0.0);
            let over = r.budget == "falls" || p.tenure.refused >= k.refusals;
            w.emit(Event::new("politics.budget_defeated", 60.0 * f).country(c).args(a));
            if over { government::fall(w, c, "budget", None); }
        }
        MotionKind::Trust if !falls => {
            p.capital = (p.capital + 8.0).min(100.0);
            p.legitimacy = (p.legitimacy + 0.01).min(1.0);
            for i in p.government.coalition.clone() { let q = &mut p.parties[i as usize]; q.relation = (q.relation + 0.08).min(1.0); }
            w.emit(Event::new("politics.confidence_won", 45.0 * f).country(c).args(args! {"country" => E::Country(c), "yes" => t.support, "needed" => t.against + 1}));
        }
        MotionKind::Trust => { w.emit(Event::new("politics.confidence_lost", 64.0 * f).country(c).args(a)); government::fall(w, c, "no_confidence", None); }
        MotionKind::Censure if !falls => {
            p.capital = (p.capital + 5.0).min(100.0);
            if let Some(q) = m.by.and_then(|i| p.parties.get_mut(i as usize)) { q.buzz = (q.buzz - 0.02).max(0.0); }
            w.emit(Event::new("politics.motion_failed", 40.0 * f).country(c).args(a));
        }
        MotionKind::Censure => {
            w.emit(Event::new("politics.motion_carried", 68.0 * f).country(c).args(a));
            match next { Some(n) if constructive(&r) => government::change(w, ctx, c, n, None, "no_confidence", None), _ => government::fall(w, c, "no_confidence", None) }
        }
    }
    out
}

fn vote(p: &mut Politics, now: Date) -> Date { *p.tenure.budget.get_or_insert(Date::new(now.year(), 12)) }
pub fn due(co: &mut Country, now: Date) { if runs(&co.politics) && co.politics.forming.is_none() && co.politics.tenure.motion.is_none() { vote(&mut co.politics, now); } }
fn purse(w: &mut World, ctx: &Ctx, c: CountryId) {
    let now = w.date;
    let p = &mut w.country_mut(c).politics;
    if p.tenure.motion.is_some() { return; }
    let due = vote(p, now);
    if due > now { return; }
    let t = tally(w, ctx.data, c, MotionKind::Budget, None);
    let quiet = Motion { kind: MotionKind::Budget, by: None, since: now, due: now, next: vec![], hopeless: false };
    if !t.falls { let p = &w.country(c).politics; if p.coalition_seats() >= government::majority(p) && !p.tenure.rolled { let p = &mut w.country_mut(c).politics; p.tenure.budget = Some(Date::new(now.year() + 1, 12)); p.tenure.refused = 0; } else { resolve(w, ctx, c, &quiet); } return; }
    let by = movers(&w.country(c).politics, &t);
    lay(w, ctx, c, MotionKind::Budget, by, None, &t);
}

pub fn persuade(w: &World, data: &GameData, c: CountryId, kind: MotionKind, next: Option<&[u8]>) -> Option<(u8, f64)> {
    let t = tally(w, data, c, kind, next);
    let p = &w.country(c).politics;
    let k = &book(data).w;
    let short = if t.falls { (t.against + 1).saturating_sub(t.needed.min(t.against + 1)).max(1) } else { 1 };
    t.voters.iter().filter(|v| v.side < 0 && !p.parties[v.party as usize].outcast && !next.is_some_and(|n| n.first() == Some(&v.party))).map(|v| { let gap = v.lean - k.vote_no; (v.party, (k.deal - gap) / k.deal, v.seats >= short) }).max_by(|a, b| (a.2, a.1).partial_cmp(&(b.2, b.1)).unwrap()).map(|x| (x.0, x.1))
}

pub fn snap(w: &World, data: &GameData, c: CountryId) -> bool {
    let co = w.country(c);
    let p = &co.politics;
    let (r, k) = (rules(data, co), &book(data).w);
    if r.dissolve == "none" || left(p, w.date) < 7 { return false; }
    let since = p.elections.iter().rev().find(|e| e.kind == ElectionKind::Parliament).map_or(99, |e| w.date.months_since(e.date));
    if since < r.guard.max(6) { return false; }
    let ready: u32 = (0..p.parties.len() as u8).filter(|i| gain(p, *i) > k.snap_gain).map(|i| p.parties[i as usize].seats).sum();
    let share = if r.dissolve == "chamber" { r.share } else { 0.5 };
    ready as f64 > share * p.seats_total as f64
}

pub fn wish(w: &World, data: &GameData, c: CountryId, i: u8) -> Option<Vec<LawOp>> { agenda::wishes(w, data, c, i).into_iter().map(|x| x.ops).find(|o| !o.iter().all(|y| parliament::in_force(w.country(c), data, y))) }
