use super::*;
use crate::{make::role_key, press};

fn r(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
struct Q<'a> { w: &'a World, d: &'a GameData, a: CountryId, lang: &'a str }
impl Q<'_> {
    fn t(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn name(&self, e: E) -> String { self.w.name(self.d, e, self.lang) }
    fn one(&self, e: E) -> Value { json!({"id": e, "name": self.name(e)}) }
    fn who(&self, p: PersonId) -> Value {
        let x = self.w.person(p);
        json!({"id": E::Person(p), "name": x.called(self.lang), "female": x.female, "face": x.face, "age": x.age(self.w.date), "country": x.country, "position": x.office.map_or_else(|| self.t(&role_key(x)), |o| self.t(&format!("office.{}", o.id()))), "status": format!("{:?}", x.status).to_lowercase()})
    }
    fn how(&self, l: &Leaf) -> String {
        let a = args! {"who" => l.from.unwrap_or(E::Country(self.a))};
        match l.how.as_str() { "told" | "handed" if l.from.is_some() => press::say(self.w, self.d, self.lang, &format!("files.how.{}", l.how), &a), k if self.d.has_text(&format!("op.{k}")) => self.t(&format!("op.{k}")), "told" | "handed" => self.t("files.how.earlier"), k => self.t(&format!("files.how.{k}")) }
    }
    fn group(&self, e: E) -> &'static str {
        let E::Person(p) = e else { return "abroad" };
        let (x, q) = (self.w.person(p), &self.w.country(self.a).politics);
        if x.country != self.a { return "abroad"; }
        if choose::cabinet(self.w, self.a).contains(&p) { return "cabinet"; }
        match x.party { Some(i) if q.governing(i) => "coalition", Some(_) => "opposition", None => "home" }
    }
    fn leaf(&self, e: E, l: &Leaf) -> Value {
        let (w, d) = (self.w, self.d);
        let x = deed(w, d, e, l);
        let s = if let (E::Person(p), Some(i)) = (e, x.as_ref().and_then(|x| x.at)) { w.person(p).secrets.get(i) } else { None };
        let say = |k: &str| press::say(w, d, self.lang, k, &l.args);
        let (text, more) = match l.key.as_str() {
            "secret" => (s.map(|s| self.t(&format!("secret.{}", s.key))).unwrap_or_default(), s.filter(|s| d.has_text(&format!("story.{}", s.key))).map(|s| self.t(&format!("story.{}", s.key)))),
            "tie" => (say("files.leaf.tie"), None),
            "plot" => (say("finding.people.conspirator"), None),
            "fortune" => (say(if l.args.contains_key("country") { "finding.people.fortune_abroad" } else { "finding.people.fortune" }), None),
            "rumor" => (say("finding.people.rumor"), None),
            "op" => (say("files.leaf.op"), None),
            _ => (say("files.leaf.leaker"), None),
        };
        let heavy = x.as_ref().map_or(0.0, |x| x.severity);
        let names: Vec<Value> = l.args.iter().filter(|(k, _)| *k != "who" && *k != "actor").filter_map(|(_, v)| v.as_str()?.parse::<E>().ok()).filter(|x| *x != e).map(|x| self.one(x)).collect();
        let known = x.as_ref().is_some_and(|x| x.public);
        json!({"key": l.key, "text": text, "more": more, "names": names, "date": l.date, "weight": r(heavy), "sure": r(l.sure), "how": self.how(l), "op": l.op.map(|o| o.0), "breach": r(l.breach), "public": known,
            "forged": l.how == "fabricate", "deed": x.as_ref().filter(|_| l.key == "tie" || l.key == "plot").map(|x| self.t(&format!("secret.{}", x.key))), "private": x.as_ref().is_some_and(|x| !ops::crime(&x.key)), "stands": stands(heavy, l.breach), "year": s.and_then(|s| s.args.get("year").cloned())})
    }
    fn file(&self, e: E, f: &Folder) -> Value {
        let (w, d) = (self.w, self.d);
        let proof = |l: &Leaf| deed(w, d, e, l).map_or(0.0, |x| x.proof);
        let mut leaves: Vec<&Leaf> = f.leaves.iter().collect();
        leaves.sort_by(|a, b| proof(b).total_cmp(&proof(a)).then(b.date.cmp(&a.date)));
        let mut knows: Vec<PersonId> = f.leaves.iter().filter_map(|l| w.ops.get(l.op?.0 as usize)).chain(f.given.iter().filter_map(|g| w.ops.get(g.op?.0 as usize))).flat_map(|o| o.insiders.iter().map(|x| x.person)).chain(f.leaves.iter().filter_map(|l| if let Some(E::Person(p)) = l.from { Some(p) } else { None })).collect();
        knows.sort_unstable();
        knows.dedup();
        json!({
            "id": e, "name": self.name(e), "person": if let E::Person(p) = e { self.who(p) } else { Value::Null }, "country": match e { E::Person(p) => w.person(p).country, E::Country(c) => c, _ => self.a }, "since": f.since, "moved": f.moved,
            "group": self.group(e), "gravest": r(leaves.iter().filter_map(|l| deed(w, d, e, l)).map(|x| x.severity).fold(0.0, f64::max)),
            "strength": r(together(leaves.iter().map(|l| proof(l)))), "breach": r(f.leaves.iter().map(|l| l.breach).fold(0.0, f64::max)),
            "leaves": leaves.iter().map(|l| self.leaf(e, l)).collect::<Vec<_>>(), "knows": knows.into_iter().map(|p| self.who(p)).collect::<Vec<_>>(),
            "given": f.given.iter().rev().map(|g| json!({"date": g.date, "way": g.way, "way_name": self.t(&format!("files.way.{}", g.way)), "to": g.to, "to_name": self.name(g.to), "weight": r(g.weight), "op": g.op.map(|o| o.0), "out": g.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.published.is_some())})).collect::<Vec<_>>(),
        })
    }
}
pub fn view(w: &World, d: &GameData, a: CountryId, lang: &str, only: Option<E>) -> Value {
    let q = Q { w, d, a, lang };
    let mut list: Vec<(E, Folder)> = match only { Some(e) => vec![(e, folder(w, d, a, e))], None => all(w, d, a) };
    list.retain(|x| !x.1.leaves.is_empty());
let gravest = |z: &(E, Folder)| deeds(w, d, z.0, &z.1).iter().map(|x| x.severity).fold(0.0, f64::max);
    let mut list: Vec<(f64, (E, Folder))> = list.into_iter().map(|z| (gravest(&z), z)).collect();
    list.sort_by(|x, y| y.0.total_cmp(&x.0).then(y.1.1.moved.cmp(&x.1.1.moved)).then(x.1.0.cmp(&y.1.0)));
    json!(list.iter().map(|(_, (e, f))| q.file(*e, f)).collect::<Vec<_>>())
}
