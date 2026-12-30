use crate::rules::{Rules, rules};
use crate::{make::clamp01, ops::{die, protection, public_event, secret_event}, press};
use EntityRef as E;
use ni_core::prelude::*;

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Illness {
    pub id: String, pub pl: String, pub en: String, #[serde(default)] pub chronic: bool, pub base: f64, pub slope: f64, pub stress: f64, pub drink: f64, pub grade: [f64; 2],
    #[serde(default)] pub away: [i32; 2], #[serde(default)] pub fatal: f64, #[serde(default)] pub leaves: String, #[serde(default)] pub progress: f64, #[serde(default)] pub death: f64,
    #[serde(default)] pub relapse: f64, #[serde(default)] pub heal: f64, #[serde(default)] pub visible: f64, #[serde(default)] pub wits: f64,
}
pub fn book(d: &GameData) -> &'static [Illness] {
    d.table(|d| serde_json::from_value::<Vec<Illness>>(d.extra("people/illnesses.json").expect("missing data/people/illnesses.json")).expect("data/people/illnesses.json"))
}
pub fn of<'a>(d: &GameData, id: &str) -> Option<&'a Illness> { book(d).iter().find(|i| i.id == id) }
pub fn label(d: &GameData, id: &str, lang: &str) -> String { of(d, id).map_or(id.to_string(), |i| if lang == "pl" { i.pl.clone() } else { i.en.clone() }) }

pub fn chief(w: &World, c: CountryId) -> Option<PersonId> {
    let p = &w.country(c).politics;
    let own = |x: PersonId| w.people.get(x.i()).is_some_and(|q| q.country == c);
    p.ruler.as_ref().filter(|_| p.regime != Regime::ConstitutionalMonarchy).and_then(|r| r.person).filter(|x| own(*x)).or(Some(p.government.leader).filter(|x| own(*x) && w.person(*x).name() == p.government.leader_name)).or_else(|| p.presidency.as_ref().filter(|_| p.regime == Regime::Presidential).and_then(|r| r.person).filter(|x| own(*x)))
}
pub fn notables(w: &World) -> Vec<PersonId> {
    let mut v: Vec<PersonId> = w.people.iter().filter(|p| p.office.is_some() || !p.vitals.ills.is_empty() || p.vitals.away.is_some()).map(|p| p.id).collect();
    for c in &w.countries {
        let p = &c.politics;
        v.push(p.government.leader);
        v.extend(p.ruler.iter().flat_map(|r| r.person.into_iter().chain(r.heir.as_ref().and_then(|h| h.person))));
        v.extend(p.presidency.as_ref().and_then(|x| x.person));
        v.extend(p.parties.iter().filter(|q| q.dissolved.is_none()).filter_map(|q| q.leader));
        v.extend(p.succession.blessed.into_iter().chain(p.succession.testament));
        v.extend(p.offices.iter().map(|o| o.1));
    }
    v.retain(|x| w.people.get(x.i()).is_some_and(|p| !matches!(p.status, LifeStatus::Dead | LifeStatus::Missing)));
    v.sort();
    v.dedup();
    v
}
pub fn treat(w: &World, x: PersonId, top: bool) -> f64 { care(w, w.person(x).country, top).max(if w.person(x).fortune.owns("clinic") { 0.95 } else { 0.0 }) }
pub fn care(w: &World, c: CountryId, top: bool) -> f64 { let h = w.country(c).society.health; if top { h.max(0.45) * 0.6 + 0.4 } else { h } }
pub fn hazard(p: &Person, i: &Illness, now: Date) -> f64 {
    let age = p.age(now) as f64;
    let drinks = if p.secrets.iter().any(|s| s.key == "addiction") { i.drink } else { 0.0 };
    i.base * ((age.min(95.0) - 60.0) * i.slope).exp().min(12.0) * (0.55 + i.stress * p.stress.powi(2) + drinks) * (1.5 - p.health).clamp(0.4, 1.5)
}
pub fn strain(p: &Person, now: Date) -> f64 { (0.0004 * ((p.age(now) as f64 - 40.0) * 0.095).exp() * (1.6 - p.health) * (1.0 + 0.6 * p.stress)).min(0.7) }

pub fn hides(w: &World, ctx: &Ctx, x: PersonId, i: &Illness) -> bool {
    let p = w.person(x);
    let co = w.country(p.country);
    if p.vitals.open { return false; }
    if chief(w, p.country) != Some(x) && p.office.is_none() { return false; }
    let shut = 1.0 - co.policy(ctx.data.policy("press_freedom"));
    0.25 + 0.6 * shut + 0.35 * (1.0 - p.traits.integrity) + 0.2 * p.traits.ambition - 0.35 * i.visible + if co.politics.regime.democratic() { -0.12 } else { 0.18 } > 0.5
}

pub fn strike(w: &mut World, ctx: &Ctx, x: PersonId, i: &Illness, rng: &mut Rng) {
    let rs = rules(ctx.data);
    let now = w.date;
    let c = w.person(x).country;
    let top = chief(w, c) == Some(x);
    let help = treat(w, x, top);
    let grade = rng.range(i.grade[0], i.grade[1]);
    if !i.chronic && rng.chance(i.fatal * grade * (1.6 - help) * if w.person(x).age(now) > 75 { 1.4 } else { 1.0 }) { pass_away(w, x, Some(&i.id), rs); return; }
    let hush = hides(w, ctx, x, i);
    let p = w.person_mut(x);
    p.health = (p.health - 0.12 * grade).max(0.02);
    if i.chronic { p.vitals.ills.push(Ill { kind: i.id.clone(), since: now, grade }); }
    else if !i.leaves.is_empty() && grade > 0.55 && !p.vitals.ills.iter().any(|z| z.kind == i.leaves) { p.vitals.ills.push(Ill { kind: i.leaves.clone(), since: now, grade: 0.4 * grade }); }
    if i.wits > 0.0 && !i.chronic { dull(p, i.wits * grade); }
    let months = if i.chronic { 0 } else { i.away[0] + ((i.away[1] - i.away[0]) as f64 * grade.powi(2) * (1.3 - 0.5 * help)).round() as i32 };
    if months > 0 { fell(w, ctx, x, months, &i.id, hush); } else { diagnosed(w, x, &i.id, hush); }
}
fn dull(p: &mut Person, by: f64) { p.traits.competence = (p.traits.competence - by).max(0.05); p.traits.cunning = (p.traits.cunning - 0.8 * by).max(0.03); p.dim(by); }
fn hush_up(w: &mut World, x: PersonId, grade: f64) {
    let c = w.person(x).country;
    let now = w.date;
    let mut known = vec![E::Country(c)];
    let mut near: Vec<PersonId> = w.country(c).politics.offices.iter().filter(|o| o.1 != x).map(|o| o.1).filter(|o| w.people.get(o.i()).is_some_and(|p| p.active() && p.opinion_of(E::Person(x)) + 0.5 * p.opinion_of(E::Country(c)) > 0.1)).collect();
    near.truncate(3);
    known.extend(near.into_iter().map(E::Person));
    let p = w.person_mut(x);
    p.vitals.hush = true;
    if let Some(s) = p.secrets.iter_mut().find(|s| s.key == "illness" && !s.public) { s.severity = s.severity.max(0.3 + 0.35 * grade); for k in known { if !s.known_by.contains(&k) { s.known_by.push(k); } } }
    else { p.secrets.push(Secret { key: "illness".into(), args: args! {"year" => now.year()}, severity: 0.3 + 0.35 * grade, known_by: known, public: false, fake: false }); }
}
fn diagnosed(w: &mut World, x: PersonId, ill: &str, hush: bool) {
    let c = w.person(x).country;
    let top = chief(w, c) == Some(x);
    let grade = w.person(x).burden();
    let infl = w.person(x).influence;
    if hush { hush_up(w, x, grade); }
    if top { secret_event(w, c, "people.leader_ill", 63.0, args! {"who" => E::Person(x), "ill" => format!("#illness.{ill}")}, &[E::Person(x)]); }
    else if !hush && (infl > 0.5 || w.person(x).office.is_some()) { public_event(w, &[c], "people.ill", 14.0 + 22.0 * infl, args! {"who" => E::Person(x), "ill" => format!("#illness.{ill}")}, &[E::Person(x)], None); }
}
pub fn fell(w: &mut World, _ctx: &Ctx, x: PersonId, months: i32, ill: &str, hush: bool) {
    let now = w.date;
    let c = w.person(x).country;
    let top = chief(w, c) == Some(x);
    let infl = w.person(x).influence;
    let v = &mut w.person_mut(x).vitals;
    v.since = Some(now);
    v.away = Some(now.plus(months).max(v.away.unwrap_or(now)));
    v.leave = false;
    if hush { hush_up(w, x, 0.6); }
    let a = args! {"who" => E::Person(x), "ill" => format!("#illness.{ill}"), "months" => months};
    if top { if hush { secret_event(w, c, "people.leader_down_secret", 68.0, a, &[E::Person(x)]); } else { public_event(w, &[c], "people.leader_down", 64.0, a, &[E::Person(x)], None); } }
    else if hush { secret_event(w, c, "people.down_secret", 18.0 + 20.0 * infl, a, &[E::Person(x)]); }
    else if infl > 0.4 || w.person(x).office.is_some() { public_event(w, &[c], "people.down", 18.0 + 26.0 * infl, a, &[E::Person(x)], None); }
}
pub fn pass_away(w: &mut World, x: PersonId, ill: Option<&str>, rs: &'static Rules) {
    let now = w.date;
    let (c, infl, was) = (w.person(x).country, w.person(x).influence, w.person(x).active());
    let top = chief(w, c) == Some(x);
    let why = ill.map_or(if w.person(x).age(now) < 75 { "#illness.unnamed" } else { "#illness.age" }.to_string(), |i| format!("#illness.{i}"));
    let shock = if w.person(x).vitals.hush { 0.03 } else { 0.0 };
    let cause = w.cause(None, "cause.people.death", args! {"who" => E::Person(x)}, false);
    die(w, x, Some(cause), rs);
    if shock > 0.0 && top { let co = w.country_mut(c); co.politics.legitimacy = (co.politics.legitimacy - shock).max(0.0); co.explain.add("legitimacy", "why.legitimacy.hidden_illness", -shock, Some(cause)); }
    if was && (infl > 0.45 || top) { public_event(w, &[c], "people.died_of", if top { 66.0 } else { 20.0 + 45.0 * infl }, args! {"who" => E::Person(x), "age" => w.person(x).age(now), "ill" => why}, &[E::Person(x)], Some(cause)); }
}
pub fn uncover(w: &mut World, ctx: &Ctx, x: PersonId) {
    let n = w.person(x).secrets.iter().position(|s| s.key == "illness" && !s.public);
    let c = w.person(x).country;
    let top = chief(w, c) == Some(x);
    let v = &mut w.person_mut(x).vitals;
    v.hush = false;
    v.gossip = 0.0;
    v.open = true;
    if let Some(n) = n { press::secret_out(w, ctx, x, n, None); }
    if top { let co = w.country_mut(c); co.politics.legitimacy = (co.politics.legitimacy - 0.025).max(0.0); co.explain.add("legitimacy", "why.legitimacy.hidden_illness", -0.025, None); }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let now = w.date;
    let list = notables(w);
    let ills = book(ctx.data);
    for x in list {
        let p = w.person(x);
        if p.status == LifeStatus::Dead { continue; }
        let c = p.country;
        let top = chief(w, c) == Some(x);
        let help = treat(w, x, top || p.office.is_some());
        let mut rng = ctx.rng("people.vitals", x.0 as u64);
        if !p.vitals.seeded {
            let sick = p.vitals.ills.is_empty() && p.secrets.iter().any(|s| s.key == "illness" && !s.public);
            let kinds: Vec<&Illness> = ills.iter().filter(|i| i.chronic).collect();
            let pick = rng.weighted(&kinds.iter().map(|i| hazard(p, i, now)).collect::<Vec<_>>()).map(|i| (kinds[i].id.clone(), rng.range(kinds[i].grade[0], kinds[i].grade[1])));
            let v = &mut w.person_mut(x).vitals;
            v.seeded = true;
            if let (true, Some((kind, grade))) = (sick, pick) { v.ills.push(Ill { kind, since: now.plus(-12), grade }); v.hush = true; }
        }
        let p = w.person(x);
        if rng.chance(strain(p, now) / 12.0) { pass_away(w, x, None, rs); continue; }
        let mut lost = None;
        let mut again = None;
        for z in &p.vitals.ills {
            let Some(i) = of(ctx.data, &z.kind) else { continue };
            if rng.chance(i.death * z.grade.powi(2) * (1.7 - help)) { lost = Some(z.kind.clone()); break; }
            if again.is_none() && p.vitals.away.is_none() && rng.chance(i.relapse * z.grade * (1.0 + p.stress)) { again = Some((z.kind.clone(), 1 + (3.0 * z.grade * rng.f()).round() as i32)); }
        }
        if let Some(k) = lost { pass_away(w, x, Some(&k), rs); continue; }
        let mut hit = None;
        for i in ills { if (!i.chronic || !p.vitals.ills.iter().any(|z| z.kind == i.id)) && rng.chance(hazard(p, i, now) / 12.0) { hit = Some(i); break; } }
        let mut healed = false;
        let p = w.person_mut(x);
        let calm = p.vitals.leave;
        let mut fade = 0.0;
        p.vitals.ills.retain_mut(|z| {
            let Some(i) = of(ctx.data, &z.kind) else { return false };
            let pace = i.progress * (1.8 - help) * (0.8 + 0.8 * p.stress) * if calm { 0.4 } else { 1.0 };
            z.grade = if i.heal > 0.0 && rng.chance(i.heal * help / 14.0 * (1.0 - z.grade)) { 0.0 } else { (z.grade + pace).min(1.0) };
            fade += i.wits * z.grade;
            if z.grade <= 0.0 { healed = true; }
            z.grade > 0.0
        });
        if fade > 0.0 { dull(p, fade); }
        let load = if p.office.is_some() || top { 0.012 + 0.03 * p.stress } else { 0.0 };
        p.vitals.wear = (p.vitals.wear + load * ((p.born - now.year()) as f64 * -1.0 / 65.0).powi(2) - 0.022).clamp(0.0, 1.0);
        let mut back = false;
        if p.vitals.away.is_some_and(|d| d <= now) {
            back = true;
            (p.vitals.away, p.vitals.since) = (None, None);
            if p.vitals.leave { p.vitals.leave = false; p.stress = (p.stress - 0.25).max(0.0); p.health = (p.health + 0.05).min(1.0); }
        } else if p.vitals.leave { p.stress = (p.stress - 0.08).max(0.0); p.vitals.wear = (p.vitals.wear - 0.05).max(0.0); }
        if p.vitals.ills.is_empty() && p.vitals.away.is_none() && p.vitals.hush { p.vitals.hush = false; p.vitals.gossip = 0.0; }
        if back && top { let infl = 40.0; let hush = p.vitals.hush; let a = args! {"who" => E::Person(x)}; if hush { secret_event(w, c, "people.leader_back", infl, a, &[E::Person(x)]); } else { public_event(w, &[c], "people.leader_back", infl, a, &[E::Person(x)], None); } }
        if healed && top { secret_event(w, c, "people.leader_healed", 38.0, args! {"who" => E::Person(x)}, &[E::Person(x)]); }
        if let Some((k, m)) = again { let hush = of(ctx.data, &k).is_some_and(|i| hides(w, ctx, x, i)); fell(w, ctx, x, m, &k, hush); }
        else if let Some(i) = hit { strike(w, ctx, x, i, &mut rng); }
        rumours(w, ctx, x, top);
    }
    for c in w.country_ids() { assassins(w, ctx, c); }
}
pub fn hatred(w: &World, c: CountryId, x: PersonId) -> f64 { let p = w.person(x); let boss = chief(w, c); (-p.opinion_of(E::Country(c))).max(boss.map_or(0.0, |b| -p.opinion_of(E::Person(b)))).max(0.0) }
fn assassins(w: &mut World, ctx: &Ctx, c: CountryId) {
    let rs = rules(ctx.data);
    let co = w.country(c);
    let p = &co.politics;
    let (Some(plot), Some(boss)) = (&p.plot, chief(w, c)) else { return };
    if plot.strength < 0.5 || p.pillars[0] < 0.4 || !w.person(boss).active() { return; }
    let nerve = |x: PersonId| { let q = w.person(x); 0.45 * q.traits.courage + 0.35 * q.traits.cunning + 0.4 * hatred(w, c, x) + if q.office.is_some() { 0.25 } else { 0.0 } - 0.5 * q.fear - 0.25 * q.traits.empathy };
    let Some(hand) = plot.members.iter().copied().filter(|x| w.people.get(x.i()).is_some_and(|q| q.active()) && *x != boss).max_by(|a, b| nerve(*a).total_cmp(&nerve(*b)).then(b.cmp(a))) else { return };
    let guard = protection(w, boss, rs) * (0.35 + 0.4 * co.services.counter + 0.25 * p.pillars[1]);
    let odds = 0.45 * plot.strength.min(1.0) + nerve(hand) - guard - w.person(boss).fortune.goods.iter().filter(|g| g.id == "bunker").count() as f64 * 0.05;
    if odds < 0.42 { return; }
    let mut rng = ctx.rng("people.assassins", c.0 as u64);
    let roll = odds + rng.range(-0.2, 0.2);
    let (shooter, me) = (E::Person(hand), E::Person(boss));
    let cause = w.cause(None, "cause.people.assassins", args! {"who" => me}, false);
    if let Some(q) = &mut w.country_mut(c).politics.plot { q.strength *= 0.55; q.exposure += 0.45; }
    if roll > 0.55 && w.person(boss).fortune.owns("double") {
        w.person_mut(boss).fortune.goods.retain(|g| g.id != "double");
        public_event(w, &[c], "people.interest_double", 66.0, args! {"who" => me}, &[me], Some(cause));
        return;
    }
    if roll > 0.78 {
        public_event(w, &[c], "people.leader_murdered", 78.0, args! {"who" => me}, &[me], Some(cause));
        die(w, boss, Some(cause), rs);
        return;
    }
    let hurt = roll > 0.55;
    if rng.chance(0.6 + 0.3 * w.country(c).services.counter) { let q = w.person_mut(hand); q.status = LifeStatus::Arrested; q.office = None; }
    let q = w.person_mut(boss);
    q.fear = clamp01(q.fear + 0.35 * (1.2 - q.traits.courage));
    q.stress = clamp01(q.stress + 0.3);
    public_event(w, &[c], if hurt { "people.leader_shot" } else { "people.leader_attempt" }, 72.0, args! {"who" => me, "hand" => shooter}, &[me, shooter], Some(cause));
    let co = w.country_mut(c);
    co.politics.approval = clamp01(co.politics.approval + 0.02);
    if hurt { let m = 1 + rng.below(3) as i32; w.person_mut(boss).vitals.open = true; fell(w, ctx, boss, m, "wound", false); }
}
fn rumours(w: &mut World, ctx: &Ctx, x: PersonId, top: bool) {
    let p = w.person(x);
    if !p.vitals.hush || p.status == LifeStatus::Dead { return; }
    let c = p.country;
    let co = w.country(c);
    let press = co.policy(ctx.data.policy("press_freedom")) * co.media.iter().map(|m| m.independence * m.quality).fold(0.0, f64::max);
    let known = p.secrets.iter().find(|s| s.key == "illness" && !s.public);
    let Some(s) = known else { w.person_mut(x).vitals.hush = false; return };
    let loose: f64 = s.known_by.iter().filter_map(|e| if let E::Person(q) = e { w.people.get(q.i()) } else { None }).map(|q| (0.45 - 0.5 * q.traits.loyalty - 0.6 * q.opinion_of(E::Person(x)) - 0.3 * q.fear).max(0.0)).sum();
    let seen = p.vitals.ills.iter().filter_map(|z| of(ctx.data, &z.kind).map(|i| i.visible * z.grade)).fold(0.0, f64::max) + if p.vitals.away.is_some() { 0.45 } else { 0.0 };
    let step = seen * (0.03 + 0.4 * press) * if top { 1.0 } else { 0.5 } + 0.12 * loose * seen.max(0.3);
    let v = &mut w.person_mut(x).vitals;
    let before = v.gossip;
    v.gossip += step;
    let now = v.gossip;
    if top && before < 0.5 && now >= 0.5 { public_event(w, &[c], "people.health_rumours", 42.0, args! {"who" => E::Person(x)}, &[E::Person(x)], None); }
    if now >= 1.0 { uncover(w, ctx, x); }
}

pub fn actions() -> Vec<ActionDef> {
    vec![
        action("people.health_statement", "succession", false, vec![param("open", ParamKind::Bool)]),
        action("people.leader_leave", "succession", false, vec![param("months", ParamKind::Number { min: 1.0, max: 6.0, unit: "months".into() })]),
    ]
}
pub fn owns(a: &str) -> bool { matches!(a, "people.health_statement" | "people.leader_leave") }
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let x = chief(w, c).ok_or("there is no head of state right now who could be treated")?;
    let p = w.person(x);
    let mut out = Preview::default();
    if cmd.action == "people.leader_leave" {
        if !p.fit(w.date) { return Err("the leader is already unable to work".into()); }
        let m = cmd.num("months")?.clamp(1.0, 6.0);
        out.cost.capital = 2.0 + m;
        out.effects.insert("stress".into(), -0.08 * m - 0.25);
        out.warnings.push("warn.people.leave_acting".into());
        return Ok(out);
    }
    if cmd.flag("open") {
        if !p.vitals.hush && p.vitals.open { return Err("the public already knows".into()); }
        if p.vitals.ills.is_empty() && p.vitals.away.is_none() { return Err("the doctors have nothing to announce".into()); }
        out.effects.insert("approval".into(), -0.02 * p.burden());
        out.effects.insert("trust".into(), 0.01);
        if p.burden() > 0.4 { out.warnings.push("warn.people.fitness_doubts".into()); }
    } else {
        if p.vitals.open { return Err("this can no longer be hidden".into()); }
        if p.vitals.hush { return Err("the illness is already being kept secret".into()); }
        out.cost.covert = 1.0;
        out.warnings.push("warn.people.hush_leak".into());
        out.effects.insert("leak_risk".into(), w.country(c).policy(ctx.data.policy("press_freedom")) * 0.4);
    }
    Ok(out)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    preview(w, ctx, cmd)?;
    let c = cmd.actor;
    let x = chief(w, c).expect("checked above");
    let me = E::Person(x);
    let now = w.date;
    let cause = w.cause(Some(c), "cause.people.health", args! {"who" => me}, false);
    let out = |k: &str| Outcome { cause: Some(cause), key: format!("result.people.{k}"), args: args! {"who" => me}, data: Value::Null };
    if cmd.action == "people.leader_leave" {
        let m = cmd.num("months")?.clamp(1.0, 6.0).round() as i32;
        let v = &mut w.person_mut(x).vitals;
        (v.away, v.since, v.leave) = (Some(now.plus(m)), Some(now), true);
        public_event(w, &[c], "people.leader_leave", 46.0, args! {"who" => me, "months" => m}, &[me], Some(cause));
        return Ok(out("leader_leave"));
    }
    if cmd.flag("open") {
        let ill = w.person(x).vitals.ills.iter().max_by(|a, b| a.grade.total_cmp(&b.grade)).map_or("#illness.unnamed".to_string(), |i| format!("#illness.{}", i.kind));
        let p = w.person_mut(x);
        (p.vitals.hush, p.vitals.open, p.vitals.gossip) = (false, true, 0.0);
        for s in p.secrets.iter_mut().filter(|s| s.key == "illness") { s.public = true; }
        let hit = 0.02 * p.burden();
        let co = w.country_mut(c);
        co.politics.legitimacy = clamp01(co.politics.legitimacy + 0.01 - hit);
        co.explain.add("legitimacy", "why.legitimacy.candour", 0.01 - hit, Some(cause));
        public_event(w, &[c], "people.health_open", 48.0, args! {"who" => me, "ill" => ill}, &[me], Some(cause));
        return Ok(out("health_open"));
    }
    let g = w.person(x).burden();
    hush_up(w, x, g);
    Ok(out("health_hushed"))
}
