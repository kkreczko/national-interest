use crate::sway;
use ni_core::{card::*, prelude::*};
use ni_people::interest::{self, purse};
use ni_politics::elections;
use EntityRef as E;

const PTS: f64 = 100.0;

struct Gift3 { way: GiftWay, party: u8, sum: f64 }

fn asked(w: &World, d: &GameData, c: CountryId, me: Option<PersonId>, item: &str) -> Option<Gift3> {
    let p = &w.country(c).politics;
    let (mut way, mut party, mut sum) = (GiftWay::Open, None, None);
    for (k, x) in item.split(':').filter(|x| !x.is_empty()).enumerate() {
        match GiftWay::parse(x) { Some(y) if k == 0 => way = y, _ if party.is_none() => party = Some(x.parse::<u8>().ok()?), _ => sum = Some(x.parse::<f64>().ok()?) }
    }
    let live = |i: &u8| p.parties.get(*i as usize).is_some_and(|q| q.live());
    let party = match party { Some(i) => Some(i).filter(live)?, None => me.and_then(|m| w.person(m).party).filter(live).or_else(|| (0..p.parties.len() as u8).find(live))? };
    let sum = match sum { Some(x) => x, None => { let free = me.map_or(0.0, |m| purse::can_pay(w.late(), m, ni_people::rules::rules(d))); free.min(party_law(d, w.country(c)).limit.unwrap_or(campaign_pot(d, w.country(c)) * ballot_rules(d).floor)) } };
    (sum.is_finite() && sum >= 0.0).then_some(Gift3 { way, party, sum })
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let (d, c) = (ctx.data, ask.country);
    let co = w.country(c);
    let p = &co.politics;
    let rules = ballot_rules(d);
    let of = |i: u8| E::Party(c, i).to_string();
    let named = |k: Card, i: u8| k.told("#card.sway.party", format!("@{}", of(i)), &of(i));
    let late = w.late();
    let me = interest::leader(late, c).filter(|_| ask.sees && late.interest.on());
    let level = |k: &str| co.policy(d.policy(k));
    Some(match ask.concept {
        "campaign_pot" => {
            let own = campaign_money(d, co);
            Card::of(campaign_pot(d, co)).parts(own.iter().enumerate().filter(|x| *x.1 > 0.0).map(|(i, x)| CardPart::new(format!("@{}", of(i as u8)), *x).topic(format!("campaign_money/{i}"))))
        }
        "campaign_money" => {
            let g = asked(w, d, c, me, ask.item)?;
            let own = campaign_money(d, co)[g.party as usize];
            let heard = sway::heard(w, c, me, ask.viewer.omniscient, g.party as usize);
            let mut k = Card::of(own + heard).part("#card.sway.own", own, "campaign_pot");
            if heard > 0.0 { k = k.part("#card.sway.known", heard, ""); }
            named(k, g.party)
        }
        "gift_effect" => {
            let g = asked(w, d, c, me, ask.item)?;
            let vote = sway::next(p)?;
            let (votes, seats) = elections::gift_effect(w, d, c, vote.kind, g.party, g.sum);
            let own = campaign_money(d, co)[g.party as usize];
            let had = p.given(g.party);
            let had = if ask.viewer.omniscient { had } else { sway::heard(w, c, me, false, g.party as usize) };
            let odds = campaign_weight(d, co, own, had + g.sum, 0.0) / campaign_weight(d, co, own, had, 0.0) - 1.0;
            let mut k = named(Card::of(votes[0] * PTS), g.party).fact("#card.sway.sum", g.sum, "money", "").fact("#concept.campaign_money", own + had, "money", &format!("campaign_money/{}", g.party)).fact("#card.sway.odds", odds, "percent", "");
            if vote.kind == ElectionKind::Parliament { k = k.fact("#card.sway.seats", seats[0] as f64, "number", "").fact("#card.sway.seats_low", seats[1] as f64, "number", "").fact("#card.sway.seats_high", seats[2] as f64, "number", ""); }
            k.range = Some((votes[1] * PTS, votes[2] * PTS));
            k
        }
        "gift_room" => {
            let g = asked(w, d, c, me, ask.item)?;
            let own = campaign_money(d, co)[g.party as usize];
            named(Card::of(campaign_room(d, co, g.party)), g.party).fact("#card.sway.own", own, "money", "campaign_pot").fact("#card.sway.reach", rules.reach.exp(), "number1", "")
        }
        "gift_limit" => {
            let l = party_law(d, co);
            let yes = |x: bool| if x { "#card.sway.barred" } else { "#card.sway.allowed" };
            let k = l.limit.map_or_else(|| Card::words("#card.sway.no_limit"), Card::of);
            let k = match l.anonymous { None => k.told("#card.sway.nameless", "#card.sway.no_limit", ""), Some(x) => k.fact("#card.sway.nameless", x, "money", "") };
            k.told("#card.sway.firms", yes(l.firms), "").told("#card.sway.foreign", yes(l.foreign), "")
        }
        "gift_circle" => {
            let g = asked(w, d, c, me, ask.item)?;
            let x = sway::hand(w, d, c, me?, g.party, g.way, g.sum);
            x.circle.iter().fold(Card::of(x.circle.len() as f64), |k, q| {
                let role = if Some(*q) == x.give.via { "between" } else if x.give.firm.is_some() && w.person(*q).party != Some(g.party) { "firm" } else { "party" };
                k.told(&format!("#card.sway.knows.{role}"), format!("@{}", E::Person(*q)), &E::Person(*q).to_string())
            })
        }
        "gift_gap" => {
            let g = asked(w, d, c, me, ask.item)?;
            let x = sway::hand(w, d, c, me?, g.party, g.way, g.sum);
            let strength = interest::strength(late, d, c);
            Card::of(x.gap).fact("#card.sway.shown", x.read.shown.min(g.sum), "money", "").fact("#card.sway.hole", if g.way.hidden() { (g.sum - x.read.shown).max(0.0) } else { 0.0 }, "money", "").fact("#card.sway.seen", rules.materiality / strength.max(1e-9), "percent", "prosecution").fact("#card.sway.audit", rules.audit_months as f64, "months", "")
        }
        "voting_rules" => Card::default().fact("#policy.election_threshold", p.chamber.threshold, "percent", "policy.election_threshold").fact("#policy.district_seats", p.chamber.district_part(), "percent", "policy.district_seats").fact("#card.seats_all", p.seats_total as f64, "number", ""),
        "voting_change" => {
            let ch = &p.chamber;
            let (k, t) = match ask.item.split_once(':') { Some((k, t)) => (k.parse::<f64>().ok()?, t.parse::<f64>().ok()?), None => (ch.district_part(), ch.threshold) };
            if !(0.0..=1.0).contains(&k) || !(0.0..=1.0).contains(&t) || p.parties.is_empty() { return None; }
            let (was, now) = (elections::seats_under(co, d, ch.district_part(), ch.threshold), elections::seats_under(co, d, k, t));
            let moved = |i: usize| now[i] as f64 - was[i] as f64;
            let rows = |ours: bool| (0..now.len()).filter(move |i| p.governing(*i as u8) == ours).filter(|i| moved(*i) != 0.0).map(|i| (format!("@{}", of(i as u8)), moved(i), of(i as u8))).collect::<Vec<_>>();
            let mut card = Card::of(rows(true).iter().map(|x| x.1).sum()).parts(rows(true).into_iter().map(|(n, v, t)| CardPart::new(n, v).topic(t)));
            for (n, v, t) in rows(false) { card = card.fact(&n, v, "number", &t); }
            card.fact("#policy.election_threshold", t, "percent", "policy.election_threshold").fact("#policy.district_seats", k, "percent", "policy.district_seats")
        }
        "voting_court" => {
            if p.powers.court.is_none() { return Some(Card::words("#card.sway.no_court")); }
            let left = p.next_election.map(|n| n.months_since(w.date));
            let g = rules.ballot_grounds;
            let k = Card::words(if left.is_some_and(|m| m < rules.settled_months) { "#card.sway.late" } else { "#card.sway.early" });
            let k = left.map_or(k.clone(), |m| k.clone().fact("#card.months_left", m as f64, "months", "next_election"));
            k.fact("#card.sway.settled", rules.settled_months as f64, "months", "").fact("#card.sway.ground_any", g[0], "percent0", "").fact("#card.sway.ground_size", g[1], "percent0", "").fact("#card.sway.ground_late", g[2], "percent0", "")
        }
        "paid_ahead.*" => {
            let st = ni_economy::stat::Stat::new(d);
            let kind = ni_economy::ahead::KINDS.into_iter().find(|k| *k == ask.item)?;
            let paid = late.country(c);
            let (to, all) = ni_economy::ahead::monthly(&st, paid, kind);
            let mut rows: Vec<usize> = (0..to.len()).filter(|g| to[*g] > 0.0).collect();
            rows.sort_by(|a, b| to[*b].total_cmp(&to[*a]));
            let id = |g: usize| GroupKind::ALL[g].id();
            let k = Card::of(all).parts(rows.iter().map(|g| CardPart::new(format!("#group.{}", id(*g)), to[*g]).topic(format!("group.{}", id(*g)))));
            match rows.first() { Some(g) => k.told("#card.sway.most", format!("#group.{}", id(*g)), &format!("group.{}", id(*g))).fact("#card.sway.of_income", to[*g] / ni_economy::ahead::income(paid, *g).max(1e-9), "percent", ""), None => k }
        }
        "ahead_owed" => {
            let a = &co.econ.x.ahead;
            if !a.runs() { return Some(Card::of(0.0)); }
            let rest = a.monthly.max(0.0) * a.left as f64;
            Card::of(a.owed + rest).part("#card.sway.paid", a.owed, "").part("#card.sway.to_pay", rest, "").told("#card.sway.benefit", format!("#budget.{}", a.kind), &format!("paid_ahead.{}", a.kind)).fact("#card.sway.raise", a.part, "percent", "").fact("#card.months_left", a.left as f64, "months", "")
        }
        "state_newsrooms" => {
            let mut k = Card::of(sway::newsrooms(co).count() as f64).fact("#card.sway.newsrooms", co.media.len() as f64, "number", "").fact("#policy.state_media", level("state_media"), "percent0", "policy.state_media").fact("#policy.press_freedom", level("press_freedom"), "percent0", "policy.press_freedom");
            if ask.sees { for (i, m) in sway::newsrooms(co) { let e = E::Media(c, i as u8).to_string(); k = k.fact(&format!("@{e}"), m.independence, "percent0", &e); } }
            k
        }
        "past_gift" => {
            let (date, i) = ask.item.split_once(':')?;
            let (date, i) = (date.parse::<i32>().ok()?, i.parse::<u8>().ok()?);
            let x = p.elections.iter().rev().find(|e| e.date.0 == date)?.chests.iter().find(|x| x.party == i)?;
            let sum: f64 = x.gifts.iter().filter(|g| ask.viewer.omniscient || Some(g.from) == me.map(E::Person)).map(|g| g.sum).sum();
            if sum <= 0.0 { return None; }
            let mut k = named(Card::of(x.votes[0] * PTS), i).fact("#card.sway.sum", sum, "money", "").fact("#card.sway.seats", x.seats[0] as f64, "number", "").told("#card.sway.accounts", if x.audited { "#card.sway.checked" } else { "#card.sway.waiting" }, "");
            k.range = Some((x.votes[1] * PTS, x.votes[2] * PTS));
            k
        }
        _ => return None,
    })
}
