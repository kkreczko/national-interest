use crate::rules::{Rules, rules};
use super::{leader, purse, risk};
use crate::{attitude::*, leak::{self, Motive}, make::*, ops::*, press, talk::money};
use ni_core::prelude::*;
use EntityRef as E;

pub const SOLD: [&str; 10] = ["contract", "law", "permit", "post", "verdict", "article", "vote", "silence", "loyalty", "secrets"];
pub const OWN: [&str; 3] = ["kickback", "skim", "insider"];
pub fn secret_of(what: &str) -> String { match what { "kickback" => "kickbacks".into(), "skim" => "skimming".into(), "insider" => "insider_trading".into(), "kin" => "nepotism".into(), "patronage" => "quiet_money".into(), w => format!("sold_{w}") } }
fn weight(what: &str, rs: &'static Rules) -> f64 { rs.deal.weight.get(what).copied().unwrap_or(rs.deal.weight_other) }

pub struct New<'a> {
    pub country: CountryId, pub what: &'a str, pub payer: E, pub by: Option<PersonId>, pub taker: PersonId, pub via: Option<PersonId>, pub matter: String, pub firm: Option<FirmId>,
    pub amount: f64, pub rest: f64, pub months: i32, pub state: DealState, pub knows: Vec<PersonId>,
}
pub fn gravity(w: &World, p: PersonId, what: &str, amount: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.deal;
    let size = (1.0 + amount / income_unit(w, w.person(p).country)).log10();
    (weight(what, rs) * (rule.gravity[0] + rule.gravity[1] * size)).clamp(rule.gravity[2], rule.gravity[3])
}
pub fn record(w: &mut World, n: New, rs: &'static Rules) -> u32 {
    let rule = &rs.deal;
    let id = w.interest.id();
    let now = w.date;
    let grave = gravity(w, n.taker, n.what, n.amount, rs);
    let mut knows: Vec<PersonId> = n.by.into_iter().chain(n.via).chain(n.knows).filter(|p| *p != n.taker && w.people.get(p.i()).is_some_and(|x| x.status != LifeStatus::Dead)).collect();
    knows.sort();
    knows.dedup();
    let mut known: Vec<E> = knows.iter().map(|p| E::Person(*p)).collect();
    if let E::Country(c) = n.payer { if c != n.country { known.push(n.payer); bind(w, E::Person(n.taker), n.payer, TieKind::Leverage, rule.hold[0] * grave + rule.hold[1], vec![c]); } }
    w.person_mut(n.taker).secrets.push(Secret { key: secret_of(n.what), args: args! {"deal" => id, "year" => now.year(), "payer" => n.payer}, severity: grave, known_by: known, public: false, fake: false });
    w.interest.deals.push(Deal { id, country: n.country, what: n.what.into(), payer: n.payer, by: n.by, taker: n.taker, via: n.via, matter: n.matter, firm: n.firm, amount: n.amount, rest: n.rest, gravity: grave, since: now, due: now.plus(n.months), state: n.state, knows, leak: None, told: false });
    id
}
pub fn grow(w: &mut World, i: usize, amount: f64, knows: &[PersonId], rs: &'static Rules) {
    let rule = &rs.deal;
    let now = w.date;
    let (id, taker, what, sum) = { let d = &mut w.interest.deals[i]; d.amount += amount; d.due = now.plus(rule.due_months); (d.id, d.taker, d.what.clone(), d.amount) };
    let grave = gravity(w, taker, &what, sum, rs);
    let d = &mut w.interest.deals[i];
    d.gravity = grave;
    let fresh: Vec<PersonId> = knows.iter().copied().filter(|p| *p != taker && !d.knows.contains(p)).collect();
    d.knows.extend(&fresh);
    if let Some(n) = secret_index(w, taker, id) { let s = &mut w.person_mut(taker).secrets[n]; s.severity = grave; for p in fresh { if !s.known_by.contains(&E::Person(p)) { s.known_by.push(E::Person(p)); } } }
}
pub fn secret_index(w: &World, p: PersonId, deal: u32) -> Option<usize> { w.person(p).secrets.iter().position(|s| s.args.get("deal").and_then(Value::as_u64) == Some(deal as u64)) }

pub fn bind(w: &mut World, a: E, b: E, kind: TieKind, strength: f64, known: Vec<CountryId>) {
    if a == b { return; }
    if let Some(i) = w.ties.indices_of(a).iter().map(|i| *i as usize).find(|i| w.ties.list[*i].to == b && w.ties.list[*i].kind == kind) { let t = &mut w.ties.list[i]; t.strength = t.strength.max(strength); return; }
    let since = w.date;
    w.ties.add(Tie { from: a, to: b, kind, strength: strength.clamp(0.0, 1.0), since, hidden: true, known_to: known });
}

pub fn fund(w: &mut World, d: &GameData, from: E, by: Option<PersonId>, to: CountryId, amount: f64) -> f64 {
    let rs = rules(d);
    let rule = &rs.deal;
    let _ = d;
    if amount <= 0.0 { return 0.0; }
    match from {
        E::Firm(f) => {
            let home = f.country();
            let want = if home == to { amount } else { fx(w, to, home, amount) };
            let co = w.country_mut(home);
            let (acc, dealer) = (co.firms[f.idx()].acc, co.econ.fx_dealer);
            let want = want.min(co.econ.ledger.balance(acc).max(0.0) * rule.reserve);
            let Some(group) = capital_group(w, to) else { return 0.0 };
            if home == to { return w.country_mut(home).econ.ledger.pay(acc, group, want, Flow::Bribe); }
            let sent = w.country_mut(home).econ.ledger.pay(acc, dealer, want, Flow::Bribe);
            let there = fx(w, home, to, sent);
            let co = w.country_mut(to);
            let dealer = co.econ.fx_dealer;
            co.econ.ledger.pay(dealer, group, there, Flow::Bribe)
        }
        E::Country(c) => { let want = fx(w, to, c, amount); give(w, c, to, want, GroupKind::MiddleClass, Flow::Bribe) }
        _ => {
            let Some(p) = by.or(if let E::Person(p) = from { Some(p) } else { None }) else { return 0.0 };
            let home = w.person(p).country;
            let want = if home == to { amount } else { fx(w, to, home, amount) };
            let got = purse::spend(w, p, want, true, 8, rs).sum;
            if home == to { got } else { fx(w, home, to, got) }
        }
    }
}
pub fn capital_group(w: &World, c: CountryId) -> Option<Acc> { let co = w.country(c); co.regions.iter().find(|r| r.id == co.capital).or(co.regions.first()).map(|r| r.groups[GroupKind::MiddleClass.i()].acc) }
pub fn face(w: &World, e: E) -> Option<PersonId> {
    match e {
        E::Person(p) => Some(p),
        E::Firm(f) => { let f = w.firm(f); f.owners.iter().filter_map(|(e, s)| if let E::Person(p) = e { Some((*p, *s)) } else { None }).filter(|x| w.person(x.0).active()).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0).or(f.ceo.filter(|p| w.person(*p).active())) }
        E::Country(c) => { let o = &w.country(c).politics; o.holder(Office::IntelligenceChief).or(o.holder(Office::Foreign)).filter(|p| w.person(*p).active()).or_else(|| w.people.iter().filter(|p| p.country == c && p.active() && matches!(p.roles[0], Role::Spy | Role::Diplomat)).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| p.id)) }
        _ => None,
    }
}

pub fn feel_for(w: &World, k: PersonId, about: PersonId, rs: &'static Rules) -> f64 {
    let rule = &rs.deal;
    let x = w.person(k);
    let c = w.person(about).country;
    if leader(w, c) == Some(about) && x.country == c { rule.own_state[0] * feeling(w, k, rs) + rule.own_state[1] * x.opinion_of(E::Person(about)) } else { x.opinion_of(E::Person(about)) }
}
pub fn motive(w: &World, d: &Deal, k: PersonId, rs: &'static Rules) -> Motive { motive_about(w, d, k, d.taker, rs) }
pub fn motive_about(w: &World, d: &Deal, k: PersonId, about: PersonId, rs: &'static Rules) -> Motive {
    let rule = &rs.deal;
    let x = w.person(k);
    let t = &x.traits;
    let feel = feel_for(w, k, about, rs);
    let mine = Some(k) == d.by || Some(k) == d.via || k == d.taker;
    let cheated = d.state == DealState::Broken && Some(k) == d.by;
    let hook = w.ties.of(E::Person(k)).filter(|y| y.kind == TieKind::Leverage && y.to != E::Person(about)).map(|y| y.strength).fold(0.0, f64::max);
    let home = E::Country(w.person(about).country);
    let watched = w.country(d.country).services.watched.iter().any(|y| y.0 == k) && x.country == d.country && home == E::Country(d.country);
    Motive {
        grievance: rule.grievance[0] * (-feel).max(0.0) + if cheated { rule.grievance[1] } else { 0.0 },
        opposition: rule.principle[0] * (d.gravity * t.integrity * rule.principle[1] - rule.principle[2]).max(0.0) * if mine { rule.principle[3] } else { 1.0 },
        money: (t.greed - rule.paid[0]).max(0.0) * (1.0 - t.integrity) * rule.paid[1],
        blackmail: rule.blackmail * hook,
        restraint: rule.restraint[0] * t.loyalty + rule.restraint[1] * feel.max(0.0) + rule.restraint[2] * x.fear + rule.restraint[3] * (1.0 - t.courage) + if mine { rule.restraint[4] + rule.restraint[5] * d.gravity } else { 0.0 } + if watched { rule.restraint[6] * t.cunning } else { 0.0 },
    }
}
pub fn sour(w: &mut World, who: PersonId, about: PersonId, weight: f64, key: &str, rs: &'static Rules) {
    let rule = &rs.deal;
    let now = w.date;
    let c = w.person(about).country;
    let boss = leader(w, c) == Some(about);
    let x = w.person_mut(who);
    remember(x, Memory { args: args! {"who" => E::Person(about)}, ..Memory::new(now, E::Person(about), weight, key) }, rs);
    if boss { remember(x, Memory { args: args! {"who" => E::Person(about)}, ..Memory::new(now, E::Country(c), weight * rule.sour_state, key) }, rs); }
    refresh(w, who, rs);
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.deal;
    for i in 0..w.interest.deals.len() { if w.interest.deals[i].state == DealState::Pending { deliver(w, ctx, i); } }
    let now = w.date;
    let mut talk: Vec<(usize, PersonId, PersonId)> = vec![];
    let mut loud: Vec<usize> = vec![];
    for (i, d) in w.interest.deals.iter().enumerate() {
        let taker = w.person(d.taker);
        if taker.status == LifeStatus::Dead { continue; }
        let seen = |p: PersonId| secret_index(w, p, d.id).is_some_and(|n| w.person(p).secrets[n].public);
        if !d.told && (seen(d.taker) || matches!(d.payer, E::Person(g) if seen(g))) { loud.push(i); continue; }
        if d.leak.is_some() || d.state == DealState::Out || now.months_since(d.since) > rule.leak_months { continue; }
        let best = d.knows.iter().filter(|p| matches!(w.person(**p).status, LifeStatus::Active | LifeStatus::Retired)).map(|p| (*p, motive(w, d, *p, rs).margin())).filter(|x| x.1 > rs.leak.threshold).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        let giver = if let E::Person(g) = d.payer { Some(g).filter(|g| Some(*g) != d.by && w.person(*g).status != LifeStatus::Dead) } else { None };
        let back = giver.filter(|_| d.via.is_none() && matches!(taker.status, LifeStatus::Active | LifeStatus::Retired)).map(|g| (d.taker, motive_about(w, d, d.taker, g, rs).margin(), g)).filter(|x| x.1 > rs.leak.threshold);
        let pick = match (best, back) { (Some(a), Some(b)) if b.1 > a.1 => Some((b.0, b.1, b.2)), (Some(a), _) => Some((a.0, a.1, giver.filter(|_| Some(a.0) == d.via).unwrap_or(d.taker))), (None, b) => b };
        if let Some((p, m, about)) = pick { if now.months_since(d.since) as f64 >= rule.leak_wait[0] * (1.0 - m / rule.leak_wait[1]) { talk.push((i, p, about)); } }
    }
    for (i, p, about) in talk {
        let (taker, id) = (about, w.interest.deals[i].id);
        let Some(n) = secret_index(w, taker, id) else { continue };
        match leak::journalist_for(w, p, rs).or_else(|| leak::any_journalist(w, p, rs)) {
            Some((c, m, j)) => { w.interest.deals[i].leak = Some((p, now)); press::open(w, c, m, j, E::Person(taker), Some(n as u16), None, rule.leak_proof, Some(p), rs); }
            None => w.interest.deals[i].leak = Some((p, now)),
        }
    }
    for i in loud { come_out(w, ctx, i); }
    let keep: Vec<bool> = w.interest.deals.iter().map(|d| { let age = now.months_since(d.since); age < if leader(w, d.country) == Some(d.taker) { rule.kept[0] } else if d.told { rule.kept[1] } else { rule.kept[2] } && w.person(d.taker).status != LifeStatus::Dead }).collect();
    let mut k = keep.into_iter();
    w.interest.deals.retain(|_| k.next().unwrap_or(true));
}

pub fn come_out(w: &mut World, ctx: &Ctx, i: usize) {
    let rs = rules(ctx.data);
    let rule = &rs.deal;
    let d = w.interest.deals[i].clone();
    if d.told { return; }
    { let x = &mut w.interest.deals[i]; x.told = true; x.state = DealState::Out; x.rest = 0.0; }
    let me = E::Person(d.taker);
    let home = w.person(d.taker).country;
    if matches!(d.what.as_str(), "campaign" | "patronage") { return super::chest::come_out(w, ctx, &d); }
    let a = args! {"who" => me, "payer" => d.payer, "what" => format!("#interest.what.{}", d.what), "amount" => money(round2(d.amount))};
    let cause = w.cause(None, "cause.people.interest_out", args! {"who" => me}, false);
    public_event(w, &[home], if OWN.contains(&d.what.as_str()) { "people.interest_self" } else { "people.interest_out" }, rule.loud[0] + rule.loud[1] * d.gravity * (rule.loud[2] + w.person(d.taker).influence).min(1.0), a, &[me, d.payer], Some(cause));
    if let E::Firm(_) = d.payer { w.impact(d.payer, rule.firm_hurt * d.gravity, 0.0, cause); }
    if let E::Country(x) = d.payer { if x != home { w.diplomacy.add_score(home, x, rule.state_hurt * d.gravity); } }
    if let Some(l) = w.interest.lands.get_mut(home.i()) { l.scandals += 1; if l.leader == d.taker { l.clean = 0.0; } }
    risk::open(w, ctx, home, d.taker, "press", rule.taker_evidence[0] + rule.taker_evidence[1] * d.gravity);
    let giver = if let E::Person(g) = d.payer { Some(g).filter(|g| Some(*g) != d.by) } else { None };
    if let Some(g) = giver { let at = w.person(g).country; if let Some(l) = w.interest.lands.get_mut(at.i()) { if l.leader == g { l.clean = 0.0; } } risk::open(w, ctx, at, g, "press", rule.giver_evidence[0] + rule.giver_evidence[1] * d.gravity); }
    if leader(w, home) != Some(d.taker) && giver.is_none_or(|g| leader(w, home) != Some(g)) { return; }
    let who = format!("#interest.what.{}", d.what);
    match d.knows.as_slice() {
        [p] => {
            crate::intel::finding(w, home, E::Person(*p), "finding.people.interest_leaker", args! {"who" => E::Person(*p), "what" => who.clone()}, 1.0, true, rs);
            secret_event(w, home, "people.interest_source", rule.loud_source[0], args! {"who" => E::Person(*p), "what" => who}, &[E::Person(*p)]);
        }
        [] => {}
        v => { let es: Vec<E> = v.iter().map(|p| E::Person(*p)).collect(); secret_event(w, home, "people.interest_suspects", rule.loud_source[1], args! {"n" => v.len(), "what" => who}, &es); }
    }
}
pub fn round2(x: f64) -> f64 { if x <= 0.0 { return 0.0; } let k = 10f64.powf(x.log10().floor() - 1.0); (x / k).round() * k }

fn close(w: &mut World, ctx: &Ctx, i: usize, ok: bool) {
    let rs = rules(ctx.data);
    let rule = &rs.deal;
    let d = w.interest.deals[i].clone();
    let boss = leader(w, d.country) == Some(d.taker) && super::played(w, d.country);
    if ok {
        w.interest.deals[i].state = DealState::Done;
        w.interest.deals[i].rest = 0.0;
        if d.rest > 0.0 { let got = fund(w, ctx.data, d.payer, d.by, d.country, d.rest); purse::bribe(w, ctx.data, d.taker, got); w.interest.deals[i].amount += got; }
        if let Some(p) = d.by { sour(w, p, d.taker, rule.kept_word, "memory.interest_kept", rs); }
    } else {
        w.interest.deals[i].state = DealState::Broken;
        w.interest.deals[i].rest = 0.0;
        if let Some(p) = d.by { sour(w, p, d.taker, rule.cheated, "memory.interest_cheated", rs); }
        if let (E::Country(x), true) = (d.payer, d.payer != E::Country(d.country)) { w.diplomacy.add_score(d.country, x, rule.cheated_state); }
    }
    if boss { secret_event(w, d.country, if ok { "people.interest_paid_off" } else { "people.interest_broken" }, if ok { rule.loud_close[0] } else { rule.loud_close[1] }, args! {"payer" => d.payer, "who" => d.by.map_or(d.payer, E::Person), "what" => format!("#interest.what.{}", d.what)}, &[d.payer]); }
}
pub fn renege(w: &mut World, ctx: &Ctx, i: usize) { close(w, ctx, i, false); }

pub fn deliver(w: &mut World, ctx: &Ctx, i: usize) {
    let rs = rules(ctx.data);
    let rule = &rs.deal;
    let d = w.interest.deals[i].clone();
    let c = d.country;
    let now = w.date;
    let late = now > d.due;
    let in_power = w.person(d.taker).active();
    match d.what.as_str() {
        "contract" => {
            let Some(f) = d.firm.filter(|f| !w.firm(*f).bankrupt) else { return close(w, ctx, i, false) };
            let boss = in_power && (leader(w, c) == Some(d.taker) || w.person(d.taker).office.is_some());
            if boss {
                if let Some(n) = w.network.projects.iter().rposition(|p| p.owner == c && !p.done && !p.cancelled && p.started >= d.since.plus(-1) && p.progress < rule.fresh) {
                    let was = w.network.projects[n].contractor;
                    if was != Some(f) {
                        w.network.projects[n].contractor = Some(f);
                        let cause = w.cause(Some(c), "cause.people.interest_contract", args! {"firm" => E::Firm(f)}, true);
                        w.impact(E::Firm(f), rule.won[0], 0.0, cause);
                        if let Some(o) = was { w.impact(E::Firm(o), rule.won[1], 0.0, cause); if let Some(q) = face(w, E::Firm(o)) { let m = Memory { cause: Some(cause), args: args! {"firm" => E::Firm(f)}, ..Memory::new(now, E::Country(c), rule.won[2], "memory.interest_passed_over") }; remember(w.person_mut(q), m, rs); } }
                    }
                    let j = &mut w.network.projects[n];
                    j.cost += (d.amount + d.rest) * rule.price_on;
                    return close(w, ctx, i, true);
                }
            }
            if late || !boss { close(w, ctx, i, false); }
        }
        "law" => {
            let (id, want) = parse_law(&d.matter);
            if let Some(id) = id {
                let stage = w.country(c).politics.bills.iter().find(|b| b.id == id).map(|b| b.stage);
                match stage {
                    Some(BillStage::Passed) => close(w, ctx, i, want),
                    Some(BillStage::Rejected | BillStage::Withdrawn) | None => close(w, ctx, i, !want),
                    _ if late => close(w, ctx, i, false),
                    _ => {}
                }
            } else if let Some((k, goal, from)) = parse_policy(&d.matter) {
                let v = policy(w, ctx.data, c, &k);
                if (v - from) / (goal - from).abs().max(1e-9) * (goal - from).signum() > rule.policy_done { close(w, ctx, i, true); } else if late { close(w, ctx, i, false); }
            } else { close(w, ctx, i, false); }
        }
        "vote" | "verdict" => {
            let done = match Matter::parse(d.matter.split('/').next().unwrap_or("")) {
                Some(Matter::Bill(id)) => w.country(c).politics.bills.iter().find(|b| b.id == id).is_none_or(|b| b.stage != BillStage::Debate),
                Some(Matter::Case(id)) => w.country(c).politics.powers.court.as_ref().and_then(|k| k.cases.iter().find(|q| q.id == id)).is_none_or(|q| q.state != CaseState::Pending),
                None => true,
            };
            if done || late { close(w, ctx, i, true); }
        }
        _ => close(w, ctx, i, true),
    }
}
pub fn parse_law(m: &str) -> (Option<u32>, bool) {
    let mut p = m.split('/');
    let id = p.next().and_then(|s| s.strip_prefix("bill:")).and_then(|s| s.parse().ok());
    (id, p.next() != Some("against"))
}
pub fn parse_policy(m: &str) -> Option<(String, f64, f64)> {
    let mut p = m.strip_prefix("policy:")?.split('/');
    Some((p.next()?.to_string(), p.next()?.parse().ok()?, p.next()?.parse().ok()?))
}
