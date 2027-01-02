use super::{give::{self, Plan, head, plan}, *};
use crate::{attitude::reasons_about, make::policy, ops::{KINDS, kind, seen_traits, target_country, traced}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

const ACTION: &str = "people.give_file";
pub fn cabinet(w: &World, c: CountryId) -> Vec<PersonId> {
    let q = &w.country(c).politics;
    let mut v: Vec<PersonId> = q.offices.iter().filter(|x| x.0 != Office::OppositionLeader).map(|x| x.1).chain([q.leader()]).filter(|p| w.people.get(p.i()).is_some_and(|x| x.active() && x.country == c)).collect();
    v.sort_unstable();
    v.dedup();
    v
}
fn held(w: &World, a: CountryId, p: PersonId) -> bool {
    let own = E::Country(a);
    w.person(p).secrets.iter().any(|s| !s.public && s.known_by.contains(&own)) || w.ties.of(E::Person(p)).any(|t| t.hidden && t.to != own && t.known_to.contains(&a))
}
pub fn usual(w: &World, a: CountryId) -> f64 {
    let own = E::Country(a);
    let (s, n) = w.people.iter().filter(|p| p.country == a).flat_map(|p| &p.secrets).filter(|s| s.known_by.contains(&own)).fold((0.0, 0.0), |(s, n), x| (s + x.severity, n + 1.0));
    if n > 0.0 { s / n } else { 0.0 }
}
pub fn unread(w: &World, a: CountryId, r: CountryId) -> Option<PersonId> {
    let tried = |p: PersonId| w.ops.iter().any(|o| o.actor == a && o.target == E::Person(p) && o.kind == "gather");
    cabinet(w, r).into_iter().filter(|p| !held(w, a, *p) && !tried(*p)).max_by(|x, y| w.person(*x).influence.total_cmp(&w.person(*y).influence).then(y.cmp(x)))
}
fn told(w: &World, a: CountryId, file: E, way: &str, to: E, leaves: usize) -> bool { w.country(a).services.files.get(&file).is_some_and(|f| f.given.iter().any(|g| g.way == way && (g.to == to || way == "leak") && g.leaves as usize >= leaves)) }
pub fn risk(w: &World, d: &GameData, a: CountryId, r: CountryId) -> f64 {
    let rs = book(d);
    kind("hand_over", rs).map_or(0.0, |k| (w.diplomacy.design(a, r)[1] * k.wrong + w.diplomacy.dread(a, r)) * traced(w, a, r, k, true, rs))
}

struct Desk<'a, 'b> { w: &'a World, ctx: &'a Ctx<'b>, a: CountryId, scruple: f64, free: f64, out: Vec<Candidate> }
impl Desk<'_, '_> {
    fn order(&self, file: E, way: &str, to: Option<E>) -> Option<(Value, Plan)> {
        let mut v = json!({"file": file, "way": way});
        if let Some(t) = to { v["to"] = json!(t); }
        let p = plan(self.w, self.ctx, &Command::new(self.a, Source::Algorithm, ACTION, v.clone())).ok()?;
        v["to"] = json!(p.to);
        if matches!(way, "court" | "committee") { give::system(self.ctx, "politics").ok()?; }
        (!told(self.w, self.a, file, way, p.to, p.deeds.len())).then_some((v, p))
    }
    fn put(&mut self, v: Value, p: &Plan, goals: &[(&str, f64)]) {
        let rs = book(self.ctx.data);
        let seen = p.deeds.iter().filter(|x| !matches!(p.way, "court") || !stands(x.severity, x.breach)).map(|x| x.breach).fold(0.0, f64::max);
        let outside = if give::quiet(p.way) { p.outside } else { seen };
        let wrong = kind("hand_over", rs).map_or(rs.ai.wrong_none, |k| if give::quiet(p.way) { oversight::weight(k, outside) } else { outside });
        let mut value: BTreeMap<String, f64> = BTreeMap::new();
        for (k, x) in goals { *value.entry(k.to_string()).or_default() += x; }
        *value.entry("survival".into()).or_default() -= outside * self.free * rs.ops.scandal_pressure;
        *value.entry("ideology".into()).or_default() -= wrong * self.scruple * rs.ai.scruple_cost;
        self.out.push(Candidate { action: ACTION.into(), params: v, value, key: "why.ai.people.hand_over".into(), args: args! {"who" => p.file, "to" => p.to} });
    }
    fn used(&self, l: PersonId, p: &Plan) -> bool {
        let (w, d) = (self.w, self.ctx.data);
        let Some(x) = p.person else { return false };
        let v = Viewer { country: Some(self.a), omniscient: false };
        let care = reasons_about(w, v, l, E::Person(x), book(d)).iter().filter(|r| r.known).map(|r| r.value).sum::<f64>().clamp(-1.0, 1.0);
        give::uses(w, d, &seen_traits(w, v, l, book(d)), care, l, x, p)
    }
    fn desk(&self, p: &Plan) -> f64 { give::desk(self.w, p.to).map_or(0.0, |(c, m, _)| self.w.country(c).media[m as usize].independence) }
    fn home(&mut self, x: PersonId, hurt: f64) {
        let (w, d, a) = (self.w, self.ctx.data, self.a);
        let rule = rules(d);
        let file = E::Person(x);
        if let Some((v, p)) = self.order(file, "leak", None) { let g = hurt * p.strongest().severity * self.desk(&p); self.put(v, &p, &[("survival", g)]); }
        for way in ["court", "committee"] {
            let Some((v, p)) = self.order(file, way, None) else { continue };
            let kept = if way == "court" { together(p.deeds.iter().filter(|y| stands(y.severity, y.breach)).map(|y| y.proof)) * crate::interest::strength(w, d, a) } else { p.proof() };
            self.put(v, &p, &[("survival", hurt * kept)]);
        }
        let q = &w.country(a).politics;
        for i in 0..q.parties.len() as u8 {
            let Some((v, p)) = self.order(file, "party", Some(E::Party(a, i))) else { continue };
            let Some(l) = head(w, a, i) else { continue };
            let share = f64::from(q.parties[i as usize].seats) / f64::from(q.seats_total.max(1));
            let press = if self.used(l, &p) { hurt * p.proof() * self.free } else { 0.0 };
            self.put(v, &p, &[("survival", press), ("stability", rule.thanks * p.proof() * share)]);
        }
    }
    fn rival(&mut self, r: CountryId, h: f64) {
        let (w, d, a) = (self.w, self.ctx.data, self.a);
        let ai = &book(d).ai;
        let (price, press) = (risk(w, d, a, r), policy(w, d, r, "press_freedom"));
        let list = cabinet(w, r);
        let held: Vec<PersonId> = list.iter().copied().filter(|p| held(w, a, *p)).collect();
        for x in held {
            let file = E::Person(x);
            let infl = w.person(x).influence;
            if let Some((v, p)) = self.order(file, "leak", None) { let g = h * p.strongest().severity * infl * self.desk(&p); self.put(v, &p, &[("power", ai.lie[1] * g), ("security", ai.lie[0] * g - price)]); }
            let q = &w.country(r).politics;
            for i in 0..q.parties.len() as u8 {
                let Some((v, p)) = self.order(file, "party", Some(E::Party(r, i))) else { continue };
                let Some(l) = head(w, r, i) else { continue };
                let share = f64::from(q.parties[i as usize].seats) / f64::from(q.seats_total.max(1));
                let g = h * p.proof() * infl * (if self.used(l, &p) { press } else { 0.0 } + if q.governing(i) { rules(d).thanks * share } else { 0.0 });
                self.put(v, &p, &[("power", ai.lie[1] * g), ("security", ai.lie[0] * g - price)]);
            }
        }
    }
    fn friend(&mut self, file: E, t: CountryId, of: CountryId) {
        let (w, d, a) = (self.w, self.ctx.data, self.a);
        if t == a || of == a || !w.country(t).alive() || w.diplomacy.design(a, t)[0] > w.diplomacy.design(a, t)[1] { return; }
        let Some((v, p)) = self.order(file, "state", Some(E::Country(t))) else { return };
        let worth = trade::worth(w, t, file, &p.deeds);
        if worth <= 0.0 { return; }
        let k = w.diplomacy.design(a, of);
        self.put(v, &p, &[("power", rules(d).goodwill * worth / 100.0 * w.diplomacy.design(a, t)[1]), ("security", book(d).ai.lie[0] * k[0] * worth - risk(w, d, a, of))]);
    }
}

pub fn candidates(w: &World, ctx: &Ctx, a: CountryId, scruple: f64, foes: &[(PersonId, f64)], pressure: f64, rivals: &[(CountryId, f64)]) -> Vec<Candidate> {
    let d = ctx.data;
    let ai = &book(d).ai;
    let mut k = Desk { w, ctx, a, scruple, free: policy(w, d, a, "press_freedom"), out: vec![] };
    for (x, h) in foes { k.home(*x, ai.disclose * h * pressure); }
    for (r, h) in rivals { k.rival(*r, *h); }
    let mut ops: BTreeMap<(CountryId, CountryId), f64> = BTreeMap::new();
    for o in w.ops.iter().filter(|o| o.actor != a && o.published.is_none() && o.detected_by.contains(&a) && w.date.months_since(o.started) < ai.fresh && KINDS.contains(&o.kind.as_str())) {
        let Some(t) = target_country(w, o.target).filter(|t| *t != a && *t != o.actor && !o.detected_by.contains(t)) else { continue };
        let g = ops.entry((o.actor, t)).or_default();
        *g = g.max(ops::gravity(o, book(d)));
    }
    for (by, t) in ops.into_keys() { k.friend(E::Country(by), t, by); }
    let moles: Vec<(PersonId, CountryId)> = w.ties.list.iter().filter(|t| t.hidden && t.kind == TieKind::Agent && t.known_to.contains(&a)).filter_map(|t| match (t.from, t.to) { (E::Person(p), E::Country(z)) if z != a && w.person(p).active() && !t.known_to.contains(&w.person(p).country) => Some((p, z)), _ => None }).collect();
    for (p, z) in moles { k.friend(E::Person(p), w.person(p).country, z); }
    k.out
}
