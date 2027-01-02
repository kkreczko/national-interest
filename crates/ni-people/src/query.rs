use crate::rules::rules;
use crate::{attitude::*, intel, leak, make::*, ops::*, press, talk};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use EntityRef as E;

fn round(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }

struct View<'a> { w: &'a World, d: &'a GameData, v: Viewer, lang: &'a str }
impl View<'_> {
    fn text(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn say(&self, k: &str, a: &Args) -> String { press::say(self.w, self.d, self.lang, k, a) }
    fn name(&self, e: E) -> String { self.w.name(self.d, e, self.lang) }
    fn known_office(&self, p: &Person) -> String { p.office.map(|o| self.text(&format!("office.{}", o.id()))).unwrap_or_else(|| self.text(&role_key(p))) }
    fn known_opinion(&self, p: PersonId) -> f64 { let rs = rules(self.d); let own = E::Country(self.w.person(p).country); if self.v.omniscient { self.w.person(p).opinion_of(own) } else { reasons_about(self.w, self.v, p, own, rs).iter().filter(|r| r.known).map(|r| r.value).sum::<f64>().clamp(-1.0, 1.0) } }
    fn brief(&self, p: PersonId) -> Value {
        let x = self.w.person(p);
        json!({"id": E::Person(p), "name": x.called(self.lang), "female": x.female, "face": x.face, "age": x.age(self.w.date), "country": x.country, "role": role_id(x.roles[0]), "roles": x.roles.iter().map(|r| role_id(*r)).collect::<Vec<_>>(), "position": self.known_office(x), "office": x.office.map(|o| o.id()),
            "party": x.party.map(|i| E::Party(x.country, i)), "party_name": x.party.map(|i| self.name(E::Party(x.country, i))), "employer": x.employer, "employer_name": x.employer.map(|e| self.name(e)), "region": x.region.map(E::Region), "status": format!("{:?}", x.status).to_lowercase(), "influence": round(x.influence), "opinion": round(self.known_opinion(p)), "known": round(dossier(self.w, self.v, p))})
    }
    fn reasons(&self, p: PersonId, about: E) -> Vec<Value> {
        let rs = rules(self.d);
        reasons_about(self.w, self.v, p, about, rs).iter().map(|r| json!({"text": self.say(&r.key, &r.args), "key": r.key, "value": round(r.value), "known": r.known, "date": r.date, "cause": r.cause, "cause_text": r.cause.filter(|c| cause_known(self.w, self.v, *c)).and_then(|c| self.w.causes.get(c.i())).map(|c| self.say(&c.key, &c.args))})).collect()
    }
    fn tie(&self, t: &Tie, other: E) -> Value { json!({"kind": tie_id(t.kind), "text": self.text(&format!("tie.{}", tie_id(t.kind))), "from": t.from, "to": t.to, "other": other, "name": self.name(other), "strength": round(t.strength), "since": t.since, "secret": t.hidden}) }
    fn finding(&self, f: &Finding) -> Value {
        let text = if f.key == "finding.people.metric" { let mut a = f.args.clone(); let (id, x) = (f.args.get("id").and_then(Value::as_str).unwrap_or(""), f.args.get("value").and_then(Value::as_f64).unwrap_or(0.0)); a.insert("value".into(), json!(amount(id, x, self.lang))); a.insert("country".into(), json!(f.about)); self.say(&f.key, &a) } else { self.say(&f.key, &f.args) };
        json!({"date": f.date, "about": f.about, "name": self.name(f.about), "key": f.key, "text": text, "confidence": round(f.confidence)})
    }
}
pub fn amount(metric: &str, x: f64, lang: &str) -> String {
    let s = match metric { "nukes" | "military" => format!("{x:.0}"), "gdp" => format!("{x:.0}"), _ => format!("{:.0}%", x * 100.0) };
    if lang == "pl" { s.replace('%', "\u{a0}%") } else { s }
}

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let rs = rules(ctx.data);
    let method = method.strip_prefix("people.").unwrap_or(method);
    let lang = p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or(&w.settings.lang);
    let q = View { w, d: ctx.data, v, lang };
    let country = p["country"].as_str().and_then(|s| ctx.data.find_country(s).or_else(|| match s.parse() { Ok(E::Country(c)) if c.i() < w.countries.len() => Some(c), _ => None })).or_else(|| p["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)));
    let person = || p["person"].as_str().and_then(|s| s.parse().ok()).and_then(|e| if let E::Person(x) = e { Some(x) } else { None }).filter(|x| x.i() < w.people.len()).ok_or_else(|| "unknown person".to_string());
    let me = v.country.or(country);
    let need = || me.ok_or_else(|| "choose a country".to_string());
    Some(match method {
        "list" => Ok(list(&q, country, p)),
        "person" => person().map(|x| card(&q, ctx, x)),
        "reasons" => person().map(|x| { let about = p["about"].as_str().and_then(|s| s.parse().ok()).unwrap_or(E::Country(w.person(x).country)); json!(q.reasons(x, about)) }),
        "network" => p["entity"].as_str().ok_or("choose an entity".to_string()).and_then(|s| s.parse()).map(|e| network(&q, e, p["depth"].as_u64().unwrap_or(1).clamp(1, 3) as usize, p["limit"].as_u64().unwrap_or(60).clamp(5, 200) as usize)),
        "operations" => need().map(|c| json!(w.ops.iter().enumerate().rev().filter(|(_, o)| v.omniscient && country.is_none_or(|x| o.actor == x) || o.actor == c && v.sees(c)).take(p["limit"].as_u64().unwrap_or(100) as usize).map(|(i, _)| operation(&q, i)).collect::<Vec<_>>())),
        "findings" => need().and_then(|c| if v.sees(c) { let mut f: Vec<&Finding> = w.country(c).services.findings.iter().collect(); f.sort_by_key(|x| std::cmp::Reverse(x.date)); Ok(json!(f.iter().map(|f| q.finding(f)).collect::<Vec<_>>())) } else { Err("these findings belong to another country".into()) }),
        "newspaper" => { let last = Date((w.date.0 - 1).max(0)); let date = p["date"].as_i64().map(|d| Date(d as i32)).unwrap_or(last); Ok(press::paper(w, ctx.data, country.filter(|c| w.country(*c).full()).or(v.country).unwrap_or_else(|| press::first_full(w)), date, lang)) }
        "conversation" => person().and_then(|x| need().map(|c| conversation(&q, ctx, c, x))),
        "conversations" => need().map(|c| json!(w.talks.iter().rev().filter(|t| t.country == c && v.sees(c)).take(50).map(|t| json!({"talk": t.id, "person": q.brief(t.with), "closed": t.closed, "last": t.lines.last(), "pending": t.pending.len()})).collect::<Vec<_>>())),
        "services" => need().and_then(|c| if v.sees(c) { Ok(services(&q, c)) } else { Err("these are another country's services".into()) }),
        "files" => need().and_then(|c| if v.sees(c) { {
            let about: Option<E> = p["about"].as_str().and_then(|s| s.parse().ok());
            let mut out = crate::files::view::view(w, ctx.data, c, lang, about);
            if let (Some(e), true) = (about, out[0].is_object()) { out[0]["ways"] = json!(crate::files::ways(w, ctx, c, e)); }
            Ok(out)
        } } else { Err("these are another country's services".into()) }),
        "sharing" => need().and_then(|c| if v.sees(c) { Ok(json!({"partners": crate::files::share::view(w, ctx.data, c, lang), "tabled": crate::files::proof::view(w, ctx.data, c, lang)})) } else { Err("these are another country's services".into()) }),
        "defence" => need().and_then(|c| if v.sees(c) { Ok(crate::hold::view(w, ctx.data, c, lang)) } else { Err("these are another country's services".into()) }),
        "media" => country.or(v.country).ok_or("choose a country".to_string()).map(|c| media(&q, c)),
        "estimate" => need().and_then(|c| { let s = country.ok_or("choose a country")?; let all: BTreeMap<&str, Value> = METRICS.iter().filter(|m| p["metric"].as_str().is_none_or(|x| x == **m)).filter_map(|m| intel::estimate(w, c, s, m, rs).map(|e| (*m, json!({"name": q.text(&format!("metric.{m}")), "value": e.value, "low": e.low, "high": e.high, "confidence": round(e.confidence)})))).collect(); Ok(json!(all)) }),
        "insider" => person().map(|x| insider(&q, x)),
        _ => return crate::interest::view::query(w, ctx, v, method, p, country, lang).or_else(|| crate::info::view::query(w, ctx, v, method, country, lang)),
    })
}

fn list(q: &View, country: Option<CountryId>, p: &Value) -> Value {
    let rule = &rules(q.d).query;
    let w = q.w;
    let search = p["search"].as_str().unwrap_or("").to_lowercase();
    let near = p["near"].as_str().and_then(|s| s.parse::<E>().ok());
    let linked: Option<BTreeSet<PersonId>> = near.map(|e| w.ties.dependents(e).filter(|t| tie_known(t, q.v)).map(|t| t.from).chain(w.ties.of(e).filter(|t| tie_known(t, q.v)).map(|t| t.to)).filter_map(|e| if let E::Person(x) = e { Some(x) } else { None }).collect());
    let min = p["min_influence"].as_f64().unwrap_or(0.0);
    let mut v: Vec<(&Person, f64)> = w.people.iter().filter(|x| country.is_none_or(|c| x.country == c) && x.influence >= min
        && p["role"].as_str().is_none_or(|r| x.roles.iter().any(|y| role_id(*y) == r)) && p["party"].as_u64().is_none_or(|i| x.party == Some(i as u8))
        && p["status"].as_str().map_or(x.status != LifeStatus::Dead || !search.is_empty(), |s| s == "any" || format!("{:?}", x.status).to_lowercase() == s)
        && !(p["office"].as_bool() == Some(true) && x.office.is_none()) && linked.as_ref().is_none_or(|l| l.contains(&x.id)) && (search.is_empty() || x.name().to_lowercase().contains(&search))).map(|x| (x, 0.0)).collect();
    let sort = p["sort"].as_str().unwrap_or("influence");
    for (x, k) in &mut v { *k = match sort { "opinion" => q.known_opinion(x.id), "hostile" => -q.known_opinion(x.id) * (rule.hostile + x.influence), "age" => -x.born as f64, _ => x.influence }; }
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.id.cmp(&b.0.id)));
    let total = v.len();
    let (from, n) = (p["offset"].as_u64().unwrap_or(0) as usize, p["limit"].as_u64().unwrap_or(100).min(500) as usize);
    json!({"total": total, "people": v.into_iter().skip(from).take(n).map(|(x, _)| q.brief(x.id)).collect::<Vec<_>>()})
}

fn card(q: &View, ctx: &Ctx, p: PersonId) -> Value {
    let rs = rules(ctx.data);
    let rule = &rs.query;
    let w = q.w;
    let x = w.person(p);
    let me = E::Person(p);
    let file = dossier(w, q.v, p);
    let mut out = q.brief(p);
    let t = seen_traits(w, q.v, p, rs);
    out["traits"] = json!({"ambition": round(t.ambition), "courage": round(t.courage), "greed": round(t.greed), "integrity": round(t.integrity), "loyalty": round(t.loyalty), "cunning": round(t.cunning), "empathy": round(t.empathy), "aggression": round(t.aggression), "competence": round(t.competence)});
    skills(q, p, &mut out);
    out["traits_certainty"] = json!(round(clamp01(file * rs.ops.known_full)));
    let open = file > rule.views_known[0] || x.influence > rule.views_known[1];
    out["views"] = if open { json!(x.views.map(round)) } else { Value::Null };
    out["goal"] = if file > rule.goal_known { json!(q.text(&format!("goal.{}", x.goal))) } else { Value::Null };
    let inside = q.v.omniscient || file > rule.inside_known;
    out["wealth"] = if inside { json!(x.wealth) } else { Value::Null };
    out["stress"] = if inside { json!(round(x.stress)) } else { Value::Null };
    out["fear"] = if inside { json!(round(x.fear)) } else { Value::Null };
    out["health"] = if inside { json!(round(x.health)) } else { Value::Null };
    let told = inside || x.vitals.open || q.v.country == Some(x.country) && crate::vitals::chief(w, x.country) == Some(p);
    out["illnesses"] = if told { json!(x.vitals.ills.iter().map(|i| q.text(&format!("illness.{}", i.kind))).collect::<Vec<_>>()) } else { json!([]) };
    out["away"] = if told || !x.vitals.hush { json!(x.vitals.away) } else { Value::Null };
    out["reasons"] = json!(q.reasons(p, E::Country(x.country)));
    if let Some(c) = q.v.country.filter(|c| *c != x.country) { out["reasons_us"] = json!(q.reasons(p, E::Country(c))); }
    let family = |i: usize, r: &Relative| json!({"index": i, "name": spelled(&r.name, q.lang), "relation": q.text(&format!("relation.{}", r.relation)), "adult": r.adult, "alive": r.alive, "person": r.person.map(E::Person), "closeness": if inside { json!(round(r.closeness)) } else { Value::Null }});
    out["family"] = json!(x.family.iter().enumerate().filter(|(_, r)| file > rule.family_known || r.person.is_some() || q.v.omniscient).map(|(i, r)| family(i, r)).collect::<Vec<_>>());
    let ours = |s: &Secret| s.public || q.v.omniscient || q.v.country.is_some_and(|c| s.known_by.contains(&E::Country(c)));
    out["secrets"] = json!(x.secrets.iter().enumerate().filter(|(_, s)| ours(s)).map(|(i, s)| json!({"index": i, "text": q.say(&format!("secret.{}", s.key), &s.args), "severity": round(s.severity), "public": s.public, "fake": s.fake})).collect::<Vec<_>>());
    out["memories"] = json!(x.memories.iter().rev().filter(|m| memory_known(w, q.v, p, m, rs) && m.key != "memory.impact").take(rule.memories_shown).map(|m| json!({"date": m.date, "text": q.say(&m.key, &m.args), "about": m.about, "weight": round(strength(m, w.date, rs)), "cause": m.cause})).collect::<Vec<_>>());
    let mut ties: Vec<(&Tie, E)> = w.ties.of(me).map(|t| (t, t.to)).chain(w.ties.dependents(me).map(|t| (t, t.from))).filter(|(t, _)| tie_known(t, q.v)).collect();
    ties.sort_by(|a, b| b.0.strength.abs().total_cmp(&a.0.strength.abs()));
    ties.dedup_by(|a, b| a.1 == b.1 && a.0.kind == b.0.kind);
    out["ties"] = json!(ties.into_iter().take(rule.ties_shown).map(|(t, o)| q.tie(t, o)).collect::<Vec<_>>());
    out["news"] = json!(w.events.iter().rev().filter(|e| e.entities.contains(&me) && (q.v.omniscient || q.v.country.map_or(e.visibility == Visibility::Public, |c| e.visible_to(c)))).take(rule.news_shown).map(|e| json!({"date": e.date, "event": e.id, "title": q.say(&format!("event.{}.title", e.key), &e.args)})).collect::<Vec<_>>());
    if let Some(c) = q.v.country {
        out["findings"] = json!(w.country(c).services.findings.iter().filter(|f| f.about == me).map(|f| q.finding(f)).collect::<Vec<_>>());
        out["watched_until"] = json!(w.country(c).services.watched.iter().find(|y| y.0 == p).map(|y| y.1));
        out["suggestions"] = json!(talk::suggestions(w, ctx, c, p));
        out["file"] = json!(q.v.sees(c) && !crate::files::folder(w, ctx.data, c, E::Person(p)).leaves.is_empty());
        out["evidence"] = if x.country == c { json!(round(evidence(w, c, p, rs))) } else { Value::Null };
    }
    out
}

fn skills(q: &View, p: PersonId, out: &mut Value) {
    let (w, x) = (q.w, q.w.person(p));
    let mut list: Vec<(Skill, f64)> = Skill::ALL.into_iter().map(|s| (s, w.shown_skill(q.v, p, s))).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    out["skills"] = json!(list.iter().map(|(s, v)| json!({"id": s.id(), "name": q.text(&format!("skill.{}", s.id())), "value": round(*v)})).collect::<Vec<_>>());
    out["skills_error"] = json!(round(w.error_of(q.v, p)));
    let Some(k) = &x.skills else { return };
    out["basis"] = json!({
        "school": k.school(), "school_name": q.text(&format!("school.{}", k.school())), "subject": k.subject(), "subject_name": q.text(&format!("subject.{}", k.subject())),
        "career": x.roles.iter().map(|r| q.text(&format!("role.{}{}", if x.female { "female." } else { "" }, role_id(*r)))).collect::<Vec<_>>(),
        "posts": k.posts.iter().map(|p| json!({"office": p.0.id(), "name": q.text(&format!("office.{}", p.0.id())), "months": p.1.round(), "now": x.office == Some(p.0), "gain": round(x.practice(p.0)), "ability": round(w.shown_ability(q.v, x.id, p.0))})).collect::<Vec<_>>(),
    });
}

fn network(q: &View, root: E, depth: usize, limit: usize) -> Value {
    let w = q.w;
    let mut nodes: BTreeMap<E, usize> = BTreeMap::from([(root, 0)]);
    let mut edges: Vec<&Tie> = vec![];
    let mut layer = vec![root];
    for step in 1..=depth {
        let mut found: Vec<&Tie> = layer.iter().flat_map(|e| w.ties.of(*e).chain(w.ties.dependents(*e))).filter(|t| tie_known(t, q.v)).collect();
        found.sort_by(|a, b| b.strength.abs().total_cmp(&a.strength.abs()).then(a.from.cmp(&b.from)).then(a.to.cmp(&b.to)));
        layer.clear();
        for t in found {
            let new: Vec<E> = [t.from, t.to].into_iter().filter(|e| !nodes.contains_key(e)).collect();
            if nodes.len() + new.len() > limit { continue; }
            for e in new { nodes.insert(e, step); layer.push(e); }
            if !edges.iter().any(|x| std::ptr::eq(*x, t)) { edges.push(t); }
        }
    }
    json!({"root": root, "nodes": nodes.iter().map(|(e, s)| { let mut o = json!({"id": e, "name": q.name(*e), "step": s}); if let E::Person(p) = e { let x = w.person(*p); o["influence"] = json!(round(x.influence)); o["opinion"] = json!(round(q.known_opinion(*p))); o["position"] = json!(q.known_office(x)); o["face"] = json!(x.face); o["female"] = json!(x.female); } o }).collect::<Vec<_>>(),
        "edges": edges.iter().map(|t| json!({"from": t.from, "to": t.to, "kind": tie_id(t.kind), "text": q.text(&format!("tie.{}", tie_id(t.kind))), "strength": round(t.strength), "secret": t.hidden})).collect::<Vec<_>>()})
}

fn papers(q: &View, p: PersonId) -> Vec<Value> {
    let ties = q.w.ties.of(E::Person(p)).filter(|t| t.strength > 0.0 && tie_known(t, q.v));
    ties.filter_map(|t| { let E::Person(j) = t.to else { return None }; let (c, m, _) = leak::outlet_of(q.w, j)?; Some(json!({"journalist": t.to, "name": q.name(t.to), "outlet": E::Media(c, m), "outlet_name": q.name(E::Media(c, m)), "kind": q.text(&format!("tie.{}", tie_id(t.kind))), "strength": round(t.strength)})) }).collect()
}

fn printed(q: &View, o: &Operation) -> Value {
    if o.published.is_none() { return Value::Null; }
    let own: BTreeSet<u32> = q.w.events.iter().filter(|e| e.cause == Some(o.cause) && e.visibility == Visibility::Public).map(|e| e.id).collect();
    let first = q.w.countries.iter().flat_map(|c| c.media.iter().enumerate().flat_map(move |(m, x)| x.articles.iter().map(move |a| (c.id, m as u8, a)))).filter(|(.., a)| a.section == "front" && a.event == Some(a.variant) && a.event.is_some_and(|e| own.contains(&e))).min_by_key(|(c, m, a)| (a.date, *c, *m));
    first.map_or(Value::Null, |(c, m, a)| json!({"outlet": E::Media(c, m), "outlet_name": q.name(E::Media(c, m)), "journalist": a.author.map(E::Person), "name": a.author.map(|j| q.name(E::Person(j))), "date": a.date}))
}

fn operation(q: &View, i: usize) -> Value {
    let rs = rules(q.d);
    let w = q.w;
    let o = &w.ops[i];
    let a = E::Country(o.actor);
    let insiders: Vec<Value> = o.insiders.iter().map(|x| { let mut b = q.brief(x.person); b["version"] = json!(x.version); b["told"] = json!(o.versions.get(x.version as usize)); b["since"] = json!(x.since); b["risky"] = json!(leak::seems_risky(w, q.v, x.person, rs)); if o.published.is_some() { b["suspicion"] = json!(round(leak::suspicion(w, q.v, i, x.person, rs))); } b["press"] = json!(papers(q, x.person)); b }).collect();
    let (source, who): (&str, Vec<PersonId>) = match leak::source(w, i) {
        leak::Source::Unpublished => ("none", vec![]),
        leak::Source::Interception(_) => ("interception", vec![]),
        leak::Source::Victim(p) => ("victim", vec![p]),
        leak::Source::Certain(p) => ("certain", vec![p]),
        leak::Source::Suspects(v) => ("suspects", v),
        leak::Source::Service => ("service", vec![]),
    };
    let args = args! {"n" => who.len(), "who" => who.first().map_or(a, |p| E::Person(*p)), "by" => o.intercepted.map_or(a, |x| E::Country(x.0))};
    json!({"op": o.id.0, "actor": o.actor, "kind": o.kind, "text": q.text(&format!("op.{}", o.kind)), "title": o.params.get("title"), "words": o.params.get("text"), "target": o.target, "target_name": q.name(o.target), "status": o.status, "started": o.started, "progress": round(o.progress), "budget": o.budget,
        "note": o.params.get("note").and_then(Value::as_str).map(|k| q.text(k)), "stolen": o.params.get("stolen"), "insiders": insiders, "published": o.published,
        "printed": printed(q, o), "version_out": if matches!(source, "certain" | "suspects") { json!(o.leak.map(|l| l.2)) } else { Value::Null },
        "source": {"kind": source, "text": q.say(&format!("source.people.{source}"), &args), "people": who.into_iter().map(E::Person).collect::<Vec<_>>()},
        "leaker": if q.v.omniscient { json!(o.leak.map(|l| E::Person(l.0))) } else { Value::Null }})
}

fn insider(q: &View, p: PersonId) -> Value {
    let rs = rules(q.d);
    let mut o = q.brief(p);
    let t = seen_traits(q.w, q.v, p, rs);
    o["loyalty"] = json!(round(t.loyalty));
    o["integrity"] = json!(round(t.integrity));
    o["greed"] = json!(round(t.greed));
    o["risky"] = json!(leak::seems_risky(q.w, q.v, p, rs));
    o["reasons"] = json!(q.reasons(p, E::Country(q.w.person(p).country)));
    o
}

fn conversation(q: &View, ctx: &Ctx, c: CountryId, p: PersonId) -> Value {
    let w = q.w;
    let t = w.talks.iter().rev().find(|t| t.country == c && t.with == p && !t.closed);
    let pending = |x: &Command| json!({"action": x.action, "params": x.params, "name": q.text(&format!("action.{}", x.action)), "summary": x.params.get("summary"), "preview": if x.action.starts_with("people.") { crate::preview(w, ctx, x) } else { ctx.systems.iter().find(|s| x.action.split('.').next() == Some(s.id())).map_or(Err("unknown action".into()), |s| s.preview(w, ctx, x)) }.map_or_else(|e| json!({"error": e}), |p| json!(p))});
    json!({"person": q.brief(p), "talk": t.map(|t| t.id), "lines": t.map(|t| t.lines.iter().map(|l| { let mut v = json!(l); v["laid"] = json!(l.laid.iter().filter_map(|s| crate::files::table::Thing::parse(s)).filter_map(|x| Some(json!({"id": x.id(), "title": crate::files::table::title(w, ctx.data, q.lang, c, &x)?}))).collect::<Vec<_>>()); v }).collect::<Vec<_>>()).unwrap_or_default(), "pending": t.map(|t| t.pending.iter().map(pending).collect::<Vec<_>>()).unwrap_or_default(), "suggestions": talk::suggestions(w, ctx, c, p), "table": crate::files::table::offered(w, ctx.data, q.lang, c, p), "table_most": crate::files::rules(ctx.data).table})
}

fn services(q: &View, c: CountryId) -> Value {
    let rule = &rules(q.d).query;
    let w = q.w;
    let s = &w.country(c).services;
    let me = E::Country(c);
    let mut intel: Vec<Value> = w.country_ids().filter(|x| *x != c).map(|x| (x, s.intel.get(x.i()).copied().unwrap_or(0.0))).filter(|x| x.1 > rule.intel_shown).map(|(x, v)| json!({"country": x, "name": q.name(E::Country(x)), "value": round(v as f64), "focus": s.focus.contains(&x)})).collect();
    intel.sort_by(|a, b| b["value"].as_f64().unwrap_or(0.0).total_cmp(&a["value"].as_f64().unwrap_or(0.0)));
    let agents: Vec<Value> = w.ties.dependents(me).filter(|t| t.kind == TieKind::Agent && tie_known(t, q.v)).filter_map(|t| if let E::Person(p) = t.from { let mut b = q.brief(p); b["strength"] = json!(round(t.strength)); Some(b) } else { None }).chain(crate::hold::posing(w, c).map(|(p, x)| { let mut b = q.brief(p); b["strength"] = json!(round(x)); b })).collect();
    let held: Vec<Value> = w.ties.dependents(me).filter(|t| matches!(t.kind, TieKind::Leverage | TieKind::Funds) && tie_known(t, q.v)).filter_map(|t| if let E::Person(p) = t.from { let mut b = q.brief(p); b["kind"] = json!(tie_id(t.kind)); b["strength"] = json!(round(t.strength)); Some(b) } else { None }).collect();
    json!({"foreign": round(s.foreign), "counter": round(s.counter), "cyber": round(s.cyber), "loyalty": round(s.loyalty), "points": round(s.points), "points_gain": round(s.points_gain), "teams": crate::crew::teams(w, q.d, c), "teams_free": crate::crew::free(w, q.d, c), "focus": s.focus, "intel": intel,
        "reins": crate::oversight::view(w, q.d, c, q.lang), "stations": crate::station::view(w, q.d, c, q.lang),
        "watched": s.watched.iter().map(|x| { let mut b = q.brief(x.0); b["until"] = json!(x.1); b }).collect::<Vec<_>>(), "agents": agents, "held": held,
        "agencies": (0..7u8).map(|i| json!({"id": E::Agency(c, i), "name": q.name(E::Agency(c, i)), "head": agency_head(w, c, i).filter(|p| w.person(*p).employer == Some(E::Agency(c, i))).map(|p| q.brief(p))})).collect::<Vec<_>>(),
        "prisoners": w.people.iter().filter(|p| p.country == c && p.status == LifeStatus::Arrested).map(|p| q.brief(p.id)).collect::<Vec<_>>(),
        "secrets": w.people.iter().flat_map(|p| p.secrets.iter().enumerate().filter(|(_, s)| !s.public && s.known_by.contains(&me)).map(move |(i, s)| (p, i, s))).map(|(p, i, s)| json!({"person": E::Person(p.id), "name": p.called(q.lang), "index": i, "text": q.say(&format!("secret.{}", s.key), &s.args), "severity": round(s.severity), "fake": s.fake})).collect::<Vec<_>>(),
        "pressure": {"strike": round(s.pressure.strike), "protest": round(s.pressure.protest), "support": round(s.pressure.support), "capital_flight": round(s.pressure.capital_flight), "scandal": round(s.pressure.scandal)}})
}

fn media(q: &View, c: CountryId) -> Value {
    let rs = rules(q.d);
    let rule = &rs.query;
    let w = q.w;
    let g = gov(w, c, rs);
    json!(w.country(c).media.iter().enumerate().map(|(i, m)| json!({"id": E::Media(c, i as u8), "name": m.name, "owner": m.owner, "owner_name": m.owner.map(|o| q.name(o)), "views": m.views.map(round), "reach": round(m.reach), "quality": round(m.quality), "independence": round(m.independence), "slant": press::slant_id(press::slant(w, m, &g, rs)),
        "journalists": m.journalists.iter().filter(|j| w.person(**j).active()).map(|j| q.brief(*j)).collect::<Vec<_>>(),
        "inquiries": m.inquiries.iter().enumerate().filter(|(_, x)| q.v.omniscient || q.v.country.is_some_and(|a| press::knows_inquiry(w, a, c, x, rs))).map(|(n, x)| json!({"story": n, "journalist": E::Person(x.journalist), "about": x.about, "about_name": q.name(x.about), "op": x.op.map(|o| o.0), "since": x.since, "killed": x.killed, "near": x.evidence > rule.near})).collect::<Vec<_>>()})).collect::<Vec<_>>())
}
