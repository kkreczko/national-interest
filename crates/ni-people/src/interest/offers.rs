use crate::rules::{Rules, rules};
use super::{deals::{self, New}, lawless, leader, played, purse, risk, strength};
use crate::{make::*, ops::*, press, talk::money};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Debug)]
pub struct Want { pub what: &'static str, pub matter: String, pub firm: Option<FirmId>, pub from: E, pub by: PersonId, pub gain: f64, pub amount: f64 }

pub fn worth(w: &World, c: CountryId, gain: f64, share: f64, top: f64, rs: &'static Rules) -> f64 { let rule = &rs.offer; let u = income_unit(w, c).max(1e-12); (gain * share).min(top * u * (1.0 + (1.0 + gain / (rule.size * u)).ln())) }
pub fn habit(w: &World, p: PersonId, rot: f64, rs: &'static Rules) -> f64 { let rule = &rs.offer; let t = &w.person(p).traits; ((rot * (rule.habit[0] + t.greed) - rule.habit[1] * t.integrity - rule.habit[2]) * rule.habit[3]).clamp(0.0, rule.habit[4]) }
pub fn builders(w: &World, d: &GameData, c: CountryId) -> Vec<FirmId> {
    let rule = &rules(d).offer;
    let mut v: Vec<&Firm> = w.country(c).firms.iter().filter(|f| !f.bankrupt && f.ownership != Ownership::State && d.industries[f.industry.i()].id.contains("constr")).collect();
    v.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
    v.into_iter().take(rule.builders).map(|f| f.id).collect()
}
pub fn works<'a>(w: &'a World, c: CountryId, rs: &'static Rules) -> impl Iterator<Item = &'a Project> {
    let since = w.date.plus(-rs.offer.works_months);
    w.network.projects.iter().filter(move |p| p.owner == c && p.started >= since && !p.cancelled)
}
fn typical_work(w: &World, c: CountryId, rs: &'static Rules) -> f64 {
    let v: Vec<f64> = works(w, c, rs).map(|p| p.cost).collect();
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}
fn private_firms(w: &World, c: CountryId, n: usize, rs: &'static Rules) -> Vec<FirmId> { let rule = &rs.offer; big_firms(w, c, n * 2).into_iter().filter(|f| { let f = w.firm(*f); f.ownership != Ownership::State && !f.owners.iter().any(|o| matches!(o.0, E::Country(_)) && o.1 > rule.state_share) }).take(n).collect() }
pub fn law_wants(w: &World, ctx: &Ctx, c: CountryId, bills: usize) -> Vec<Want> {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let mut out = vec![];
    for b in w.country(c).politics.bills.iter().rev().filter(|b| b.stage == BillStage::Debate).take(bills) {
        let mut sum: std::collections::BTreeMap<FirmId, f64> = Default::default();
        for x in ctx.exposure(w, c, &b.ops) { if let E::Firm(f) = x.target { if f.country() == c { *sum.entry(f).or_default() += if x.money != 0.0 { x.money } else { x.magnitude * w.firm(f).revenue_y * rule.law[0] }; } } }
        let Some((f, m)) = sum.into_iter().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()).then(b.0.cmp(&a.0))) else { continue };
        if m.abs() < rule.law[1] * income_unit(w, c) || w.firm(f).bankrupt || w.firm(f).ownership == Ownership::State { continue; }
        let Some(by) = deals::face(w, E::Firm(f)) else { continue };
        let gain = m.abs() * rule.law[2];
        out.push(Want { what: "law", matter: format!("bill:{}{}", b.id, if m > 0.0 { "" } else { "/against" }), firm: Some(f), from: E::Firm(f), by, gain, amount: worth(w, c, gain, rule.law[3], rule.law[4], rs).min(w.firm(f).revenue_y * rule.law[5]) });
    }
    out
}
pub fn firm_wants(w: &World, d: &GameData, c: CountryId, pick: u64) -> Vec<Want> {
    let rs = rules(d);
    let rule = &rs.offer;
    let mut out = vec![];
    let unit = income_unit(w, c);
    let typical = typical_work(w, c, rs);
    let list = builders(w, d, c);
    if typical > 0.0 && !list.is_empty() {
        let f = list[pick as usize % list.len()];
        if let Some(by) = deals::face(w, E::Firm(f)) { let gain = typical * rule.contract[0]; out.push(Want { what: "contract", matter: String::new(), firm: Some(f), from: E::Firm(f), by, gain, amount: worth(w, c, gain, rule.contract[1], rule.contract[2], rs).max(rule.contract[3] * unit) }); }
    }
    let tax = policy(w, d, c, "corporate_tax");
    let mut rich: Vec<(&Firm, PersonId, f64)> = big_firms(w, c, rule.permit_firms[0]).into_iter().map(|f| w.firm(f)).filter(|f| f.ownership != Ownership::State && f.profit_y > 0.0 && f.tax_evasion < rule.permit[0]).filter_map(|f| deals::face(w, E::Firm(f.id)).map(|p| { let t = &w.person(p).traits; (f, p, f.profit_y * tax * rule.permit[1] * (rule.permit[2] + t.greed) * (rule.permit[3] - t.integrity)) })).collect();
    rich.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(&b.1)));
    if let Some((f, by, gain)) = rich.get(pick as usize % rich.len().clamp(1, rule.permit_firms[1])) { out.push(Want { what: "permit", matter: String::new(), firm: Some(f.id), from: E::Firm(f.id), by: *by, gain: *gain, amount: worth(w, c, *gain, rule.permit[4], rule.permit[5], rs).max(unit) }); }
    out
}
fn post_want(w: &World, c: CountryId, pick: u64, rs: &'static Rules) -> Option<Want> {
    let rule = &rs.offer;
    let co = w.country(c);
    let offices = [Office::Energy, Office::Economy, Office::Finance, Office::Interior];
    let o = offices[pick as usize % 4];
    let now = co.politics.holder(o);
    let party = co.politics.portfolio.iter().find(|x| x.0 == o).map(|x| x.1);
    private_firms(w, c, rule.post_firms, rs).into_iter().filter_map(|f| deals::face(w, E::Firm(f)).map(|p| (f, p))).find_map(|(f, by)| {
        let who = w.ties.of(E::Person(by)).filter(|t| matches!(t.kind, TieKind::Friend | TieKind::Family | TieKind::Patron) && t.strength > rule.post[0]).filter_map(|t| if let E::Person(q) = t.to { Some(q) } else { None })
            .find(|q| { let x = w.person(*q); x.country == c && x.active() && x.office.is_none() && Some(*q) != now && *q != co.politics.leader() && (x.party.is_none() || party.is_none() || x.party == party) && !matches!(x.roles[0], Role::Judge | Role::Journalist | Role::Criminal | Role::Officer) })?;
        let gain = w.firm(f).revenue_y * rule.post[1];
        Some(Want { what: "post", matter: format!("office:{}:{}", o.id(), who.0), firm: Some(f), from: E::Person(by), by, gain, amount: worth(w, c, gain, rule.post[2], rule.post[3], rs) })
    })
}
fn foreign_want(w: &World, c: CountryId, to: PersonId, rs: &'static Rules) -> Option<Want> {
    let rule = &rs.offer;
    let unit = income_unit(w, c);
    let best = w.country_ids().filter(|x| *x != c && w.country(*x).full()).filter_map(|x| {
        let s = &w.country(x).services;
        let need = s.foreign * rule.foreign[0] + if s.focus.contains(&c) { rule.foreign[1] } else { 0.0 } - rule.foreign[2] * w.diplomacy.score(x, c) + rule.foreign[3] * closeness(w, x, c, rs) - rule.foreign[4];
        (need > 0.0).then_some((x, need))
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let (x, need) = best;
    let by = deals::face(w, E::Country(x))?;
    let amount = (unit * rule.foreign_pay[0] * (rule.foreign_pay[1] + need) * (rule.foreign_pay[2] + w.person(to).influence)).min(fx(w, x, c, w.country(x).econ.m.gdp * rule.foreign_pay[3]));
    Some(Want { what: "secrets", matter: x.0.to_string(), firm: None, from: E::Country(x), by, gain: amount * rule.foreign_pay[4], amount })
}
fn wish(w: &World, d: &GameData, c: CountryId, pick: u64) -> Option<Want> {
    let rs = rules(d);
    let rule = &rs.offer;
    let (k, cut) = { let x = &rule.wish[pick as usize % rule.wish.len()]; (x.0.as_str(), x.1) };
    let v = policy(w, d, c, k);
    let floor = d.policies[d.policy(k).i()].min;
    let goal = floor + (v - floor) * cut;
    if v - goal < 1e-3 { return None; }
    let f = *private_firms(w, c, rule.wish_firms, rs).get(pick as usize / 5 % 5)?;
    let by = deals::face(w, E::Firm(f))?;
    let firm = w.firm(f);
    let gain = firm.profit_y.max(firm.revenue_y * rule.wish_gain[0]) * match k { "corporate_tax" => (v - goal) * rule.wish_gain[1], _ => rule.wish_gain[2] };
    Some(Want { what: "law", matter: format!("policy:{k}/{goal:.4}/{v:.4}"), firm: Some(f), from: E::Firm(f), by, gain, amount: worth(w, c, gain, rule.wish_pay[0], rule.wish_pay[1], rs) })
}
fn kin_want(w: &World, c: CountryId, to: PersonId, pick: u64, rs: &'static Rules) -> Option<Want> {
    let rule = &rs.offer;
    let n = w.person(to).family.iter().position(|r| r.adult && r.alive)?;
    let f = *private_firms(w, c, rule.kin_firms, rs).get(pick as usize % 8)?;
    let by = deals::face(w, E::Firm(f)).filter(|p| *p != to)?;
    let unit = income_unit(w, c);
    Some(Want { what: "kin", matter: format!("kin:{n}"), firm: Some(f), from: E::Firm(f), by, gain: unit * rule.kin[0], amount: unit * rule.kin[1] })
}
fn leverage_want(w: &World, c: CountryId, to: PersonId, rs: &'static Rules) -> Option<Want> {
    let rule = &rs.offer;
    let s = w.person(to).secrets.iter().filter(|s| !s.public && !s.fake && s.severity > rule.leverage[0]).flat_map(|s| s.known_by.iter().filter_map(move |e| if let E::Country(x) = e { Some((*x, s.severity)) } else { None })).filter(|(x, _)| *x != c && w.diplomacy.score(c, *x) < rule.leverage[1] && w.country(*x).alive()).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let by = deals::face(w, E::Country(s.0))?;
    Some(Want { what: "obey", matter: s.0.0.to_string(), firm: None, from: E::Country(s.0), by, gain: s.1 * rule.leverage[2] * income_unit(w, c), amount: 0.0 })
}

pub fn belief(w: &World, d: &GameData, c: CountryId, by: PersonId) -> f64 {
    let rule = &rules(d).offer;
    let l = &w.interest.lands[c.i()];
    let t = &w.person(by).traits;
    rule.belief[0] + rule.belief[1] * lawless(w, d, c) - rule.belief[2] * l.clean + rule.belief[3] * l.taken.min(rule.belief_most[0]) as f64 - rule.belief[4] * l.refused.min(rule.belief_most[1]) as f64 + rule.belief[5] * t.courage + rule.belief[6] * t.greed - rule.belief[7] * t.integrity
}

pub fn expire(w: &mut World, _ctx: &Ctx) {
    let rs = rules(_ctx.data);
    let rule = &rs.offer;
    let now = w.date;
    let gone: Vec<Approach> = w.interest.offers.iter().filter(|o| o.until < now || leader(w, o.country) != Some(o.to) || !w.person(o.by).active()).cloned().collect();
    for o in gone {
        w.interest.offers.retain(|x| x.id != o.id);
        hang_up(w, &o);
        if o.what == "obey" && o.until < now { refuse_obey(w, &o, rs); } else if o.until < now { deals::sour(w, o.by, o.to, rule.ignored, "memory.interest_ignored", rs); }
    }
}
fn hang_up(w: &mut World, o: &Approach) { if let Some(t) = o.talk.and_then(|t| w.talks.get_mut(t as usize)) { t.closed = true; t.pending.clear(); } }

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let Some(to) = leader(w, c).filter(|p| w.person(*p).active() && w.person(*p).country == c) else { return };
    standing(w, ctx, c, to);
    let rot = lawless(w, ctx.data, c);
    let human = played(w, c);
    let l = &w.interest.lands[c.i()];
    let rest = (rule.rest[0] + rule.rest[1] * (1.0 - rot) + rule.rest[2] * l.refused.min(rule.belief_most[1]) as f64) as i32;
    if w.interest.offers.iter().any(|o| o.country == c) || w.date.months_since(l.last_offer) < rest { return; }
    let mut rng = ctx.rng("people.interest.offer", c.0 as u64);
    let pick = rng.next_u64() >> 8;
    let mut list = firm_wants(w, ctx.data, c, pick);
    list.extend(law_wants(w, ctx, c, if human { 3 } else { 1 }));
    list.extend(post_want(w, c, pick / 7, rs));
    if pick % 4 == 0 { list.extend(foreign_want(w, c, to, rs)); }
    if pick % 3 == 0 { list.extend(kin_want(w, c, to, pick / 11, rs)); }
    if human { list.extend(wish(w, ctx.data, c, pick / 13)); }
    let hook = if pick % 3 == 1 { leverage_want(w, c, to, rs) } else { None };
    let debts = w.interest.lands[c.i()].debts.clone();
    if let Some((p, _)) = debts.first().filter(|x| w.person(x.0).active() && x.0 != to) { for x in list.iter_mut().filter(|x| x.by == *p) { x.amount = 0.0; } }
    let unit = income_unit(w, c);
    let last: Vec<String> = w.interest.deals.iter().rev().filter(|d| d.taker == to).take(2).map(|d| d.what.clone()).collect();
    list.retain(|x| x.by != to && w.person(x.by).active() && (x.amount >= rule.least * unit || x.amount == 0.0) && !w.interest.deals.iter().any(|d| d.taker == to && d.state == DealState::Pending && d.what == x.what && d.matter == x.matter));
    let ws: Vec<f64> = list.iter().map(|x| { let b = belief(w, ctx.data, c, x.by) - rule.wants[0]; if b <= 0.0 { 0.0 } else { b * (1.0 + x.gain / unit).ln() * if last.iter().any(|k| k == x.what) { rule.wants[1] } else { 1.0 } } }).collect();
    let Some(want) = hook.or_else(|| rng.weighted(&ws).map(|i| list[i].clone())) else { return };
    approach(w, ctx, c, to, want);
}

pub fn approach(w: &mut World, ctx: &Ctx, c: CountryId, to: PersonId, x: Want) -> u32 {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let now = w.date;
    let id = w.interest.id();
    let amount = deals::round2(x.amount);
    w.interest.lands[c.i()].last_offer = now;
    let mut o = Approach { id, country: c, to, from: x.from, by: x.by, what: x.what.into(), matter: x.matter, firm: x.firm, amount, gain: x.gain, since: now, until: now.plus(rule.until_months), talk: None };
    if played(w, c) {
        let (key, a) = line(w, ctx.data, &o);
        let lang = w.settings.lang.clone();
        let text = press::say(w, ctx.data, &lang, &key, &a);
        let summary = press::say(w, ctx.data, &lang, &format!("pending.people.{}", if o.amount <= 0.0 { "obey_offer" } else { "take_offer" }), &a);
        let pending = vec![Command::new(c, Source::Player, "people.take_offer", json!({"offer": id, "summary": summary}))];
        let t = w.talks.len() as u32;
        w.talks.push(Conversation { id: t, country: c, with: x.by, lines: vec![Line { player: false, text, date: now, parts: vec![], laid: vec![] }], pending, closed: false });
        o.talk = Some(t);
        w.interest.offers.push(o.clone());
        secret_event(w, c, if o.what == "obey" { "people.interest_pressed" } else { "people.interest_offer" }, rule.loud_offer, args! {"who" => E::Person(x.by), "from" => x.from, "what" => format!("#interest.what.{}", o.what)}, &[E::Person(x.by)]);
    } else {
        w.interest.offers.push(o.clone());
        let yes = if o.what == "obey" { let t = &w.person(to).traits; t.courage + rule.obeys[0] * t.integrity < rule.obeys[1] } else { agrees(w, ctx.data, c, to, o.amount.max(worth(w, c, o.gain, rule.obeys_sum[0], rule.obeys_sum[1], rs)), &o.what) > 0.0 };
        let _ = if yes { take(w, ctx, id, "") } else { refuse(w, ctx, id, false).map(|_| 0) };
    }
    id
}
pub fn agrees(w: &World, d: &GameData, c: CountryId, p: PersonId, amount: f64, what: &str) -> f64 {
    let rs = rules(d);
    let rule = &rs.offer;
    let x = w.person(p);
    let t = &x.traits;
    let purse = rule.purse[0] * x.wealth + rule.purse[1] * income_unit(w, x.country);
    let grave = deals::gravity(w, p, what, amount, rs);
    rule.agrees[0] * (1.0 + amount / purse).ln() * (rule.agrees[1] + t.greed) + rule.agrees[2] * lawless(w, d, c) - rule.agrees[3] * t.integrity - (rule.agrees[4] + rule.agrees[5] * grave) * strength(w, d, c) * (rule.agrees[6] - rule.agrees[7] * t.cunning) - rule.agrees[8] * grave
}
pub fn bill_title(w: &World, c: CountryId, matter: &str) -> Option<String> { let id = deals::parse_law(matter).0?; w.country(c).politics.bills.iter().find(|b| b.id == id).map(|b| b.title.clone()) }
pub fn kin_name(w: &World, p: PersonId, matter: &str) -> Option<String> { matter.strip_prefix("kin:").and_then(|n| n.parse::<usize>().ok()).and_then(|n| w.person(p).family.get(n)).map(|r| r.name.clone()) }
pub fn line(w: &World, _d: &GameData, o: &Approach) -> (String, Args) {
    let mut a = args! {"me" => E::Person(o.by), "from" => o.from, "amount" => money(o.amount), "country" => E::Country(o.country), "leader" => E::Person(o.to)};
    if let Some(f) = o.firm { a.insert("firm".into(), json!(E::Firm(f))); }
    let mut key = o.what.clone();
    match o.what.as_str() {
        "law" => {
            if let Some(t) = bill_title(w, o.country, &o.matter) { a.insert("title".into(), json!(t)); key = if deals::parse_law(&o.matter).1 { "law_for".into() } else { "law_against".into() }; }
            else if let Some((k, goal, from)) = deals::parse_policy(&o.matter) { a.insert("title".into(), json!(format!("#policy.{k}"))); a.insert("goal".into(), json!(format!("{:.0}", 100.0 * (1.0 - goal / from.max(1e-9))))); key = "wish".into(); }
        }
        "post" => { let mut p = o.matter.split(':').skip(1); if let (Some(k), Some(n)) = (p.next(), p.next().and_then(|n| n.parse().ok())) { a.insert("office".into(), json!(format!("#office.{k}"))); a.insert("other".into(), json!(E::Person(PersonId(n)))); } }
        "kin" => { a.insert("other".into(), json!(kin_name(w, o.to, &o.matter).unwrap_or_default())); }
        _ => {}
    }
    (format!("offer.{key}{}", if o.amount <= 0.0 && o.what != "obey" { "_debt" } else { "" }), a)
}

pub fn find(w: &World, id: u32) -> Option<usize> { w.interest.offers.iter().position(|o| o.id == id) }
pub fn take(w: &mut World, ctx: &Ctx, id: u32, way: &str) -> Result<u32, String> {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let i = find(w, id).ok_or("this offer is no longer open")?;
    let o = w.interest.offers.remove(i);
    hang_up(w, &o);
    let c = o.country;
    let d = ctx.data;
    let now = w.date;
    { let l = &mut w.interest.lands[c.i()]; l.taken += 1; l.refused = l.refused.saturating_sub(1); l.clean = 0.0; if o.amount <= 0.0 { l.debts.retain(|x| x.0 != o.by); } }
    if o.what == "obey" { obey(w, ctx, &o); return Ok(0); }
    let split = if matches!(o.what.as_str(), "contract" | "law" | "post") { rule.split } else { 1.0 };
    let got = deals::fund(w, d, o.from, Some(o.by), c, o.amount * split);
    let way = if way.is_empty() { if w.person(o.to).traits.cunning > rule.account_cunning[0] { "account" } else { "cash" } } else { way };
    purse::receive(w, d, o.to, got, way);
    let holder = |k: Office| w.country(c).politics.holder(k).filter(|p| *p != o.to);
    let mut knows: Vec<PersonId> = match o.what.as_str() { "contract" => holder(Office::Economy).into_iter().collect(), "permit" => holder(Office::Finance).into_iter().collect(), _ => vec![] };
    if o.what == "post" { knows.extend(o.matter.rsplit(':').next().and_then(|n| n.parse().ok()).map(PersonId)); }
    let instant = !matches!(o.what.as_str(), "contract" | "law");
    let deal = deals::record(w, New { country: c, what: &o.what, payer: o.from, by: Some(o.by), taker: o.to, via: None, matter: o.matter.clone(), firm: o.firm, amount: got, rest: o.amount * (1.0 - split), months: if o.what == "contract" { rule.months[0] } else { rule.months[1] }, state: DealState::Pending, knows }, rs);
    deals::bind(w, E::Person(o.to), E::Person(o.by), TieKind::Patron, rule.tie, vec![]);
    match o.what.as_str() {
        "permit" => if let Some(f) = o.firm { let f = w.firm_mut(f); f.tax_evasion = (f.tax_evasion + rule.permit_step[0]).min(rule.permit_step[1]); },
        "post" => seat(w, c, &o.matter, rs),
        "secrets" => sell_out(w, c, &o, rs),
        "kin" => { let u = income_unit(w, c); let l = &mut w.interest.lands[c.i()]; l.debts.push((o.by, u * rule.kin_debt[0])); if let Some(r) = o.matter.strip_prefix("kin:").and_then(|n| n.parse::<usize>().ok()).and_then(|n| w.person_mut(o.to).family.get_mut(n)) { r.closeness = clamp01(r.closeness + rule.kin_debt[1]); } }
        "law" if !played(w, c) => push_bill(w, c, &o.matter, rs),
        _ => {}
    }
    if instant { if let Some(i) = w.interest.deals.iter().position(|x| x.id == deal) { deals::deliver(w, ctx, i); } }
    let _ = now;
    Ok(deal)
}
fn sell_out(w: &mut World, c: CountryId, o: &Approach, rs: &'static Rules) {
    let rule = &rs.offer;
    let E::Country(x) = o.from else { return };
    if let Some(v) = w.country_mut(x).services.intel.get_mut(c.i()) { *v = (*v + rule.sell_out[0] as f32).min(1.0); }
    w.diplomacy.add_score(c, x, rule.sell_out[1]);
}
pub fn seat(w: &mut World, c: CountryId, matter: &str, rs: &'static Rules) {
    let rule = &rs.offer;
    let mut p = matter.split(':').skip(1);
    let (Some(o), Some(x)) = (p.next().and_then(Office::parse), p.next().and_then(|n| n.parse().ok()).map(PersonId)) else { return };
    if !w.people.get(x.i()).is_some_and(|q| q.country == c && q.active()) { return; }
    let old = w.country(c).politics.holder(o);
    let list = &mut w.country_mut(c).politics.offices;
    list.retain(|y| y.0 != o);
    list.push((o, x));
    if let Some(q) = old.filter(|q| *q != x) { w.person_mut(q).office = None; let now = w.date; crate::attitude::remember(w.person_mut(q), Memory::new(now, E::Country(c), rule.seat[0], "memory.dismissed"), rs); }
    w.person_mut(x).office = Some(o);
    let a = args! {"who" => E::Person(x), "office" => format!("#office.{}", o.id()), "country" => E::Country(c)};
    public_event(w, &[c], "people.interest_post", rule.seat[1], a, &[E::Person(x)], None);
}
pub fn push_bill(w: &mut World, c: CountryId, matter: &str, rs: &'static Rules) {
    let rule = &rs.offer;
    let (Some(id), want) = deals::parse_law(matter) else { return };
    let crowd: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.roles.contains(&Role::Mp)).map(|p| p.id).collect();
    let po = &mut w.country_mut(c).politics;
    let Some(b) = po.bills.iter_mut().find(|b| b.id == id) else { return };
    if !want && b.government >= rule.bill[0] { b.stage = BillStage::Withdrawn; return; }
    for p in crowd.into_iter().step_by(rule.bill_step[0]).take(rule.bill_step[1]) { if !b.promises.iter().any(|q| q.0 == p) { b.promises.push((p, if want { rule.bill[1] } else { rule.bill[2] })); } }
}

fn obey(w: &mut World, ctx: &Ctx, o: &Approach) {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let E::Country(x) = o.from else { return };
    let c = o.country;
    sell_out(w, c, o, rs);
    w.diplomacy.add_score(x, c, rule.obey[0]);
    let iso = w.country(x).iso3.clone();
    let before = w.country(c).measures.len();
    w.country_mut(c).measures.retain(|m| !matches!(&m.op, LawOp::Embargo { country, on: true, .. } if *country == iso));
    let freed = before != w.country(c).measures.len();
    let _ = ctx;
    deals::record(w, New { country: c, what: "secrets", payer: o.from, by: Some(o.by), taker: o.to, via: None, matter: o.matter.clone(), firm: None, amount: 0.0, rest: 0.0, months: 1, state: DealState::Done, knows: vec![] }, rs);
    let me = E::Country(c);
    public_event(w, &[c, x], "people.interest_turn", if freed { rule.obey[1] } else { rule.obey[2] }, args! {"country" => me, "other" => E::Country(x)}, &[me, E::Country(x)], None);
}
fn refuse_obey(w: &mut World, o: &Approach, rs: &'static Rules) {
    let rule = &rs.offer;
    let E::Country(x) = o.from else { return };
    let me = E::Country(x);
    let n = (0..w.person(o.to).secrets.len()).filter(|i| { let s = &w.person(o.to).secrets[*i]; !s.public && s.known_by.contains(&me) }).max_by(|a, b| { let s = &w.person(o.to).secrets; s[*a].severity.total_cmp(&s[*b].severity) });
    let Some(n) = n else { return };
    if let Some((c, m, j)) = crate::leak::any_journalist(w, o.by, rs).or_else(|| crate::leak::any_journalist(w, o.to, rs)) { press::open(w, c, m, j, E::Person(o.to), Some(n as u16), None, rule.obey_proof, Some(o.by), rs); }
}
pub fn refuse(w: &mut World, ctx: &Ctx, id: u32, report: bool) -> Result<(), String> {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let i = find(w, id).ok_or("this offer is no longer open")?;
    let o = w.interest.offers.remove(i);
    hang_up(w, &o);
    let c = o.country;
    if o.what == "obey" { refuse_obey(w, &o, rs); return Ok(()); }
    let rot = lawless(w, ctx.data, c);
    { let l = &mut w.interest.lands[c.i()]; l.refused += 1; l.clean = clamp01(l.clean + if report { rule.clean[0] } else { rule.clean[1] }); if o.amount <= 0.0 { l.debts.retain(|x| x.0 != o.by); } }
    let owed = o.amount <= 0.0;
    deals::sour(w, o.by, o.to, if report { rule.refused[0] } else if owed { rule.refused[1] } else { rule.refused[2] - rule.refused[3] * rot }, if report { "memory.interest_reported" } else if owed { "memory.interest_cheated" } else { "memory.interest_refused" }, rs);
    let a = w.country_mut(c).politics.anchors.entry("favor/2".into()).or_insert(0.0);
    *a -= (rule.favor[0] + rule.favor[1] * rot) * if report { rule.favor[2] } else { 1.0 };
    if report {
        risk::open(w, ctx, c, o.by, "reported", rule.report[0]);
        w.country_mut(c).society.trust = clamp01(w.country(c).society.trust + rule.report[1]);
        public_event(w, &[c], "people.interest_reported", rule.report[2], args! {"who" => E::Person(o.by), "leader" => E::Person(o.to), "from" => o.from}, &[E::Person(o.by), E::Person(o.to)], None);
    }
    Ok(())
}

pub fn standing(w: &mut World, ctx: &Ctx, c: CountryId, to: PersonId) {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let share = w.interest.lands[c.i()].kickback;
    if share > rule.standing_from {
        let jobs: Vec<(usize, FirmId, f64)> = w.network.projects.iter().enumerate().filter(|(_, p)| p.owner == c && !p.done && !p.cancelled).filter_map(|(i, p)| p.contractor.filter(|f| !w.firm(*f).bankrupt && f.country() == c).map(|f| (i, f, p.cost / p.months.max(1) as f64))).collect();
        let mut by: std::collections::BTreeMap<FirmId, f64> = Default::default();
        for (i, f, monthly) in jobs {
            let got = deals::fund(w, ctx.data, E::Firm(f), None, c, monthly * share);
            if got <= 0.0 { continue; }
            w.network.projects[i].cost += got;
            *by.entry(f).or_default() += got;
        }
        for (f, got) in by {
            purse::receive(w, ctx.data, to, got, if w.person(to).traits.cunning > rule.account_cunning[1] { "account" } else { "cash" });
            let minister = w.country(c).politics.holder(Office::Economy).filter(|p| *p != to);
            let boss = deals::face(w, E::Firm(f)).filter(|p| *p != to);
            ongoing(w, c, "kickback", E::Firm(f), boss, to, got, minister.into_iter().collect(), rs);
        }
    }
    if !played(w, c) && w.date.0 % 12 == c.0 as i32 % 12 {
        let rot = lawless(w, ctx.data, c);
        let h = habit(w, to, rot, rs);
        w.interest.lands[c.i()].kickback = h;
        if h > rule.skim_from[0] { if let Some(f) = state_firm(w, c, rs) { let v = w.firm(f).revenue_y * rule.skim_from[1] * h / rule.skim_from[2]; let _ = skim(w, ctx, c, to, f, v, "account"); } }
    }
}
pub fn state_firm(w: &World, c: CountryId, rs: &'static Rules) -> Option<FirmId> { let rule = &rs.offer; w.country(c).firms.iter().filter(|f| !f.bankrupt && f.owners.iter().any(|o| o.0 == E::Country(c) && o.1 > rule.state_firm)).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y).then(b.id.cmp(&a.id))).map(|f| f.id) }
pub fn ongoing(w: &mut World, c: CountryId, what: &str, payer: E, by: Option<PersonId>, taker: PersonId, got: f64, knows: Vec<PersonId>, rs: &'static Rules) -> u32 {
    let rule = &rs.offer;
    let date = w.date;
    match w.interest.deals.iter().position(|d| d.what == what && d.taker == taker && d.payer == payer && !d.told && date.months_since(d.since) < rule.ongoing_months[0]) {
        Some(i) => { let all: Vec<PersonId> = by.into_iter().chain(knows).collect(); deals::grow(w, i, got, &all, rs); w.interest.deals[i].id }
        None => deals::record(w, New { country: c, what, payer, by, taker, via: None, matter: String::new(), firm: if let E::Firm(f) = payer { Some(f) } else { None }, amount: got, rest: 0.0, months: rule.ongoing_months[1], state: DealState::Done, knows }, rs),
    }
}
pub fn spare(w: &World, c: CountryId, f: FirmId, rs: &'static Rules) -> f64 {
    let rule = &rs.offer;
    let taken: f64 = w.interest.deals.iter().filter(|d| d.country == c && d.what == "skim" && d.payer == E::Firm(f)).map(|d| d.amount / (1.0 + w.date.months_since(d.since) as f64 / 12.0)).sum();
    ((w.firm(f).revenue_y * rule.spare[0]).min(rule.spare[1] * income_unit(w, c)) - taken).max(0.0)
}
pub fn skim(w: &mut World, ctx: &Ctx, c: CountryId, to: PersonId, f: FirmId, amount: f64, way: &str) -> f64 {
    let rs = rules(ctx.data);
    let rule = &rs.offer;
    let got = deals::fund(w, ctx.data, E::Firm(f), None, c, amount.min(spare(w, c, f, rs)));
    if got <= 0.0 { return 0.0; }
    purse::receive(w, ctx.data, to, got, way);
    let boss = w.firm(f).ceo.filter(|p| *p != to && w.person(*p).active());
    let treasurer = w.country(c).politics.holder(Office::Finance).filter(|p| *p != to);
    ongoing(w, c, "skim", E::Firm(f), boss, to, got, treasurer.into_iter().collect(), rs);
    let cause = w.cause(Some(c), "cause.people.interest_skim", args! {"firm" => E::Firm(f)}, true);
    w.impact(E::Firm(f), rule.skim_hurt, 0.0, cause);
    got
}
