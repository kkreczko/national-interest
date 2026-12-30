use crate::rules::{Rules, rules};
use super::{deals::{self, New}, lawless, leader, purse, strength};
use crate::{attitude::*, make::*, ops::*, press, talk};
use ni_core::prelude::*;
use EntityRef as E;

pub const FOR: [&str; 7] = ["vote", "verdict", "silence", "article", "loyalty", "influence", "permit"];
pub const SOURCES: [&str; 2] = ["purse", "patron"];

pub fn fear(w: &World, d: &GameData, t: &Traits, c: CountryId) -> f64 { 0.32 * strength(w, d, c) * (1.2 - 0.6 * t.cunning) - 0.1 * lawless(w, d, c) }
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
    let x = w.person(p);
    let shy = fear(w, ctx.data, t, x.country);
    Ok(match what {
        "vote" | "verdict" => talk::vote_margin(w, c, p, t, talk::resist(w, ctx, c, p, matter, against)?, amount, rs) - shy,
        _ => {
            let there = fx(w, c, x.country, amount);
            let purse = 0.2 * x.wealth + 3.0 * income_unit(w, x.country);
            let need = match what { "silence" => 0.12, "article" => 0.2, "loyalty" => 0.08, _ => 0.28 };
            let feel = if x.country == c { feeling(w, p, rs) } else { x.opinion_of(E::Country(c)) };
            0.5 * (1.0 + there / purse).ln() * (0.3 + t.greed) - 0.45 * t.integrity * t.integrity - need + 0.35 * feel - shy - if x.country != c { 0.12 * t.loyalty } else { 0.0 }
        }
    })
}
pub fn patron(w: &World, c: CountryId, boss: PersonId, amount: f64) -> Option<PersonId> {
    w.people.iter().filter(|p| p.country == c && p.active() && p.id != boss && matches!(p.roles[0], Role::Owner | Role::Banker | Role::Ceo | Role::Royal) && p.fortune.free() * 0.35 > amount)
        .map(|p| (p.id, 0.6 * p.opinion_of(E::Person(boss)) + 0.4 * p.opinion_of(E::Country(c)) + 0.3 * p.traits.greed - 0.4 * p.traits.integrity + 0.03 * (p.wealth / amount.max(1e-9)).max(1.0).ln())).filter(|x| x.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}

pub struct Gift<'a> { pub to: PersonId, pub what: &'a str, pub matter: String, pub against: bool, pub amount: f64, pub source: &'a str, pub via: Option<PersonId>, pub about: Option<PersonId> }
pub fn give(w: &mut World, ctx: &Ctx, c: CountryId, g: Gift) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let boss = leader(w, c).ok_or("this state has no leader who could pay")?;
    let t = w.person(g.to).traits;
    let there = w.person(g.to).country;
    let now = w.date;
    let m = margin(w, ctx, c, g.to, &t, g.what, &g.matter, g.against, g.amount)?;
    let line = if g.what == "verdict" { 0.72 } else { 0.86 };
    let (me, it) = (E::Person(boss), E::Person(g.to));
    let who = args! {"who" => it};
    if m <= 0.0 {
        let grave = deals::gravity(w, boss, if g.what == "verdict" { "verdict" } else { "vote" }, g.amount);
        let id = w.interest.id();
        let witness = g.via.unwrap_or(g.to);
        w.person_mut(boss).secrets.push(Secret { key: "bribe_given".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: vec![E::Person(witness)], public: false, fake: false });
        deals::sour(w, g.to, boss, -0.18 - 0.2 * t.integrity, "memory.interest_insulted", rs);
        if t.integrity + 0.35 * t.courage > line && g.via.is_none() {
            let n = w.person(boss).secrets.len() - 1;
            if let Some((pc, pm, j)) = crate::leak::journalist_for(w, g.to, rs).or_else(|| crate::leak::any_journalist(w, g.to, rs)) { press::open(w, pc, pm, j, me, Some(n as u16), None, 0.7, Some(g.to), rs); }
            return Ok(Outcome { key: "result.people.pay_outrage".into(), args: who, ..Default::default() });
        }
        return Ok(Outcome { key: "result.people.pay_refused".into(), args: who, ..Default::default() });
    }
    let (payer, sum) = if g.source == "patron" {
        let p = patron(w, c, boss, g.amount).ok_or("no patron is ready to pay this for you")?;
        let got = purse::spend(w, p, g.amount, true, 8).sum;
        w.interest.lands[c.i()].debts.push((p, got));
        deals::bind(w, me, E::Person(p), TieKind::Owes, 0.5, vec![]);
        (p, got)
    } else {
        if purse::can_pay(w, boss) < g.amount { return Err("you do not have that much at hand".into()); }
        (boss, purse::spend(w, boss, g.amount, true, 8).sum)
    };
    let fee = if let Some(v) = g.via { let f = sum * 0.08; purse::bribe(w, ctx.data, v, if w.person(v).country == c { f } else { fx(w, c, w.person(v).country, f) }); f } else { 0.0 };
    let got = if there == c { sum - fee } else { fx(w, c, there, sum - fee) };
    purse::bribe(w, ctx.data, g.to, got);
    let knows = if payer != boss { vec![payer] } else { vec![] };
    let id = deals::record(w, New { country: there, what: match g.what { "influence" => "loyalty", x => x }, payer: E::Person(boss), by: None, taker: g.to, via: g.via, matter: if g.against { format!("{}/against", g.matter) } else { g.matter.clone() }, firm: None, amount: got, rest: 0.0, months: 24, state: if matches!(g.what, "vote" | "verdict") { DealState::Pending } else { DealState::Done }, knows });
    let grave = w.interest.deal(id).map_or(0.4, |d| d.gravity);
    let known: Vec<E> = [Some(g.via.unwrap_or(g.to)), Some(payer).filter(|p| *p != boss)].into_iter().flatten().map(E::Person).collect();
    w.person_mut(boss).secrets.push(Secret { key: "bribe_given".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: known, public: false, fake: false });
    let cause = w.cause(Some(c), "cause.people.interest_pay", args! {"who" => it}, true);
    match g.what {
        "vote" | "verdict" => { let gap = talk::resist(w, ctx, c, g.to, &g.matter, g.against)?; talk::promise(w, c, g.to, &g.matter, g.against, gap + 0.22); }
        "silence" => hush(w, g.to),
        "article" => article(w, c, g.to, g.about, cause, rs),
        "loyalty" => loyalty(w, c, g.to, 1.0, rs),
        _ => { let k = 3.0 + 9.0 * w.person(g.to).influence; w.diplomacy.add_score(c, there, k); let v = w.diplomacy.trust_mut(there, c); *v = (*v + 0.02).min(1.0); remember(w.person_mut(g.to), Memory { cause: Some(cause), ..Memory::new(now, E::Country(c), 0.35, "memory.interest_friend") }, rs); }
    }
    let x = w.person_mut(g.to);
    remember(x, Memory { cause: Some(cause), args: args! {"who" => me}, ..Memory::new(now, me, 0.22, "memory.interest_paid") }, rs);
    Ok(Outcome { args: who, data: json!({"deal": id, "payer": E::Person(payer)}), ..Outcome::ok("result.people.pay", cause) })
}
fn hush(w: &mut World, p: PersonId) {
    for c in &mut w.countries { for o in &mut c.media { for q in &mut o.inquiries { if q.journalist == p || q.source == Some(p) { q.killed = true; } } } }
    for d in &mut w.interest.deals { if d.leak.is_some_and(|l| l.0 == p) && !d.told { d.leak = None; } }
}
fn article(w: &mut World, c: CountryId, j: PersonId, about: Option<PersonId>, cause: CauseId, rs: &'static Rules) {
    let Some(E::Media(mc, m)) = w.person(j).employer else { return };
    if let Some(q) = about {
        let n = (0..w.person(q).secrets.len()).filter(|i| !w.person(q).secrets[*i].public).max_by(|a, b| { let s = &w.person(q).secrets; s[*a].severity.total_cmp(&s[*b].severity) });
        if let Some(n) = n { press::open(w, mc, m, j, E::Person(q), Some(n as u16), None, 0.45, None, rs); return; }
        if let Some(i) = w.person(q).party { let r = w.country(mc).media[m as usize].reach; w.impact(E::Party(w.person(q).country, i), -0.25 * r.sqrt(), 0.0, cause); }
    } else if let Some(i) = w.country(c).politics.government.coalition.first().copied() { let r = w.country(mc).media[m as usize].reach; w.impact(E::Party(c, i), 0.3 * r.sqrt(), 0.0, cause); }
}
pub fn loyalty(w: &mut World, c: CountryId, p: PersonId, k: f64, rs: &'static Rules) {
    let now = w.date;
    let x = w.person_mut(p);
    remember(x, Memory::new(now, E::Country(c), 0.3 * k, "memory.interest_loyal"), rs);
    let (office, first, infl) = (x.office, x.roles[0], x.influence);
    let slot = match (office, first) { (Some(Office::ArmyChief | Office::Defense), _) | (_, Role::Officer) => Some(0), (Some(Office::IntelligenceChief), _) | (_, Role::Spy) => Some(1), (_, Role::Owner | Role::Banker | Role::Ceo) => Some(2), _ => None };
    let po = &mut w.country_mut(c).politics;
    if let Some(i) = slot { let v = po.anchors.entry(format!("favor/{i}")).or_insert(0.0); *v = (*v + 0.09 * infl * k * (1.0 - 2.0 * *v).max(0.2)).min(0.4); }
    for g in po.powers.governors.iter_mut().filter(|g| g.person == Some(p)) { g.relation = (g.relation + 0.3 * k).min(1.0); }
    refresh(w, p, rs);
}
pub fn campaign(w: &mut World, c: CountryId, amount: f64, hidden: bool) -> Result<Outcome, String> {
    let boss = leader(w, c).ok_or("this state has no leader who could pay")?;
    let i = w.person(boss).party.or(w.country(c).politics.government.coalition.first().copied()).ok_or("there is no party to give money to")?;
    if purse::can_pay(w, boss) < amount { return Err("you do not have that much at hand".into()); }
    let sum = purse::spend(w, boss, amount, hidden, 9).sum;
    let me = E::Party(c, i);
    let cause = w.cause(Some(c), "cause.people.interest_campaign", args! {"party" => me}, hidden);
    w.impact(me, 0.15, sum, cause);
    let now = w.date;
    if hidden {
        let grave = deals::gravity(w, boss, "vote", sum);
        let banker = w.people.iter().filter(|p| p.country == c && p.active() && p.party == Some(i) && p.id != boss).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| E::Person(p.id));
        w.person_mut(boss).secrets.push(Secret { key: "slush_fund".into(), args: args! {"year" => now.year()}, severity: grave, known_by: banker.into_iter().collect(), public: false, fake: false });
    }
    Ok(Outcome { args: args! {"party" => me}, ..Outcome::ok("result.people.fund_campaign", cause) })
}
