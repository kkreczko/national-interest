use crate::{barter, diplomacy::*, orgs::is_bound, power::*};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

pub const IDS: [&str; 2] = ["trade_answer", "trade_talks"];
pub const WAYS: [&str; 3] = ["duties", "controls", "bear"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("nations.")) }

#[derive(Deserialize)]
pub struct Rules { pub trade: f64, pub notice: f64, pub heat: f64, pub pride: f64, pub exporters: f64, pub relations: f64, pub worst: f64, pub escalation: f64, pub shield: f64, pub home: f64, pub months: i32, pub goods: [usize; 2], pub majority: f64, pub ban: f64, pub truce: f64, pub patience: f64, pub eased: f64, pub mend: f64, pub rebuff: f64, pub lasting: f64, pub news: News }
#[derive(Deserialize)]
pub struct News { pub barrier: [f64; 2], pub answer: [f64; 2], pub truce: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/reprisal.json").expect("nations/reprisal.json")).expect("nations/reprisal.json")) }

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    vec![action("nations.trade_answer", "foreign", false, vec![param("country", ParamKind::Country), param("way", choice(&WAYS))]), action("nations.trade_talks", "foreign", false, vec![param("country", ParamKind::Country)])]
}

fn general(w: &World, d: &GameData, c: CountryId) -> f64 { let x = w.country(c); x.policies[d.policy("tariff_general").i()] }
fn free(w: &World, a: CountryId, b: CountryId) -> bool { w.diplomacy.treaty(a, b, TreatyKind::FreeTrade) || w.diplomacy.treaty(a, b, TreatyKind::CustomsUnion) }
fn covered(w: &World, d: &GameData, good: &Option<String>) -> Vec<usize> { match good { Some(g) => d.find_good(g).map(|g| g.i()).into_iter().collect(), None => (0..barter::goods(w)).filter(|g| !["drugs", "illegal", "illicit"].contains(&d.goods[*g].category.as_str())).collect() } }
pub fn heat(k: &Rules, pain: f64) -> f64 { 1.0 - (-pain.max(0.0) / k.heat).exp() }

struct Blow { by: CountryId, on: CountryId, kind: &'static str, rate: f64, hit: f64, harm: f64, ops: Vec<LawOp>, base: f64, cause: CauseId }
fn blows(w: &World, d: &GameData, since: Date) -> Vec<Blow> {
    let k = rules(d);
    let mut out = vec![];
    for c in w.countries.iter().filter(|c| c.alive()) {
        let by = c.id;
        let usual = general(w, d, by);
        let fresh: Vec<&Measure> = c.measures.iter().filter(|m| m.since >= since && matches!(m.op, LawOp::Tariff { .. } | LawOp::Embargo { on: true, .. }) && !is_bound(w, m)).collect();
        let was = w.diplomacy.customs.get(by.i()).copied().unwrap_or(usual);
        if fresh.is_empty() && usual <= was + 1e-6 { continue; }
        let mut found: BTreeMap<(CountryId, u8), Blow> = BTreeMap::new();
        let mut lay = |on: CountryId, kind: &'static str, rate: f64, hit: f64, op: LawOp, cause: CauseId| {
            if hit <= 0.0 || rate <= 0.0 { return; }
            let b = found.entry((on, u8::from(kind == "embargo"))).or_insert(Blow { by, on, kind, rate: 0.0, hit: 0.0, harm: 0.0, ops: vec![], base: was, cause });
            b.hit += hit;
            b.harm += rate * hit;
            b.rate = b.harm / b.hit;
            b.ops.push(op);
        };
        for m in fresh {
            let known = |on: CountryId| w.diplomacy.grudges.iter().any(|g| g.until.is_none() && g.by == by && g.on == on && g.ops.contains(&m.op));
            match &m.op {
                LawOp::Tariff { country, good, rate } => {
                    let list = covered(w, d, good);
                    let whom: Vec<CountryId> = match country { Some(x) => d.find_country(x).into_iter().collect(), None => w.country_ids().filter(|x| *x != by).collect() };
                    for on in whom.into_iter().filter(|x| !known(*x)) { let old = if free(w, by, on) { 0.0 } else { usual }; lay(on, "duty", rate - old, list.iter().map(|g| barter::would(w, by, on, *g)).sum(), m.op.clone(), m.cause); }
                }
                LawOp::Embargo { country, good, .. } => if let Some(on) = d.find_country(country).filter(|x| !known(*x)) { let hit = covered(w, d, good).iter().map(|g| barter::would(w, by, on, *g) + barter::would(w, on, by, *g)).sum(); lay(on, "embargo", k.ban, hit, m.op.clone(), m.cause); }
                _ => {}
            }
        }
        if usual > was + 1e-6 {
            let cause = c.politics.laws.iter().rev().find(|l| l.ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == "tariff_general"))).map_or(CauseId(0), |l| l.cause);
            for on in w.country_ids().filter(|x| *x != by && !free(w, by, *x)) { lay(on, "duty", usual - was, (0..barter::goods(w)).map(|g| barter::sale(w, by, on, g)).sum(), LawOp::SetPolicy { policy: "tariff_general".into(), value: usual }, cause); }
        }
        out.extend(found.into_values());
    }
    out.retain(|b| !at_war(w, b.by, b.on) && b.harm / barter::gdp(w, b.on) > k.notice);
    out
}
pub fn open(w: &World, by: CountryId, on: CountryId) -> impl Iterator<Item = &Grudge> { w.diplomacy.grudges.iter().filter(move |g| g.until.is_none() && g.by == by && g.on == on) }
fn stands(w: &World, d: &GameData, g: &Grudge) -> bool {
    let c = w.country(g.by);
    g.ops.iter().any(|o| match o {
        LawOp::SetPolicy { .. } => general(w, d, g.by) > g.base + 1e-6 && !free(w, g.by, g.on),
        LawOp::Tariff { country, good, .. } => c.measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: x, good: y, .. } if x == country && y == good)),
        LawOp::Embargo { country, good, .. } => c.measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country: x, good: y, on: true } if x == country && y == good)),
        _ => false,
    })
}
fn takings(w: &mut World, k: &Rules) {
    let mut sum: BTreeMap<(CountryId, CountryId), (f64, CauseId)> = BTreeMap::new();
    for t in std::mem::take(&mut w.diplomacy.takings) { let e = sum.entry((t.by, t.on)).or_insert((0.0, t.cause)); e.0 += t.yearly; }
    for ((by, on), (yearly, cause)) in sum {
        let pain = yearly / barter::gdp(w, on);
        if pain <= k.notice || at_war(w, by, on) || !w.country(on).alive() { continue; }
        shift(w, by, on, -strain(k, pain), k.lasting);
        w.emit(Event::new("firms_taken", k.news.barrier[0] + k.news.barrier[1] * heat(k, pain) * (pain * 100.0).min(1.0)).country(on).country(by).cause(cause).args(args! {"from" => cref(by), "to" => cref(on), "musd" => (yearly * 10.0).round() / 10.0}));
    }
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let k = rules(ctx.data);
    let now = w.date;
    takings(w, k);
    let Some(since) = w.diplomacy.scanned else {
        w.diplomacy.customs = w.slots().map(|c| general(w, ctx.data, c)).collect();
        w.diplomacy.scanned = Some(now);
        return;
    };
    let list = blows(w, ctx.data, since);
    w.diplomacy.customs = w.slots().map(|c| general(w, ctx.data, c)).collect();
    w.diplomacy.scanned = Some(now);
    let gone: Vec<usize> = (0..w.diplomacy.grudges.len()).filter(|i| { let g = &w.diplomacy.grudges[*i]; g.until.is_none() && (!stands(w, ctx.data, g) || at_war(w, g.by, g.on)) }).collect();
    for i in gone {
        let g = w.diplomacy.grudges[i].clone();
        w.diplomacy.grudges[i].until = Some(now);
        if !at_war(w, g.by, g.on) { let back = strain(k, g.harm / barter::gdp(w, g.on)); shift(w, g.by, g.on, k.eased * back, k.lasting); }
    }
    for g in &mut w.diplomacy.grudges { if g.answer.is_empty() && now.months_since(g.since) >= k.months { g.answer = "bear".into(); } }
    w.diplomacy.grudges.retain(|g| g.until.is_none_or(|u| now.months_since(u) < 60));
    let mut told: BTreeMap<CountryId, Vec<(f64, CountryId, &'static str, f64, f64, CauseId)>> = BTreeMap::new();
    let mut whole: BTreeMap<CountryId, f64> = BTreeMap::new();
    for b in &list { *whole.entry(b.by).or_default() += b.hit; }
    for b in list {
        let pain = b.harm / barter::gdp(w, b.on);
        let reply = open(w, b.on, b.by).next().is_some();
        let sanctioned = w.events.iter().rev().take_while(|e| e.date >= since).any(|e| e.key == "sanctions" && e.countries.first() == Some(&b.by) && e.countries.get(1) == Some(&b.on));
        if !sanctioned { shift(w, b.by, b.on, -strain(k, pain), k.lasting); }
        let id = w.diplomacy.next_id;
        w.diplomacy.next_id += 1;
        told.entry(b.by).or_default().push((pain, b.on, b.kind, b.rate, b.hit, b.cause));
        w.diplomacy.grudges.push(Grudge { id, by: b.by, on: b.on, since: now, until: None, kind: b.kind.into(), rate: b.rate, hit: b.hit, harm: b.harm, aimed: b.hit / whole[&b.by], grave: pain >= k.heat, reply, ops: b.ops, base: b.base, answer: String::new(), answered: None, cause: b.cause });
    }
    for (by, mut v) in told {
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let (pain, on, kind, rate, hit, cause) = v[0];
        if kind == "embargo" && v.len() == 1 { continue; }
        let mut e = Event::new(if v.len() == 1 { "trade_barrier" } else { "trade_barriers" }, k.news.barrier[0] + k.news.barrier[1] * heat(k, pain) * (pain * 100.0).min(1.0)).country(by).cause(cause);
        for x in v.iter().take(8) { e = e.country(x.1); }
        w.emit(e.args(args! {"from" => cref(by), "to" => cref(on), "rate" => (rate * 100.0).round(), "worth" => (hit / 1000.0 * 10.0).round() / 10.0, "count" => v.len()}));
    }
}
fn strain(k: &Rules, pain: f64) -> f64 { (k.relations * pain.max(0.0).sqrt()).min(k.worst) }

pub fn team(w: &World, me: CountryId) -> Vec<CountryId> {
    w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::CustomsUnion && t.members.len() > 2 && t.members.contains(&me)).max_by_key(|t| t.members.len()).map_or_else(|| vec![me], |t| t.members.iter().copied().filter(|c| w.country(*c).alive()).collect())
}
pub fn sides(w: &World, a: CountryId, b: CountryId) -> [Vec<CountryId>; 2] {
    let us = team(w, a);
    if us.contains(&b) { [vec![a], vec![b]] } else { [us, team(w, b)] }
}
fn between([us, them]: &[Vec<CountryId>; 2], g: &Grudge) -> bool { g.until.is_none() && (us.contains(&g.by) && them.contains(&g.on) || them.contains(&g.by) && us.contains(&g.on)) }
fn called(w: &World, d: &GameData, side: &[CountryId], speaker: CountryId) -> String {
    if side.len() < 2 { return cref(speaker).to_string(); }
    let union = w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::CustomsUnion && t.members.contains(&speaker)).max_by_key(|t| t.members.len()).and_then(|t| t.name.clone());
    union.map_or_else(|| "#treaty.customs_union".into(), |n| { let k = format!("bloc.{n}"); if d.text("en", &k) == k { n } else { format!("#{k}") } })
}
pub fn voice(w: &World, team: &[CountryId]) -> CountryId { team.iter().copied().max_by(|a, b| (!w.country(*a).played()).cmp(&!w.country(*b).played()).then(barter::gdp(w, *a).total_cmp(&barter::gdp(w, *b))).then(b.cmp(a))).unwrap_or(team[0]) }

pub struct Plan { pub ops: Vec<LawOp>, pub hit: f64, pub harm: f64, pub hurt: f64, pub cost: f64, pub top: Option<GoodId> }
fn both(w: &World, us: &[CountryId], f: impl Fn(CountryId) -> f64) -> f64 { let _ = w; us.iter().map(|c| f(*c)).sum() }
pub fn plan(w: &World, d: &GameData, us: &[CountryId], foe: CountryId, way: &str) -> Plan {
    let k = rules(d);
    let mut p = Plan { ops: vec![], hit: 0.0, harm: 0.0, hurt: 0.0, cost: 0.0, top: None };
    let wrongs: Vec<&Grudge> = w.diplomacy.grudges.iter().filter(|g| g.until.is_none() && g.by == foe && us.contains(&g.on) && g.answer.is_empty()).collect();
    let (hit, harm) = wrongs.iter().fold((0.0, 0.0), |s, g| (s.0 + g.hit, s.1 + g.harm));
    if hit <= 0.0 { return p; }
    let iso = w.country(foe).iso3.clone();
    let rate = (harm / hit).clamp(0.05, k.ban);
    let usual = general(w, d, us[0]);
    let ours = |good: &str, embargo: bool| us.iter().all(|c| w.country(*c).measures.iter().any(|m| match &m.op { LawOp::Tariff { country: Some(x), good: g, .. } => !embargo && *x == iso && g.as_deref().is_none_or(|g| g == good), LawOp::Embargo { country, good: g, on: true } => *country == iso && g.as_deref().is_none_or(|g| g == good), _ => false }));
    let mut list: Vec<(f64, f64, f64, f64, usize)> = covered(w, d, &None).into_iter().filter_map(|g| {
        if ours(&d.goods[g].id, way == "controls") { return None; }
        if way == "duties" {
            let sale = both(w, us, |c| barter::sale(w, c, foe, g));
            if sale <= 0.0 { return None; }
            let (need, out) = (sale / barter::sold(w, foe, g).max(1e-9), sale / both(w, us, |c| barter::bought(w, c, g)).max(1e-9));
            Some((sale * (need - out), sale, rate * sale * need.min(1.0), rate * sale * out.min(1.0), g))
        } else {
            let (sale, back) = (both(w, us, |c| barter::sale(w, foe, c, g)), both(w, us, |c| barter::sale(w, c, foe, g)));
            if sale <= 0.0 { return None; }
            let made = both(w, us, |c| barter::sold(w, c, g));
            let share = |x: f64, all: f64| (x / all.max(1e-9)).min(1.0);
            let ruled = share(made, w.country_ids().map(|c| w.country(c).econ.exports.get(g).copied().unwrap_or(0.0) * WEEKS_PER_YEAR * w.trade.world_price[g]).sum::<f64>());
            let hurt = sale * share(sale, barter::bought(w, foe, g)) * ruled + back * share(back, barter::sold(w, foe, g));
            let cost = sale * share(sale, made) + back * share(back, both(w, us, |c| barter::bought(w, c, g)));
            let sale = sale + back;
            (hurt > cost).then_some((hurt - cost, sale, hurt, cost, g))
        }
    }).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.4.cmp(&b.4)));
    let most = k.goods[usize::from(way == "controls")];
    for (_, sale, hurt, cost, g) in list {
        if p.ops.len() >= most || p.harm >= harm { break; }
        let more = sale * if way == "duties" { rate } else { k.ban };
        if (p.harm + more - harm).abs() >= harm - p.harm { continue; }
        let good = d.goods[g].id.clone();
        p.top = p.top.or(Some(GoodId(g as u16)));
        p.ops.push(if way == "duties" && rate < k.ban { LawOp::Tariff { country: Some(iso.clone()), good: Some(good), rate: ((usual + rate) * 100.0).round() / 100.0 } } else { LawOp::Embargo { country: iso.clone(), good: Some(good), on: true } });
        p.hit += sale;
        p.harm += more;
        p.hurt += hurt;
        p.cost += cost;
    }
    p
}
fn sheltered(w: &World, near: &[std::collections::BTreeSet<CountryId>], me: CountryId, by: CountryId) -> f64 {
    if !allied(w, me, by) { return 0.0; }
    let fear = w.country_ids().map(|x| w.diplomacy.threat(me, x)).fold(0.0, f64::max);
    let force = |x: CountryId| strength(w.country(x)) * reach(w, near, x, me);
    fear * force(by) / (strength(w.country(me)) + w.country_ids().filter(|x| allied(w, me, *x)).map(force).sum::<f64>()).max(1e-9)
}
pub fn stake(w: &World, ctx: &Ctx, near: &[std::collections::BTreeSet<CountryId>], me: CountryId, foe: CountryId, p: &Plan, us: &[CountryId]) -> Vec<(&'static str, &'static str, f64)> {
    let k = rules(ctx.data);
    let harm: f64 = open(w, foe, me).filter(|g| g.answer.is_empty()).map(|g| g.harm).sum();
    let aimed = us.iter().flat_map(|c| open(w, foe, *c)).filter(|g| g.answer.is_empty()).map(|g| g.aimed).sum::<f64>().min(1.0);
    let anger = heat(k, harm / barter::gdp(w, me)) * if open(w, foe, me).all(|g| g.reply) { aggression(w, me) } else { 1.0 };
    let part = barter::gdp(w, me) / us.iter().map(|c| barter::gdp(w, *c)).sum::<f64>().max(1e-9);
    let theirs = p.hurt / barter::gdp(w, foe);
    let ours = p.cost * part / barter::gdp(w, me);
    let felt = 1.0 - (-p.harm / barter::gdp(w, foe) / k.notice).exp();
    let press = felt * theirs / (theirs + harm / barter::gdp(w, me)).max(1e-12);
    let weight = us.iter().map(|c| barter::gdp(w, *c)).sum::<f64>();
    let lever = weight / (weight + barter::gdp(w, foe));
    let home: f64 = ctx.exposure(w, me, &p.ops).iter().filter(|e| matches!(e.target, EntityRef::Industry(..) | EntityRef::Group(..))).map(|e| e.money).sum::<f64>() / w.country(me).econ.m.gdp.max(1e-9);
    vec![
        ("why.reprisal.pride", "prestige", k.pride * anger * aimed), ("why.reprisal.exporters", "survival", k.exporters * anger * felt),
        ("why.reprisal.pressure", "growth", k.trade * press * harm / barter::turnover(w, me)), ("why.reprisal.cost", "growth", -k.trade * ours * barter::gdp(w, me) / barter::turnover(w, me)),
        ("why.reprisal.escalation", "growth", -k.escalation * (p.hit * part / barter::turnover(w, me)).min(trade_share(w, me, foe)) * (1.0 - lever)), ("why.reprisal.shield", "security", -k.shield * sheltered(w, near, me, foe)),
        ("why.reprisal.home", "survival", (k.home * home * 100.0).clamp(-k.exporters, k.exporters)),
    ].into_iter().filter(|x| x.2.abs() > 1e-4).collect()
}
fn worth(c: &Country, v: &[(&str, &str, f64)]) -> f64 { v.iter().map(|x| c.ai.goals.get(x.1).copied().unwrap_or(0.4) * x.2).sum() }
pub fn agreed(w: &World, ctx: &Ctx, near: &[std::collections::BTreeSet<CountryId>], us: &[CountryId], foe: CountryId, p: &Plan) -> f64 {
    if us.len() < 2 { return 1.0; }
    let all: f64 = us.iter().map(|c| w.country(*c).population()).sum();
    let quiet = Ctx { data: ctx.data, seed: ctx.seed, tick: ctx.tick, systems: &[] };
    us.iter().filter(|c| worth(w.country(**c), &stake(w, &quiet, near, **c, foe, p, us)) >= 0.0).map(|c| w.country(*c).population()).sum::<f64>() / all.max(1e-9)
}
pub fn waiting(w: &World, us: &[CountryId]) -> Vec<CountryId> { let mut v: Vec<CountryId> = w.diplomacy.grudges.iter().filter(|g| g.until.is_none() && us.contains(&g.on) && g.answer.is_empty() && !at_war(w, g.by, g.on)).map(|g| g.by).collect(); v.sort_unstable(); v.dedup(); v }
fn quarrels(w: &World, me: CountryId) -> Vec<(CountryId, Vec<CountryId>)> {
    let whole = team(w, me);
    let mut foes: Vec<CountryId> = w.diplomacy.grudges.iter().filter(|g| g.until.is_none() && whole.contains(&g.on) && g.by != me).map(|g| g.by).collect();
    foes.sort_unstable();
    foes.dedup();
    foes.into_iter().map(|foe| { let [us, _] = sides(w, me, foe); (foe, us) }).filter(|(foe, us)| us.iter().any(|c| open(w, *foe, *c).next().is_some())).collect()
}

pub fn truce(w: &World, d: &GameData, me: CountryId, with: CountryId) -> Vec<(&'static str, f64)> {
    let k = rules(d);
    let [us, them] = sides(w, me, with);
    let pain = us.iter().flat_map(|c| open(w, with, *c)).map(|g| g.harm).sum::<f64>() / barter::gdp(w, me);
    let own = us.iter().flat_map(|c| them.iter().map(move |x| (*c, *x))).flat_map(|(c, x)| open(w, c, x)).filter(|g| !g.reply).map(|g| heat(k, g.harm / barter::gdp(w, g.on)) * (-f64::from(w.date.months_since(g.since)) / k.patience).exp()).fold(0.0, f64::max);
    let mut v = vec![("why.truce.exporters", k.truce * heat(k, pain)), ("why.truce.protection", -k.truce * own), ("why.relations", w.diplomacy.score(me, with) / 400.0)];
    v.extend(crate::diplomacy::shown(w, me, with, false));
    v.retain(|x| x.1.abs() > 0.005);
    v
}
pub fn settle(w: &mut World, ctx: &Ctx, a: CountryId, b: CountryId) {
    let sides = sides(w, a, b);
    let cause = w.cause(Some(a), "cause.truce", args! {"a" => cref(a), "b" => cref(b)}, false);
    for i in 0..w.diplomacy.grudges.len() {
        let g = w.diplomacy.grudges[i].clone();
        if !between(&sides, &g) { continue; }
        let off: Vec<LawOp> = g.ops.iter().filter_map(|o| match o {
            LawOp::Tariff { country: Some(c), good, .. } => Some(LawOp::Tariff { country: Some(c.clone()), good: good.clone(), rate: 0.0 }),
            LawOp::Embargo { country, good, .. } => Some(LawOp::Embargo { country: country.clone(), good: good.clone(), on: false }),
            _ => None,
        }).collect();
        if off.is_empty() { if crate::blocs::trades_alone(w, g.by, g.on) { sign(w, g.by, g.on, TreatyKind::FreeTrade, false, Some(60)); } else if !free(w, g.by, g.on) { let (since, members) = (w.date, sides.concat()); w.diplomacy.treaties.push(Treaty { kind: TreatyKind::FreeTrade, members, since, until: Some(since.plus(60)), name: None, secret: false, pays: None, scope: None }); } } else { ni_core::laws::enact(w, ctx.data, g.by, &off, cause); }
        w.diplomacy.grudges[i].until = Some(w.date);
    }
    let k = rules(ctx.data);
    shift(w, a, b, k.mend, k.lasting);
    if sides.iter().all(|x| x.len() == 1) { w.emit(Event::new("trade_truce", k.news.truce).country(a).country(b).cause(cause).args(args! {"a" => cref(a), "b" => cref(b)})); return; }
    let mut e = Event::new("trade_truce_union", k.news.truce).country(a).country(b).cause(cause);
    let mut others: Vec<CountryId> = sides.iter().flatten().copied().filter(|c| *c != a && *c != b).collect();
    others.sort_by_key(|c| !w.country(*c).played());
    for c in others.into_iter().take(6) { e = e.country(c); }
    let names = [called(w, ctx.data, &sides[0], a), called(w, ctx.data, &sides[1], b)];
    w.emit(e.args(args! {"a" => names[0].clone(), "b" => names[1].clone(), "from" => cref(a), "to" => cref(b)}));
}
fn settled(w: &World, d: &GameData, me: CountryId) -> Vec<Call> {
    if !w.country(me).played() { return vec![]; }
    w.events.iter().rev().take_while(|e| e.date.plus(1) >= w.date).filter(|e| e.key == "trade_truce_union").filter_map(|e| {
        let all = sides(w, e.countries[0], e.countries[1]);
        let i = all.iter().position(|x| x.contains(&me))?;
        let (ours, theirs) = (e.countries[i], e.countries[1 - i]);
        if ours == me { return None; }
        let count = |f: &dyn Fn(&Grudge) -> bool| w.diplomacy.grudges.iter().filter(|g| g.until == Some(e.date) && f(g)).count();
        let (laid, borne) = (count(&|g| g.by == me && all[1 - i].contains(&g.on)), count(&|g| g.on == me && all[1 - i].contains(&g.by)));
        if laid + borne == 0 { return None; }
        let a = args! {"from" => cref(ours), "union" => called(w, d, &all[i], ours), "to" => called(w, d, &all[1 - i], theirs), "laid" => laid, "borne" => borne};
        Some(Call::new(format!("truce:{}", e.id), "foreign", "call.trade_truce", a, e.date, e.date.plus(1).max(w.date)).from(cref(ours), crate::orgs::leader(w, ours)).reply(Answer::quiet("noted", "reply.trade_truce")).lapses("lapse.trade_truce"))
    }).collect()
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let foe = cmd.country(ctx.data, "country")?;
    if foe == me { return Err("choose another country".into()); }
    let mut p = Preview::default();
    let [us, _] = sides(w, me, foe);
    if cmd.action == "nations.trade_talks" {
        if w.diplomacy.silent(me, foe) { return Err("talks with this country are broken off".into()); }
        let all = sides(w, me, foe);
        if !w.diplomacy.grudges.iter().any(|g| between(&all, g) && (g.by == foe || g.on == foe)) { return Err("there is no trade quarrel between us".into()); }
        if w.diplomacy.offers.iter().any(|o| matches!(o.what, OfferKind::Truce) && (o.from == me && o.to == foe || o.from == foe && o.to == me)) { return Err("talks are already under way".into()); }
        let v = truce(w, ctx.data, foe, me);
        if foreseen(w, cmd, foe) { p.success = Some(chance(sum(&v))); }
        for (k, x) in v { p.effects.insert(k.into(), x); }
        p.cost.capital = 4.0;
        return Ok(p);
    }
    if !waiting(w, &us).contains(&foe) { return Err("this state has put up no new barrier that waits for our answer".into()); }
    let way = cmd.str("way")?;
    if !WAYS.contains(&way) { return Err("unknown way to answer".into()); }
    if way == "bear" { return Ok(p); }
    let near = neighbors(w);
    let plan = plan(w, ctx.data, &us, foe, way);
    if plan.ops.is_empty() { return Err("there is nothing we could answer with that would hurt them more than us".into()); }
    let votes = agreed(w, ctx, &near, &us, foe, &plan);
    if us.len() > 1 { p.effects.insert("reprisal_votes".into(), votes); if votes < rules(ctx.data).majority { return Err("the other members of the customs union do not agree".into()); } }
    for (k, _, x) in stake(w, ctx, &near, me, foe, &plan, &us) { if x > 0.0 { p.winners.push((cref(me), x, k.into())); } else { p.losers.push((cref(me), x, k.into())); } }
    p.effects.insert("reprisal_hit".into(), plan.hit);
    p.effects.insert("reprisal_goods".into(), plan.ops.len() as f64);
    p.cost.capital = 5.0;
    p.warnings.push("warn.reprisal".into());
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let cost = preview(w, ctx, cmd)?.cost;
    let foe = cmd.country(ctx.data, "country")?;
    let done = |key: &str, cause: CauseId| Ok(Outcome { cause: Some(cause), key: key.into(), args: args! {"country" => cref(foe)}, data: Value::Null });
    let c = w.country_mut(me);
    c.politics.capital = (c.politics.capital - cost.capital).max(0.0);
    let [us, _] = sides(w, me, foe);
    let now = w.date;
    if cmd.action == "nations.trade_talks" {
        let cause = w.cause(Some(me), "cause.trade_talks", args! {"a" => cref(me), "b" => cref(foe)}, false);
        if answers_himself(w, foe) || by_model(w, foe) { offer(w, me, foe, OfferKind::Truce); return done("result.trade_talks_sent", cause); }
        if sum(&truce(w, ctx.data, foe, me)) > 0.0 { settle(w, ctx, me, foe); return done("result.trade_truce", cause); }
        shift(w, me, foe, -rules(ctx.data).rebuff, rules(ctx.data).lasting);
        return done("result.trade_talks_failed", cause);
    }
    let way = cmd.str("way")?.to_string();
    let plan = if way == "bear" { None } else { Some(plan(w, ctx.data, &us, foe, &way)) };
    for g in w.diplomacy.grudges.iter_mut().filter(|g| g.until.is_none() && g.by == foe && us.contains(&g.on) && g.answer.is_empty() && (way != "bear" || g.on == me)) { g.answer = way.clone(); g.answered = Some(now); }
    let cause = w.cause(Some(me), if plan.is_some() { "cause.reprisal" } else { "cause.reprisal_borne" }, args! {"from" => cref(me), "to" => cref(foe)}, false);
    let Some(plan) = plan else { return done("result.reprisal_borne", cause) };
    for c in &us { ni_core::laws::enact(w, ctx.data, *c, &plan.ops, cause); }
    let news = &rules(ctx.data).news;
    let good = plan.top.map_or(String::new(), |g| format!("#good.{}", ctx.data.goods[g.i()].id));
    let mut e = Event::new(if us.len() > 1 { "trade_answer_union" } else { "trade_answer" }, news.answer[0] + news.answer[1] * (plan.hit / barter::turnover(w, foe) * 10.0).min(1.0)).country(me).country(foe).cause(cause);
    for c in us.iter().filter(|c| **c != me).take(6) { e = e.country(*c); }
    w.emit(e.args(args! {"from" => cref(me), "to" => cref(foe), "way" => format!("#reprisal.{way}"), "good" => good, "count" => plan.ops.len(), "worth" => (plan.hit / 100.0).round() / 10.0}));
    done("result.reprisal", cause)
}
pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let mut out = vec![];
    if w.diplomacy.grudges.iter().all(|g| g.until.is_some()) { return out; }
    let list: Vec<(CountryId, Vec<CountryId>)> = quarrels(w, me).into_iter().filter(|(_, us)| us.len() == 1 || voice(w, us) == me).collect();
    if list.is_empty() { return out; }
    let near = neighbors(w);
    let c = w.country(me);
    let mut add = |action: &str, p: Value, key: String, foe: CountryId, v: Vec<(&str, f64)>| { let mut value: BTreeMap<String, f64> = BTreeMap::new(); for (g, x) in v { *value.entry(g.into()).or_default() += x; } out.push(Candidate { action: action.into(), params: p, key, args: args! {"country" => cref(foe)}, value }); };
    for (foe, us) in list.iter().filter(|(foe, us)| waiting(w, us).contains(foe)) {
        let foe = *foe;
        let turn = w.diplomacy.grudges.iter().filter(|g| g.by == foe && us.contains(&g.on)).map(|g| g.id).max().unwrap_or(0).to_string();
        for way in ["duties", "controls"] {
            let p = plan(w, ctx.data, us, foe, way);
            if p.ops.is_empty() || agreed(w, ctx, &near, us, foe, &p) < rules(ctx.data).majority { continue; }
            let v = stake(w, ctx, &near, me, foe, &p, us);
            if worth(c, &v) > 0.0 { add("nations.trade_answer", json!({"country": w.country(foe).iso3, "way": way, "_turn": turn}), format!("option.reprisal_{way}"), foe, v.iter().map(|x| (x.1, x.2)).collect()); }
        }
    }
    for foe in list.into_iter().map(|x| x.0) {
        let v = truce(w, ctx.data, me, foe);
        if sum(&v) > 0.0 { add("nations.trade_talks", json!({"country": w.country(foe).iso3}), "option.trade_talks".into(), foe, vec![("growth", sum(&v)), ("stability", 0.05)]); }
    }
    out
}
pub fn calls(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    let k = rules(ctx.data);
    let near = neighbors(w);
    let mut out = settled(w, ctx.data, me);
    out.extend(quarrels(w, me).into_iter().filter(|(foe, us)| waiting(w, us).contains(foe)).filter_map(|(foe, us)| {
        let g = open(w, foe, me).filter(|g| g.answer.is_empty()).max_by(|a, b| a.harm.total_cmp(&b.harm))?;
        let last = g.since.plus(k.months - 1).max(w.date);
        let a = args! {"from" => cref(foe), "rate" => (g.rate * 100.0).round(), "worth" => (g.hit / 100.0).round() / 10.0};
        let mut c = Call::new(format!("trade:{}", g.id), "foreign", if g.kind == "embargo" { "call.trade_embargo" } else { "call.trade_barrier" }, a, g.since, last).from(cref(foe), crate::orgs::leader(w, foe)).stake("call.why.trade_harm", args! {"n" => (g.harm / barter::gdp(w, me) * 10000.0).round() / 100.0}).law("", &g.ops).see("foreign", json!({"tab": "deals"}));
        c = c.now("call.why.trade_since", args! {"n" => w.date.months_since(g.since)});
        let mut why: Vec<(&'static str, f64)> = vec![];
        for way in ["duties", "controls"] {
            let p = plan(w, ctx.data, &us, foe, way);
            if p.ops.is_empty() || agreed(w, ctx, &near, &us, foe, &p) < k.majority { continue; }
            let v = stake(w, ctx, &near, me, foe, &p, &us);
            if why.is_empty() { why = v.iter().map(|x| (x.0, x.2)).collect(); }
            c = c.reply(Answer::new(way, &format!("reply.reprisal_{way}"), "nations.trade_answer", json!({"country": w.country(foe).iso3, "way": way})).worth(&v.iter().map(|x| (x.1, x.2)).collect::<Vec<_>>()));
        }
        why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        for (r, x) in why.into_iter().take(3) { c = c.because(if x > 0.0 { "call.why.speaks_for" } else { "call.why.speaks_against" }, args! {"what" => format!("#{r}")}); }
        c = c.reply(Answer::new("talks", "reply.trade_talks", "nations.trade_talks", json!({"country": w.country(foe).iso3})).worth(&[("growth", sum(&truce(w, ctx.data, foe, me)))]))
            .reply(Answer::new("bear", "reply.reprisal_bear", "nations.trade_answer", json!({"country": w.country(foe).iso3, "way": "bear"})).worth(&[("prestige", -0.05)]))
            .lapses("lapse.trade_barrier");
        Some(c)
    }));
    out
}
