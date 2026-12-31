use crate::{actions::warn, government, power};
use ni_core::prelude::*;
use EntityRef as E;

#[derive(serde::Deserialize)]
struct Rules { speaker: Vec<String>, early_months: i32, limit_free: i32, limit_strong: i32 }
fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| serde_json::from_value(d.extra("politics/succession.json").expect("missing data/politics/succession.json")).expect("data/politics/succession.json"))
}
pub const IDS: [&str; 4] = ["anoint", "testament", "build_base", "back_rival"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("politics.")) }

pub fn calling(q: &Person) -> &'static str { match q.roles.first() { Some(Role::Officer) => "officer", Some(Role::Cleric) => "cleric", _ => "civilian" } }
pub fn chief(w: &World, c: CountryId) -> Option<PersonId> { w.chief(c) }
pub fn personal(p: &Politics) -> bool { p.ruler.is_some() && p.regime != Regime::ConstitutionalMonarchy }
pub fn gone(w: &World, c: CountryId, x: Option<PersonId>) -> bool { x.and_then(|x| w.people.get(x.i())).is_some_and(|x| x.country == c && matches!(x.status, LifeStatus::Dead | LifeStatus::Missing | LifeStatus::Exiled | LifeStatus::Retired)) }
fn quit(w: &World, c: CountryId, x: Option<PersonId>) -> bool { x.is_some_and(|x| w.country(c).politics.quit.contains(&x)) }
fn lost(w: &World, c: CountryId, x: Option<PersonId>) -> bool { gone(w, c, x) || quit(w, c, x) }
pub fn rule(d: &GameData, co: &Country) -> &'static str {
    match co.politics.regime {
        Regime::Presidential => if rules(d).speaker.contains(&co.iso3) { "speaker" } else { "vice" },
        Regime::Parliamentary | Regime::SemiPresidential | Regime::ConstitutionalMonarchy => "party",
        Regime::AbsoluteMonarchy => "line",
        Regime::OneParty => "politburo",
        Regime::Theocracy => "council",
        Regime::Junta => "junta",
        Regime::Autocracy => "clan",
    }
}
fn heir(p: &Politics) -> Option<PersonId> { p.ruler.as_ref().filter(|_| personal(p)).and_then(|r| r.heir.as_ref()).and_then(|h| h.person).or(p.succession.blessed) }
pub fn clarity(p: &Politics) -> f64 {
    let base = p.ruler.as_ref().map_or(0.0, |r| r.clarity);
    (base + 0.55 * p.succession.backing * (1.0 - base) + if p.succession.testament.is_some() { 0.12 } else { 0.0 }).clamp(0.0, 0.97)
}
fn top<'a>(w: &'a World, c: CountryId, not: &[PersonId], f: impl Fn(&Person) -> bool, k: impl Fn(&Person) -> f64) -> Option<&'a Person> {
    w.people.iter().filter(|x| x.country == c && x.active() && !not.contains(&x.id) && !quit(w, c, Some(x.id)) && f(x)).max_by(|a, b| k(a).total_cmp(&k(b)).then(b.id.cmp(&a.id)))
}
fn political(x: &Person) -> bool { x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Minister | Role::Senator | Role::Governor)) }
fn pull(x: &Person) -> f64 { x.influence + 0.4 * x.traits.ambition + 0.25 * x.skill(Skill::Organisation) }

pub fn deputy(w: &World, d: &GameData, c: CountryId) -> (Option<PersonId>, &'static str) {
    let p = &w.country(c).politics;
    let lead = government::lead(p);
    let not: Vec<PersonId> = chief(w, c).into_iter().chain(p.quit.iter().copied()).collect();
    let ok = |x: Option<PersonId>| government::valid(w, c, x).filter(|x| !not.contains(x) && w.person(*x).fit(w.date));
    let senior = || [Office::Interior, Office::Foreign, Office::Finance, Office::Defense, Office::Justice, Office::Economy].into_iter().filter_map(|o| ok(p.holder(o))).find(|x| lead.is_none() || w.person(*x).party == lead).or_else(|| Office::CABINET.into_iter().find_map(|o| ok(p.holder(o)))).or_else(|| top(w, c, &not, |x| political(x) && x.party == lead, pull).map(|x| x.id));
    match rule(d, w.country(c)) {
        "vice" => (ok(p.succession.blessed).or_else(senior), "vice_president"),
        "speaker" => (ok(p.holder(Office::Speaker)).or_else(senior), "speaker"),
        "party" => (ok(p.succession.blessed.filter(|x| w.people.get(x.i()).is_some_and(|q| q.office.is_some()))).or_else(senior), "deputy_premier"),
        "line" => (ok(heir(p)).filter(|x| w.person(*x).age(w.date) >= 18).or_else(|| top(w, c, &not, |x| x.roles.contains(&Role::Royal) && x.age(w.date) >= 21, pull).map(|x| x.id)).or_else(senior), "heir"),
        "politburo" => (ok(heir(p)).or_else(|| top(w, c, &not, |x| political(x) && x.party == lead, pull).map(|x| x.id)), "politburo"),
        "council" => (ok(heir(p)).or_else(|| top(w, c, &not, |x| x.roles.contains(&Role::Cleric), pull).map(|x| x.id)).or_else(senior), "council"),
        "junta" => (ok(p.holder(Office::ArmyChief)).or_else(|| top(w, c, &not, |x| x.roles.contains(&Role::Officer), pull).map(|x| x.id)), "junta"),
        _ => (ok(heir(p)).or_else(senior), "clan"),
    }
}

pub fn rivals(w: &World, d: &GameData, c: CountryId) -> Vec<Rival> {
    let co = w.country(c);
    let p = &co.politics;
    let not: Vec<PersonId> = chief(w, c).into_iter().filter(|x| !gone(w, c, Some(*x))).chain(p.quit.iter().copied()).collect();
    let mut out: Vec<Rival> = vec![];
    let mut add = |person: PersonId, base: &str, force: f64| if !not.contains(&person) && government::valid(w, c, Some(person)).is_some() {
        match out.iter_mut().find(|r| r.person == person) { Some(r) => r.force += 0.5 * force, None => out.push(Rival { person, base: base.into(), force, backed: 0.0 }) }
    };
    let own = |x: PersonId| { let q = &w.person(x); (q.influence, q.traits.ambition, q.traits.cunning) };
    if personal(p) {
        if let Some(h) = heir(p) { if h.i() < w.people.len() { let (i, _, cun) = own(h); add(h, "heir", 0.12 + 0.42 * clarity(p) + 0.25 * p.succession.backing + 0.2 * i + 0.08 * cun); } }
        if let Some(t) = p.succession.testament { if t.i() < w.people.len() { add(t, "testament", 0.3 + 0.15 * p.legitimacy + 0.15 * own(t).0); } }
        let force = |i: usize, x: PersonId| { let (inf, amb, cun) = own(x); p.pillar_power[i] * (0.1 + 0.3 * inf + 0.3 * amb + 0.12 * cun) * (1.3 - 0.6 * p.pillars[i]) };
        if let Some(x) = government::valid(w, c, p.holder(Office::ArmyChief)) { add(x, "army", force(0, x)); }
        if let Some(x) = government::valid(w, c, p.holder(Office::IntelligenceChief)) { add(x, "services", force(1, x)); }
        let lead = government::lead(p);
        let fourth = if p.fourth == "clergy" { top(w, c, &not, |x| x.roles.contains(&Role::Cleric), pull) } else { top(w, c, &not, |x| political(x) && x.party == lead, pull) };
        if let Some(x) = fourth { add(x.id, if p.fourth == "clergy" { "clergy" } else { "apparatus" }, force(3, x.id) * if p.regime == Regime::OneParty || p.regime == Regime::Theocracy { 1.5 } else { 1.0 }); }
        if p.regime == Regime::AbsoluteMonarchy { if let Some(x) = top(w, c, &not, |x| x.roles.contains(&Role::Royal) && Some(x.id) != heir(p) && x.age(w.date) > 24, pull) { add(x.id, "family", 0.1 + 0.25 * x.influence + 0.2 * x.traits.ambition); } }
    } else {
        let Some(l) = government::lead(p) else { return out };
        let q = &p.parties[l as usize];
        let mut v: Vec<&Person> = w.people.iter().filter(|x| x.country == c && x.active() && x.party == Some(l) && political(x) && !not.contains(&x.id)).collect();
        v.sort_by(|a, b| pull(b).total_cmp(&pull(a)).then(a.id.cmp(&b.id)));
        for x in v.into_iter().take(4) {
            let near = 1.0 - (view_distance(&x.views, &q.views) * 2.0).min(1.0);
            add(x.id, if x.office.is_some() { "cabinet" } else if near > 0.75 { "centre" } else { "rebels" }, 0.45 * x.influence + 0.2 * x.traits.ambition + 0.15 * x.traits.cunning + 0.15 * near + if x.office.is_some() { 0.08 } else { 0.0 });
        }
        if let Some(b) = p.succession.blessed { if b.i() < w.people.len() { let force = 0.18 + 0.3 * p.succession.backing + 0.1 * p.approval; add(b, "blessed", force); } }
    }
    let _ = d;
    out.sort_by(|a, b| b.force.total_cmp(&a.force).then(a.person.cmp(&b.person)));
    out.truncate(4);
    out
}

fn interim(w: &mut World, c: CountryId, who: Option<PersonId>) {
    let who = who.or_else(|| government::stand_in(w, c, &w.country(c).politics.government.coalition));
    let info = who.map(|x| { let q = w.person(x); (q.name(), q.female, q.born) });
    let p = &mut w.country_mut(c).politics;
    p.offices.retain(|o| !p.quit.contains(&o.1));
    p.government.leader = who.unwrap_or_default();
    p.government.leader_name = info.as_ref().map_or(String::new(), |x| x.0.clone());
    let head = personal(p);
    if let (true, Some(r)) = (head, &mut p.ruler) { r.person = who; if let Some((n, f, b)) = &info { r.name = n.clone(); r.female = *f; r.born = *b; } }
    if p.regime == Regime::Presidential || head { if let Some(x) = &mut p.presidency { x.person = who; x.name = info.as_ref().map_or(String::new(), |x| x.0.clone()); x.female = info.is_some_and(|x| x.1); } }
}
fn person_or(w: &World, x: Option<PersonId>) -> Value { match x.filter(|x| x.i() < w.people.len()) { Some(x) => json!(E::Person(x)), None => json!("#politics.unnamed") } }

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let boss = chief(w, c);
    if let Some(r) = w.country(c).politics.succession.regency.clone() { if r.until <= date { end_regency(w, c); } }
    { let s = &mut w.country_mut(c).politics.succession; s.backing = (s.backing * 0.992).max(0.0); }
    let lost_heir = { let s = &w.country(c).politics.succession; (gone(w, c, s.blessed), gone(w, c, s.testament)) };
    { let s = &mut w.country_mut(c).politics.succession; if lost_heir.0 { s.blessed = None; s.backing *= 0.3; } if lost_heir.1 { s.testament = None; } }
    let line = w.country(c).politics.ruler.as_ref().and_then(|r| r.heir.as_ref()).and_then(|h| h.person);
    if gone(w, c, line) { let p = &mut w.country_mut(c).politics; if let Some(r) = &mut p.ruler { r.heir = None; r.clarity *= 0.45; } p.succession.backing *= 0.3; }
    if w.country(c).politics.succession.contest.is_some() { contest(w, ctx, c); return; }
    if ghost(w, ctx, c) { return; }
    if vacant(w, c, boss) { let left = quit(w, c, boss); pass(w, ctx, c, boss, left); return; }
    state_head(w, ctx, c);
    away(w, ctx, c, boss);
}
fn vacant(w: &World, c: CountryId, boss: Option<PersonId>) -> bool {
    let p = &w.country(c).politics;
    lost(w, c, boss) || lost(w, c, Some(p.government.leader)) && p.forming.is_none() && boss.is_none_or(|b| b == p.government.leader)
}
pub fn vacancies(w: &mut World, ctx: &Ctx) {
    for c in w.country_ids() {
        let boss = chief(w, c);
        if vacant(w, c, boss) {
            if w.country(c).politics.succession.contest.is_some() { let next = deputy(w, ctx.data, c).0; interim(w, c, next); } else { let left = quit(w, c, boss); pass(w, ctx, c, boss, left); }
        } else if !head_lost(w, c) { continue; } else { state_head(w, ctx, c); }
        if government::needs_staff(w, c) { government::staff(w, c); }
    }
}
fn throne(w: &World, c: CountryId) -> Option<Ruler> {
    let p = &w.country(c).politics;
    p.ruler.clone().or_else(|| p.holder(Office::HeadOfState).and_then(|x| w.people.get(x.i())).map(|x| Ruler { person: Some(x.id), name: x.name(), female: x.female, born: x.born, ..Default::default() }))
}
fn head_lost(w: &World, c: CountryId) -> bool {
    let p = &w.country(c).politics;
    if p.regime == Regime::ConstitutionalMonarchy { lost(w, c, throne(w, c).and_then(|r| r.person)) } else { lost(w, c, p.presidency.as_ref().and_then(|x| x.person)) }
}
fn ghost(w: &mut World, ctx: &Ctx, c: CountryId) -> bool {
    let date = w.date;
    let p = &w.country(c).politics;
    let Some(r) = p.ruler.clone() else { return false };
    if r.person.is_some_and(|x| w.people.get(x.i()).is_some_and(|x| x.country == c)) { return false; }
    let age = (date.year() - r.born) as f64;
    if !ctx.rng("politics.mortality", c.0 as u64).chance(0.0018 * (0.085 * (age - 40.0)).exp() / 12.0) { return false; }
    pass(w, ctx, c, None, false);
    true
}
fn state_head(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let p = &w.country(c).politics;
    if p.regime == Regime::ConstitutionalMonarchy {
        let Some(r) = throne(w, c).filter(|r| lost(w, c, r.person)) else { return };
        let left = quit(w, c, r.person);
        let next = r.heir.clone().filter(|h| !gone(w, c, h.person)).or_else(|| top(w, c, &[], |x| x.roles.contains(&Role::Royal), pull).map(|x| Heir { person: Some(x.id), name: x.name(), female: x.female, born: x.born }));
        let k = government::weight(w.country(c));
        w.emit(Event::new(if left { "politics.monarch_abdicated" } else { "politics.monarch_died" }, 58.0 * k).country(c).args(args! {"country" => E::Country(c), "leader" => r.name.clone(), "next" => person_or(w, next.as_ref().and_then(|h| h.person))}));
        let seat = &mut w.country_mut(c).politics.ruler;
        if seat.is_none() && next.is_some() { *seat = Some(r.clone()); }
        if let Some(x) = seat { let h = next.unwrap_or(Heir { born: date.year() - 45, ..Default::default() }); (x.person, x.name, x.female, x.born, x.heir) = (h.person, h.name, h.female, h.born, None); }
        settled(w, c, r.person);
        return;
    }
    if p.regime == Regime::Presidential { return; }
    if personal(p) {
        let (seat, r) = (p.presidency.as_ref().and_then(|x| x.person), p.ruler.clone().unwrap_or_default());
        if seat != r.person && quit(w, c, seat) {
            if let Some(x) = &mut w.country_mut(c).politics.presidency { (x.person, x.name, x.female) = (r.person, r.name, r.female); }
            settled(w, c, seat);
        }
        return;
    }
    if p.presidency.is_none() { let who = p.holder(Office::HeadOfState); settled(w, c, who); return; }
    let Some(pr) = p.presidency.clone().filter(|x| lost(w, c, x.person)) else { return };
    let stand = government::valid(w, c, p.holder(Office::Speaker));
    let early = date.plus(rules(ctx.data).early_months);
    let (name, female) = stand.map_or((String::new(), false), |x| (w.person(x).name(), w.person(x).female));
    let k = government::weight(w.country(c));
    w.emit(Event::new("politics.president_lost", 62.0 * k).country(c).args(args! {"country" => E::Country(c), "leader" => pr.name.clone(), "who" => person_or(w, stand), "months" => rules(ctx.data).early_months}));
    if let Some(x) = &mut w.country_mut(c).politics.presidency { x.person = stand; x.name = name; x.female = female; x.next = x.next.min(early); }
    settled(w, c, pr.person);
}
fn settled(w: &mut World, c: CountryId, x: Option<PersonId>) {
    let p = &mut w.country_mut(c).politics;
    let Some(x) = x.filter(|x| p.quit.contains(x)) else { return };
    p.quit.retain(|y| *y != x);
    p.left.push(x);
    p.offices.retain(|o| o.1 != x);
}
fn away(w: &mut World, ctx: &Ctx, c: CountryId, boss: Option<PersonId>) {
    let date = w.date;
    let k = government::weight(w.country(c));
    let Some(b) = boss else { return };
    if w.person(b).fit(date) {
        if w.country_mut(c).politics.succession.acting.take().is_some_and(|a| a.told) { w.emit(Event::new("politics.acting_over", 30.0 * k).country(c).entity(E::Person(b)).args(args! {"country" => E::Country(c), "who" => E::Person(b)})); }
        return;
    }
    let v = w.person(b).vitals.clone();
    let since = v.since.unwrap_or(date);
    let free = w.country(c).politics.regime.democratic();
    if w.country(c).politics.succession.acting.is_none() {
        let (who, title) = deputy(w, ctx.data, c);
        let name = who.map_or(String::new(), |x| w.person(x).name());
        let e = Event::new(if v.hush { "politics.acting_secret" } else { "politics.acting" }, if v.hush { 44.0 } else { 48.0 } * k).country(c).entity(E::Person(b)).args(args! {"country" => E::Country(c), "leader" => E::Person(b), "who" => person_or(w, who), "title" => format!("#acting.{title}")});
        w.emit(if v.hush { e.secret(vec![c]) } else { e });
        w.country_mut(c).politics.succession.acting = Some(Acting { who, name, title: title.into(), since: date, until: v.away, told: !v.hush });
    } else {
        let bad = w.country(c).politics.succession.acting.as_ref().is_some_and(|a| gone(w, c, a.who));
        let next = if bad { Some(deputy(w, ctx.data, c)) } else { None };
        let a = w.country_mut(c).politics.succession.acting.as_mut().expect("checked above");
        a.until = v.away;
        a.told |= !v.hush;
        if let Some((who, _)) = next { a.who = who; }
    }
    let months = date.months_since(since);
    let limit = if free { rules(ctx.data).limit_free } else { rules(ctx.data).limit_strong };
    if !free && !v.leave {
        let p = &mut w.country_mut(c).politics;
        let gap = 0.035 * (1.0 - clarity(p));
        p.succession.strain = (p.succession.strain + gap).min(0.5);
        if let Some(q) = &mut p.plot { q.strength += gap; }
    }
    if months >= limit && !v.leave {
        w.emit(Event::new("politics.unfit", 66.0 * k).country(c).entity(E::Person(b)).args(args! {"country" => E::Country(c), "who" => E::Person(b), "months" => months}));
        let x = w.person_mut(b);
        x.status = LifeStatus::Retired;
        x.office = None;
        pass(w, ctx, c, boss, true);
    }
}

pub fn pass(w: &mut World, ctx: &Ctx, c: CountryId, boss: Option<PersonId>, unfit: bool) {
    let date = w.date;
    let co = w.country(c);
    let p = &co.politics;
    let k = government::weight(co);
    let kind = rule(ctx.data, co);
    let old = match (&p.ruler, personal(p)) { (Some(r), true) => r.name.clone(), _ => p.government.leader_name.clone() };
    let shown = if old.is_empty() { "#politics.unnamed".to_string() } else { old.clone() };
    let cause = w.cause(None, "cause.succession", args! {"country" => E::Country(c)}, false);
    let (stand, title) = deputy(w, ctx.data, c);
    let p = &w.country(c).politics;
    if personal(p) {
        if !unfit { w.emit(Event::new("politics.ruler_died", 76.0 * k).country(c).cause(cause).args(args! {"country" => E::Country(c), "leader" => shown})); }
        let p = &w.country(c).politics;
        let weakest = (0..4).map(|i| p.pillars[i] + (1.0 - p.pillar_power[i]) * 0.5).fold(1.0, f64::min);
        let bet = (1.0 - clarity(p)) * (0.25 + 0.75 * (1.0 - weakest)) + 0.4 * p.succession.strain;
        let list = rivals(w, ctx.data, c);
        let first = p.ruler.as_ref().and_then(|r| r.heir.clone()).filter(|h| !gone(w, c, h.person)).or_else(|| p.succession.blessed.or(p.succession.testament).and_then(|x| w.people.get(x.i())).map(|x| Heir { person: Some(x.id), name: x.name(), female: x.female, born: x.born }));
        let known = first.is_some();
        let pick = first.or_else(|| list.first().map(|r| { let x = w.person(r.person); Heir { person: Some(x.id), name: x.name(), female: x.female, born: x.born } }));
        let named = pick.clone().unwrap_or(Heir { person: None, name: String::new(), female: false, born: date.year() - 50 });
        let hot = bet > 0.32 || !known && list.len() > 1 && bet > 0.22;
        w.country_mut(c).politics.succession.acting = None;
        let pol = &mut w.country_mut(c).politics;
        pol.legitimacy = (pol.legitimacy - 0.12 * bet).max(0.0);
        if hot {
            let pillar = u8::from(pol.pillars[1] < pol.pillars[0]);
            for x in &mut pol.pillars { *x = (*x - 0.35 * bet).max(0.0); }
            pol.plot = Some(Plot { since: date, strength: 0.3 + bet * 0.5, exposure: 0.0, pillar, members: vec![], foreign: None });
            w.emit(Event::new("politics.succession_contested", 74.0 * k).country(c).cause(cause).args(args! {"country" => E::Country(c), "leader" => if named.name.is_empty() { "#politics.unnamed".to_string() } else { named.name.clone() }}));
            if list.len() > 1 {
                let months = 2 + (2.0 * bet).round() as i32;
                w.country_mut(c).politics.succession.contest = Some(Contest { kind: "clan".into(), since: date, until: date.plus(months), rivals: list, old });
                interim(w, c, named.person.or(stand));
                return;
            }
        }
        crown(w, ctx, c, named, cause);
        return;
    }
    if !unfit { w.emit(Event::new("politics.leader_died", 70.0 * k).country(c).cause(cause).entity(boss.map_or(E::Country(c), E::Person)).args(args! {"country" => E::Country(c), "leader" => shown, "who" => person_or(w, stand), "title" => format!("#acting.{title}")})); }
    w.country_mut(c).politics.succession.acting = None;
    match kind {
        "vice" | "speaker" => {
            let early = date.plus(rules(ctx.data).early_months);
            if let Some(x) = &mut w.country_mut(c).politics.presidency { if kind == "speaker" { x.next = x.next.min(early); } }
            interim(w, c, stand);
            let party = stand.and_then(|x| w.person(x).party);
            let p = &mut w.country_mut(c).politics;
            if let (Some(x), true) = (&mut p.presidency, party.is_some()) { x.party = party; }
            let co = p.government.coalition.clone();
            let name = stand.map_or(String::new(), |x| w.person(x).name());
            government::change(w, ctx, c, co, Some((stand, name)), "succession", Some(cause));
        }
        _ => {
            let list = rivals(w, ctx.data, c);
            if list.len() < 2 || !w.country(c).full() || w.country(c).politics.forming.is_some() { let pick = list.first().map(|r| r.person); government::install(w, ctx, c, pick, "leader_lost"); return; }
            w.emit(Event::new("politics.party_race", 50.0 * k).country(c).cause(cause).args(args! {"country" => E::Country(c), "party" => government::lead(&w.country(c).politics).map_or(json!("#why.no_party"), |i| json!(E::Party(c, i))), "a" => E::Person(list[0].person), "b" => E::Person(list[1].person)}));
            w.country_mut(c).politics.succession.contest = Some(Contest { kind: "party".into(), since: date, until: date.plus(2), rivals: list, old });
            interim(w, c, stand);
        }
    }
}
fn crown(w: &mut World, ctx: &Ctx, c: CountryId, next: Heir, cause: CauseId) {
    let date = w.date;
    let young = next.person.is_some() && date.year() - next.born < 18;
    let council: Vec<PersonId> = if young { let p = &w.country(c).politics; [p.holder(Office::HeadOfGovernment), p.holder(Office::ArmyChief), p.holder(Office::Foreign)].into_iter().filter_map(|x| government::valid(w, c, x)).filter(|x| Some(*x) != next.person).collect() } else { vec![] };
    let k = government::weight(w.country(c));
    let p = &mut w.country_mut(c).politics;
    let still = p.succession.testament.is_some() && p.succession.testament == next.person;
    p.succession = Succession { strain: 0.0, ..Default::default() };
    if still { p.legitimacy = (p.legitimacy + 0.03).min(1.0); }
    if let Some(x) = &mut p.ruler { x.person = next.person; x.name = next.name.clone(); x.female = next.female; x.born = next.born; x.heir = None; x.clarity = (x.clarity * 0.8).clamp(0.12, 0.7); }
    if let Some(x) = &mut p.presidency { x.person = next.person; x.name = next.name.clone(); x.female = next.female; }
    if young { p.succession.regency = Some(Regency { council: council.clone(), until: date.plus((18 - (date.year() - next.born)) * 12) }); }
    let coalition = p.government.coalition.clone();
    if young { w.emit(Event::new("politics.regency", 64.0 * k).country(c).cause(cause).args(args! {"country" => E::Country(c), "leader" => next.name.clone(), "who" => person_or(w, council.first().copied())})); }
    government::change(w, ctx, c, coalition, Some((next.person, next.name)), "succession", Some(cause));
}
fn end_regency(w: &mut World, c: CountryId) {
    let k = government::weight(w.country(c));
    w.country_mut(c).politics.succession.regency = None;
    let who = chief(w, c);
    w.emit(Event::new("politics.regency_over", 46.0 * k).country(c).args(args! {"country" => E::Country(c), "who" => person_or(w, who)}));
}
fn contest(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let Some(mut t) = w.country(c).politics.succession.contest.clone() else { return };
    t.rivals.retain(|r| government::valid(w, c, Some(r.person)).is_some());
    let fresh = rivals(w, ctx.data, c);
    for r in &mut t.rivals { if let Some(f) = fresh.iter().find(|f| f.person == r.person) { r.force += 0.35 * (f.force - r.force); } r.force += 0.12 * r.backed; r.backed *= 0.6; }
    if t.until > date && t.rivals.len() > 1 { w.country_mut(c).politics.succession.contest = Some(t); return; }
    let mut rng = ctx.rng("politics.contest", c.0 as u64);
    for r in &mut t.rivals { r.force += r.backed * 0.2 + rng.range(-0.04, 0.04); }
    t.rivals.sort_by(|a, b| b.force.total_cmp(&a.force).then(a.person.cmp(&b.person)));
    let k = government::weight(w.country(c));
    let cause = w.cause(None, "cause.succession", args! {"country" => E::Country(c)}, false);
    w.country_mut(c).politics.succession.contest = None;
    let Some(best) = t.rivals.first().cloned() else { if t.kind == "party" { government::install(w, ctx, c, None, "leader_lost"); } else { crown(w, ctx, c, Heir { born: date.year() - 50, ..Default::default() }, cause); } return };
    let lead = best.force - t.rivals.get(1).map_or(0.0, |r| r.force);
    let x = w.person(best.person);
    let next = Heir { person: Some(x.id), name: x.name(), female: x.female, born: x.born };
    w.emit(Event::new(if t.kind == "party" { "politics.party_race_over" } else { "politics.clans_settled" }, if t.kind == "party" { 52.0 } else { 70.0 } * k).country(c).cause(cause).entity(E::Person(best.person)).args(args! {"country" => E::Country(c), "who" => E::Person(best.person), "base" => format!("#rival.{}", best.base), "other" => person_or(w, t.rivals.get(1).map(|r| r.person))}));
    for r in t.rivals.iter().skip(1) {
        let bitter = -0.25 - 0.4 * w.person(r.person).traits.ambition;
        let m = Memory { cause: Some(cause), args: args! {"who" => E::Person(best.person)}, ..Memory::new(date, E::Person(best.person), bitter, "memory.lost_succession") };
        w.person_mut(r.person).memories.push(m);
    }
    if t.kind == "party" {
        government::install(w, ctx, c, Some(best.person), "succession");
        if let (Some(l), true) = (government::lead(&w.country(c).politics), lead < 0.06) { let q = &mut w.country_mut(c).politics.parties[l as usize]; q.cohesion = (q.cohesion - 0.12).max(0.0); q.rift = (q.rift + 0.2).min(1.0); }
        w.country_mut(c).politics.succession = Succession::default();
        return;
    }
    let steady = matches!(best.base.as_str(), "heir" | "testament" | "blessed" | "family");
    if steady { crown(w, ctx, c, next, cause); } else {
        w.country_mut(c).politics.succession = Succession::default();
        power::seize(w, ctx, c, Some(best.person), "succession", match best.base.as_str() { "army" => 0, "services" => 1, _ => 3 }, cause);
    }
    if lead < 0.12 {
        let second = t.rivals.get(1).cloned();
        let p = &mut w.country_mut(c).politics;
        let pillar = match second.as_ref().map(|r| r.base.as_str()) { Some("army") => 0, Some("services") => 1, _ => u8::from(p.pillars[1] < p.pillars[0]) };
        p.pillars[pillar as usize] = (p.pillars[pillar as usize] - 0.2).max(0.0);
        p.plot = Some(Plot { since: date, strength: 0.45, exposure: 0.0, pillar, members: second.into_iter().map(|r| r.person).collect(), foreign: None });
        p.revolt = (p.revolt + 0.08).min(0.95);
    }
}

pub fn defs() -> Vec<ActionDef> {
    let person = || param("person", ParamKind::Entity { kinds: vec!["person".into()] });
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    vec![
        action("politics.anoint", "succession", false, vec![person()]),
        action("politics.testament", "succession", true, vec![person()]),
        action("politics.build_base", "succession", false, vec![param("budget", num(0.0, 0.002, "gdp"))]),
        action("politics.back_rival", "succession", false, vec![person(), optional("budget", num(0.0, 0.001, "gdp"))]),
    ]
}
fn jealous(w: &World, c: CountryId, x: PersonId) -> Vec<(PersonId, f64)> {
    let boss = chief(w, c);
    let p = &w.country(c).politics;
    let mut v: Vec<(PersonId, f64)> = p.offices.iter().map(|o| o.1).filter(|y| *y != x && Some(*y) != boss && government::valid(w, c, Some(*y)).is_some()).map(|y| (y, w.person(y).traits.ambition * w.person(y).influence)).filter(|y| y.1 > 0.3).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.dedup_by_key(|y| y.0);
    v.truncate(4);
    v
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let p = &w.country(c).politics;
    let mut out = Preview::default();
    let kind = cmd.action.trim_start_matches("politics.");
    if kind == "build_base" {
        let h = heir(p).ok_or("name a successor first")?;
        let b = cmd.num("budget")?.clamp(0.0, 0.002);
        out.cost = Cost { capital: 5.0, money: b * w.country(c).econ.m.gdp, covert: 0.0 };
        out.required = vec![h];
        out.effects.insert("succession_backing".into(), backing(w, c, h, b));
        if p.succession.backing > 0.7 { warn(&mut out, "heir_too_strong"); }
        return Ok(out);
    }
    let x = cmd.person(w, "person")?;
    let q = w.person(x);
    if q.country != c || !q.active() { return Err("this person cannot take power in this country".into()); }
    if kind == "back_rival" {
        let t = p.succession.contest.as_ref().ok_or("there is no succession struggle under way")?;
        let r = t.rivals.iter().find(|r| r.person == x).ok_or("this person is not contending for power")?;
        let b = cmd.opt_num("budget", 0.0).clamp(0.0, 0.001);
        out.cost = Cost { capital: 6.0, money: b * w.country(c).econ.m.gdp, covert: 0.0 };
        out.effects.insert("rival_force".into(), 0.12 + push(b));
        out.effects.insert("rival_force_now".into(), r.force);
        warn(&mut out, "rivals_remember");
        return Ok(out);
    }
    if chief(w, c) == Some(x) { return Err("this person is already in power".into()); }
    if q.age(w.date) < 18 && p.regime != Regime::AbsoluteMonarchy { return Err("this person is too young".into()); }
    if p.regime.democratic() && q.party != government::lead(p) { return Err("the successor should belong to the ruling party".into()); }
    if kind == "testament" {
        if p.regime.democratic() { return Err("in a democracy a leader's testament does not decide the successor".into()); }
        if p.succession.testament == Some(x) { return Err("this testament is already in the safe".into()); }
        out.cost = Cost { capital: 2.0, money: 0.0, covert: 1.0 };
        if heir(p).is_some_and(|h| h != x) { warn(&mut out, "two_heirs"); }
    } else {
        if heir(p) == Some(x) { return Err("this person has already been named".into()); }
        out.cost.capital = if p.regime.democratic() { 6.0 } else { 9.0 };
        for (y, z) in jealous(w, c, x) { out.losers.push((E::Person(y), -0.35 * z, "why.politics.passed_over".into())); }
        if heir(p).is_some() { warn(&mut out, "old_heir"); }
        if !p.regime.democratic() && q.traits.ambition > 0.7 && q.traits.loyalty < 0.45 { warn(&mut out, "impatient_heir"); }
    }
    out.required = vec![x];
    let _ = ctx;
    Ok(out)
}
fn push(b: f64) -> f64 { 0.2 * (1.0 - (-b / 0.0004).exp()) }
fn backing(w: &World, c: CountryId, h: PersonId, b: f64) -> f64 {
    let p = &w.country(c).politics;
    let q = w.person(h);
    ((0.08 + 0.12 * (1.0 - (-b / 0.0006).exp())) * (0.5 + 0.5 * q.influence + 0.3 * q.skill(Skill::Organisation)) * (1.0 - p.succession.backing)).max(0.0)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let date = w.date;
    let check = preview(w, ctx, cmd)?;
    let k = government::weight(w.country(c));
    let kind = cmd.action.trim_start_matches("politics.").to_string();
    let who = if kind == "build_base" { heir(&w.country(c).politics).expect("checked above") } else { cmd.person(w, "person")? };
    let me = E::Person(who);
    let cause = w.cause(Some(c), &format!("cause.politics.{kind}"), args! {"who" => me}, kind == "testament");
    let remember = |w: &mut World, x: PersonId, v: f64, key: &str| { let m = Memory { cause: Some(cause), args: args! {"who" => me}, ..Memory::new(date, E::Country(c), v, key) }; w.person_mut(x).memories.push(m); };
    if check.cost.money > 0.0 { let co = w.country_mut(c); let gov = co.econ.gov; if let Some(to) = co.regions.iter().find(|r| r.id == co.capital).and_then(|r| r.econ.small_acc) { co.econ.ledger.pay(gov, to, check.cost.money, Flow::Other); } }
    match kind.as_str() {
        "build_base" => {
            let g = check.effects.get("succession_backing").copied().unwrap_or(0.0);
            let s = &mut w.country_mut(c).politics.succession;
            s.backing = (s.backing + g).min(1.0);
            let x = w.person_mut(who);
            x.influence = (x.influence + 0.04).min(1.0);
            remember(w, who, 0.12, "memory.groomed");
        }
        "back_rival" => {
            let g = check.effects.get("rival_force").copied().unwrap_or(0.0);
            let others: Vec<PersonId> = { let t = w.country_mut(c).politics.succession.contest.as_mut().expect("checked above"); for r in &mut t.rivals { if r.person == who { r.backed += g / 0.2 * 0.5; r.force += 0.5 * g; } } t.rivals.iter().map(|r| r.person).filter(|x| *x != who).collect() };
            remember(w, who, 0.4, "memory.backed_race");
            for x in others { remember(w, x, -0.3, "memory.backed_other"); }
        }
        "testament" => {
            w.country_mut(c).politics.succession.testament = Some(who);
            remember(w, who, 0.2, "memory.in_testament");
        }
        _ => {
            for (y, z) in jealous(w, c, who) { remember(w, y, -0.35 * z, "memory.passed_over"); }
            let old = heir(&w.country(c).politics);
            if let Some(o) = old.filter(|o| *o != who && o.i() < w.people.len()) { remember(w, o, -0.8, "memory.disinherited"); }
            let q = w.person(who);
            let h = Heir { person: Some(who), name: q.name(), female: q.female, born: q.born };
            let p = &mut w.country_mut(c).politics;
            p.succession.blessed = Some(who);
            p.succession.since = Some(date);
            p.succession.backing = if old.is_some() { p.succession.backing * 0.4 } else { p.succession.backing.max(0.08) };
            if personal(p) { if let Some(r) = &mut p.ruler { r.heir = Some(h); r.clarity = if old.is_some() { (r.clarity * 0.8).max(0.3) } else { (r.clarity + 0.2).min(0.8) }; } }
            let x = w.person_mut(who);
            x.influence = (x.influence + 0.08).min(1.0);
            remember(w, who, 0.6, "memory.anointed");
            w.emit(Event::new("politics.heir_named", 48.0 * k).country(c).entity(me).cause(cause).args(args! {"country" => E::Country(c), "who" => me, "leader" => person_or(w, chief(w, c))}));
        }
    }
    Ok(Outcome { cause: Some(cause), key: format!("result.politics.{kind}"), args: args! {"who" => me}, data: Value::Null })
}
pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let co = w.country(c);
    let p = &co.politics;
    let mut out = vec![];
    let cand = |action: &str, params: Value, value: &[(&str, f64)], key: &str, args: Args| Candidate { action: action.into(), params, value: value.iter().map(|(k, v)| (k.to_string(), *v)).collect(), key: key.into(), args };
    if let Some(t) = p.succession.contest.as_ref().filter(|t| w.date.months_since(t.since) == 1) {
        if let Some(r) = t.rivals.iter().max_by(|a, b| { let f = |r: &Rival| r.force + 0.4 * w.person(r.person).opinion_of(E::Country(c)); f(a).total_cmp(&f(b)).then(b.person.cmp(&a.person)) }) { out.push(cand("politics.back_rival", json!({"person": E::Person(r.person)}), &[("stability", 0.35), ("survival", 0.3)], "why.ai.succession", args! {"who" => E::Person(r.person)})); }
        return out;
    }
    if !personal(p) || (w.date.0 + 7 * c.0 as i32) % 12 != 0 { return out; }
    let Some(b) = chief(w, c) else { return out };
    let boss = w.person(b);
    let worry = ((boss.age(w.date) as f64 - 58.0) / 25.0).max(0.0) + 0.6 * boss.burden();
    if let Some(h) = heir(p) {
        if worry > 0.25 && clarity(p) < 0.75 && p.succession.backing < 0.6 { out.push(cand("politics.build_base", json!({"budget": 0.0003}), &[("survival", 0.2 + 0.3 * worry), ("stability", 0.2)], "why.ai.succession", args! {"who" => E::Person(h)})); }
        return out;
    }
    let dread = 0.5 * boss.traits.ambition + 0.5 * p.coup_risk - 0.3 * boss.traits.empathy;
    if worry < 0.3 + 0.4 * dread { return out; }
    let lead = government::lead(p);
    let fits = |x: &Person| match p.regime { Regime::AbsoluteMonarchy => x.roles.contains(&Role::Royal), Regime::Theocracy => x.roles.contains(&Role::Cleric), Regime::Junta => x.roles.contains(&Role::Officer), _ => political(x) && x.party == lead };
    if let Some(x) = top(w, c, &[b], |x| fits(x) && x.age(w.date) > 28 && x.age(w.date) < 68, |x| 0.5 * x.influence + 0.4 * x.opinion_of(E::Person(b)) + 0.4 * x.opinion_of(E::Country(c)) + 0.4 * x.traits.loyalty + 0.3 * x.skill(Skill::Organisation)) {
        out.push(cand("politics.anoint", json!({"person": E::Person(x.id)}), &[("survival", 0.25 + 0.4 * worry), ("stability", 0.3)], "why.ai.succession", args! {"who" => E::Person(x.id)}));
    }
    let _ = ctx;
    out
}

pub fn view(w: &World, ctx: &Ctx, c: CountryId, sees: bool, lang: &str) -> Value {
    let data = ctx.data;
    let co = w.country(c);
    let p = &co.politics;
    let t = |k: &str| data.text(lang, k).to_string();
    let who = |x: Option<PersonId>| x.filter(|x| x.i() < w.people.len()).map(|x| { let q = w.person(x); json!({"id": x, "ref": E::Person(x), "name": q.called(lang), "face": q.face, "female": q.female, "country": q.country, "role": calling(q), "age": q.age(w.date), "office": q.office.map(|o| t(&format!("office.{}", o.id()))), "influence": q.influence, "opinion": if sees { Some(q.opinion_of(E::Country(c))) } else { None }}) });
    let s = &p.succession;
    let boss = chief(w, c);
    let kind = rule(data, co);
    let (dep, title) = deputy(w, data, c);
    let mut v = json!({"rule": kind, "rule_name": t(&format!("succession.rule.{kind}")), "rule_text": t(&format!("succession.rule.{kind}.desc")), "leader": who(boss), "deputy": who(dep), "deputy_title": t(&format!("acting.{title}")), "personal": personal(p),
        "acting": s.acting.as_ref().filter(|a| sees || a.told).map(|a| json!({"who": who(a.who), "since": a.since, "until": if sees { a.until } else { None }, "title": t(&format!("acting.{}", a.title))})),
        "regency": s.regency.as_ref().map(|r| json!({"until": r.until, "council": r.council.iter().map(|x| who(Some(*x))).collect::<Vec<_>>()})),
        "heir": who(heir(p).filter(|_| sees || personal(p))),
        "contest": s.contest.as_ref().map(|x| json!({"kind": x.kind, "old": spelled(&x.old, lang), "since": x.since, "until": x.until, "rivals": x.rivals.iter().map(|r| json!({"who": who(Some(r.person)), "base": r.base, "base_name": t(&format!("rival.{}", r.base)), "force": r.force})).collect::<Vec<_>>()}))});
    let open = boss.map(|b| &w.person(b).vitals).filter(|z| sees || z.open || !z.hush && z.away.is_some());
    if let (Some(z), Some(b)) = (open, boss) {
        let q = w.person(b);
        let word = match 0.75 * q.burden() + 0.25 * (1.0 - q.health) { x if x < 0.12 => "good", x if x < 0.28 => "fair", x if x < 0.5 => "poor", _ => "grave" };
        v["health"] = json!({"grade": word, "grade_name": t(&format!("health.grade.{word}")), "stress": if sees { Some(q.stress) } else { None }, "wear": if sees { Some(z.wear) } else { None }, "away": z.away, "leave": z.leave, "hush": sees && z.hush, "open": z.open, "gossip": if sees { Some(z.gossip) } else { None },
            "ills": z.ills.iter().map(|i| json!({"id": i.kind, "name": t(&format!("illness.{}", i.kind)), "since": i.since, "grade": i.grade})).collect::<Vec<_>>()});
    }
    if sees {
        v["clarity"] = json!(if personal(p) { Some(clarity(p)) } else { None });
        v["backing"] = json!(s.backing);
        v["testament"] = json!(who(s.testament));
        v["strain"] = json!(s.strain);
        v["rivals"] = json!(rivals(w, data, c).iter().map(|r| json!({"who": who(Some(r.person)), "base": r.base, "base_name": t(&format!("rival.{}", r.base)), "force": r.force})).collect::<Vec<_>>());
    }
    v
}
