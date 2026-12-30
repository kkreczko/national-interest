use super::{open, Seat, past, shown, tidy};
use ni_core::prelude::*;
use ni_llm::{Request, prompts};

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let (w, c, rules) = (&e.world, seat.country, MindRules::of(&e.data));
    let mut options = e.candidates(c);
    let total = |x: &Candidate| x.value.values().map(|v| v.abs()).sum::<f64>();
    options.retain(|o| o.action != ni_nations::ROUTINE);
    options.sort_by(|a, b| total(b).total_cmp(&total(a)));
    let options = open(e, c, options, 0.0, rules.options[&MindKind::State]);
    if options.is_empty() { return None; }
    let lang = &w.settings.lang;
    let mut report = ni_nations::briefing(w, &e.ctx(), c);
    super::about::widen(e, c, &mut report, &options);
    report["what_you_decided_before"] = past(e, seat);
    let q = prompts::nation(lang, &w.name(&e.data, EntityRef::Country(c), lang), super::months(e, seat), &tidy(report), &shown(e, c, &options), rules.moves[&MindKind::State], rules.answer_limit[&MindKind::State]);
    Some((leader(w, c).map_or(EntityRef::Country(c), EntityRef::Person), options, q))
}
pub fn leader(w: &World, c: CountryId) -> Option<PersonId> { w.people.get(w.country(c).politics.leader().i()).filter(|p| p.active() && p.country == c).map(|p| p.id) }

pub fn rules(e: &Engine, c: CountryId) -> Vec<Candidate> {
    let options = e.candidates(c);
    e.would(c, options.clone()).into_iter().filter(|x| x.action != ni_nations::ROUTINE).filter_map(|x| options.iter().find(|o| o.action == x.action && o.params == x.params).cloned()).collect()
}

pub fn carry(e: &mut Engine, c: CountryId, o: &Candidate, why: &str) -> Result<(), String> {
    let mut p = o.params.clone();
    if let Some(m) = p.as_object_mut() { m.insert(MIND.into(), json!(e.world.minds.next)); if !why.is_empty() { m.insert("_reason".into(), json!(why)); } }
    e.execute(Command::new(c, Source::Llm, &o.action, p)).map(|_| ())
}
