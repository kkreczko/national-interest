use crate::rules::{Rules, rules};
use super::{deals, lawless, leader, offers, purse, risk, shop, strength};
use crate::{make::*, press::say, talk};
use ni_core::prelude::*;
use EntityRef as E;

fn r3(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
struct Lens<'a> { w: &'a World, d: &'a GameData, lang: &'a str }
impl Lens<'_> {
    fn t(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn who(&self, e: E) -> Value { json!({"id": e, "name": self.w.name(self.d, e, self.lang)}) }
    fn person(&self, p: PersonId) -> Value { let x = self.w.person(p); json!({"id": E::Person(p), "name": x.called(self.lang), "female": x.female, "face": x.face, "age": x.age(self.w.date), "role": role_id(x.roles[0]), "roles": x.roles.iter().map(|r| role_id(*r)).collect::<Vec<_>>(), "position": x.office.map_or_else(|| self.t(&role_key(x)), |o| self.t(&format!("office.{}", o.id()))), "country": x.country, "status": format!("{:?}", x.status).to_lowercase(), "party": x.party.map(|i| E::Party(x.country, i))}) }
    fn matter(&self, c: CountryId, p: PersonId, what: &str, m: &str, firm: Option<FirmId>) -> String {
        if let Some(t) = offers::bill_title(self.w, c, m) { return t; }
        if let Some((k, ..)) = deals::parse_policy(m) { return self.t(&format!("policy.{k}")); }
        if let Some(k) = m.strip_prefix("office:").and_then(|s| s.split(':').next()) { return self.t(&format!("office.{k}")); }
        if let Some(n) = offers::kin_name(self.w, p, m) { return spelled(&n, self.lang).to_string(); }
        if let Some(x) = m.strip_prefix("case:").and_then(|s| s.split('/').next()).and_then(|s| s.parse::<u32>().ok()) { if let Some(t) = self.w.country(c).politics.powers.court.as_ref().and_then(|k| k.cases.iter().find(|q| q.id == x)).map(|q| q.title.clone()) { return t; } }
        let _ = what;
        firm.map(|f| self.w.name(self.d, E::Firm(f), self.lang)).unwrap_or_default()
    }
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value, country: Option<CountryId>, lang: &str) -> Option<Result<Value, String>> {
    let c = country.or(v.country);
    Some(match method {
        "purse" => c.ok_or("choose a country".to_string()).and_then(|c| if v.sees(c) { ledger(w, ctx, c, lang) } else { Err("a private ledger is seen only by its owner".into()) }),
        "bribable" => c.ok_or("choose a country".to_string()).and_then(|c| if v.sees(c) { Ok(json!(targets(w, ctx, c, lang, p["purpose"].as_str().unwrap_or("loyalty")))) } else { Err("a private ledger is seen only by its owner".into()) }),
        "skin" => c.ok_or("choose a country".to_string()).map(|c| json!({"skin": if v.country == Some(c) { w.interest.land(c).map(|l| l.skin.clone()).unwrap_or_default() } else { String::new() }})),
        _ => return None,
    })
}
fn targets(w: &World, ctx: &Ctx, c: CountryId, lang: &str, what: &str) -> Vec<Value> {
    let rule = &rules(ctx.data).interest_view;
    let l = Lens { w, d: ctx.data, lang };
    let boss = leader(w, c);
    let mut v: Vec<&Person> = w.people.iter().filter(|x| x.active() && Some(x.id) != boss && super::giving::fits(w, c, x.id, what).is_ok() && (what != "silence" || x.country == c && (matches!(x.roles[0], Role::Journalist | Role::Editor) || w.interest.deals.iter().any(|d| d.knows.contains(&x.id) && Some(d.taker) == boss)))).collect();
    v.sort_by(|a, b| b.influence.total_cmp(&a.influence).then(a.id.cmp(&b.id)));
    v.into_iter().take(rule.targets).map(|x| { let mut o = l.person(x.id); o["influence"] = json!(r3(x.influence)); o["matters"] = json!(if matches!(what, "vote" | "verdict") { talk::matters(w, c, x.id) } else { vec![] }.into_iter().map(|m| json!({"id": m.0, "title": m.1})).collect::<Vec<_>>()); o }).collect()
}

pub fn trophies(w: &World, c: CountryId, p: PersonId, rs: &'static Rules) -> Vec<&'static str> {
    let rule = &rs.interest_view;
    let me = E::Person(p);
    let l = w.interest.land(c);
    let po = &w.country(c).politics;
    let had = |k: &str| w.events.iter().rev().any(|e| e.key == k && e.entities.contains(&me));
    let mut v = vec![];
    if l.is_some_and(|l| l.clean > rule.clean) { v.push("clean"); }
    if w.date.months_since(l.map_or(w.date, |l| l.since)) >= rule.years { v.push("years"); }
    if had("people.leader_attempt") || had("people.leader_shot") || had("people.interest_double") { v.push("survivor"); }
    if w.wars.iter().any(|x| x.until.is_some() && (x.attackers.contains(&c) && x.score > rule.victory || x.defenders.contains(&c) && x.score < rule.victory_lost) && l.is_some_and(|l| x.since >= l.since)) { v.push("victory"); }
    if po.approval > rule.beloved { v.push("beloved"); }
    if po.anchors.get("legacy").is_some_and(|x| *x > rule.legacy) { v.push("legacy"); }
    v
}

pub fn ledger(w: &World, ctx: &Ctx, c: CountryId, lang: &str) -> Result<Value, String> {
    let rs = rules(ctx.data);
    let rule = &rs.interest_view;
    let w = w.late();
    let l = Lens { w, d: ctx.data, lang };
    if !w.interest.on() { return Ok(json!({"ready": false})); }
    let p = leader(w, c).ok_or("this state has no leader")?;
    let x = w.person(p);
    let f = &x.fortune;
    let me = E::Person(p);
    let land = &w.interest.lands[c.i()];
    let assets: Vec<Value> = f.assets.iter().map(|a| json!({"kind": a.kind.id(), "name": l.t(&format!("interest.asset.{}", a.kind.id())), "place": l.who(E::Country(a.place)), "value": a.value, "declared": a.declared, "trace": r3(a.trace as f64), "dirty": r3(a.dirty as f64), "frozen": a.frozen})).collect();
    let shares: Vec<Value> = w.countries.iter().flat_map(|k| k.firms.iter()).filter_map(|k| k.owners.iter().find(|o| o.0 == me).map(|o| json!({"firm": l.who(E::Firm(k.id)), "share": o.1, "value": o.1 * k.share_price * k.shares}))).collect();
    let flow: Vec<Value> = FLOWS.iter().zip(f.flow).filter(|x| x.1.abs() > 1e-7).map(|(k, v)| json!({"id": k, "name": l.t(&format!("interest.flow.{k}")), "value": v})).collect();
    let offers: Vec<Value> = w.interest.offers.iter().filter(|o| o.country == c && o.to == p).map(|o| { let (key, a) = offers::line(w, ctx.data, o); json!({"id": o.id, "what": o.what, "name": l.t(&format!("interest.what.{}", o.what)), "from": l.who(o.from), "by": l.person(o.by), "amount": o.amount, "matter": l.matter(c, p, &o.what, &o.matter, o.firm), "until": o.until, "text": say(w, ctx.data, lang, &key, &a)}) }).collect();
    let mut deals: Vec<&Deal> = w.interest.deals.iter().filter(|d| d.taker == p || d.payer == me).collect();
    deals.sort_by_key(|d| std::cmp::Reverse((d.state == DealState::Pending, d.since, d.id)));
    let deals: Vec<Value> = deals.into_iter().take(rule.deals).map(|d| {
        let mut knows: Vec<PersonId> = d.knows.clone();
        if d.taker != p { knows.push(d.taker); }
        knows.retain(|q| *q != p);
        let known: Vec<Value> = knows.iter().map(|q| { let mut v = l.person(*q); let feel = crate::attitude::reasons_about(w, Viewer { country: Some(c), omniscient: false }, *q, E::Person(p), rs).iter().filter(|r| r.known).map(|r| r.value).sum::<f64>().clamp(-1.0, 1.0); v["feel"] = json!(r3(feel)); v["dead"] = json!(w.person(*q).status == LifeStatus::Dead); v }).collect();
        let other = if d.taker == p { d.by.map_or_else(|| l.who(d.payer), |q| l.person(q)) } else { l.person(d.taker) };
        json!({"id": d.id, "what": d.what, "name": l.t(&format!("interest.what.{}", d.what)), "given": d.taker != p, "with": other, "payer": l.who(d.payer), "amount": if d.taker == p { d.amount } else { d.amount * crate::ops::fx(w, w.person(d.taker).country, c, 1.0) }, "rest": d.rest, "matter": l.matter(d.country, d.taker, &d.what, &d.matter, d.firm), "since": d.since, "due": d.due, "state": d.state.id(), "state_name": l.t(&format!("interest.state.{}", d.state.id())), "knows": known, "gravity": r3(d.gravity),
            "leaker": d.told.then(|| if knows.len() == 1 { Some(l.person(knows[0])) } else { None }).flatten()})
    }).collect();
    let parts = risk::exposure(w, ctx, p);
    let total: f64 = parts.iter().map(|x| x.1).sum();
    let reasons: Vec<Value> = parts.iter().map(|(k, v)| json!({"id": k, "text": l.t(&format!("interest.risk.{k}")), "value": r3(*v)})).collect();
    let free = purse::can_pay(w, p, rs);
    let goods: Vec<Value> = shop::book(ctx.data).iter().map(|g| {
        let own: Vec<&Owned> = f.goods.iter().filter(|o| o.id == g.id).collect();
        let cost = shop::price(w, c, g);
        let bar = if g.id == "style_cell" && own.is_empty() { shop::austere(w, c, p, rs).err() } else { None };
        json!({"id": g.id, "group": g.group, "name": l.t(&format!("interest.good.{}", g.id)), "about": l.t(&format!("interest.good.{}.about", g.id)), "price": cost, "upkeep": cost * g.upkeep, "target": g.target, "many": g.many, "owned": own.iter().map(|o| json!({"since": o.since, "target": o.target.map(|e| l.who(e)), "out": o.out})).collect::<Vec<_>>(), "afford": free >= cost, "barred": bar, "show": g.show})
    }).collect();
    let probes: Vec<Value> = w.interest.probes.iter().filter(|q| q.country == c && (q.stage != ProbeStage::Dropped)).filter(|q| q.stage != ProbeStage::Inquiry || q.by == "order" || q.by == "reported" || w.country(c).services.counter > rs.case.seen_counter).map(|q| json!({"id": q.id, "who": l.person(q.who), "ours": q.who == p, "by": l.t(&format!("interest.by.{}", q.by)), "stage": q.stage.id(), "stage_name": l.t(&format!("interest.stage.{}", q.stage.id())), "since": q.since, "moved": q.moved, "taken": q.taken})).collect();
    let fall = risk::odds(w, ctx, c, p, None, false);
    let coup = risk::odds(w, ctx, c, p, None, true);
    let outlets: Vec<Value> = w.country(c).media.iter().enumerate().filter(|(_, m)| m.owner != Some(E::Country(c))).map(|(i, m)| json!({"id": E::Media(c, i as u8), "name": w.name(ctx.data, E::Media(c, i as u8), lang), "reach": r3(m.reach)})).collect();
    Ok(json!({
        "ready": true, "person": l.person(p), "total": f.total(), "hidden": f.hidden(), "free": free, "dirty": f.dirty(), "shares_value": f.shares, "assets": assets, "shares": shares, "flow": flow, "offers": offers, "deals": deals,
        "exposure": {"value": r3(total.clamp(0.0, 1.0)), "reasons": reasons}, "goods": goods, "probes": probes, "kickback": land.kickback, "clean": r3(land.clean), "skin": land.skin, "filed": land.filed.map(|x| x.0),
        "debts": land.debts.iter().map(|(q, v)| json!({"who": l.person(*q), "amount": v})).collect::<Vec<_>>(), "outlets": outlets, "trophies": trophies(w, c, p, rs).into_iter().map(|k| json!({"id": k, "name": l.t(&format!("interest.trophy.{k}"))})).collect::<Vec<_>>(),
        "fall": {"threat": r3(fall.threat), "escape": r3(fall.escape), "coup_threat": r3(coup.threat), "coup_escape": r3(coup.escape)}, "corruption": r3(lawless(w, ctx.data, c)), "law": r3(strength(w, ctx.data, c)),
        "state_firms": w.country(c).firms.iter().filter(|k| !k.bankrupt && k.owners.iter().any(|o| o.0 == E::Country(c) && o.1 > rule.state_share)).map(|k| json!({"id": E::Firm(k.id), "name": k.name, "limit": offers::spare(w, c, k.id, rs)})).collect::<Vec<_>>(),
    }))
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let rs = rules(ctx.data);
    let w = w.late();
    if !w.interest.on() || !ask.sees { return if ask.concept.starts_with("purse") || ask.concept.starts_with("holding") || ask.concept.starts_with("private_good") { Some(Card::words("#card.interest_closed")) } else { None }; }
    let c = ask.country;
    let p = leader(w, c)?;
    let f = &w.person(p).fortune;
    let shut = Card::of(f.total());
    Some(match ask.concept {
        "purse" => { let mut k = shut; for kind in AssetKind::ALL { let v: f64 = f.assets.iter().filter(|a| a.kind == kind).map(|a| a.value).sum(); if v > 0.0 { k = k.part(&format!("#interest.asset.{}", kind.id()), v, ""); } } if f.shares > 0.0 { k = k.part("#interest.asset.shares", f.shares, ""); } k }
        "purse_hidden" => { let mut k = Card::of(f.hidden()); for kind in AssetKind::ALL { let v: f64 = f.assets.iter().filter(|a| a.kind == kind && !a.declared).map(|a| a.value).sum(); if v > 0.0 { k = k.part(&format!("#interest.asset.{}", kind.id()), v, ""); } } k.fact("#interest.dirty", f.dirty(), "money", "") }
        "holding.*" => { let v = if ask.item == "shares" { f.shares } else { let kind = AssetKind::parse(ask.item)?; f.assets.iter().filter(|a| a.kind == kind).map(|a| a.value).sum() }; Card::of(v) }
        "purse_flow.*" => { let i = FLOWS.iter().position(|k| *k == ask.item)?; Card::of(f.flow[i] as f64) }
        "private_good.*" => { let g = shop::find(ctx.data, ask.item)?; let v = shop::price(w, c, g); Card::of(v).fact("#interest.upkeep", v * g.upkeep, "money", "purse_flow.upkeep") }
        "purse_free" => Card::of(purse::can_pay(w, p, rs)).fact("#interest.frozen", f.assets.iter().filter(|a| a.frozen.is_some()).map(|a| a.value).sum(), "money", ""),
        "purse_risk" => { let v = risk::exposure(w, ctx, p); let sum: f64 = v.iter().map(|x| x.1).sum(); let mut k = Card::of(sum.clamp(0.0, 1.0)); for (id, x) in v { k = k.part(&format!("#interest.risk.{id}"), x, ""); } k }
        "purse_clean" => Card::of(w.interest.lands[c.i()].clean),
        "purse_escape" => { let o = risk::odds(w, ctx, c, p, None, true); Card::of(o.escape).fact("#interest.threat", o.threat, "percent", "") }
        "lawlessness" => Card::of(lawless(w, ctx.data, c)),
        "prosecution" => { let v = |k: &str| policy(w, ctx.data, c, k); let able = w.country(c).able(); Card::of(strength(w, ctx.data, c)).part("#policy.anticorruption", rs.law.strength[0] * v("anticorruption"), "policy.anticorruption").part("#policy.judicial_independence", rs.law.strength[1] * v("judicial_independence"), "policy.judicial_independence").part("#policy.press_freedom", rs.law.strength[2] * v("press_freedom"), "policy.press_freedom").part("#interest.administration", rs.law.strength[3] * able, "") }
        _ => return None,
    })
}

pub fn calls(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let Some(p) = leader(w, c) else { return vec![] };
    w.interest.offers.iter().filter(|o| o.country == c && o.to == p).map(|o| {
        let (key, a) = offers::line(w, ctx.data, o);
        let press = o.what == "obey";
        let mut k = Call::new(format!("bribe:{}", o.id), if press { "threat" } else { "offer" }, &key, a, o.since, o.until)
            .from(o.from, Some(o.by))
            .reply(Answer::new("no", if press { "reply.refuse_obey" } else { "reply.decline" }, "people.refuse_offer", json!({"offer": o.id})))
            .reply(Answer::new("report", "reply.report", "people.refuse_offer", json!({"offer": o.id, "report": true})))
            .reply(Answer::new("yes", if press { "reply.obey" } else { "reply.take" }, "people.take_offer", json!({"offer": o.id})))
            .lapses(if press { "lapse.obey" } else { "lapse.bribe" });
        let risk: f64 = risk::exposure(w, ctx, p).iter().map(|x| x.1).sum();
        k = k.titled(&format!("call.{}.title", key.trim_end_matches("_debt"))).stake(if press { "call.stake.obey" } else { "call.stake.bribe" }, args! {"n" => (100.0 * risk.clamp(0.0, 1.0)).round()}).see("interest", json!({"tab": "exposure"}));
        k = if press { k.now("call.why.pressed", args! {"from" => o.from}) } else if o.amount <= 0.0 { k.now("call.why.debt", args! {}) } else { k.now("call.why.gain", args! {"from" => o.from, "gain" => o.gain}) };
        k.grave = press;
        k.sole = true;
        k
    }).collect()
}
