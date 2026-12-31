use crate::{agenda, government, laws, parliament::{self, Forecast, Reason}, powers::{court, rules::rules}, support};
use ni_core::prelude::*;

const COSTS: [&str; 4] = ["moot", "spent", "routine", "popular"];
const WANTS: [&str; 4] = ["why.vote.ideology", "why.vote.budget", "why.vote.voters", "why.vote.sponsors"];
const MERITS: [&str; 3] = ["why.president.ideology", "why.president.voters", "why.president.constitution"];
#[derive(Clone, Debug)]
pub struct Signature { pub score: f64, pub signs: bool, pub reasons: Vec<Reason> }

pub fn signs_from(data: &GameData) -> f64 { rules(data).president.limit }
pub fn holder(w: &World, c: CountryId) -> Option<PersonId> { government::valid(w, c, w.country(c).politics.presidency.as_ref().and_then(|x| x.person)) }
pub fn own_camp(p: &Politics) -> bool { p.presidency.as_ref().and_then(|x| x.party).is_some_and(|i| p.governing(i)) }
pub fn views(w: &World, c: CountryId) -> Views {
    let p = &w.country(c).politics;
    holder(w, c).map(|h| w.person(h).views).or(p.presidency.as_ref().and_then(|x| x.party).and_then(|i| p.parties.get(i as usize)).map(|q| q.views)).unwrap_or(p.center)
}
pub fn trust(w: &World, data: &GameData, c: CountryId) -> f64 {
    let [own, of_party] = rules(data).president.trust;
    let p = &w.country(c).politics;
    let party = p.presidency.as_ref().and_then(|x| x.party).and_then(|i| p.parties.get(i as usize)).map_or(0.0, |q| q.relation);
    holder(w, c).map_or(party, |h| own * w.person(h).opinion_of(EntityRef::Country(c)) + of_party * party).clamp(-1.0, 1.0)
}
pub fn campaigning(p: &Politics, data: &GameData, date: Date) -> f64 { p.presidency.as_ref().map_or(0.0, |x| (1.0 - x.next.months_since(date) as f64 / rules(data).president.campaign).clamp(0.0, 1.0)) }

pub fn signature(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], who: &parliament::Sponsor, deals: &[(u8, f64)], exposures: &[Exposure], f: &Forecast) -> Option<Signature> {
    let co = w.country(c);
    let p = &co.politics;
    let pr = p.presidency.as_ref().filter(|x| x.veto_override > 0.0 && p.regime.democratic())?;
    let set = &rules(data).president;
    let gov = who.government.clamp(-1.0, 1.0);
    let weight = set.weight[0] + set.weight[1] * (laws::size(co, data, ops) * set.full_size).min(1.0);
    let mut r: Vec<Reason> = vec![];
    let mut add = |key: &str, value: f64| if value.abs() > set.reason_shown { r.push(Reason { key: format!("why.president.{key}"), value, who: None }) };
    add("ideology", parliament::ideology(w, data, c, ops, &views(w, c), pr.party));
    if own_camp(p) { add("own_camp", gov * set.own_camp); } else {
        add("relations", gov * trust(w, data, c) * set.relations * weight);
        add("rivalry", -gov.max(0.0) * (set.rivalry[0] + set.rivalry[1] * campaigning(p, data, w.date) + set.rivalry[2] * p.powers.feud) * weight);
    }
    if let Some(i) = pr.party {
        let e = support::electorate(co, i as usize);
        let sum: f64 = exposures.iter().filter_map(|x| match x.target { EntityRef::Group(k, g) if k == c => Some(x.magnitude * e.get(g as usize).copied().unwrap_or(0.0)), _ => None }).sum();
        add("voters", (sum * set.voters[0]).clamp(-set.voters[1], set.voters[1]));
    }
    if p.powers.court.is_some() { add("constitution", -set.constitution[0] * (court::merit(co, data, w.date, ops, false).0 - set.constitution[1]).max(0.0)); }
    for d in deals.iter().filter(|d| d.0 == PRESIDENT) { add("deal", d.1); }
    if let Some(h) = holder(w, c) { for d in who.promises.iter().filter(|d| d.0 == h) { add("promise", d.1); } }
    if let Some(h) = holder(w, c) { let x = w.person(h); add("fear", x.fear * gov * set.fear); let hold: f64 = w.ties.of(EntityRef::Person(h)).filter(|t| t.to == EntityRef::Country(c) && matches!(t.kind, TieKind::Leverage | TieKind::Funds)).map(|t| t.strength).sum(); add("leverage", gov * hold * set.leverage); }
    let raw: f64 = r.iter().map(|x| x.value).sum();
    if raw < 0.0 {
        let costs = restraint(co, data, laws::size(co, data, ops), mood(co, c, exposures), f, w.date);
        let all: f64 = costs.iter().map(|x| x.1).sum();
        for (key, value) in costs { let value = value * (-raw / all.max(1e-9)).min(1.0); if value > set.reason_shown { r.push(Reason { key: format!("why.president.{key}"), value, who: None }); } }
    }
    r.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
    let own: f64 = r.iter().map(|x| x.value).sum();
    let Some(pen) = w.minds.pen(c, ops).filter(|x| holder(w, c) == Some(x.person)) else { return Some(Signature { score: own, signs: own >= set.limit, reasons: r }) };
    let paid: f64 = r.iter().filter(|x| x.key == "why.president.deal" || x.key == "why.president.promise").map(|x| x.value).sum();
    let score = if pen.signs { own.max(set.limit) } else { (own - paid).min(set.limit - MindRules::of(data).person.firm) + paid };
    if (score - own).abs() > set.reason_shown { r.push(Reason { key: "why.president.mind".into(), value: score - own, who: None }); }
    r.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
    Some(Signature { score, signs: score >= set.limit, reasons: r })
}

fn mood(co: &Country, c: CountryId, exposures: &[Exposure]) -> f64 {
    let all = co.population().max(1e-9);
    exposures.iter().filter_map(|x| match x.target { EntityRef::Group(k, g) if k == c => Some(x.magnitude * co.regions.iter().map(|r| r.groups.get(g as usize).map_or(0.0, |z| z.size)).sum::<f64>() / all), _ => None }).sum()
}
fn restraint(co: &Country, data: &GameData, size: f64, mood: f64, f: &Forecast, date: Date) -> [(&'static str, f64); 4] {
    let p = &co.politics;
    let k = &crate::tenure::book(data).w.veto;
    let set = &rules(data).president;
    let spare = (f.yes as f64 - f.override_needed as f64) / p.seats_total.max(1) as f64;
    let recent = p.powers.refusals.iter().filter(|d| date.months_since(**d) < k.memory).count() as f64;
    let costs = [k.moot * (set.neutral + spare / k.unsure.max(1e-6)).clamp(0.0, 1.0), k.spent * recent, k.routine * (1.0 - size * set.full_size).max(0.0), (k.popular * mood).max(0.0)];
    std::array::from_fn(|i| (COSTS[i], costs[i]))
}

pub fn odds(data: &GameData, s: &Signature) -> f64 { 1.0 / (1.0 + ((rules(data).president.limit - s.score) / crate::tenure::book(data).w.veto.guess.max(1e-6)).exp()) }
pub fn yields(w: &World, data: &GameData, c: CountryId, s: &Signature, f: &Forecast) -> bool {
    let p = &w.country(c).politics;
    let k = &crate::tenure::book(data).w.veto;
    let side: Vec<(f64, f64)> = f.parties.iter().filter(|x| p.governing(x.party)).map(|x| (p.parties[x.party as usize].seats as f64, x.reasons.iter().filter(|r| WANTS.contains(&r.key.as_str())).map(|r| r.value).sum())).collect();
    let seats: f64 = side.iter().map(|x| x.0).sum();
    if seats <= 0.0 { return false; }
    let want = side.iter().map(|x| x.0 * x.1).sum::<f64>() / seats;
    let against: f64 = -s.reasons.iter().filter(|r| MERITS.contains(&r.key.as_str())).map(|r| r.value).sum::<f64>();
    want + k.standing * (p.approval - rules(data).president.neutral) < against
}
pub fn price(data: &GameData, s: &Signature) -> f64 { (rules(data).president.limit + rules(data).president.agreed - s.score).max(0.0) }

pub fn objection(w: &World, data: &GameData, c: CountryId, o: Office, who: PersonId) -> Option<f64> {
    let p = &w.country(c).politics;
    if !p.regime.democratic() { return None; }
    let x = w.person(who);
    let set = &rules(data).president;
    let merit = set.merit * x.ability(o);
    if p.regime == Regime::Presidential {
        let h = p.powers.house.as_ref().filter(|h| h.power == HousePower::Equal && h.basis == HouseBasis::Popular)?;
        let own: f64 = h.shares.iter().enumerate().filter(|(i, _)| p.governing(*i as u8)).map(|x| x.1).sum();
        if own >= set.senate_own || matches!(o, Office::Speaker) { return None; }
        let rival = h.shares.iter().enumerate().filter(|(i, _)| !p.governing(*i as u8)).max_by(|a, b| a.1.total_cmp(b.1)).and_then(|(i, _)| p.parties.get(i))?;
        let s = set.senate[0] + merit + set.senate[1] * rival.relation - set.senate[2] * view_distance(&x.views, &rival.views) + set.senate[3] * own;
        return (s < 0.0).then_some(s);
    }
    let pr = p.presidency.as_ref().filter(|x| x.powers >= set.veto_office[0])?;
    let mine = matches!(o, Office::ArmyChief | Office::IntelligenceChief | Office::CentralBankGovernor) || matches!(o, Office::Foreign | Office::Defense) && pr.powers >= set.veto_office[1];
    if !mine || own_camp(p) { return None; }
    let s = set.office[0] + set.office[1] * trust(w, data, c) - set.office[2] * view_distance(&x.views, &views(w, c)) + merit - set.office[3] * p.powers.feud - if x.party.is_some_and(|i| p.governing(i)) { set.office[4] } else { 0.0 };
    (s < 0.0).then_some(s)
}

pub fn quarrel(w: &mut World, c: CountryId, by: f64) { let p = &mut w.country_mut(c).politics; p.powers.feud = (p.powers.feud + by).clamp(0.0, 1.0); }

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).president;
    let date = w.date;
    let p = &mut w.country_mut(c).politics;
    p.powers.feud = (p.powers.feud - set.feud_fades).max(0.0);
    p.powers.refused.retain(|x| date.months_since(x.2) < set.refused_kept);
    if !p.regime.democratic() || own_camp(p) || p.seats_total == 0 { p.powers.initiative = 0.0; return; }
    let Some(pr) = p.presidency.clone() else { return };
    if pr.powers < set.initiative_powers || p.bills.iter().filter(|b| b.stage == BillStage::Debate).count() >= set.bills_most { return; }
    p.powers.initiative += set.initiative[0] + set.initiative[1] * pr.powers + set.initiative[2] * p.powers.feud + set.initiative[3] * campaigning(p, ctx.data, date);
    if p.powers.initiative < 1.0 { return; }
    p.powers.initiative = 0.0;
    let v = views(w, c);
    let Some(idea) = agenda::ideas(w, ctx.data, c, &v, pr.party, set.idea[0], None).into_iter().find(|x| x.score > set.idea[1]) else { return };
    let title = agenda::title(w, ctx.data, &idea.ops);
    let text = laws::describe_ops_for(w, ctx.data, Some(c), &w.settings.lang, &idea.ops).join(" ");
    let stance = agenda::reaction(w, ctx.data, c, &idea.ops, pr.party);
    let who = holder(w, c).map_or_else(|| pr.party.map_or(EntityRef::Country(c), |i| EntityRef::Party(c, i)), EntityRef::Person);
    parliament::introduce(w, ctx.data, c, title.clone(), text, idea.ops, vec![], who, stance, false);
    w.emit(Event::new("politics.president_bill", set.loud_bill).country(c).entity(who).args(args! {"country" => EntityRef::Country(c), "who" => who, "title" => title}));
}

pub fn vetoed(w: &mut World, data: &GameData, c: CountryId, exposures: &[Exposure]) {
    let co = w.country(c);
    let set = &rules(data).president;
    let party = co.politics.presidency.as_ref().and_then(|x| x.party);
    let mood = mood(co, c, exposures);
    let date = w.date;
    let p = &mut w.country_mut(c).politics;
    p.powers.vetoes += 1;
    p.powers.refusals.retain(|d| date.months_since(*d) < set.refusals_kept);
    p.powers.refusals.push(date);
    p.powers.feud = (p.powers.feud + set.veto_feud).min(1.0);
    if let Some(q) = party.and_then(|i| p.parties.get_mut(i as usize)) { q.buzz = (q.buzz + (-mood * set.veto_buzz[0]).clamp(set.veto_buzz[1], set.veto_buzz[2])).clamp(0.0, set.veto_buzz[3]); }
}

pub fn appraise(w: &World, data: &GameData, c: CountryId, offer: &parliament::Offer) -> f64 {
    let co = w.country(c);
    let p = &co.politics;
    let party = p.presidency.as_ref().and_then(|x| x.party);
    let v = views(w, c);
    let set = &rules(data).president;
    let trust = (set.offer_trust[0] + set.offer_trust[1] * trust(w, data, c) - set.offer_trust[2] * p.powers.feud).clamp(set.offer_bounds[0], set.offer_bounds[1]);
    trust * match offer {
        parliament::Offer::Law(ops) => (parliament::ideology(w, data, c, ops, &v, party) * set.offer_law[0] + if laws::size(co, data, ops) > set.offer_law[2] { set.offer_law[1] } else { 0.0 }).max(0.0),
        parliament::Offer::Office(o) => if party.is_none() { set.offer_office[0] } else { match o { Office::Foreign | Office::Defense | Office::Interior | Office::Finance => set.offer_office[1], _ => set.offer_office[2] } },
        parliament::Offer::Region(r, money) => (money / co.econ.m.gdp.max(1.0) * set.offer_region[0]).min(1.0).sqrt() * set.offer_region[1] * (set.offer_region[2] + party.map_or(set.offer_region[3], |i| support::regional_share(co, i as usize, *r)) * set.offer_region[4]).min(set.offer_region[5]),
        parliament::Offer::Bill(id) => p.bills.iter().find(|b| b.id == *id && b.stage == BillStage::Debate).map_or(0.0, |b| (parliament::ideology(w, data, c, &b.ops, &v, party) * set.offer_bill[0] + if holder(w, c).is_some_and(|h| b.proposer == EntityRef::Person(h)) { set.offer_bill[1] } else { set.offer_bill[2] }).max(0.0)),
    }
}
