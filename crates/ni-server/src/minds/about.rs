use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn person(v: &Value) -> Option<PersonId> { match v.as_str()?.parse() { Ok(EntityRef::Person(p)) => Some(p), _ => None } }
fn movement<'a>(w: &'a World, o: &Candidate) -> Option<&'a ni_core::model::conflict::Movement> { w.conflict.get(o.params["movement"].as_u64()? as u32) }

pub fn facts(e: &Engine, me: CountryId, o: &Candidate) -> BTreeMap<&'static str, Value> {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let name = |x: EntityRef| w.name(d, x, lang);
    let mut out = BTreeMap::new();
    if let Some(p) = o.params.as_object().into_iter().flatten().find_map(|x| person(x.1)) {
        let x = w.person(p);
        let post = x.office.map(|q| d.text(lang, &format!("office.{}", q.id())).to_string());
        out.insert("who_that_is", json!({"country": name(EntityRef::Country(x.country)), "post": post.unwrap_or_else(|| "none".into())}));
    }
    if let Some(m) = movement(w, o) {
        let seen = ni_conflict::seen(w, &e.ctx(), Viewer { country: Some(me), omniscient: false }, m);
        out.insert("the_conflict", json!({"rebels": seen["name"], "of_what_kind": seen["band_text"], "they_fight": name(EntityRef::Country(m.against())), "state_of_the_conflict": seen["phase_text"], "months": m.opened.map(|x| w.date.months_since(x)), "their_fighters_as_our_services_judge": seen["fighters"], "share_of_the_country_they_hold": seen["held"], "killed_in_the_last_twelve_months": seen["toll"]}));
    }
    if o.action == "nations.demand" {
        let p = &o.params;
        let place = p["region"].as_str().and_then(|x| x.parse::<EntityRef>().ok()).map(name);
        let third = p["third"].as_str().and_then(|x| d.find_country(x)).map(|x| name(EntityRef::Country(x)));
        let them = p["country"].as_str().and_then(|x| d.find_country(x));
        let quarrels: Vec<String> = w.conflict.disputes.iter().filter(|q| q.kind != "backing" && (q.by == me && Some(q.holder) == them || Some(q.by) == them && q.holder == me)).map(|q| format!("{}{}", d.text(lang, &format!("conflict.quarrel.{}", q.kind)), q.region.map_or(String::new(), |r| format!(": {}", name(EntityRef::Region(r)))))).collect();
        if !quarrels.is_empty() { out.insert("our_disputes_with_them", json!(quarrels)); }
        out.insert("the_ultimatum", json!({"threatened_with": p["means"].as_str().map(|x| d.text(lang, &format!("means.{x}")).to_string()), "months_to_answer": p["months"], "region": place, "third_state": third}));
    }
    out
}

pub fn abroad(e: &Engine, me: CountryId, options: &[Candidate]) -> BTreeSet<CountryId> {
    let (w, d) = (&e.world, &e.data);
    options.iter().filter_map(|o| o.params["country"].as_str().and_then(|k| d.find_country(k)).or_else(|| o.params.as_object().into_iter().flatten().find_map(|x| person(x.1)).map(|p| w.person(p).country)).or_else(|| movement(w, o).map(|m| m.against()))).filter(|c| *c != me && w.country(*c).alive()).collect()
}

pub fn widen(e: &Engine, me: CountryId, report: &mut Value, options: &[Candidate]) {
    let (w, ctx, lang) = (&e.world, e.ctx(), &e.world.settings.lang);
    let Some(list) = report["countries"].as_array_mut() else { return };
    let near = &ni_nations::power::neighbors(w)[me.i()];
    for c in abroad(e, me, options) {
        let name = w.name(&e.data, EntityRef::Country(c), lang);
        if !list.iter().any(|x| x["name"] == json!(name)) { list.push(ni_nations::known(w, &ctx, near, me, c)); }
    }
}

pub fn outcome(e: &Engine, seat: CountryId, open: bool, decision: u32) -> Vec<String> {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let mut out: Vec<String> = w.ops.iter().filter(|o| !open && o.actor == seat && w.minds.behind_cause(o.cause) == Some(decision)).map(|o| {
        let note = match o.status { OpStatus::Succeeded => format!("opres.{}.ok", o.kind), OpStatus::Failed => format!("opres.{}.fail", o.kind), OpStatus::Aborted => "minds.op.aborted".into(), _ => "minds.op.running".into() };
        format!("{}: {}", d.text(lang, &format!("op.{}", o.kind)), d.text(lang, o.params["note"].as_str().unwrap_or(&note)))
    }).collect();
    for x in w.events.iter().rev().filter(|x| (if open { x.visibility == Visibility::Public } else { x.visible_to(seat) }) && w.minds.behind_event(x) == Some(decision)) {
        let line = w.render(d, lang, &format!("event.{}.title", x.key), &x.args);
        if !out.contains(&line) { out.push(line); }
    }
    out.truncate(MindRules::of(d).outcomes);
    out
}
