use crate::rules::{Rules, rules};
use super::{deals, lawless, leader, played, purse};
use crate::{attitude::*, make::*, ops::*, press};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Good { pub id: String, pub group: String, pub price: f64, pub upkeep: f64, pub show: f64, pub shield: f64, pub legacy: f64, pub court: f64, pub quiet: bool, pub abroad: bool, pub many: bool, pub target: String }
pub fn book(d: &GameData) -> &'static [Good] {
    d.table(|d| -> Vec<Good> { let v = d.extra("people/interest.json").expect("missing data/people/interest.json"); serde_json::from_value(v["goods"].clone()).expect("data/people/interest.json") })
}
pub fn find<'a>(d: &GameData, id: &str) -> Option<&'a Good> { book(d).iter().find(|g| g.id == id) }
pub fn upkeep(d: &GameData, id: &str) -> f64 { find(d, id).map_or(0.0, |g| g.upkeep) }
pub fn show(d: &GameData, id: &str) -> f64 { find(d, id).map_or(0.0, |g| g.show) }
pub fn shield(p: &Person) -> f64 { p.fortune.goods.iter().map(|g| match g.id.as_str() { "guard" => 0.1, "bunker" => 0.05, _ => 0.0 }).sum() }
pub fn price(w: &World, c: CountryId, g: &Good) -> f64 { deals::round2(g.price * income_unit(w, c)) }

pub fn austere(w: &World, c: CountryId, p: PersonId) -> Result<(), String> {
    let f = &w.person(p).fortune;
    let t = f.total().max(1e-9);
    if f.dirty() > 0.01 * t || f.hidden() > 0.02 * t + 0.5 * income_unit(w, c) { return Err("an ascetic's cell is only for a leader with nothing to hide".into()); }
    if f.goods.iter().any(|g| matches!(g.id.as_str(), "yacht" | "plane" | "residence" | "art" | "style_gilded" | "style_marble")) { return Err("an ascetic does not keep yachts, planes and palaces".into()); }
    if w.interest.land(c).is_none_or(|l| l.clean < 0.25) { return Err("the country has not yet seen you refuse anything; keep your hands clean longer".into()); }
    Ok(())
}
pub fn check(w: &World, d: &GameData, c: CountryId, id: &str, target: Option<E>) -> Result<(PersonId, &'static Good, f64), String> {
    let p = leader(w, c).ok_or("this state has no leader who could pay")?;
    let g = find(d, id).ok_or("unknown purchase")?;
    let f = &w.person(p).fortune;
    if !g.many && f.owns(id) { return Err("you already have this".into()); }
    if g.many && f.goods.iter().any(|x| x.id == id && x.target == target) { return Err("you already have this".into()); }
    match g.target.as_str() {
        "media" => { let Some(E::Media(x, i)) = target else { return Err("choose a newspaper, station or platform".into()) }; let m = w.country(x).media.get(i as usize).ok_or("choose a newspaper, station or platform")?; if x != c || m.owner == Some(E::Country(c)) { return Err("this outlet is not for sale".into()); } }
        "country" => { let Some(E::Country(x)) = target else { return Err("choose a country".into()) }; if x == c || !w.country(x).alive() { return Err("choose another country".into()); } }
        "person" => { let Some(E::Person(x)) = target else { return Err("choose a person".into()) }; let x = w.people.get(x.i()).ok_or("choose a person")?; if x.id == p || x.country != c || !x.active() { return Err("this person cannot be groomed as your heir".into()); } }
        "kin" => if w.person(p).family.iter().all(|r| !r.adult || !r.alive) { return Err("you have no grown-up relatives".into()); },
        _ => {}
    }
    if id == "style_cell" { austere(w, c, p)?; }
    let cost = price(w, c, g);
    if purse::can_pay(w, p) < cost { return Err("you do not have that much at hand".into()); }
    Ok((p, g, cost))
}

pub fn buy(w: &mut World, ctx: &Ctx, c: CountryId, id: &str, mut target: Option<E>) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let (p, g, cost) = check(w, ctx.data, c, id, target)?;
    let now = w.date;
    let me = E::Person(p);
    let paid = purse::spend(w, p, cost, g.quiet, 9);
    if g.abroad && target.is_none() { target = purse::haven(w, ctx.data, p).map(E::Country); }
    let cause = w.cause(Some(c), "cause.people.interest_buy", args! {"what" => format!("#interest.good.{id}")}, true);
    if g.group == "style" { w.person_mut(p).fortune.goods.retain(|x| !x.id.starts_with("style_")); w.interest.lands[c.i()].skin = id.trim_start_matches("style_").into(); }
    w.person_mut(p).fortune.goods.push(Owned { id: id.into(), since: now, paid: paid.sum, target, out: false });
    match id {
        "shells" => { for a in &mut w.person_mut(p).fortune.assets { if !a.declared { a.trace *= 0.6; } } }
        "foundation" => { for a in &mut w.person_mut(p).fortune.assets { if !a.declared { a.trace *= 0.88; } } }
        "newspaper" => front(w, c, p, target, rs),
        "post" => { let r = w.person(p).family.iter().position(|r| r.adult && r.alive); if let Some(r) = r.and_then(|i| w.person_mut(p).family.get_mut(i)) { r.closeness = clamp01(r.closeness + 0.12); } let x = w.person_mut(p); x.stress = (x.stress - 0.05).max(0.0); x.secrets.push(Secret { key: "nepotism".into(), args: args! {"year" => now.year()}, severity: 0.3, known_by: vec![], public: false, fake: false }); }
        "heir" => if let Some(E::Person(x)) = target { groom(w, c, x, 0.08); if w.country(c).politics.succession.blessed.is_none() { w.country_mut(c).politics.succession.blessed = Some(x); } },
        _ => {}
    }
    if g.legacy > 0.0 { *w.country_mut(c).politics.anchors.entry("legacy".into()).or_insert(0.0) += g.legacy; }
    if g.court > 0.0 { let v = w.country_mut(c).politics.anchors.entry("favor/2".into()).or_insert(0.0); *v = (*v + g.court).min(0.4); }
    let gap = { let f = &w.person(p).fortune; paid.sum > 0.4 * f.lawful as f64 || paid.dirty > 0.1 * paid.sum };
    if g.show > 0.02 && (gap || g.show > 0.45) && paid.sum > 0.0 { lavish(w, ctx, c, p, g, paid.sum); }
    if matches!(id, "monument" | "mausoleum" | "film" | "memoir" | "club" | "foundation") { public_event(w, &[c], "people.interest_built", 24.0, args! {"who" => me, "what" => format!("#interest.good.{id}")}, &[me], None); }
    if id == "style_tent" { let v = w.country_mut(c).politics.anchors.entry("favor/0".into()).or_insert(0.0); *v = (*v + 0.04).min(0.4); }
    if id == "style_cell" { for k in 0..10u8 { w.impact(E::Group(c, k), 0.04, 0.0, cause); } let v = w.country_mut(c).politics.anchors.entry("favor/2".into()).or_insert(0.0); *v -= 0.04; public_event(w, &[c], "people.interest_ascetic", 36.0, args! {"who" => me}, &[me], None); }
    Ok(Outcome { args: args! {"what" => format!("#interest.good.{id}")}, ..Outcome::ok("result.people.buy", cause) })
}
fn lavish(w: &mut World, ctx: &Ctx, c: CountryId, p: PersonId, g: &Good, paid: f64) {
    let u = income_unit(w, c);
    let grave = (0.14 + 0.3 * g.show + 0.07 * (1.0 + paid / u).log10()).clamp(0.15, 0.7);
    let maker = w.people.iter().filter(|q| q.country == c && q.active() && q.id != p && matches!(q.roles[0], Role::Ceo | Role::Banker)).min_by(|a, b| a.traits.loyalty.total_cmp(&b.traits.loyalty).then(a.id.cmp(&b.id))).map(|q| E::Person(q.id));
    let key = if g.quiet || g.group == "safety" { "secret_purchase" } else { "lavish_life" };
    let now = w.date;
    match w.person(p).secrets.iter().position(|s| s.key == key && !s.public) {
        Some(n) => { let s = &mut w.person_mut(p).secrets[n]; s.severity = (s.severity.max(grave) + 0.05).min(0.8); if let Some(e) = maker { if !s.known_by.contains(&e) { s.known_by.push(e); } } }
        None => w.person_mut(p).secrets.push(Secret { key: key.into(), args: args! {"year" => now.year()}, severity: grave, known_by: maker.into_iter().collect(), public: false, fake: false }),
    }
    let _ = ctx;
}
fn front(w: &mut World, c: CountryId, p: PersonId, target: Option<E>, rs: &'static Rules) {
    let Some(E::Media(x, i)) = target else { return };
    let me = E::Person(p);
    let who = w.people.iter().filter(|q| q.country == c && q.active() && q.id != p && matches!(q.roles[0], Role::Owner | Role::Ceo | Role::Banker)).max_by(|a, b| { let f = |q: &Person| q.opinion_of(me) + 0.5 * q.opinion_of(E::Country(c)) + 0.3 * q.traits.loyalty; f(a).total_cmp(&f(b)).then(b.id.cmp(&a.id)) }).map(|q| q.id);
    let Some(q) = who else { return };
    let now = w.date;
    let m = &mut w.country_mut(x).media[i as usize];
    m.owner = Some(E::Person(q));
    m.independence *= 0.55;
    deals::bind(w, me, E::Media(x, i), TieKind::Owns, 0.8, vec![c]);
    remember(w.person_mut(q), Memory::new(now, E::Country(c), 0.4, "memory.interest_front"), rs);
    refresh(w, q, rs);
    w.person_mut(p).fortune.fronts.push(E::Media(x, i));
    let grave = 0.42;
    w.person_mut(p).secrets.push(Secret { key: "bought_outlet".into(), args: args! {"year" => now.year(), "outlet" => E::Media(x, i)}, severity: grave, known_by: vec![E::Person(q)], public: false, fake: false });
}
fn groom(w: &mut World, _c: CountryId, x: PersonId, k: f64) {
    let q = w.person_mut(x);
    q.influence = clamp01(q.influence + k * (1.0 - q.influence));
    for s in [Skill::Speech, Skill::Organisation] { let v = q.skill(s); q.set_skill(s, v + 0.3 * k * (1.0 - v)); }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    let owners: Vec<PersonId> = w.people.iter().filter(|p| !p.fortune.goods.is_empty() && p.status != LifeStatus::Dead).map(|p| p.id).collect();
    for p in owners {
        let c = w.person(p).country;
        let boss = leader(w, c) == Some(p);
        let short = purse::can_pay(w, p) <= 0.0;
        let list = w.person(p).fortune.goods.clone();
        for g in &list {
            if short && upkeep(ctx.data, &g.id) > 0.2 { w.person_mut(p).fortune.goods.retain(|x| !(x.id == g.id && x.target == g.target)); continue; }
            match (g.id.as_str(), g.target) {
                ("club", _) if boss => { let cause = standing_cause(w, c, "club"); for k in [GroupKind::Workers, GroupKind::ServiceWorkers, GroupKind::Students] { w.impact(E::Group(c, k.i() as u8), 0.012, 0.0, cause); } }
                ("foundation", _) if boss => { let cause = standing_cause(w, c, "foundation"); for k in [GroupKind::Jobless, GroupKind::Retirees] { w.impact(E::Group(c, k.i() as u8), 0.015, 0.0, cause); } }
                ("lobbyists", Some(E::Country(x))) => { let s = w.diplomacy.score(c, x); if s < 60.0 { w.diplomacy.add_score(c, x, 0.7); } let v = w.diplomacy.trust_mut(x, c); *v = (*v + 0.002).min(1.0); }
                ("heir", Some(E::Person(x))) if w.person(x).active() && now.month() == 1 => groom(w, c, x, 0.05),
                ("newspaper", Some(E::Media(x, i))) => if let Some(m) = w.country_mut(x).media.get_mut(i as usize) { m.independence = m.independence.min(0.6); },
                _ => {}
            }
        }
        let known: Vec<bool> = ["lavish_life", "secret_purchase", "bought_outlet"].iter().map(|k| w.person(p).secrets.iter().any(|s| s.key == *k && s.public)).collect();
        if !known.contains(&true) { continue; }
        let mut fresh = vec![];
        for g in &mut w.person_mut(p).fortune.goods { if g.out { continue; } let Some(b) = find(ctx.data, &g.id) else { continue }; if (b.group == "show" || b.group == "style") && known[0] || (b.quiet || b.group == "safety") && b.id != "newspaper" && known[1] || b.id == "newspaper" && known[2] { g.out = true; fresh.push((g.id.clone(), b.show, g.target)); } }
        for (id, shown, target) in fresh {
            if boss && shown > 0.1 {
                let cause = w.cause(None, "cause.people.interest_luxury", args! {"who" => E::Person(p), "what" => format!("#interest.good.{id}")}, false);
                let want = 1.4 - w.country(c).society.mood.clamp(0.0, 1.0);
                for k in 0..10u8 { if ![GroupKind::Entrepreneurs.i(), GroupKind::Professionals.i()].contains(&(k as usize)) { w.impact(E::Group(c, k), -0.09 * shown * want, 0.0, cause); } }
            }
            if let (true, Some(E::Media(x, i))) = (id == "newspaper", target) { if let Some(m) = w.country_mut(x).media.get_mut(i as usize) { m.reach *= 0.8; } }
        }
    }
    if now.month() == 6 { shopping(w, ctx); }
}
fn standing_cause(w: &mut World, c: CountryId, id: &str) -> CauseId {
    let key = format!("interest/{id}");
    if let Some(x) = w.country(c).politics.anchors.get(&key) { return CauseId(*x as u32); }
    let cause = w.cause(Some(c), "cause.people.interest_buy", args! {"what" => format!("#interest.good.{id}")}, false);
    w.country_mut(c).politics.anchors.insert(key, cause.0 as f64);
    cause
}

fn shopping(w: &mut World, ctx: &Ctx) {
    for c in w.country_ids() {
        if played(w, c) { continue; }
        let Some(p) = leader(w, c) else { continue };
        let x = w.person(p);
        let t = x.traits;
        let rot = lawless(w, ctx.data, c);
        let danger = w.country(c).politics.coup_risk + x.fear + w.country(c).politics.plot.as_ref().map_or(0.0, |q| q.strength);
        let free = purse::can_pay(w, p);
        let old = x.age(w.date) as f64;
        let sick = !x.vitals.ills.is_empty();
        let want = |g: &Good| -> f64 {
            let base = match g.id.as_str() {
                "guard" => 0.25 + danger, "bunker" => 0.8 * danger - 0.1, "double" => 0.5 * danger - 0.2, "clinic" => if sick { 0.7 } else { 0.01 * (old - 55.0) }, "passport" | "refuge" => 0.6 * rot * (1.0 - t.integrity) + 0.3 * danger - 0.2, "lawyers" | "shells" => 0.7 * rot * (0.4 + t.cunning) - 0.4 * t.integrity,
                "club" => 0.35 * t.ambition + 0.2 * rot - 0.2, "foundation" => 0.4 * t.empathy + 0.2 * t.cunning - 0.15, "monument" | "mausoleum" => 0.6 * rot * t.ambition - 0.3 * t.integrity - 0.1 + 0.004 * (old - 60.0), "memoir" => 0.01 * (old - 60.0), "film" => 0.3 * t.ambition * rot,
                "residence" | "yacht" | "plane" | "art" | "style_gilded" | "style_marble" => 0.7 * t.greed * (0.3 + rot) - 0.5 * t.integrity, "style_cell" => 0.5 * t.integrity - 0.5 * t.greed, _ => -1.0,
            };
            base - 0.15
        };
        let pick = book(ctx.data).iter().filter(|g| (g.target.is_empty()) && !w.person(p).fortune.owns(&g.id) && (g.group != "style" || w.interest.lands[c.i()].skin.is_empty()) && price(w, c, g) < 0.22 * free + if g.price < 1.0 { 1.0 } else { 0.0 }).map(|g| (g.id.clone(), want(g))).filter(|x| x.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        if let Some((id, _)) = pick { let _ = buy(w, ctx, c, &id, None); }
    }
}
pub fn unveil(w: &mut World, ctx: &Ctx, p: PersonId, key: &str) { if let Some(n) = w.person(p).secrets.iter().position(|s| s.key == key && !s.public) { press::secret_out(w, ctx, p, n, None); } }
