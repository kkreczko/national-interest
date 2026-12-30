use super::*;

pub const INQUIRY: f64 = 0.25;
pub const CHARGE: f64 = 0.6;
fn active(w: &World) -> bool { w.date >= Date::new(2002, 7) && w.orgs.bodies.get("court").is_some_and(|b| b.standing.contains(&Standing::Member)) }
pub fn basis(w: &World, d: &Dossier) -> Option<&'static str> {
    if d.referred { return Some("referral"); }
    if !active(w) { return None; }
    if w.orgs.member("court", d.country) { return Some("party"); }
    d.victim.filter(|v| w.orgs.member("court", *v) || w.orgs.accepted.contains(v)).map(|_| "territory")
}
fn facts(w: &World, data: &GameData, d: &Dossier) -> Why {
    let (c, now) = (d.country, w.date);
    let mut v: Why = vec![];
    let mut put = |k: &str, x: f64| if x > 0.01 { v.push((format!("why.court.{k}"), x)); };
    for x in w.wars.iter().filter(|x| x.attackers.contains(&c) && x.until.is_none_or(|u| now.months_since(u) < 120)) {
        if d.victim.is_some_and(|q| !x.defenders.contains(&q)) { continue; }
        if x.attackers[0] == c && w.orgs.mandated(x.defenders[0], "force", now).is_none() { put("aggression", 0.3); }
        put("civilians", 0.65 * x.civilian / (x.civilian + 20_000.0));
    }
    for (q, n, harsh) in agenda::occupied(w, c) { if d.victim.is_none_or(|x| x == q) && harsh { put("occupation", (0.12 + 0.05 * n as f64).min(0.4)); } }
    let mut riots = 0;
    for e in w.events.iter().rev().take_while(|e| now.months_since(e.date) < 60) {
        if e.countries.first() != Some(&c) { continue; }
        match e.key.as_str() { "nuke_strike" => put("nuclear", 0.8), "military.repression" => riots += 1, _ => {} }
    }
    if riots > 0 { put("repression", (0.1 * riots as f64).min(0.4)); }
    let plots = w.ops.iter().filter(|o| o.actor == c && o.published.is_some_and(|p| now.months_since(p) < 60) && ni_people::ops::gravity(o, ni_people::rules::rules(data)) > 0.65 && ni_people::ops::target_country(w, o.target).is_some_and(|t| d.victim.is_none_or(|v| v == t) && t != c)).count();
    if plots > 0 { put("operations", (0.12 * plots as f64).min(0.35)); }
    let given: f64 = d.supplied.iter().map(|x| x.1).sum::<f64>().min(0.3);
    if v.iter().any(|x| x.1 > 0.0) || !d.facts.is_empty() && d.indicted.is_some() { if given > 0.01 { v.push(("why.court.supplied".into(), given)); } }
    if let Some(p) = d.facts.iter().find(|f| f.0 == "why.court.past") { v.push(p.clone()); }
    v
}
pub fn proof(v: &Why) -> f64 { 1.0 - v.iter().map(|x| 1.0 - x.1.clamp(0.0, 0.95)).product::<f64>() }
fn open(w: &mut World, c: CountryId, victim: Option<CountryId>) -> usize {
    if let Some(i) = w.orgs.dossiers.iter().position(|d| d.country == c && d.victim == victim && d.stage != Trial::Closed) { return i; }
    let id = fresh(w);
    let since = w.date;
    w.orgs.dossiers.push(Dossier { id, country: c, victim, since, ..Default::default() });
    w.orgs.dossiers.len() - 1
}
pub fn refer(w: &mut World, c: CountryId, victim: Option<CountryId>, cause: CauseId) {
    let i = open(w, c, victim);
    let d = &mut w.orgs.dossiers[i];
    d.referred = true;
    d.cause = Some(cause);
    if d.stage == Trial::Watch { d.stage = Trial::Inquiry; }
    isolate(w, c, 0.1);
}
fn cooperation(w: &World, d: &Dossier) -> f64 {
    let own = if w.orgs.member("court", d.country) && w.country(d.country).politics.regime.democratic() { 0.5 } else { 0.0 };
    let theirs = d.victim.map_or(0.15, |v| if w.orgs.member("court", v) { 0.5 } else { 0.25 });
    (own + theirs + 0.1 * d.supplied.len() as f64).min(1.0)
}
fn entity(p: PersonId) -> EntityRef { EntityRef::Person(p) }

pub fn month(w: &mut World, _ctx: &Ctx) {
    if !active(w) { return; }
    let now = w.date;
    let mut seen: Vec<(CountryId, Option<CountryId>)> = w.wars.iter().filter(|x| x.until.is_none() && x.civilian > 500.0).map(|x| (x.attackers[0], Some(x.defenders[0]))).collect();
    seen.extend(w.orgs.agenda.iter().filter(|x| matches!(x.key.as_str(), "repression" | "occupation" | "annexation" | "nuclear_strike")).map(|x| (x.target, x.victim)));
    for (c, v) in seen { if !w.orgs.dossiers.iter().any(|d| d.country == c && d.victim == v) { open(w, c, v); } }
    for i in 0..w.orgs.dossiers.len() {
        let d = w.orgs.dossiers[i].clone();
        if d.stage == Trial::Closed { continue; }
        if d.stage < Trial::Indicted {
            let f = facts(w, _ctx.data, &d);
            let limit = proof(&f);
            let pace = (0.03 + 0.05 * cooperation(w, &d)) * (0.6 + 0.6 * head_skill(w, "court", Skill::Law));
            let e = d.evidence + (limit - d.evidence) * pace;
            let x = &mut w.orgs.dossiers[i];
            x.facts = f;
            x.limit = limit;
            x.evidence = e;
            if basis(w, &d).is_none() { continue; }
            if d.stage == Trial::Watch && e > INQUIRY {
                w.orgs.dossiers[i].stage = Trial::Inquiry;
                let cause = w.cause(None, "cause.court_inquiry", args! {"to" => cref(d.country)}, false);
                w.orgs.dossiers[i].cause = Some(cause);
                isolate(w, d.country, 0.06);
                let mut ev = Event::new("court_inquiry", 54.0).country(d.country).cause(cause).args(args! {"to" => cref(d.country)});
                if let Some(v) = d.victim { ev = ev.country(v); }
                w.emit(ev);
            } else if d.stage == Trial::Inquiry && e > CHARGE { charge(w, i); }
            else if d.stage == Trial::Inquiry && limit < 0.12 && now.months_since(d.since) > 48 { w.orgs.dossiers[i].stage = Trial::Closed; }
            continue;
        }
        if d.suspects.is_empty() { name(w, i); }
        pursue(w, i);
    }
    let gone: Vec<usize> = w.orgs.dossiers.iter().enumerate().filter(|(_, d)| d.stage == Trial::Watch && d.evidence < 0.02 && now.months_since(d.since) > 60).map(|x| x.0).collect();
    for i in gone.into_iter().rev() { w.orgs.dossiers.remove(i); }
}
fn name(w: &mut World, i: usize) {
    let (c, now) = (w.orgs.dossiers[i].country, w.date);
    let p = &w.country(c).politics;
    let mut list: Vec<PersonId> = leader(w, c).into_iter().collect();
    list.extend([Office::ArmyChief, Office::Defense].iter().filter_map(|o| p.holder(*o)).filter(|x| w.people.get(x.i()).is_some_and(|q| q.country == c && q.active())).take(1));
    list.dedup();
    w.orgs.dossiers[i].suspects = list.into_iter().map(|person| Suspect { person, indicted: now, fate: Custody::Wanted, since: now }).collect();
}
fn charge(w: &mut World, i: usize) {
    name(w, i);
    let now = w.date;
    let (c, victim) = (w.orgs.dossiers[i].country, w.orgs.dossiers[i].victim);
    w.orgs.dossiers[i].stage = Trial::Indicted;
    w.orgs.dossiers[i].indicted = Some(now);
    let boss = w.orgs.dossiers[i].suspects.first().map(|s| s.person);
    let cause = w.cause(None, "cause.indictment", args! {"to" => cref(c)}, false);
    w.orgs.dossiers[i].cause = Some(cause);
    isolate(w, c, 0.25);
    for m in members(w, "court") { if m != c { shift(w, m, c, -6.0, 0.6); } }
    let p = &mut w.country_mut(c).politics;
    let firm = p.approval > 0.5 || !p.regime.democratic() && p.pillars[0] > 0.55 && p.pillars[1] > 0.5;
    if firm { p.pillars[1] = (p.pillars[1] + 0.04).min(1.0); p.legitimacy = (p.legitimacy + 0.01).min(1.0); }
    else { for k in [0, 2] { p.pillars[k] = (p.pillars[k] - 0.1).max(0.0); } p.legitimacy = (p.legitimacy - 0.06).max(0.0); w.country_mut(c).services.pressure.conspiracy += 0.05; }
    let mut a = args! {"to" => cref(c), "person" => boss.map_or(json!(cref(c)), |b| json!(entity(b)))};
    a.insert("mood".into(), json!(if firm { "#court.rally" } else { "#court.cracks" }));
    let mut e = Event::new("court_indictment", 78.0).country(c).cause(cause).args(a);
    if let Some(v) = victim { e = e.country(v); }
    for s in &w.orgs.dossiers[i].suspects { e = e.entity(entity(s.person)); }
    w.emit(e);
    w.impact(boss.map_or(cref(c), entity), -0.5, 0.0, cause);
}
pub fn protected(w: &World, c: CountryId, p: PersonId) -> bool { w.country(c).politics.leader() == p || w.people.get(p.i()).is_some_and(|x| x.office.is_some()) }
fn pursue(w: &mut World, i: usize) {
    let now = w.date;
    let d = w.orgs.dossiers[i].clone();
    if now.0 % 3 == 0 && d.suspects.iter().any(|s| s.fate == Custody::Wanted) {
        isolate(w, d.country, 0.02);
        for m in members(w, "court") { if m != d.country && w.diplomacy.score(m, d.country) < 60.0 { shift(w, m, d.country, -0.3, 0.6); } }
    }
    for (k, s) in d.suspects.iter().enumerate() {
        let alive = w.people.get(s.person.i()).is_some_and(|p| p.status != LifeStatus::Dead);
        let set = |w: &mut World, f: Custody| { let x = &mut w.orgs.dossiers[i].suspects[k]; x.fate = f; x.since = now; };
        if !alive && matches!(s.fate, Custody::Wanted | Custody::Detained) { set(w, Custody::Dead); continue; }
        if s.fate != Custody::Detained || now.months_since(s.since) < 24 { continue; }
        let guilty = d.evidence + 0.2 * (head_trait(w, "court", |t| t.integrity) - 0.5) > 0.55;
        set(w, if guilty { Custody::Convicted } else { Custody::Acquitted });
        let cause = w.cause(None, "cause.verdict", args! {"person" => entity(s.person)}, false);
        if !guilty { w.person_mut(s.person).status = LifeStatus::Retired; } else { isolate(w, d.country, -0.25); }
        w.emit(Event::new(if guilty { "court_convicted" } else { "court_acquitted" }, 64.0).country(d.country).entity(entity(s.person)).cause(cause).args(args! {"person" => entity(s.person), "to" => cref(d.country)}));
    }
    if !w.orgs.dossiers[i].suspects.is_empty() && w.orgs.dossiers[i].suspects.iter().all(|s| !matches!(s.fate, Custody::Wanted | Custody::Detained)) { w.orgs.dossiers[i].stage = Trial::Closed; }
}

fn suspect(w: &World, cmd: &Command) -> Result<(usize, usize, PersonId), String> {
    let p = cmd.person(w, "person")?;
    w.orgs.dossiers.iter().enumerate().find_map(|(i, d)| d.suspects.iter().position(|s| s.person == p && s.fate == Custody::Wanted).filter(|_| d.country == cmd.actor).map(|k| (i, k, p))).ok_or("the Court is not seeking this person here".into())
}
pub fn worst(w: &World, c: CountryId) -> Option<&Dossier> { w.orgs.dossiers.iter().filter(|d| d.country == c && d.stage < Trial::Indicted).max_by(|a, b| a.limit.max(a.evidence).total_cmp(&b.limit.max(b.evidence)).then(b.id.cmp(&a.id))) }
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let mut p = Preview::default();
    if cmd.action.ends_with("evidence") {
        let t = cmd.country(ctx.data, "country")?;
        if t == me { return Err("choose another country".into()); }
        let d = worst(w, t).filter(|d| d.facts.iter().any(|f| f.1 > 0.0)).ok_or("there are no crimes we could give evidence of")?;
        if d.supplied.iter().any(|x| x.0 == me) { return Err("we have already handed over everything we have".into()); }
        p.cost.covert = 4.0;
        p.cost.capital = 2.0;
        p.effects.insert("evidence_added".into(), 0.14 * intel(w, me, t));
        p.effects.insert("evidence".into(), d.evidence);
        p.losers.push((cref(t), -0.2, "why.relations".into()));
        if basis(w, d).is_none() { p.warnings.push("warn.no_jurisdiction".into()); }
        return Ok(p);
    }
    let (_, _, x) = suspect(w, cmd)?;
    if protected(w, me, x) { return Err("this person is still in power".into()); }
    let l = w.person(x);
    p.cost.capital = 6.0 + 14.0 * l.influence;
    p.effects.insert("isolation".into(), -0.25);
    p.losers.push((entity(x), -1.0, "why.court.arrest".into()));
    if l.influence > 0.5 { p.warnings.push("warn.suspect_strong".into()); }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    if cmd.action.ends_with("evidence") {
        let t = cmd.country(ctx.data, "country")?;
        let id = worst(w, t).map(|d| d.id).ok_or("there are no crimes we could give evidence of")?;
        let gain = 0.14 * intel(w, me, t);
        if let Some(d) = w.orgs.dossiers.iter_mut().find(|d| d.id == id) { d.supplied.push((me, gain)); d.evidence = (d.evidence + 0.3 * gain).min(1.0); }
        shift(w, me, t, -7.0, 0.5);
        let cause = w.cause(Some(me), "cause.evidence", args! {"from" => cref(me), "to" => cref(t)}, false);
        w.emit(Event::new("court_evidence", 46.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
        return done("result.evidence", cause, args! {"country" => cref(t)});
    }
    let (i, k, x) = suspect(w, cmd)?;
    let cause = w.cause(Some(me), "cause.surrendered", args! {"country" => cref(me), "person" => entity(x)}, false);
    ni_people::ops::arrest(w, x, cause, ni_people::rules::rules(ctx.data));
    w.person_mut(x).status = LifeStatus::Arrested;
    let now = w.date;
    let s = &mut w.orgs.dossiers[i].suspects[k];
    s.fate = Custody::Detained;
    s.since = now;
    isolate(w, me, -0.25);
    for m in members(w, "court") { shift(w, me, m, 5.0, 0.7); }
    let army = &mut w.country_mut(me).politics.pillars[0];
    *army = (*army - 0.06).max(0.0);
    w.impact(entity(x), -1.0, 0.0, cause);
    w.emit(Event::new("court_surrendered", 70.0).country(me).entity(entity(x)).cause(cause).args(args! {"country" => cref(me), "person" => entity(x)}));
    done("result.surrendered", cause, args! {"person" => entity(x)})
}
