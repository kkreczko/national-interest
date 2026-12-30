use crate::rules::{Rules, rules};
use super::{deals::{self, New}, lawless, leader, purse, strength};
use crate::{attitude::*, make::*, ops::*, press, talk};
use ni_core::prelude::*;
use EntityRef as E;

pub const FOR: [&str; 7] = ["vote", "verdict", "silence", "article", "loyalty", "influence", "permit"];
pub const SOURCES: [&str; 2] = ["purse", "patron"];

pub fn fear(w: &World, d: &GameData, t: &Traits, c: CountryId) -> f64 { let rule = &rules(d).giving; rule.fear[0] * strength(w, d, c) * (rule.fear[1] - rule.fear[2] * t.cunning) - rule.fear[3] * lawless(w, d, c) }
pub fn fits(w: &World, c: CountryId, p: PersonId, what: &str) -> Result<(), String> {
    let x = w.person(p);
    let r = |k: Role| x.roles.contains(&k);
    let ok = match what {
        "vote" => r(Role::Mp) || r(Role::Senator) || r(Role::Governor) || w.country(c).politics.presidency.as_ref().is_some_and(|q| q.person == Some(p)),
        "verdict" => r(Role::Judge),
        "article" => r(Role::Journalist) || r(Role::Editor),
        "loyalty" => x.country == c && (r(Role::Officer) || r(Role::Spy) || r(Role::Governor) || r(Role::Judge) || x.office.is_some()),
        "influence" => x.country != c && (x.office.is_some() || r(Role::Mp) || r(Role::Senator) || r(Role::Politician)),
        "silence" => true,
        _ => false,
    };
    if ok { Ok(()) } else { Err("this person cannot give what you want to buy".into()) }
}
pub fn margin(w: &World, ctx: &Ctx, c: CountryId, p: PersonId, t: &Traits, what: &str, matter: &str, against: bool, amount: f64) -> Result<f64, String> {
    let rs = rules(ctx.data);
    let rule = &rs.giving;
    let x = w.person(p);
    let shy = fear(w, ctx.data, t, x.country);
    Ok(match what {
        "vote" | "verdict" => talk::vote_margin(w, c, p, t, talk::resist(w, ctx, c, p, matter, against)?, amount, rs) - shy,
        _ => {
            let there = fx(w, c, x.country, amount);
            let purse = rule.purse[0] * x.wealth + rule.purse[1] * income_unit(w, x.country);
            let need = rule.need.get(what).copied().unwrap_or(rule.need_other);
            let feel = if x.country == c { feeling(w, p, rs) } else { x.opinion_of(E::Country(c)) };
            rule.margin[0] * (1.0 + there / purse).ln() * (rule.margin[1] + t.greed) - rule.margin[2] * t.integrity * t.integrity - need + rule.margin[3] * feel - shy - if x.country != c { rule.margin[4] * t.loyalty } else { 0.0 }
        }
    })
}
pub fn patron(w: &World, c: CountryId, boss: PersonId, amount: f64, rs: &'static Rules) -> Option<PersonId> {
    let rule = &rs.giving;
    w.people.iter().filter(|p| p.country == c && p.active() && p.id != boss && matches!(p.roles[0], Role::Owner | Role::Banker | Role::Ceo | Role::Royal) && p.fortune.free() * rule.patron_free > amount)
        .map(|p| (p.id, rule.patron[0] * p.opinion_of(E::Person(boss)) + rule.patron[1] * p.opinion_of(E::Country(c)) + rule.patron[2] * p.traits.greed - rule.patron[3] * p.traits.integrity + rule.patron[4] * (p.wealth / amount.max(1e-9)).max(1.0).ln())).filter(|x| x.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}

pub struct Gift<'a> { pub to: PersonId, pub what: &'a str, pub matter: String, pub against: bool, pub amount: f64, pub source: &'a str, pub via: Option<PersonId>, pub about: Option<PersonId> }
pub fn give(w: &mut World, ctx: &Ctx, c: CountryId, g: Gift) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.giving;
    let boss = leader(w, c).ok_or("this state has no leader who could pay")?;
    let t = w.person(g.to).traits;
    let there = w.person(g.to).country;
    let now = w.date;
    let m = margin(w, ctx, c, g.to, &t, g.what, &g.matter, g.against, g.amount)?;
    let line = if g.what == "verdict" { rule.line[0] } else { rule.line[1] };
    let (me, it) = (E::Person(boss), E::Person(g.to));
    let who = args! {"who" => it};
    if m <= 0.0 {
        let grave = deals::gravity(w, boss, if g.what == "verdict" { "verdict" } else { "vote" }, g.amount, rs);
        let id = w.interest.id();
        let witness = g.via.unwrap_or(g.to);
        w.person_mut(boss).secrets.push(Secret { key: "bribe_given".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: vec![E::Person(witness)], public: false, fake: false });
        deals::sour(w, g.to, boss, rule.insulted[0] - rule.insulted[1] * t.integrity, "memory.interest_insulted", rs);
        if t.integrity + rule.line[2] * t.courage > line && g.via.is_none() {
            let n = w.person(boss).secrets.len() - 1;
            if let Some((pc, pm, j)) = crate::leak::journalist_for(w, g.to, rs).or_else(|| crate::leak::any_journalist(w, g.to, rs)) { press::open(w, pc, pm, j, me, Some(n as u16), None, rule.insulted_proof, Some(g.to), rs); }
            return Ok(Outcome { key: "result.people.pay_outrage".into(), args: who, ..Default::default() });
        }
        return Ok(Outcome { key: "result.people.pay_refused".into(), args: who, ..Default::default() });
    }
    let (payer, sum) = if g.source == "patron" {
        let p = patron(w, c, boss, g.amount, rs).ok_or("no patron is ready to pay this for you")?;
        let got = purse::spend(w, p, g.amount, true, 8, rs).sum;
        w.interest.lands[c.i()].debts.push((p, got));
        deals::bind(w, me, E::Person(p), TieKind::Owes, rule.owes, vec![]);
        (p, got)
    } else {
        if purse::can_pay(w, boss, rs) < g.amount { return Err("you do not have that much at hand".into()); }
        (boss, purse::spend(w, boss, g.amount, true, 8, rs).sum)
    };
    let fee = if let Some(v) = g.via { let f = sum * rule.fee; purse::bribe(w, ctx.data, v, if w.person(v).country == c { f } else { fx(w, c, w.person(v).country, f) }); f } else { 0.0 };
    let got = if there == c { sum - fee } else { fx(w, c, there, sum - fee) };
    purse::bribe(w, ctx.data, g.to, got);
    let knows = if payer != boss { vec![payer] } else { vec![] };
    let id = deals::record(w, New { country: there, what: match g.what { "influence" => "loyalty", x => x }, payer: E::Person(boss), by: None, taker: g.to, via: g.via, matter: if g.against { format!("{}/against", g.matter) } else { g.matter.clone() }, firm: None, amount: got, rest: 0.0, months: rule.months, state: if matches!(g.what, "vote" | "verdict") { DealState::Pending } else { DealState::Done }, knows }, rs);
    let grave = w.interest.deal(id).map_or(rule.gravity_none, |d| d.gravity);
    let known: Vec<E> = [Some(g.via.unwrap_or(g.to)), Some(payer).filter(|p| *p != boss)].into_iter().flatten().map(E::Person).collect();
    w.person_mut(boss).secrets.push(Secret { key: "bribe_given".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: known, public: false, fake: false });
    let cause = w.cause(Some(c), "cause.people.interest_pay", args! {"who" => it}, true);
    match g.what {
        "vote" | "verdict" => { let gap = talk::resist(w, ctx, c, g.to, &g.matter, g.against)?; talk::promise(w, c, g.to, &g.matter, g.against, gap + rule.promise); }
        "silence" => hush(w, g.to),
        "article" => article(w, c, g.to, g.about, cause, rs),
        "loyalty" => loyalty(w, c, g.to, 1.0, rs),
        _ => { let k = rule.friend[0] + rule.friend[1] * w.person(g.to).influence; w.diplomacy.add_score(c, there, k); let v = w.diplomacy.trust_mut(there, c); *v = (*v + rule.friend[2]).min(1.0); remember(w.person_mut(g.to), Memory { cause: Some(cause), ..Memory::new(now, E::Country(c), rule.friend[3], "memory.interest_friend") }, rs); }
    }
    let x = w.person_mut(g.to);
    remember(x, Memory { cause: Some(cause), args: args! {"who" => me}, ..Memory::new(now, me, rule.paid, "memory.interest_paid") }, rs);
    Ok(Outcome { args: who, data: json!({"deal": id, "payer": E::Person(payer)}), ..Outcome::ok("result.people.pay", cause) })
}
fn hush(w: &mut World, p: PersonId) {
    for c in &mut w.countries { for o in &mut c.media { for q in &mut o.inquiries { if q.journalist == p || q.source == Some(p) { q.killed = true; } } } }
    for d in &mut w.interest.deals { if d.leak.is_some_and(|l| l.0 == p) && !d.told { d.leak = None; } }
}
fn article(w: &mut World, c: CountryId, j: PersonId, about: Option<PersonId>, cause: CauseId, rs: &'static Rules) {
    let rule = &rs.giving;
    let Some(E::Media(mc, m)) = w.person(j).employer else { return };
    if let Some(q) = about {
        let n = (0..w.person(q).secrets.len()).filter(|i| !w.person(q).secrets[*i].public).max_by(|a, b| { let s = &w.person(q).secrets; s[*a].severity.total_cmp(&s[*b].severity) });
        if let Some(n) = n { press::open(w, mc, m, j, E::Person(q), Some(n as u16), None, rule.article_proof, None, rs); return; }
        if let Some(i) = w.person(q).party { let r = w.country(mc).media[m as usize].reach; w.impact(E::Party(w.person(q).country, i), rule.article[0] * r.sqrt(), 0.0, cause); }
    } else if let Some(i) = w.country(c).politics.government.coalition.first().copied() { let r = w.country(mc).media[m as usize].reach; w.impact(E::Party(c, i), rule.article[1] * r.sqrt(), 0.0, cause); }
}
pub fn loyalty(w: &mut World, c: CountryId, p: PersonId, k: f64, rs: &'static Rules) {
    let rule = &rs.giving;
    let now = w.date;
    let x = w.person_mut(p);
    remember(x, Memory::new(now, E::Country(c), rule.loyal[0] * k, "memory.interest_loyal"), rs);
    let (office, first, infl) = (x.office, x.roles[0], x.influence);
    let slot = match (office, first) { (Some(Office::ArmyChief | Office::Defense), _) | (_, Role::Officer) => Some(0), (Some(Office::IntelligenceChief), _) | (_, Role::Spy) => Some(1), (_, Role::Owner | Role::Banker | Role::Ceo) => Some(2), _ => None };
    let po = &mut w.country_mut(c).politics;
    if let Some(i) = slot { let v = po.anchors.entry(format!("favor/{i}")).or_insert(0.0); *v = (*v + rule.loyal[1] * infl * k * (1.0 - rule.loyal[2] * *v).max(rule.loyal[3])).min(rule.loyal[4]); }
    for g in po.powers.governors.iter_mut().filter(|g| g.person == Some(p)) { g.relation = (g.relation + rule.loyal[5] * k).min(1.0); }
    refresh(w, p, rs);
}
pub fn campaign(w: &mut World, c: CountryId, amount: f64, hidden: bool, rs: &'static Rules) -> Result<Outcome, String> {
    let rule = &rs.giving;
    let boss = leader(w, c).ok_or("this state has no leader who could pay")?;
    let i = w.person(boss).party.or(w.country(c).politics.government.coalition.first().copied()).ok_or("there is no party to give money to")?;
    if purse::can_pay(w, boss, rs) < amount { return Err("you do not have that much at hand".into()); }
    let sum = purse::spend(w, boss, amount, hidden, 9, rs).sum;
    let me = E::Party(c, i);
    let cause = w.cause(Some(c), "cause.people.interest_campaign", args! {"party" => me}, hidden);
    w.impact(me, rule.campaign, sum, cause);
    let now = w.date;
    if hidden {
        let grave = deals::gravity(w, boss, "vote", sum, rs);
        let banker = w.people.iter().filter(|p| p.country == c && p.active() && p.party == Some(i) && p.id != boss).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| E::Person(p.id));
        w.person_mut(boss).secrets.push(Secret { key: "slush_fund".into(), args: args! {"year" => now.year()}, severity: grave, known_by: banker.into_iter().collect(), public: false, fake: false });
    }
    Ok(Outcome { args: args! {"party" => me}, ..Outcome::ok("result.people.fund_campaign", cause) })
}
