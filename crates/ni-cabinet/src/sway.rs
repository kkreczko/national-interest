use ni_core::prelude::*;
use ni_politics::{elections, tenure};
use ni_people::interest::{self, chest, purse};
use EntityRef as E;

pub struct Vote { pub kind: ElectionKind, pub date: Date }
pub fn next(p: &Politics) -> Option<Vote> {
    let house = p.next_election.map(|date| Vote { kind: ElectionKind::Parliament, date });
    let chief = p.presidency.as_ref().map(|x| Vote { kind: ElectionKind::President, date: x.next });
    [house, chief].into_iter().flatten().filter(|v| v.date > Date::default()).min_by_key(|v| v.date)
}
fn effect(x: ([f64; 3], [i32; 3])) -> Value { json!({"votes": x.0, "seats": x.1}) }

pub struct Hand { pub give: chest::Give, pub read: chest::Read, pub stop: Option<String>, pub circle: Vec<PersonId>, pub gap: f64 }
pub fn hand(w: &World, d: &GameData, c: CountryId, me: PersonId, party: u8, way: GiftWay, amount: f64) -> Hand {
    let late = w.late();
    let head = chest::head(late, c, party, Some(me));
    let via = if way == GiftWay::Between { chest::go_between(late, c, me, head) } else { None };
    let firm = if way == GiftWay::Firm { chest::front(late, c, me) } else { None };
    let give = chest::Give { party, amount, way, via, firm };
    let read = chest::read(late, d, c, me, party, way, amount);
    let stop = interest::acts::begun(w).and_then(|_| chest::check(w, d, c, me, &give)).err();
    let hole = if way.hidden() { (amount - read.shown).max(0.0) } else { 0.0 };
    let co = w.country(c);
    let own = campaign_money(d, co).get(party as usize).copied().unwrap_or(0.0);
    Hand { circle: chest::circle(late, c, me, &give), gap: hole / (own + co.politics.given(party) + amount).max(1e-12), give, read, stop }
}
pub fn heard(w: &World, c: CountryId, me: Option<PersonId>, knows: bool, i: usize) -> f64 {
    let p = &w.country(c).politics;
    if knows { return p.given(i as u8); }
    me.map_or(0.0, |m| p.given_by(i as u8, E::Person(m))) + p.parties[i].chest.iter().filter(|g| !g.way.hidden() && Some(g.from) != me.map(E::Person)).map(|g| g.sum).sum::<f64>()
}
pub fn newsrooms(co: &Country) -> impl Iterator<Item = (usize, &MediaOutlet)> { let home = E::Country(co.id); co.media.iter().enumerate().filter(move |m| m.1.owner == Some(home)) }

const LAWS: [(Option<f64>, Option<f64>); 7] = [(Some(0.0), None), (Some(0.5), None), (Some(1.0), None), (None, Some(0.0)), (None, Some(0.03)), (None, Some(0.05)), (None, Some(0.1))];

struct Q<'a> { w: &'a World, d: &'a GameData, c: CountryId, lang: &'a str, knows: bool, sees: bool }
impl Q<'_> {
    fn t(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn shown(&self, e: E) -> Value { json!({"id": e, "name": self.w.name(self.d, e, self.lang)}) }
    fn party(&self, i: u8) -> Value { let x = &self.w.country(self.c).politics.parties[i as usize]; let e = E::Party(self.c, i); json!({"id": i, "ref": e, "name": self.w.name(self.d, e, self.lang), "short": x.short, "color": x.color}) }
}

pub fn view(w: &World, ctx: &Ctx, v: Viewer, c: CountryId, params: &Value) -> Result<Value, String> {
    let d = ctx.data;
    let q = Q { w, d, c, lang: params["lang"].as_str().unwrap_or(&w.settings.lang), knows: v.omniscient, sees: v.sees(c) };
    let co = w.country(c);
    let p = &co.politics;
    let Some(vote) = next(p) else { return Ok(json!({"vote": null})) };
    let names: Vec<usize> = (0..p.parties.len()).filter(|i| p.parties[*i].live()).collect();
    if names.is_empty() { return Ok(json!({"vote": null})); }
    let pot = campaign_pot(d, co);
    let own = campaign_money(d, co);
    let rules = ballot_rules(d);
    let law = party_law(d, co);
    let late = w.late();
    let me = interest::leader(late, c).filter(|_| late.interest.on());
    let mine = me.and_then(|m| w.person(m).party);
    let party = params["party"].as_str().and_then(|s| match s.parse() { Ok(E::Party(k, i)) if k == c => Some(i), _ => None }).filter(|i| names.contains(&(*i as usize))).or(mine.filter(|i| names.contains(&(*i as usize)))).unwrap_or(names[0] as u8);
    let free = me.map_or(0.0, |m| purse::can_pay(late, m, ni_people::rules::rules(d)));
    let sum = params["amount"].as_f64().filter(|x| *x > 0.0).unwrap_or(free.min(law.limit.unwrap_or(pot * rules.floor)));
    let before = elections::forecast(w, d, c, vote.kind);
    let given = |i: usize| heard(w, c, me, q.knows, i);
    let list: Vec<Value> = names.iter().map(|i| json!({"party": q.party(*i as u8), "polls": p.parties[*i].polls, "votes": before.as_ref().map(|f| f.votes[*i]), "seats": before.as_ref().and_then(|f| f.seats.get(*i)), "own": own[*i], "given": given(*i), "double": effect(elections::gift_effect(w, d, c, vote.kind, *i as u8, own[*i])), "governs": p.governing(*i as u8)})).collect();
    let mut out = json!({
        "vote": {"kind": vote.kind, "name": q.t(match vote.kind { ElectionKind::President => "election.president", _ => "election.parliament" }), "date": vote.date, "months": vote.date.months_since(w.date), "threshold": p.chamber.threshold, "turnout": before.as_ref().map(|f| f.turnout)},
        "parties": list, "pot": pot, "law": {"limit": law.limit, "anonymous": law.anonymous, "foreign": law.foreign, "firms": law.firms}, "free_vote": p.regime.democratic(), "sees": q.sees,
    });
    if let (true, Some(me)) = (q.sees, me) {
        let strength = interest::strength(late, d, c);
        let found = elections::gift_effect(w, d, c, vote.kind, party, sum);
        let ways: Vec<Value> = GiftWay::OWN.into_iter().map(|way| {
            let x = hand(w, d, c, me, party, way, sum);
            json!({"id": way.id(), "broken": x.read.broken, "stop": x.stop, "via": x.give.via.map(|v| q.shown(E::Person(v))), "firm": x.give.firm.map(|f| q.shown(E::Firm(f))), "know": x.circle.len(), "gap": x.gap, "seen": rules.materiality / strength.max(1e-9), "found": x.gap > 0.0 && x.gap * strength >= rules.materiality})
        }).collect();
        out["gift"] = json!({"party": q.party(party), "sum": sum, "free": free, "room": campaign_room(d, co, party), "effect": effect(found), "ways": ways, "audit_months": rules.audit_months, "strength": strength});
    }
    if q.sees {
        out["date"] = json!({"stop": tenure::dissolves(w, d, c).err()});
        let ch = &p.chamber;
        let seats = |k: f64, t: f64| elections::seats_under(co, d, k, t);
        let today = seats(ch.district_part(), ch.threshold);
        let rows: Vec<Value> = LAWS.into_iter().map(|(k, t)| (k.unwrap_or(ch.district_part()), t.unwrap_or(ch.threshold))).filter(|(k, t)| (k - ch.district_part()).abs() > 1e-6 || (t - ch.threshold).abs() > 1e-6).map(|(k, t)| {
            let s = seats(k, t);
            let mine: i64 = p.government.coalition.iter().map(|i| s[*i as usize] as i64 - today[*i as usize] as i64).sum();
            json!({"districts": k, "threshold": t, "mine": mine, "parties": names.iter().filter(|i| s[**i] != today[**i]).map(|i| json!({"party": q.party(*i as u8), "change": s[*i] as i64 - today[*i] as i64})).collect::<Vec<_>>()})
        }).collect();
        out["rules"] = json!({"districts": ch.district_part(), "threshold": ch.threshold, "late": vote.kind == ElectionKind::Parliament && vote.date.months_since(w.date) < rules.settled_months, "settled": rules.settled_months, "court": p.powers.court.is_some(), "options": rows});
        let name = |k: &str| { let x = &d.policies[d.policy(k).i()]; if q.lang == "pl" { x.name_pl.clone() } else { x.name_en.clone() } };
        out["policies"] = json!(["election_threshold", "district_seats", "state_media"].into_iter().map(|k| (k.to_string(), json!(name(k)))).collect::<serde_json::Map<_, _>>());
        let st = ni_economy::stat::Stat::new(d);
        let a = &co.econ.x.ahead;
        let paid = late.country(c);
        let kinds: Vec<Value> = ni_economy::ahead::KINDS.into_iter().filter_map(|k| {
            let (to, all) = ni_economy::ahead::monthly(&st, paid, k);
            if all <= 0.0 { return None; }
            let top = (0..10).max_by(|x, y| to[*x].total_cmp(&to[*y]))?;
            Some(json!({"kind": k, "monthly": all, "group": E::Group(c, top as u8), "name": w.name(d, E::Group(c, top as u8), q.lang), "share": to[top] / all, "of_income": to[top] / ni_economy::ahead::income(paid, top).max(1e-9)}))
        }).collect();
        out["ahead"] = json!({"kinds": kinds, "running": a.runs().then(|| json!({"kind": a.kind, "part": a.part, "left": a.left, "owed": a.owed, "monthly": a.monthly}))});
        out["press"] = json!({"state": co.policy(d.policy("state_media")), "free": co.policy(d.policy("press_freedom")), "fair": co.policy(d.policy("election_fairness")), "owned": newsrooms(co).count(), "all": co.media.len()});
        out["past"] = json!(p.elections.iter().rev().filter(|e| !e.chests.is_empty()).filter_map(|e| {
            let v: Vec<Value> = e.chests.iter().filter(|x| q.knows || x.gifts.iter().any(|g| Some(g.from) == me.map(E::Person))).map(|x| json!({"party": q.party(x.party), "own": x.own, "given": if q.knows { x.given() } else { x.gifts.iter().filter(|g| Some(g.from) == me.map(E::Person)).map(|g| g.sum).sum() }, "effect": {"votes": x.votes, "seats": x.seats}, "audited": x.audited})).collect();
            (!v.is_empty()).then(|| json!({"date": e.date, "list": v}))
        }).collect::<Vec<_>>());
    }
    Ok(out)
}
