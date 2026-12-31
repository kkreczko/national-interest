use crate::rules::rules;
use super::{deals::{self, New}, leader, offers, play, purse, risk, strength};
use crate::{attitude::*, make::*, ops::*, press, talk::money};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Copy)]
pub struct Give { pub party: u8, pub amount: f64, pub way: GiftWay, pub via: Option<PersonId>, pub firm: Option<FirmId> }
pub struct Read { pub law: PartyLaw, pub broken: Vec<&'static str>, pub shown: f64, pub before: f64 }

pub fn what(broken: &[&str]) -> &'static str { if broken.is_empty() { "patronage" } else { "campaign" } }
pub fn house(w: &World, c: CountryId, i: u8) -> Option<&Party> { w.country(c).politics.parties.get(i as usize).filter(|q| q.live()) }
pub fn head(w: &World, c: CountryId, i: u8, not: Option<PersonId>) -> Option<PersonId> {
    let q = house(w, c, i)?;
    q.leader.filter(|p| w.person(*p).active() && Some(*p) != not).or_else(|| member(w, c, i, &[not]))
}
fn member(w: &World, c: CountryId, i: u8, not: &[Option<PersonId>]) -> Option<PersonId> {
    w.people.iter().filter(|p| p.country == c && p.active() && p.party == Some(i) && !not.contains(&Some(p.id))).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| p.id)
}
pub fn go_between(w: &World, c: CountryId, me: PersonId, not: Option<PersonId>) -> Option<PersonId> {
    let near = w.ties.of(E::Person(me)).filter(|t| matches!(t.kind, TieKind::Friend | TieKind::Family)).filter_map(|t| if let E::Person(q) = t.to { Some((q, t.strength)) } else { None })
        .filter(|(q, _)| { let x = w.person(*q); x.active() && x.country == c && Some(*q) != not && x.party.is_none() && !matches!(x.roles[0], Role::Journalist | Role::Editor | Role::Judge) }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0);
    near.or_else(|| play::broker(w, c, me).filter(|q| Some(*q) != not))
}
pub fn front(w: &World, c: CountryId, me: PersonId) -> Option<FirmId> {
    let share = |f: &Firm| f.owners.iter().filter(|o| o.0 == E::Person(me)).map(|o| o.1).sum::<f64>();
    let warm = |f: &Firm| deals::face(w, E::Firm(f.id)).map_or(-1.0, |p| w.person(p).opinion_of(E::Person(me)) + share(f));
    w.country(c).firms.iter().filter(|f| !f.bankrupt && !f.owners.iter().any(|o| matches!(o.0, E::Country(_))) && deals::face(w, E::Firm(f.id)).is_some_and(|p| p != me && w.person(p).country == c)).max_by(|a, b| warm(a).total_cmp(&warm(b)).then(b.id.cmp(&a.id))).map(|f| f.id)
}
pub fn read(w: &World, d: &GameData, c: CountryId, me: PersonId, i: u8, way: GiftWay, amount: f64) -> Read {
    let co = w.country(c);
    let law = party_law(d, co);
    let before = co.politics.given_by(i, E::Person(me));
    let abroad = w.person(me).country != c;
    Read { broken: law.broken(way, abroad, before + amount), shown: (law.shown(way, before + amount) - law.shown(way, before)).max(0.0), law, before }
}
pub fn check(w: &World, d: &GameData, c: CountryId, me: PersonId, g: &Give) -> Result<Read, String> {
    if house(w, c, g.party).is_none() { return Err("there is no such party to give money to".into()); }
    if head(w, c, g.party, Some(me)).is_none() { return Err("nobody in this party can take the money".into()); }
    let r = read(w, d, c, me, g.party, g.way, g.amount);
    if g.way == GiftWay::Open && let Some(x) = r.law.limit.filter(|_| r.broken.contains(&"limit")) { return Err(format!("the law lets one giver pay a party no more than {} a year; {} is left", money(deals::round2(x)), money(deals::round2((x - r.before).max(0.0))))); }
    if g.way == GiftWay::Between && g.via.is_none() { return Err("nobody is ready to carry this money for you".into()); }
    if g.way == GiftWay::Firm && g.firm.and_then(|f| deals::face(w, E::Firm(f))).is_none_or(|p| p == me) { return Err("no company is ready to give this money in its name".into()); }
    Ok(r)
}
pub fn put(w: &mut World, c: CountryId, i: u8, from: E, sum: f64, way: GiftWay, shown: f64, deal: Option<u32>) {
    let date = w.date;
    if sum > 0.0 { w.country_mut(c).politics.parties[i as usize].chest.push(Gift { from, sum, date, way, shown, deal }); }
}

pub fn give(w: &mut World, ctx: &Ctx, c: CountryId, me: PersonId, g: Give) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.giving;
    let set = &rs.campaign;
    if purse::can_pay(w, me, rs) < g.amount { return Err("you do not have that much at hand".into()); }
    let r = check(w, ctx.data, c, me, &g)?;
    let taker = head(w, c, g.party, Some(me)).ok_or("nobody in this party can take the money")?;
    let party = E::Party(c, g.party);
    let now = w.date;
    let own = w.person(me).party == Some(g.party);
    let kind = what(&r.broken);
    let boss = E::Person(me);
    if !g.way.hidden() {
        let sum = purse::spend(w, me, g.amount, false, 9, rs).sum;
        let cause = w.cause(Some(c), "cause.people.interest_campaign", args! {"party" => party}, false);
        put(w, c, g.party, boss, sum, g.way, sum, None);
        tie_between(w, party, boss, TieKind::Funds, set.tie, false, vec![]);
        public_event(w, &[c], "people.campaign_gift", set.loud_open, args! {"who" => boss, "party" => party, "amount" => money(deals::round2(sum))}, &[boss, party], Some(cause));
        return Ok(Outcome { args: args! {"party" => party}, ..Outcome::ok("result.people.fund_campaign", cause) });
    }
    let via = match g.way { GiftWay::Between => g.via, GiftWay::Firm => g.firm.and_then(|f| deals::face(w, E::Firm(f))), _ => None };
    let gap = g.amount - r.shown;
    if !own && gap > 0.0 && !r.broken.is_empty() && offers::agrees(w, ctx.data, c, taker, gap, kind) <= 0.0 {
        let t = w.person(taker).traits;
        let shy = via.unwrap_or(me);
        let grave = deals::gravity(w, shy, kind, g.amount, rs);
        let id = w.interest.id();
        w.person_mut(shy).secrets.push(Secret { key: "slush_fund".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: vec![E::Person(taker)], public: false, fake: false });
        deals::sour(w, taker, shy, rule.insulted[0] - rule.insulted[1] * t.integrity, "memory.interest_insulted", rs);
        if t.integrity + rule.line[2] * t.courage > rule.line[1] {
            let n = w.person(shy).secrets.len() - 1;
            if let Some((pc, pm, j)) = crate::leak::journalist_for(w, taker, rs).or_else(|| crate::leak::any_journalist(w, taker, rs)) { press::open(w, pc, pm, j, E::Person(shy), Some(n as u16), None, rule.insulted_proof, Some(taker), rs); }
        }
        return Ok(Outcome { key: "result.people.campaign_refused".into(), args: args! {"party" => party, "who" => E::Person(taker)}, ..Default::default() });
    }
    let all = purse::spend(w, me, g.amount, true, 9, rs).sum;
    let fee = if let Some(v) = via { let f = all * rule.fee; purse::bribe(w, ctx.data, v, f); f } else { 0.0 };
    let sum = all - fee;
    let shown = r.shown.min(sum);
    let id = hide(w, ctx, c, g.party, boss, taker, via, g.firm.filter(|_| g.way == GiftWay::Firm), sum, kind);
    let known: Vec<E> = match via { Some(v) => vec![E::Person(v)], None => w.interest.deal(id).map(|d| d.knows.iter().map(|p| E::Person(*p)).chain([E::Person(taker)]).collect()).unwrap_or_default() };
    let grave = deals::gravity(w, me, kind, sum, rs);
    if kind == "campaign" || via.is_some() { w.person_mut(me).secrets.push(Secret { key: if kind == "campaign" { "slush_fund" } else { "quiet_gift" }.into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: known, public: false, fake: false }); }
    if let (Some(v), "campaign") = (via, kind) { w.person_mut(v).secrets.push(Secret { key: "slush_fund".into(), args: args! {"deal" => id, "year" => now.year()}, severity: grave, known_by: vec![boss, E::Person(taker)], public: false, fake: false }); }
    put(w, c, g.party, boss, sum, g.way, shown, Some(id));
    let cause = w.cause(Some(c), "cause.people.interest_campaign", args! {"party" => party}, true);
    if via.is_none() { remember(w.person_mut(taker), Memory { cause: Some(cause), args: args! {"who" => boss}, ..Memory::new(now, boss, rule.paid, "memory.interest_paid") }, rs); }
    Ok(Outcome { args: args! {"party" => party}, data: json!({"deal": id}), ..Outcome::ok("result.people.fund_campaign", cause) })
}
fn insiders(w: &World, c: CountryId, i: u8, taker: Option<PersonId>, giver: Option<PersonId>, via: Option<PersonId>, firm: Option<FirmId>) -> Vec<PersonId> {
    let mut knows: Vec<PersonId> = member(w, c, i, &[taker, giver, via]).into_iter().collect();
    if let Some(p) = firm.and_then(|f| w.firm(f).ceo).filter(|p| w.person(*p).active() && Some(*p) != giver) { knows.push(p); }
    knows
}
pub fn circle(w: &World, c: CountryId, me: PersonId, g: &Give) -> Vec<PersonId> {
    if !g.way.hidden() { return vec![]; }
    let taker = head(w, c, g.party, Some(me));
    let via = match g.way { GiftWay::Between => g.via, GiftWay::Firm => g.firm.and_then(|f| deals::face(w, E::Firm(f))), _ => None };
    let mut all: Vec<PersonId> = taker.into_iter().chain(via).collect();
    for p in insiders(w, c, g.party, taker, Some(me), via, g.firm.filter(|_| g.way == GiftWay::Firm)) { if !all.contains(&p) { all.push(p); } }
    all
}
pub fn hide(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, from: E, taker: PersonId, via: Option<PersonId>, firm: Option<FirmId>, sum: f64, kind: &'static str) -> u32 {
    let rs = rules(ctx.data);
    let giver = if let E::Person(p) = from { Some(p) } else { None };
    let knows = insiders(w, c, i, Some(taker), giver, via, firm);
    deals::record(w, New { country: c, what: kind, payer: from, by: None, taker, via, matter: format!("party:{i}"), firm, amount: sum, rest: 0.0, months: rs.giving.months, state: DealState::Done, knows }, rs)
}

pub fn behind(d: &Deal, not: PersonId) -> Option<PersonId> {
    if d.what != "campaign" { return None; }
    let giver = if let E::Person(p) = d.payer { Some(p) } else { None };
    if d.via == Some(not) { giver } else { d.via.or(giver) }.filter(|p| *p != not)
}
pub fn abroad(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, from: E, sum: f64) {
    if sum <= 0.0 || house(w, c, i).is_none() { return; }
    let law = party_law(ctx.data, w.country(c));
    let Some(taker) = head(w, c, i, None) else { return put(w, c, i, from, sum, GiftWay::Abroad, 0.0, None) };
    let kind = what(&law.broken(GiftWay::Abroad, true, sum));
    let id = hide(w, ctx, c, i, from, taker, None, None, sum, kind);
    put(w, c, i, from, sum, GiftWay::Abroad, 0.0, Some(id));
}
pub fn from_circle(w: &mut World, ctx: &Ctx, c: CountryId, i: u8, who: PersonId, ready: f64, hidden: bool) -> f64 {
    let rs = rules(ctx.data);
    let way = if hidden { GiftWay::Quiet } else { GiftWay::Open };
    let want = ready.min(campaign_room(ctx.data, w.country(c), i));
    let r = read(w, ctx.data, c, who, i, way, want);
    let me = E::Person(who);
    let want = if hidden { want } else { r.law.limit.map_or(want, |x| want.min((x - r.before).max(0.0))) };
    if want <= 0.0 { return 0.0; }
    let capital = w.country(c).capital;
    let firm = if hidden || !r.law.firms { crate::react::own_firm(w, who).filter(|f| f.country() == c) } else { None };
    let paid = firm.and_then(|f| { let acc = w.firm(f).acc; let co = w.country_mut(c); let to = co.regions.iter().find(|r| r.id == capital)?.groups[GroupKind::Professionals.i()].acc; Some(co.econ.ledger.pay(acc, to, want, Flow::Other)) }).unwrap_or(0.0);
    let sum = paid + if want > paid { purse::spend(w, who, want - paid, hidden, 9, rs).sum } else { 0.0 };
    if sum <= 0.0 { return 0.0; }
    let taker = head(w, c, i, Some(who)).filter(|_| hidden);
    let deal = taker.map(|t| {
        let kind = what(&r.broken);
        let id = hide(w, ctx, c, i, me, t, None, None, sum, kind);
        if kind == "campaign" { let grave = deals::gravity(w, who, kind, sum, rules(ctx.data)); let year = w.date.year(); w.person_mut(who).secrets.push(Secret { key: "slush_fund".into(), args: args! {"deal" => id, "year" => year}, severity: grave, known_by: vec![E::Person(t)], public: false, fake: false }); }
        id
    });
    put(w, c, i, me, sum, way, if hidden { 0.0 } else { sum }, deal);
    sum
}
pub fn come_out(w: &mut World, ctx: &Ctx, d: &Deal) {
    let rs = rules(ctx.data);
    let rule = &rs.deal;
    let home = w.person(d.taker).country;
    let me = E::Person(d.taker);
    let party = w.person(d.taker).party.map_or(me, |i| E::Party(home, i));
    let giver = if let E::Person(p) = d.payer { Some(p) } else { None };
    let known = d.via.is_none() || giver.is_some_and(|g| deals::secret_index(w, g, d.id).is_some_and(|n| w.person(g).secrets[n].public));
    let front = d.firm.map(E::Firm).or(d.via.map(E::Person)).unwrap_or(d.payer);
    let shown = if known { d.payer } else { front };
    let crime = d.what == "campaign";
    let cause = w.cause(None, "cause.people.campaign_out", args! {"party" => party}, false);
    let key = match (crime, known) { (true, true) => "people.campaign_out", (true, false) => "people.campaign_front", _ => "people.campaign_quiet" };
    let loud = rule.loud[0] + rule.loud[1] * d.gravity * (rule.loud[2] + giver.filter(|_| known).map_or(0.0, |g| w.person(g).influence).max(w.person(d.taker).influence)).min(1.0);
    public_event(w, &[home], key, loud, args! {"party" => party, "who" => me, "payer" => shown, "amount" => money(deals::round2(d.amount))}, &[me, party, shown], Some(cause));
    if let E::Country(x) = d.payer { if x != home { w.diplomacy.add_score(home, x, rule.state_hurt * d.gravity); } }
    if known && let Some(l) = giver.and_then(|g| w.interest.lands.get_mut(home.i()).filter(|l| l.leader == g)) { l.scandals += 1; if crime { l.clean = 0.0; } }
    if !crime { return; }
    risk::open(w, ctx, home, d.taker, "press", rule.taker_evidence[0] + rule.taker_evidence[1] * d.gravity);
    let next = if known { giver } else { d.via };
    if let Some(g) = next { let at = w.person(g).country; risk::open(w, ctx, at, g, "press", rule.giver_evidence[0] + rule.giver_evidence[1] * d.gravity); }
}

pub fn shift(d: &GameData, co: &Country, i: u8, sum: f64) -> f64 {
    let own = campaign_money(d, co);
    let Some(q) = co.politics.parties.get(i as usize) else { return 0.0 };
    let had = co.politics.given(i);
    let k = campaign_weight(d, co, own[i as usize], had + sum, 0.0) / campaign_weight(d, co, own[i as usize], had, 0.0);
    q.polls * k / (1.0 + q.polls * (k - 1.0)) - q.polls
}
pub fn plan(w: &World, ctx: &Ctx, c: CountryId) -> Option<(Give, f64)> {
    let rs = rules(ctx.data);
    let set = &rs.campaign;
    let co = w.country(c);
    let soon = [co.politics.next_election, co.politics.presidency.as_ref().map(|p| p.next)].into_iter().flatten().map(|n| n.months_since(w.date)).filter(|m| *m >= 0).min()?;
    if soon > set.season || !w.interest.on() { return None; }
    let me = leader(w, c)?;
    let i = w.person(me).party.or(co.politics.government.coalition.first().copied())?;
    if co.politics.given_by(i, E::Person(me)) > 0.0 { return None; }
    head(w, c, i, Some(me))?;
    let have = (purse::can_pay(w, me, rs) * set.part).min(campaign_room(ctx.data, co, i));
    let law = party_law(ctx.data, co);
    let u = income_unit(w, c);
    let open = law.limit.map_or(have, |x| x.min(have));
    let all = Give { party: i, amount: have, way: GiftWay::Quiet, via: None, firm: None };
    let bold = have > open && play::dares(w, ctx.data, c, &offers::Want { what: "campaign", matter: String::new(), firm: None, from: E::Person(me), by: me, gain: have, amount: have });
    let g = if bold { match go_between(w, c, me, None) { Some(v) if w.person(me).traits.cunning > rs.circle.go_between[0] => Give { way: GiftWay::Between, via: Some(v), ..all }, _ => all } } else { Give { amount: open, way: GiftWay::Open, ..all } };
    if g.amount < set.least * u { return None; }
    let worth = shift(ctx.data, co, i, g.amount);
    Some((g, worth))
}

pub fn audit(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let set = &rs.campaign;
    let law = ballot_rules(ctx.data);
    let now = w.date;
    let mut due: Vec<(CountryId, usize, usize)> = vec![];
    for co in &w.countries { for (n, e) in co.politics.elections.iter().enumerate().rev().take(3) { if now.months_since(e.date) >= law.audit_months { for (k, x) in e.chests.iter().enumerate() { if !x.audited { due.push((co.id, n, k)); } } } } }
    for (c, n, k) in due {
        let x = { let x = &mut w.country_mut(c).politics.elections[n].chests[k]; x.audited = true; x.clone() };
        let gap = x.gap();
        let part = gap / (x.own + x.given()).max(1e-12);
        if gap <= 0.0 || part * strength(w, ctx.data, c) < law.materiality { continue; }
        let party = E::Party(c, x.party);
        let Some(who) = x.gifts.iter().filter_map(|g| g.deal).filter_map(|d| w.interest.deal(d)).map(|d| d.taker).next().or_else(|| head(w, c, x.party, None)) else { continue };
        let q = &mut w.country_mut(c).politics.parties[x.party as usize];
        q.funds *= 1.0 - part;
        let cause = w.cause(None, "cause.people.campaign_accounts", args! {"party" => party}, false);
        public_event(w, &[c], "people.campaign_accounts", set.loud_accounts[0] + set.loud_accounts[1] * part, args! {"party" => party, "amount" => money(deals::round2(gap)), "who" => E::Person(who)}, &[party, E::Person(who)], Some(cause));
        risk::open(w, ctx, c, who, "accounts", law.audit_evidence[0] + law.audit_evidence[1] * part);
    }
}
