use crate::{power::*, rules::{Rules, rules}};
use ni_core::prelude::*;
use ni_people::{info::{self, book, facts, rise}, press};

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let story: Vec<&str> = book::PLANTABLE.to_vec();
    vec![
        power("story", NEWS, States, vec![pick("story", &story), share("belief", 0.02, 0.8, 0.2), maybe("about", Kind::Text)], |w, a| { if w.info.calm { return Err("the news model is not running in this world".into()); } if !a.s("about").is_empty() { crate::target::subject(w, a.ctx.data, a.s("about"))?; } Ok(Guess::new()) }, plant),
        power("reveal", NEWS, Person, vec![], |w, a| { let n = w.person(a.who()).secrets.iter().filter(|s| !s.public).count(); if n == 0 { Err("this person has no secrets left".into()) } else { Ok(guess(&[("secrets", n as f64)])) } }, |w, a| { let x = a.who(); for n in 0..w.person(x).secrets.len() { if !w.person(x).secrets[n].public { press::secret_out(w, a.ctx, x, n, None); } } Ok(()) }),
        power("silence", NEWS, States, vec![share("strength", 0.1, 1.0, 0.8), num("months", 1.0, 240.0, "months", 12.0)], plain, |w, a| { let k = a.n("strength"); let s = a.aim.states.clone(); hush(w, a.ctx.data, &s, k); a.spell(w, "silence", "", &[("strength", k)]); Ok(()) }),
    ]
}
pub fn hush(w: &mut World, d: &GameData, states: &[CountryId], k: f64) { info::fit(w, d); for c in states { let l = &mut w.info.lands[c.i()]; l.silenced = l.silenced.max(k); } }
pub fn free(w: &mut World, rule: &Rules, s: &Spell) { for c in &s.states { if let Some(l) = w.info.lands.get_mut(c.i()) { l.silenced *= rule.news.kept_silence; } } }
fn plant(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let d = a.ctx.data;
    info::fit(w, d);
    let k = book::book(d).kind(a.s("story"));
    let about = if a.s("about").is_empty() { None } else { Some(crate::target::subject(w, d, a.s("about"))?) };
    let here = facts::all(w, d);
    let belief = a.n("belief");
    let mut n = 0;
    for c in a.aim.states.clone() {
        let h = &here[c.i()];
        let theme = match (rise::theme(w, d, k, h, c), about) { (Some(t), Some(e)) => rise::Theme { subject: e, ..t }, (Some(t), None) => t, (None, Some(e)) => rise::Theme { subject: e, other: None, faith: None }, _ => continue };
        let truth = rise::truth(w, k, h, &theme, ni_people::rules::rules(a.ctx.data));
        let id = rise::born(w, rise::Birth { kind: k.id.clone(), home: c, theme, truth, origin: EntityRef::Country(c), hidden: false, claim: rule.news.claim, event: None, against: None, denial: false }, ni_people::rules::rules(a.ctx.data));
        if let Some(s) = w.info.find_mut(id).and_then(|n| n.spot_mut(c)) { s.belief.iter_mut().for_each(|b| *b = b.max(belief)); s.reach = s.reach.max((rule.news.reach * belief).min(rule.news.reach_most)); }
        n += 1;
    }
    a.note("states", n);
    if n == 0 { return Err("this story has no subject there; name whom it is about".into()); }
    Ok(())
}
