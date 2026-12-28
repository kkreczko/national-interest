use crate::content::Content;
use ni_core::prelude::*;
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
    out["own_country_now"] = json!({
        "growth_a_year": share(m.growth), "inflation": share(m.inflation), "unemployment": share(m.unemployment), "average_pay_a_month": wage(m.wage), "minimum_wage_a_month": wage(m.wage * set("minimum_wage")), "vat": share(set("vat")),
        "support_for_the_government": share(co.politics.approval), "months_to_election": co.politics.next_election.map(|q| q.months_since(w.date)), "what_people_worry_about": co.society.issues.iter().take(4).map(|i| d.text(lang, &i.0)).collect::<Vec<_>>(),
        "bills_before_parliament": co.politics.bills.iter().filter(|b| b.stage == BillStage::Debate).map(|b| b.title.clone()).collect::<Vec<_>>(), "laws_of_the_last_months": co.politics.laws.iter().rev().filter(|l| !l.repealed && w.date.months_since(l.date) <= r.months).take(r.laws).map(|l| l.title.clone()).collect::<Vec<_>>(),
    });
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
        out["agreements_with_the_state_of_the_leader"] = json!(w.diplomacy.treaties.iter().filter(|t| t.members.contains(&actor) && t.members.contains(&x.country) && t.until.is_none_or(|u| u > w.date)).map(|t| t.name.clone().unwrap_or_else(|| d.text(lang, &format!("treaty.{}", ni_nations::diplomacy::kind_id(t.kind))).to_string())).collect::<Vec<_>>());
        out["blocs_shared_with_the_state_of_the_leader"] = json!(co.blocs.iter().filter(|b| w.country(actor).in_bloc(b)).collect::<Vec<_>>());
    }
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

pub fn question(e: &Engine, actor: CountryId, who: PersonId, lang: &str, history: &[Turn], said: &str) -> (Request, Value) {
    let actions = ni_people::talk_actions(&e.world, &e.ctx(), actor, who);
    let r = &Content::of(&e.data).talk;
    (prompts::talk(lang, &knowledge(e, actor, who), &history[history.len().saturating_sub(r.turns)..], said, &actions, r.answer), actions)
}

#[derive(Default)]
pub struct Heard { pub pending: Vec<Value>, pub refused: Vec<Value> }
impl Heard {
    fn add(&mut self, e: &Engine, actor: CountryId, action: &str, params: Value, summary: String) {
        match e.preview(&Command::new(actor, Source::Player, action, params.clone())) {
            Ok(_) => self.pending.push(json!({"action": action, "params": params, "summary": summary})),
            Err(why) => self.refused.push(json!({"summary": summary, "why": why})),
        }
    }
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
    if let Some(at) = answer["threat"].as_str().filter(|t| *t != "none") {
        out.add(e, actor, "people.threaten", json!({"person": person, "text": said, "against": if at == "family" { "relative" } else { "person" }, "demand": "support"}), named("pending.people.threaten"));
    }
    for p in answer["leader_promised"].as_array().unwrap_or(&empty).iter().take(r.promises) {
        let (quote, order) = (p["quote"].as_str().unwrap_or_default(), p["order"].as_str().unwrap_or_default());
        if order.trim().is_empty() || !crate::reader::found(quote, said, Content::of(&e.data)) { continue; }
        let summary = named("pending.politics.promise").replace("{what}", crate::reader::bare(quote));
        let read = e.query(Viewer { country: Some(actor), omniscient: true }, "politics.draft", &json!({"text": order})).ok().filter(|v| v["problem"].is_null() && v["ops"].as_array().is_some_and(|o| !o.is_empty()));
        match read { Some(v) => out.add(e, actor, "politics.promise", json!({"person": person, "ops": v["ops"]}), summary), None => out.refused.push(json!({"summary": summary, "why": "no change of the law was found in this promise"})) }
    }
    out
}
