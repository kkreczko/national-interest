use crate::prelude::*;

pub fn blood(relation: &str) -> bool { matches!(relation, "son" | "daughter" | "brother" | "sister") }
pub fn kin(w: &World, x: PersonId) -> Vec<PersonId> {
    let Some(p) = w.people.get(x.i()) else { return vec![] };
    p.family.iter().filter(|r| r.alive && blood(&r.relation)).filter_map(|r| r.person).filter(|q| w.people.get(q.i()).is_some_and(|q| q.country == p.country && q.active())).collect()
}
pub fn keeps(w: &World, c: CountryId, next: Option<PersonId>) -> bool {
    let Some(r) = w.country(c).politics.ruler.as_ref().filter(|r| r.house) else { return false };
    let (Some(old), Some(next)) = (r.person.and_then(|x| w.people.get(x.i())), next) else { return false };
    old.id == next || old.family.iter().any(|x| x.person == Some(next) && blood(&x.relation))
}
