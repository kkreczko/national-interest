use super::{open, Seat, past, shown, tidy};
use ni_core::prelude::*;
use ni_llm::{Request, prompts};

pub fn fields(w: &World, c: CountryId) -> Vec<&'static str> {
    let b = &w.country(c).politics.cabinet;
    FIELDS.iter().map(|f| f.0).filter(|f| b.rein(f) != Rein::Mine && ni_cabinet::holder(w, c, f).is_some()).collect()
}

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let (w, c, rules) = (&e.world, seat.country, MindRules::of(&e.data));
    let who = ni_cabinet::holder(w, c, &seat.field)?;
    let options = open(e, c, ni_cabinet::offers(w, &e.ctx(), c, &seat.field, e.candidates(c), usize::MAX, None), w.country(c).politics.cabinet.reserve, rules.options[&MindKind::Cabinet]);
    if options.is_empty() { return None; }
    let lang = &w.settings.lang;
    let post = e.data.text(lang, &format!("cabinet.field.{}", seat.field)).to_string();
    let mut report = ni_cabinet::briefing(w, &e.ctx(), c, &seat.field, who);
    super::about::widen(e, c, &mut report, &options);
    report["what_you_decided_before"] = past(e, seat);
    let q = prompts::minister(lang, &w.name(&e.data, EntityRef::Person(who), lang), &post, &w.name(&e.data, EntityRef::Country(c), lang), super::months(e, seat), &tidy(report), &shown(e, c, &options), rules.moves[&MindKind::Cabinet], rules.answer_limit[&MindKind::Cabinet]);
    Some((EntityRef::Person(who), options, q))
}

pub fn rules(e: &Engine, seat: &Seat) -> Vec<Candidate> { ni_cabinet::usual_moves(&e.world, &e.ctx(), seat.country, &seat.field, e.candidates(seat.country), None) }

pub fn carry(e: &mut Engine, seat: &Seat, o: &Candidate, why: &str) -> Result<(), String> {
    let cmd = ni_cabinet::entrust(&e.world, &e.ctx(), seat.country, &seat.field, e.candidates(seat.country), o, why)?;
    e.execute(cmd).map(|_| ())
}
