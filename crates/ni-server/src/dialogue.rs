use crate::{affairs, content::Content, laid::{self, Table}};
use ni_core::{laws::LawOp, prelude::*};
use ni_llm::{Request, Turn, prompts};

fn priced(v: &mut Value, rate: f64, code: &str) {
    match v {
        Value::String(s) if s.contains('¤') => *s = s.split('¤').enumerate().map(|(i, x)| match x.parse::<f64>() { Ok(n) if i % 2 == 1 => format!("{:.2} million {code}", n * rate), _ => x.to_string() }).collect(),
        Value::Array(a) => a.iter_mut().for_each(|x| priced(x, rate, code)),
        Value::Object(o) => o.values_mut().for_each(|x| priced(x, rate, code)),
        _ => {}
    }
}
fn address(r: Regime, office: Option<Office>) -> &'static str {
    match r {
        Regime::AbsoluteMonarchy => "address.monarch",
        Regime::Presidential => "address.president",
        Regime::Parliamentary | Regime::ConstitutionalMonarchy => "address.prime_minister",
        Regime::SemiPresidential if office == Some(Office::HeadOfGovernment) => "address.prime_minister",
        Regime::SemiPresidential => "address.president",
        _ => "address.leader",
    }
}
fn share(x: f64) -> String { format!("{:.1}%", 100.0 * x) }
fn hundredth(x: f64) -> String { format!("{:.0} of 100", 100.0 * x) }

pub const TOPICS: [(&str, &str); 28] = [("growth_a_year", "growth"), ("inflation", "inflation"), ("unemployment", "unemployment"), ("support_for_the_government", "approval"), ("average_pay_a_month", "wage"), ("pay_after_prices", "real_wage/mid"), ("debt_to_gdp", "debt_gdp"), ("health_of_the_people", "health"), ("education", "education"), ("crime", "crime"), ("stability", "stability"), ("trust_in_the_state", "trust"), ("mood", "mood"), ("unrest", "unrest"), ("interest_on_new_debt", "bond_yield"),
    ("wait_for_planned_treatment", "hospital_wait"), ("people_waiting", "hospital_wait"), ("deaths_a_year_that_good_care_would_have_prevented", "avoidable_deaths"), ("doctors_per_1000_people", "medical_staff"), ("prisoners", "prisoners"), ("prisoners_for_100_places", "prison_crowding"), ("months_a_case_waits_in_court", "court_backlog"),
    ("part_of_the_money_it_asks_for_that_lenders_give", "funding"), ("shortfall_of_the_budget_to_gdp", "balance_gdp"), ("seats_of_the_ruling_parties", "coalition"), ("seats_needed_for_a_majority", "majority"), ("strongest_reason_to_leave", "coalition"), ("speaks_for_leaving", "coalition")];
pub fn topic(d: &GameData, path: &str) -> Option<String> { let key = path.split('.').nth(1)?; TOPICS.iter().find(|t| t.0 == key).map(|t| t.1.to_string()).filter(|t| d.concepts.find(t).is_some()) }

fn past(co: &Country, key: &str, months: usize) -> Option<f64> { let h = co.history.get(key)?; h.len().checked_sub(months + 1).map(|i| f64::from(h[i])) }
pub fn moving(e: &Engine, c: CountryId, now: f64, before: impl Fn(&Country, usize) -> Option<f64>, show: impl Fn(f64) -> String) -> Value {
    let r = &Content::of(&e.data).facts;
    let co = e.world.country(c);
    let long = co.history.get("cpi").map_or(0, |h| h.len().saturating_sub(1)).min(r.months);
    let mut v = json!({"now": show(now)});
    if let Some(x) = Some(long).filter(|n| *n >= r.least).and_then(|n| before(co, n)) {
        let (a, b) = (show(now), show(x));
        v["before"] = json!(b);
        v["months_between"] = json!(long);
        v["trend"] = json!(if a == b { "steady" } else { crate::grounds::moved(now, x, r.steady) });
    }
    v
}
pub fn figures(e: &Engine, c: CountryId, wage: impl Fn(f64) -> String + Copy) -> Value {
    let co = e.world.country(c);
    let m = &co.econ.m;
    let of = |key: &'static str, now: f64, show: fn(f64) -> String| moving(e, c, now, move |co, n| past(co, key, n), show);
    let real = |co: &Country, n: usize| Some((m.wage / past(co, "wage", n)?) / (m.cpi / past(co, "cpi", n)?) - 1.0);
    let mut pay = json!({"now": wage(m.wage)});
    let long = co.history.get("cpi").map_or(0, |h| h.len().saturating_sub(1)).min(Content::of(&e.data).facts.months);
    if let Some(x) = Some(long).filter(|n| *n >= Content::of(&e.data).facts.least).and_then(|n| real(co, n)) {
        pay = json!({"change": format!("{:+.1}%", 100.0 * x), "over_months": long, "trend": if x.abs() < Content::of(&e.data).facts.steady / 2.0 { "steady" } else if x > 0.0 { "up" } else { "down" }});
    }
    json!({
        "growth_a_year": of("growth", m.growth, share), "inflation": of("inflation", m.inflation, share), "unemployment": of("unemployment", m.unemployment, share), "average_pay_a_month": moving(e, c, m.wage, |co, n| past(co, "wage", n), wage), "pay_after_prices": pay,
        "support_for_the_government": of("approval", co.politics.approval, share), "debt_to_gdp": moving(e, c, m.debt / m.gdp.max(1e-9), |co, n| Some(past(co, "debt", n)? / past(co, "gdp", n)?.max(1e-9)), share), "interest_on_new_debt": of("bond_yield", m.bond_yield, share),
        "health_of_the_people": of("health", co.society.health, hundredth), "education": of("education", co.society.education, hundredth), "crime": of("crime", co.society.crime, hundredth), "stability": of("stability", co.politics.stability, hundredth), "trust_in_the_state": of("trust", co.society.trust, hundredth), "mood": of("mood", co.society.mood, hundredth),
    })
}

pub fn knowledge(e: &Engine, actor: CountryId, who: PersonId) -> Value {
    let (w, d, ctx) = (&e.world, &e.data, e.ctx());
    let (lang, r) = (w.settings.lang.as_str(), &Content::of(d).talk);
    let x = w.person(who);
    let co = w.country(x.country);
    let m = &co.econ.m;
    let mut out = ni_people::persona(w, &ctx, Viewer { country: Some(actor), omniscient: false }, who);
    let local = |v: f64| format!("{:.1} billion {}", v * co.currency.per_usd / 1000.0, co.currency.code);
    let wage = |v: f64| format!("{:.0} {}", v * co.currency.per_usd, co.currency.code);
    let set = |k: &str| d.find_policy(k).map_or(0.0, |p| co.enacted(d, p));
    out["today"] = json!(format!("{}-{:02}", w.date.year(), w.date.month()));
    let mut now = json!({
        "minimum_wage_a_month": wage(m.wage * set("minimum_wage")), "vat": share(set("vat")), "months_to_election": co.politics.next_election.map(|q| q.months_since(w.date)), "what_people_worry_about": co.society.issues.iter().take(4).map(|i| d.text(lang, &i.0)).collect::<Vec<_>>(),
        "bills_before_parliament": co.politics.bills.iter().filter(|b| b.stage == BillStage::Debate).map(|b| b.title.clone()).collect::<Vec<_>>(), "laws_of_the_last_months": co.politics.laws.iter().rev().filter(|l| !l.repealed && w.date.months_since(l.date) <= r.months).take(r.laws).map(|l| l.title.clone()).collect::<Vec<_>>(),
    });
    if let (Some(a), Value::Object(b)) = (now.as_object_mut(), figures(e, x.country, wage)) { a.extend(b); }
    out["own_country_now"] = now;
    let lead = x.country != actor && (co.politics.leader() == who || matches!(x.office, Some(Office::HeadOfState | Office::HeadOfGovernment | Office::Foreign)));
    if x.country == actor && matches!(x.office, Some(Office::Finance | Office::HeadOfGovernment | Office::Economy | Office::CentralBankGovernor | Office::OppositionLeader)) {
        let mut taxes: Vec<_> = co.econ.x.budget.revenue.iter().collect();
        let mut costs: Vec<_> = co.econ.x.budget.spending.iter().collect();
        for v in [&mut taxes, &mut costs] { v.sort_by(|a, b| b.year.total_cmp(&a.year)); v.truncate(r.lines); }
        out["budget"] = json!({"revenue_a_year": local(m.revenue), "spending_a_year": local(m.spending), "balance_to_gdp": share((m.revenue - m.spending) / m.gdp.max(1e-9)), "debt_to_gdp": share(m.debt / m.gdp.max(1e-9)), "largest_revenue_a_year": taxes.iter().map(|b| json!([d.text(lang, &format!("budget.{}", b.key)), local(b.year)])).collect::<Vec<_>>(), "largest_spending_a_year": costs.iter().map(|b| json!([d.text(lang, &format!("budget.{}", b.key)), local(b.year)])).collect::<Vec<_>>()});
    }
    if let (true, Some(f)) = (x.country == actor, x.office.and_then(field_of)) { out["own_post"] = ni_cabinet::briefing(w, &ctx, x.country, f, who); }
    if lead {
        let mut b = ni_nations::briefing(w, &ctx, x.country);
        if let Some(v) = b["countries"].as_array_mut() { v.truncate(r.states); }
        let mut state = json!({});
        for k in ["economy", "military", "countries", "wars", "threats", "blocs", "our_recent_moves"] { state[k] = b[k].take(); }
        out["own_state"] = state;
        out["agreements_with_the_state_of_the_leader"] = json!(w.diplomacy.treaties.iter().filter(|t| t.members.contains(&actor) && t.members.contains(&x.country) && t.until.is_none_or(|u| u > w.date)).map(|t| ni_nations::diplomacy::title(d, lang, t)).collect::<Vec<_>>());
        out["blocs_shared_with_the_state_of_the_leader"] = json!(co.blocs.iter().filter(|b| w.country(actor).in_bloc(b)).collect::<Vec<_>>());
    }
    out["government_now"] = ni_politics::briefing(w, d, lang, x.country);
    if let Some(i) = x.party { let v = ni_politics::place(w, d, lang, x.country, i); if !v.is_null() { out["own_place_in_the_coalition"] = v; } }
    for (k, v) in [("hospitals", affairs::hospitals(e, x.country, lang)), ("prisons", affairs::prisons(e, x.country)), ("public_debt", affairs::purse(e, x.country))] { if !v.is_null() { out[k] = v; } }
    if let Some(p) = x.party.and_then(|i| co.politics.parties.get(i as usize)) { out["own_party"] = json!({"polls": share(p.polls), "seats": p.seats, "relation_with_the_government": (p.relation * 100.0).round() / 100.0}); }
    let firm = match x.employer { Some(EntityRef::Firm(f)) => Some(w.firm(f)), _ => None };
    if let Some(f) = firm { out["own_company"] = json!({"industry": pick(lang, &d.industries[f.industry.i()].name_pl, &d.industries[f.industry.i()].name_en), "revenue_a_year": local(f.revenue_y), "profit_a_year": local(f.profit_y), "debt": local(f.debt), "employees": (f.workers * 1000.0).round()}); }
    let inquiries: Vec<Value> = co.media.iter().flat_map(|o| &o.inquiries).filter(|q| q.journalist == who && !q.killed).map(|q| json!({"about": w.name(d, q.about, lang), "evidence": share(q.evidence), "months": w.date.months_since(q.since)})).collect();
    if x.roles.contains(&Role::Journalist) || x.roles.contains(&Role::Editor) { out["stories_in_work"] = json!(inquiries); }
    let g = w.country(actor);
    if let Some(l) = w.people.get(g.politics.leader().i()) {
        out["talks_to"]["office"] = json!(d.text(lang, address(g.politics.regime, l.office)));
        out["talks_to"]["gender"] = json!(if l.female { "female" } else { "male" });
        out["talks_to"]["system_of_government"] = json!(ni_politics::laws::regime_id(g.politics.regime));
    }
    out["promises_the_leader_made_to_this_person"] = json!(g.politics.pledges.iter().filter(|p| p.who == Some(who)).map(|p| json!({"promise": ni_politics::pledge_text(w, d, lang, actor, &p.what), "months_ago": w.date.months_since(p.made), "state": match p.kept { Some(true) => "kept", Some(false) => "broken", None => "open" }})).collect::<Vec<_>>());
    let earlier: Vec<Value> = w.talks.iter().rev().filter(|t| t.country == actor && t.with == who && t.closed).flat_map(|t| t.lines.iter().rev()).take(r.earlier).map(|l| json!({"who": if l.player { "leader" } else { "you" }, "months_ago": w.date.months_since(l.date), "said": l.text})).collect();
    out["earlier_conversations"] = json!(earlier.into_iter().rev().collect::<Vec<_>>());
    priced(&mut out, g.currency.per_usd, &g.currency.code);
    out
}
fn pick(lang: &str, pl: &str, en: &str) -> String { if lang == "pl" { pl } else { en }.to_string() }

pub fn question(e: &Engine, actor: CountryId, who: PersonId, lang: &str, history: &[Turn], said: &str) -> (Request, Value, Value) { asked(e, actor, who, lang, history, said, &Table::default()) }
pub fn asked(e: &Engine, actor: CountryId, who: PersonId, lang: &str, history: &[Turn], said: &str, table: &Table) -> (Request, Value, Value) {
    let actions = ni_people::talk_actions(&e.world, &e.ctx(), actor, who, &table.files);
    let r = &Content::of(&e.data).talk;
    let mut report = knowledge(e, actor, who);
    report["can_be_asked_of_the_leader"] = json!(laid::requests(e, actor, who, &actions));
    if !table.report.is_empty() { report["on_the_table"] = json!(table.report); }
    (prompts::talk(lang, &report, &history[history.len().saturating_sub(r.turns)..], said, &actions, &offers(e, actor, who), r.answer), actions, report)
}

pub fn speaks_for_state(w: &World, actor: CountryId, who: PersonId) -> bool { let x = w.person(who); x.country != actor && (w.country(x.country).politics.leader() == who || matches!(x.office, Some(Office::HeadOfState | Office::HeadOfGovernment | Office::Foreign))) }
fn offers(e: &Engine, actor: CountryId, who: PersonId) -> Value {
    if !speaks_for_state(&e.world, actor, who) { return Value::Null; }
    let options = |k: &str| e.actions().find(|a| a.id == "nations.demand").and_then(|a| a.params.iter().find(|p| p.id == k)).map(|p| if let ParamKind::Choice { options } = &p.kind { options.clone() } else { vec![] }).unwrap_or_default();
    json!({"demand": options("demand"), "means": options("means")})
}
fn region_named(e: &Engine, c: CountryId, said: &str) -> Option<RegionId> {
    let stem = Content::of(&e.data).law.stem;
    e.world.country(c).regions.iter().map(|r| r.id).find(|r| ["pl", "en"].iter().any(|l| crate::reader::found(&e.world.name(&e.data, EntityRef::Region(*r), l), said, Content::of(&e.data))) || said.eq_ignore_ascii_case(&EntityRef::Region(*r).to_string()) && stem > 0)
}

#[derive(Default)]
pub struct Heard { pub offered: Value, pub pending: Vec<Value>, pub refused: Vec<Value> }
impl Heard {
    fn add(&mut self, e: &Engine, actor: CountryId, action: &str, params: Value, summary: String) {
        match e.preview(&Command::new(actor, Source::Player, action, params.clone())) {
            Ok(_) => self.pending.push(json!({"action": action, "params": params, "summary": summary})),
            Err(why) => self.refused.push(json!({"summary": summary, "why": why})),
        }
    }
}
pub fn ultimatum(e: &Engine, actor: CountryId, who: PersonId, lang: &str, said: &str) -> Option<Value> {
    let low = said.to_lowercase();
    if !speaks_for_state(&e.world, actor, who) || !Content::of(&e.data).talk.ultimatum.split('|').any(|k| low.contains(k)) { return None; }
    let there = e.world.person(who).country;
    let country = e.world.name(&e.data, EntityRef::Country(there), lang);
    let plan = e.query(Viewer { country: Some(actor), omniscient: true }, "politics.plan", &json!({"text": format!("Ultimatum, {country}: {}", said.replace(['.', '!', '?', ';', '\n'], ","))})).ok()?;
    let mut params = plan["points"].as_array()?.iter().flat_map(|p| p["actions"].as_array().into_iter().flatten()).find(|a| a["action"] == "nations.demand")?["params"].clone();
    params["country"] = json!(EntityRef::Country(there));
    let mut out = Heard::default();
    out.add(e, actor, "nations.demand", params, e.data.text(lang, "pending.nations.demand").replace("{country}", &country).replace("{what}", said));
    out.pending.pop()
}
pub fn settle(e: &Engine, actor: CountryId, who: PersonId, lang: &str, said: &str, actions: &Value, answer: &Value) -> Heard {
    let r = &Content::of(&e.data).talk;
    let mut out = Heard::default();
    let empty = vec![];
    for c in answer["commitments"].as_array().unwrap_or(&empty).iter().take(r.commitments) {
        if let Some((action, mut params)) = prompts::commitment(actions, c) {
            for k in ["amount", "budget"] { if let Some(x) = params[k].as_f64() { params[k] = json!(x / e.world.country(actor).currency.per_usd.max(1e-9)); } }
            out.add(e, actor, &action, params, c["summary"].as_str().unwrap_or_default().to_string());
        }
    }
    let person = json!(EntityRef::Person(who));
    let named = |k: &str| e.data.text(lang, k).replace("{who}", &e.world.person(who).called(lang));
    let real = |x: &Value| crate::reader::found(x["quote"].as_str().unwrap_or_default(), said, Content::of(&e.data));
    let demanded = answer["leader_demands"].as_array().unwrap_or(&empty).iter().find(|x| real(x));
    if let Some(x) = demanded {
        let there = e.world.person(who).country;
        let mut p = json!({"country": EntityRef::Country(there), "demand": x["demand"], "means": x["means"], "months": x["months"].as_f64().unwrap_or(3.0).clamp(1.0, 12.0).round()});
        for k in ["object", "third"] { if let Some(t) = x[k].as_str().map(str::trim).filter(|t| !t.is_empty()) { p[k] = json!(t); } }
        if x["demand"] == "cede_region" { if let Some(r) = region_named(e, there, x["object"].as_str().unwrap_or_default()) { p["region"] = json!(EntityRef::Region(r)); } }
        let country = e.world.name(&e.data, EntityRef::Country(there), lang);
        out.add(e, actor, "nations.demand", p, e.data.text(lang, "pending.nations.demand").replace("{country}", &country).replace("{what}", x["quote"].as_str().unwrap_or_default()));
    }
    let paid = |p: &Value| p["action"] == "people.deal" && p["params"]["amount"].as_f64().is_some_and(|a| a > 0.0);
    if let Some(x) = answer["leader_offers"].as_array().unwrap_or(&empty).iter().find(|x| real(x) && x["amount"].as_f64().is_some_and(|a| a > 0.0)).filter(|_| !out.pending.iter().any(paid)) {
        out.offered = json!(x["amount"].as_f64().unwrap_or(0.0) / e.world.country(actor).currency.per_usd.max(1e-9));
    }
    if let Some(at) = answer["threat"].as_str().filter(|t| *t != "none" && demanded.is_none()) {
        out.add(e, actor, "people.threaten", json!({"person": person, "text": said, "against": if at == "family" { "relative" } else { "person" }, "demand": "support"}), named("pending.people.threaten"));
    }
    for p in answer["leader_promised"].as_array().unwrap_or(&empty).iter().take(r.promises) {
        let (quote, order) = (p["quote"].as_str().unwrap_or_default(), p["order"].as_str().unwrap_or_default());
        if order.trim().is_empty() || !crate::reader::found(quote, said, Content::of(&e.data)) { continue; }
        let read = e.query(Viewer { country: Some(actor), omniscient: true }, "politics.draft", &json!({"text": order})).ok().filter(|v| v["problem"].is_null() && v["ops"].as_array().is_some_and(|o| !o.is_empty()));
        let summary = vowed(e, actor, who, lang, crate::reader::bare(quote), read.as_ref().map_or(&Value::Null, |v| &v["ops"]));
        match read { Some(v) => out.add(e, actor, "politics.promise", json!({"person": person, "ops": v["ops"]}), summary), None => out.refused.push(json!({"summary": summary, "why": "no change of the law was found in this promise"})) }
    }
    out
}
fn vowed(e: &Engine, actor: CountryId, who: PersonId, lang: &str, what: &str, ops: &Value) -> String {
    let ops: Vec<LawOp> = serde_json::from_value(ops.clone()).unwrap_or_default();
    let party = if ops.is_empty() { None } else { ni_politics::answers_to(&e.world, &e.data, actor, who, &ops) };
    let text = match party {
        Some((i, months)) => e.data.text(lang, "pending.politics.promise_partner").replace("{party}", &e.world.name(&e.data, EntityRef::Party(actor, i), lang)).replace("{n}", &months.to_string()),
        None => e.data.text(lang, "pending.politics.promise").to_string(),
    };
    text.replace("{who}", &e.world.person(who).called(lang)).replace("{what}", what)
}

pub fn vow(e: &Engine, actor: CountryId, who: PersonId, lang: &str, said: &str) -> Option<Value> {
    if e.world.person(who).country != actor { return None; }
    let vows = &Content::of(&e.data).speech.vows;
    let mut out = Heard::default();
    for s in said.split_inclusive(['.', '!', '?', ';', '\n']).filter(|s| !s.contains('?')) {
        let low = s.to_lowercase();
        if !vows.split('|').any(|k| low.contains(k)) { continue; }
        let Some(ops) = e.query(Viewer { country: Some(actor), omniscient: true }, "politics.draft", &json!({"text": s.trim()})).ok().filter(|v| v["problem"].is_null()).map(|v| v["ops"].clone()).filter(|o| o.as_array().is_some_and(|o| !o.is_empty())) else { continue };
        let summary = vowed(e, actor, who, lang, crate::reader::bare(s).trim_end_matches('!'), &ops);
        out.add(e, actor, "politics.promise", json!({"person": EntityRef::Person(who), "ops": ops}), summary);
    }
    if out.pending.is_empty() { None } else { Some(out.pending.remove(0)) }
}

pub fn terms(e: &Engine, actor: CountryId, who: PersonId, lang: &str, said: &str) -> Option<String> {
    let (w, d) = (&e.world, &e.data);
    let (x, low) = (w.person(who), said.to_lowercase());
    if x.country != actor || !Content::of(d).talk.coalition.split('|').any(|k| low.contains(k)) { return None; }
    let i = x.party?;
    let v = ni_politics::place(w, d, lang, actor, i);
    let bonds = v["speaks_for_staying"].as_array()?;
    let first = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let law = first(&v["law_the_party_wants_most"]);
    let fill = |key: &str, reason: &str| d.text(lang, key).replace("{party}", &w.name(d, EntityRef::Party(actor, i), lang)).replace("{reason}", reason);
    let Some(top) = v["strongest_reason_to_leave"].as_str() else {
        let stay = fill("talk.terms.stay", &first(bonds.first().unwrap_or(&Value::Null)));
        return Some(if law.is_empty() { stay } else { format!("{stay} {}", fill("talk.terms.wish", "").replace("{law}", &law)) });
    };
    let keep = ni_politics::KEEP.iter().position(|k| v["what_would_keep_the_party"] == *k).unwrap_or(2);
    let keep = if keep == 0 && law.is_empty() { 2 } else { keep };
    let open = v["promises_still_open"][0]["what"].as_str().unwrap_or_default();
    Some(format!("{} {}", fill("talk.terms.leave", top), fill(&format!("talk.terms.keep.{keep}"), "").replace("{law}", if keep == 1 { open } else { &law })))
}
