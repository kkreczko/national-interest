use crate::make::{Maker, Spec};
use crate::rules::rules;
pub use ni_core::house::{blood, keeps, kin};
use ni_core::prelude::*;
use EntityRef as E;

pub fn embody(w: &mut World, m: &mut Maker, who: PersonId, i: usize, role: Role, spec: Spec, adult: i32) -> PersonId {
    let q = w.person(who).clone();
    let kin = &q.family[i];
    let x = m.person(w, role, Spec { name: Some(kin.name.clone()), female: Some(matches!(kin.relation.as_str(), "daughter" | "sister")), ..spec });
    let back = match kin.relation.as_str() { "son" | "daughter" => if q.female { "mother" } else { "father" }, _ => if q.female { "sister" } else { "brother" } };
    let old = w.date.year() - w.person(x).born;
    let r = &mut w.person_mut(who).family[i];
    (r.person, r.adult) = (Some(x), old >= adult);
    w.person_mut(x).family.retain(|f| f.relation != back);
    join(w, m, x, who, back, kin.closeness);
    for (a, b) in [(who, x), (x, who)] { m.tie(w, E::Person(a), E::Person(b), TieKind::Family, kin.closeness, 0.0); }
    x
}
fn join(w: &mut World, m: &Maker, x: PersonId, to: PersonId, relation: &str, closeness: f64) {
    let (name, old) = { let q = w.person(to); (q.name(), w.date.year() - q.born) };
    let adult = old >= rules(m.d).make.child_adult as i32;
    w.person_mut(x).family.push(Relative { name, relation: relation.into(), adult, closeness, alive: true, person: Some(to) });
}

pub fn found(w: &mut World, m: &mut Maker, who: PersonId, role: Role, spec: Spec, heir: Option<Heir>, kin: Vec<Heir>) -> Option<PersonId> {
    let rule = &rules(m.d).make;
    w.person_mut(who).family.retain(|r| !blood(&r.relation));
    let mut made: Vec<(PersonId, bool)> = vec![];
    let named = heir.is_some();
    for h in heir.into_iter().chain(kin) {
        let child = h.born - w.person(who).born >= rule.child_after - rule.house_early;
        let relation = match (child, h.female) { (true, true) => "daughter", (true, false) => "son", (false, true) => "sister", (false, false) => "brother" };
        let name = if h.name.is_empty() { m.namesake(w, who, h.female) } else { h.name };
        w.person_mut(who).family.push(Relative { name, relation: relation.into(), adult: true, closeness: if child { rule.close_child } else { rule.close_sibling }, alive: true, person: None });
        let i = w.person(who).family.len() - 1;
        let x = embody(w, m, who, i, role, Spec { born: Some(h.born), ..spec.clone() }, rule.child_adult as i32);
        for (y, other) in made.clone() {
            if other != child { continue; }
            let side = |f: bool| if f { "sister" } else { "brother" };
            for (a, b) in [(x, y), (y, x)] { let f = side(w.person(b).female); join(w, m, a, b, f, rule.close_sibling); m.tie(w, E::Person(a), E::Person(b), TieKind::Family, rule.close_sibling, 0.0); }
        }
        made.push((x, child));
    }
    made.first().filter(|_| named).map(|x| x.0)
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rule = &rules(ctx.data).make;
    for c in w.country_ids().collect::<Vec<_>>() {
        let p = &w.country(c).politics;
        let Some(who) = p.ruler.as_ref().filter(|r| r.house).and_then(|r| r.person).filter(|x| w.people.get(x.i()).is_some_and(|x| x.active())) else { continue };
        if !kin(w, who).is_empty() { continue; }
        let q = w.person(who);
        let Some(i) = (0..q.family.len()).filter(|i| { let r = &q.family[*i]; r.alive && r.adult && r.person.is_none() && blood(&r.relation) }).max_by(|a, b| q.family[*a].closeness.total_cmp(&q.family[*b].closeness).then(b.cmp(a))) else { continue };
        let year = w.date.year();
        let gap = if matches!(q.family[i].relation.as_str(), "son" | "daughter") { rule.child_after } else { rule.house_gap };
        let spec = Spec { party: q.party, views: Some(q.views), born: Some((q.born + gap).min(year - rule.child_adult as i32)), influence: rule.heir_influence, wealth: rule.heir_wealth[1], ..Default::default() };
        let role = q.roles[0];
        let mut m = Maker::new(w, ctx.data, c, ctx.rng("people.house", c.0 as u64));
        embody(w, &mut m, who, i, role, spec, rule.child_adult as i32);
    }
}
