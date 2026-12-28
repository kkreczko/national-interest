use super::*;

fn r(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }

pub fn query(w: &World, ctx: &Ctx, v: Viewer, me: Option<CountryId>) -> Value {
    let o = &w.orgs;
    let lang = &w.settings.lang;
    let text = |k: &str| ctx.data.text(lang, k).to_string();
    let now = w.date;
    let know = |c: CountryId| if v.sees(c) { 1.0 } else { me.map_or(0.2, |m| intel(w, m, c)) };
    let why = |list: &Why, n: usize| { let mut l: Vec<&(String, f64)> = list.iter().collect(); l.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs())); l.into_iter().take(n).map(|x| json!({"text": text(&x.0), "value": r(x.1, 2)})).collect::<Vec<_>>() };
    let sure = |b: &Ballot, open: bool| !open || v.sees(b.country) || me.is_some_and(|m| vote::readable(w, m, b));
    let ballots = |list: &[Ballot], open: bool| -> Vec<Value> { list.iter().map(|b| {
        let k = know(b.country);
        let sure = sure(b, open);
        json!({"country": b.country, "vote": if sure { json!(b.vote) } else { Value::Null }, "veto": b.veto && sure, "sure": sure, "why": if open && k < 0.15 { json!([]) } else { json!(why(&b.why, 4)) }, "permanent": o.permanent.contains(&b.country)})
    }).collect() };
    let council = o.council(now);
    let kind = |d: &Draft| text(council::label(d).trim_start_matches('#'));
    let drafts: Vec<Value> = o.drafts.iter().rev().take(40).map(|d| {
        let open = d.stage == Stage::Tabled;
        let voters = council::voters(w, d);
        let b = if open { vote::poll(w, ctx, d, &voters, true) } else { d.ballots.clone() };
        let known: Vec<Ballot> = b.iter().filter(|x| sure(x, open)).cloned().collect();
        let (yes, no, vetoes) = vote::tally(&known);
        json!({"id": d.id, "kind": d.kind, "text": kind(d), "scope": if d.scope.is_empty() { Value::Null } else { json!(text(&format!("scope.{}", d.scope))) }, "matter": text(&format!("matter.{}", d.matter)), "gravity": r(d.gravity, 2),
            "target": d.target, "victim": d.victim, "sponsor": d.sponsor, "assembly": d.assembly, "tabled": d.tabled.0, "vote_on": d.vote_on.0, "stage": d.stage.id(), "closed": d.closed.map(|c| c.0),
            "yes": yes, "no": no, "unknown": b.len() - known.len(), "needed": if d.assembly { Value::Null } else { json!(vote::NEEDED) }, "vetoes": vetoes, "passes": council::passes(d, &known), "ballots": if d.assembly { json!([]) } else { json!(ballots(&b, open)) },
            "mine": me.and_then(|m| d.cast.iter().find(|x| x.0 == m)).map(|x| x.1), "voting": me.is_some_and(|m| voters.contains(&m)), "warned": d.warned, "may_veto": me.is_some_and(|m| !d.assembly && o.permanent.contains(&m))})
    }).collect();
    let bodies: Vec<Value> = BODIES.iter().map(|b| {
        let x = &o.bodies.get(*b).cloned().unwrap_or_default();
        json!({"id": b, "name": text(&format!("org.{b}")), "about": text(&format!("org.{b}.about")), "members": x.standing.iter().filter(|s| **s == Standing::Member).count(), "suspended": w.country_ids().filter(|c| o.standing(b, *c) == Standing::Suspended).collect::<Vec<_>>(),
            "mine": me.map(|m| o.standing(b, m).id()), "head": person(w, w.late().orgs.bodies.get(*b).and_then(|x| x.head)).map(|p| json!({"id": EntityRef::Person(p.id), "name": p.called(lang), "country": p.country}))})
    }).collect();
    let evader = |e: &Evader| e.known.is_some() || v.sees(e.country) || know(e.country) > 0.6;
    let mut cold: Vec<(CountryId, f64)> = w.country_ids().map(|c| (c, o.isolated(c))).filter(|x| x.1 > 0.15).collect();
    cold.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    json!({
        "bodies": bodies,
        "council": council.iter().map(|c| { let s = o.seats.iter().find(|s| s.country == *c && s.until >= now && s.from <= now); json!({"country": c, "permanent": o.permanent.contains(c), "until": s.map(|s| s.until.0), "group": s.map(|s| text(&format!("group_un.{}", s.group))), "vetoes": o.vetoes[c.i()]}) }).collect::<Vec<_>>(),
        "next_council": o.seats.iter().filter(|s| s.from > now).map(|s| s.country).collect::<Vec<_>>(),
        "agenda": o.agenda.iter().take(14).map(|x| json!({"text": text(&format!("matter.{}", x.key)), "target": x.target, "victim": x.victim, "gravity": r(x.gravity, 2), "options": x.options.iter().map(|f| json!({"kind": f.kind, "text": text(&format!("resolution.{}", f.kind)), "scope": f.scope, "scope_text": if f.scope.is_empty() { Value::Null } else { json!(text(&format!("scope.{}", f.scope))) }, "yes": f.yes, "vetoes": f.vetoes, "passes": f.passes})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "drafts": drafts,
        "regimes": o.regimes.iter().filter(|x| x.ended.is_none()).map(|x| json!({"id": x.id, "target": x.target, "scope": text(&format!("scope.{}", x.scope)), "since": x.since.0, "review": x.review.0, "enforcing": w.country_ids().filter(|c| bound(w, *c, x.target) > 0).count(), "evaders": x.evaders.iter().filter(|e| evader(e)).map(|e| json!({"country": e.country, "public": e.known.is_some()})).collect::<Vec<_>>(), "evading": me.is_some_and(|m| x.evaders.iter().any(|e| e.country == m)), "on_us": me == Some(x.target)})).collect::<Vec<_>>(),
        "mandates": o.mandates.iter().map(|m| json!({"target": m.target, "text": text(&format!("resolution.{}", m.kind)), "since": m.since.0, "until": m.until.0})).collect::<Vec<_>>(),
        "missions": o.missions.iter().filter(|m| m.ended.is_none()).map(|m| json!({"id": m.id, "host": m.host, "other": m.other, "since": m.since.0, "troops": m.strength().round(), "wanted": m.wanted, "dead": m.dead.round(), "waiting": m.troops.is_empty(), "power": r(mission::power(w, m), 2), "from": m.troops.iter().map(|t| json!({"country": t.0, "troops": t.1.round()})).collect::<Vec<_>>(), "ours": me.and_then(|x| m.troops.iter().find(|t| t.0 == x)).map(|t| t.1.round())})).collect::<Vec<_>>(),
        "programmes": o.programmes.iter().rev().take(20).map(|p| json!({"id": p.id, "country": p.country, "phase": p.phase.id(), "asked": p.asked.0, "since": p.since.0, "total_usd": r(p.total, 0), "drawn_usd": r(p.drawn, 0), "owed_usd": r(p.owed, 0), "paid": p.paid, "parts": 8, "strikes": p.strikes, "next": p.next.plus(3).0, "support": r(p.support, 2), "ballots": ballots(&p.ballots, false),
            "conditions": p.conditions.iter().map(|x| json!({"key": x.key, "text": text(&format!("fund.condition.{}", x.key)), "from": x.from, "target": x.target, "due": x.due.0, "met": fund::met(w, ctx, p.country, x)})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "loans": o.loans.iter().filter(|l| Some(l.country) == me || v.omniscient).map(|l| json!({"country": l.country, "sector": text(&format!("sector.{}", l.sector)), "total_usd": r(l.total, 0), "drawn_usd": r(l.drawn, 0), "owed_usd": r(l.owed, 0), "halted": l.halted})).collect::<Vec<_>>(),
        "trouble": me.map(|m| json!({"need": r(fund::need(w.country(m)), 2), "why": why(&fund::trouble(w.country(m)), 6), "quota": r(o.quota.get(m.i()).copied().unwrap_or(0.0), 4)})),
        "cases": o.dossiers.iter().filter(|d| d.stage >= Trial::Inquiry || Some(d.country) == me && d.evidence > 0.1).map(|d| json!({"id": d.id, "country": d.country, "victim": d.victim, "stage": d.stage.id(), "since": d.since.0, "evidence": r(d.evidence, 2), "limit": r(d.limit, 2), "referred": d.referred, "basis": court::basis(w, d).map(|b| text(&format!("court.basis.{b}"))), "facts": why(&d.facts, 6), "indicted": d.indicted.map(|x| x.0),
            "suspects": d.suspects.iter().filter_map(|s| w.people.get(s.person.i()).map(|p| json!({"id": EntityRef::Person(p.id), "name": p.called(lang), "face": p.face, "female": p.female, "age": p.age(now), "fate": s.fate.id(), "since": s.since.0, "protected": court::protected(w, d.country, s.person)}))).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "atom": w.country_ids().filter(|c| { let s = o.safeguards[c.i()]; o.member("atom", *c) && (s.access != Entry::Full || s.doubt > 0.12 || Some(*c) == me) }).map(|c| { let s = o.safeguards[c.i()]; json!({"country": c, "access": s.access.id(), "doubt": r(s.doubt, 2), "reported": s.reported.map(|x| x.0)}) }).collect::<Vec<_>>(),
        "outside_atom": w.country_ids().filter(|c| !o.member("atom", *c) && w.country(*c).military.nukes > 0).collect::<Vec<_>>(),
        "disputes": o.disputes.iter().rev().take(12).map(|d| json!({"id": d.id, "from": d.from, "to": d.to, "since": d.since.0, "due": d.due.0, "state": d.state.id(), "why": why(&d.why, 4)})).collect::<Vec<_>>(),
        "isolation": cold.iter().take(16).map(|(c, x)| json!({"country": c, "value": r(*x, 2)})).collect::<Vec<_>>(),
        "treasury_usd": r(o.treasury, 0),
        "me": me.map(|m| json!({"isolation": r(o.isolated(m), 2), "arrears": o.arrears[m.i()], "withheld": o.withheld[m.i()], "closed_polls": o.closed_polls[m.i()], "on_council": council.contains(&m), "permanent": o.permanent.contains(&m), "running": o.running.contains_key(&m), "vetoes": o.vetoes[m.i()], "access": o.safeguards[m.i()].access.id()})),
    })
}
