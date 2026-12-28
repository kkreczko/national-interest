use super::{Seat, tidy};
use ni_core::prelude::*;
use ni_llm::{Request, prompts};
use ni_politics::clubs::{self, Case};

pub fn seats(e: &Engine, date: Date, covers: impl Fn(&Country) -> bool) -> Vec<(CountryId, String)> {
    let w = &e.world;
    w.countries.iter().filter(|c| c.alive() && covers(c)).flat_map(|c| clubs::choosing(w, &e.ctx(), c.id, date).into_iter().map(move |(b, p)| (c.id, format!("{b}.{p}")))).collect()
}
pub fn parliaments(e: &Engine, covers: impl Fn(&Country) -> bool) -> usize { e.world.countries.iter().filter(|c| c.alive() && clubs::votes(c) && covers(c)).count() }
pub fn of(field: &str) -> Option<(u32, u8)> { let (b, p) = field.split_once('.')?; Some((b.parse().ok()?, p.parse().ok()?)) }
fn case(e: &Engine, seat: &Seat) -> Option<Case> { let (b, p) = of(&seat.field)?; clubs::case(&e.world, &e.ctx(), seat.country, b, p) }
pub fn actor(seat: &Seat) -> EntityRef { of(&seat.field).map_or(EntityRef::Country(seat.country), |x| EntityRef::Party(seat.country, x.1)) }

fn options(e: &Engine, seat: &Seat, x: &Case) -> Vec<Candidate> {
    let Some((bill, _)) = of(&seat.field) else { return vec![] };
    let title = e.world.country(seat.country).politics.bills.iter().find(|b| b.id == bill).map(|b| b.title.clone()).unwrap_or_default();
    Whip::ALL.iter().map(|l| Candidate { action: WHIP.into(), params: if x.amended { json!({"line": l, "ops": x.ops}) } else { json!({"line": l}) }, value: Default::default(), key: format!("minds.club.{}", l.id()), args: args! {"title" => title.clone()} }).collect()
}
fn usual(x: &Case) -> usize { usize::from(x.score <= 0.0) }

fn briefing(e: &Engine, seat: &Seat, bill: u32, party: u8, x: &Case) -> Value {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let (c, rules) = (w.country(seat.country), &MindRules::of(d).club);
    let p = &c.politics;
    let q = &p.parties[party as usize];
    let b = p.bills.iter().find(|b| b.id == bill).expect("bill");
    let round = |x: f64| (x * 100.0).round() / 100.0;
    let name = |x: EntityRef| w.name(d, x, lang);
    let club = |i: u8| name(EntityRef::Party(c.id, i));
    let place = |i: u8| if ni_politics::lead(p) == Some(i) { "leads the government" } else if p.governing(i) { "in the government" } else { "in the opposition" };
    let mut lean: Vec<(usize, f64)> = q.views.iter().copied().enumerate().filter(|x| x.1.abs() > 0.15).collect();
    lean.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let past: Vec<Value> = p.bills.iter().rev().filter_map(|b| b.result.as_ref().map(|r| (b, r))).take(rules.votes).map(|(b, r)| json!({"bill": b.title, "of_the_government": b.government >= 1.0, "our_votes_for": r.by_party.get(party as usize), "votes_for": r.yes, "needed": r.needed, "passed": b.stage == BillStage::Passed})).collect();
    let said: Vec<Value> = w.minds.record.iter().rev().filter(|d| d.kind == MindKind::Club && d.by == Decider::Model && d.country == seat.country && of(&d.field).is_some_and(|x| x.1 == party)).take(rules.votes).map(|x| json!({"date": format!("{}-{:02}", x.date.year(), x.date.month()), "line": x.chosen.iter().map(|o| w.render(d, lang, &o.key, &o.args)).collect::<Vec<_>>(), "why": x.line})).collect();
    json!({
        "date": format!("{}-{:02}", w.date.year(), w.date.month()), "country": name(EntityRef::Country(c.id)),
        "club": {"party": club(party), "leader": q.leader.filter(|x| w.person(*x).active()).map(|x| name(EntityRef::Person(x))), "seats": q.seats, "place": place(party), "wants": lean.into_iter().map(|(i, x)| d.text(lang, &format!("axis.{}.{}", ["econ", "social", "auth", "foreign"][i], if x > 0.0 { "up" } else { "down" })).to_string()).collect::<Vec<_>>(), "share_in_polls": round(q.polls), "share_of_seats": round(q.seats as f64 / p.seats_total.max(1) as f64), "discipline_0_to_1": round(q.cohesion), "relation_to_the_government": round(q.relation)},
        "bill": {"title": b.title, "text": b.text, "changes": ni_politics::laws::describe_ops_for(w, d, Some(seat.country), lang, &x.ops), "brought_by": if b.government >= 1.0 { "the government".to_string() } else { name(b.proposer) }, "constitutional": x.constitutional, "changes_as_the_committee_is_expected_to_soften_them": x.amended},
        "score_of_the_rules": round(x.score), "what_moves_the_score": x.reasons.iter().filter(|r| r.1.abs() >= 0.01).map(|r| json!({"why": d.text(lang, &r.0), "who": r.2.map(name), "worth": round(r.1)})).collect::<Vec<_>>(),
        "chamber": {"seats": p.seats_total, "votes_needed": x.needed, "expected_for_if_you_follow_the_usual_line": x.yes, "other_clubs": x.others.iter().map(|(i, y)| json!({"party": club(*i), "place": place(*i), "seats": p.parties[*i as usize].seats, "expected_for": y})).collect::<Vec<_>>()},
        "wavering_members": x.wavering.iter().map(|v| json!({"name": name(EntityRef::Person(v.0)), "leans": if v.1 { "for" } else { "against" }, "mostly_because_of": d.text(lang, &v.2)})).collect::<Vec<_>>(),
        "government": {"approval": round(p.approval), "months_to_the_election": p.next_election.map(|x| x.months_since(w.date))},
        "economy": {"growth": round(c.econ.m.growth), "inflation": round(c.econ.m.inflation), "unemployment": round(c.econ.m.unemployment), "deficit_percent_of_gdp": round(100.0 * (c.econ.m.spending - c.econ.m.revenue) / c.econ.m.gdp.max(1.0)), "debt_percent_of_gdp": round(100.0 * c.econ.m.debt / c.econ.m.gdp.max(1.0))},
        "last_votes": past, "lines_you_set_before": said, "recent_events": ni_cabinet::public_news(w, &e.ctx(), c.id),
    })
}

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let (bill, party) = of(&seat.field)?;
    let x = case(e, seat)?;
    let (w, lang) = (&e.world, e.world.settings.lang.as_str());
    let options = options(e, seat, &x);
    let list: Vec<Value> = options.iter().enumerate().map(|(i, o)| json!({"option": i, "move": w.render(&e.data, lang, &o.key, &o.args), "usual": i == usual(&x)})).collect();
    let q = prompts::club(lang, &w.name(&e.data, EntityRef::Party(seat.country, party), lang), &w.name(&e.data, EntityRef::Country(seat.country), lang), &tidy(briefing(e, seat, bill, party, &x)), &json!(list), MindRules::of(&e.data).answer_limit[&MindKind::Club]);
    Some((actor(seat), options, q))
}
pub fn rules(e: &Engine, seat: &Seat) -> Vec<Candidate> { case(e, seat).map(|x| vec![options(e, seat, &x).swap_remove(usual(&x))]).unwrap_or_default() }
pub fn check(e: &Engine, seat: &Seat, o: &Candidate) -> Result<(), String> {
    let x = case(e, seat).ok_or("this move is no longer possible")?;
    if options(e, seat, &x).iter().any(|y| y.params == o.params) { Ok(()) } else { Err(AMENDED.into()) }
}
