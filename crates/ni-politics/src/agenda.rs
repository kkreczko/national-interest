use crate::{government, issue, laws, manifesto, parliament::{self, Offer, Sponsor}, power, reform::{self, Crowd}};
use ni_core::{prelude::*, statute};
use std::collections::BTreeMap;

fn remedies(issue: &str) -> &'static [(&'static str, f64)] {
    match issue.trim_start_matches("issue.") {
        "prices" => &[("vat_food", -0.3), ("tariff_general", -0.3), ("excise_fuel", -0.15)],
        "jobs" => &[("spend_infrastructure", 0.3), ("corporate_tax", -0.15), ("vocational_focus", 0.25), ("business_regulation", -0.2)],
        "incomes" => &[("minimum_wage", 0.12), ("income_tax_low", -0.25), ("child_benefit", 0.25)],
        "health" => &[("spend_health", 0.15), ("public_health", 0.2)],
        "schools" => &[("spend_education", 0.15), ("tuition_fees", -0.15)],
        "crime" => &[("spend_police", 0.2), ("sentencing", 0.2), ("organized_crime_focus", 0.25), ("police_powers", 0.15)],
        "housing" => &[("spend_housing", 0.45)],
        "corruption" => &[("anticorruption", 0.2), ("open_tenders", 0.2), ("merit_service", 0.15), ("lobbying_transparency", 0.25)],
        "migration" => &[("border_control", 0.2), ("immigration", -0.2), ("integration_programs", 0.2)],
        "freedom" => &[("press_freedom", 0.15), ("assembly_rights", 0.15)],
        "war" => &[("spend_military", 0.3)],
        "inequality" => &[("income_tax_high", 0.2), ("social_assistance", 0.25), ("wealth_tax", 0.15)],
        "energy" => &[("subsidy_energy", 0.3), ("spend_infrastructure", 0.2)],
        "works" => &[("upkeep_share", 0.15), ("spend_infrastructure", 0.1)],
        "deficit" => &[("vat", 0.08), ("income_tax_high", 0.12), ("corporate_tax", 0.12), ("public_wages", -0.06), ("subsidy_energy", -0.3), ("audit_large", 0.2), ("retirement_age", 0.12), ("spend_administration", -0.12)],
        _ => &[],
    }
}
#[derive(serde::Deserialize)]
struct Defence { eager: f64, step: f64, least: f64 }
fn guarded(data: &GameData) -> &'static Defence { data.table(|d| serde_json::from_value::<Defence>(d.extra("nations/guard.json").expect("nations/guard.json")).expect("nations/guard.json")) }
pub fn threat(data: &GameData, w: &World, c: CountryId) -> f64 {
    let (Some(g), Some(p)) = (w.diplomacy.guards.get(c.i()), data.find_policy("spend_military")) else { return 0.0 };
    let now = w.country(c).enacted(data, p);
    if now <= 0.0 || g.want <= now { return 0.0; }
    let gap = (g.want / now).ln();
    gap / (gap + guarded(data).eager)
}
pub fn defence(data: &GameData, w: &World, c: CountryId) -> Option<(LawOp, f64)> {
    let k = guarded(data);
    let co = w.country(c);
    let (g, p) = (w.diplomacy.guards.get(c.i())?, data.find_policy("spend_military")?);
    let now = co.enacted(data, p);
    if now <= 0.0 || g.want <= 0.0 { return None; }
    let army = g.army.filter(|a| a[1] > 0.0).map_or(now, |[share, men]| share * co.military.personnel / men);
    let goal = (g.want.clamp((now * (1.0 - k.step)).min(army), now * (1.0 + k.step)) * 10_000.0).round() / 10_000.0;
    let gap = (g.want / now).ln().abs();
    ((goal - now).abs() > k.least).then(|| (LawOp::SetPolicy { policy: "spend_military".into(), value: goal }, gap / (gap + k.eager)))
}
#[derive(Clone, Debug)]
pub struct Idea { pub ops: Vec<LawOp>, pub score: f64, pub issue: Option<String>, pub weight: f64, pub ideology: f64, pub policy: PolicyId }

fn step(data: &GameData, c: &Country, p: PolicyId, by: f64) -> Option<LawOp> {
    let d = &data.policies[p.i()];
    let old = c.enacted(data, p);
    let mut value = (old + by * laws::span(d)).clamp(d.min, d.max);
    value = if d.unit == "bool" { if by > 0.0 { 1.0 } else { 0.0 } } else if d.unit == "years" { if (value - old).abs() < 1.0 { old + by.signum() } else { value.round() } } else { laws::round(value, 4) }.clamp(d.min, d.max);
    ((value - old).abs() > laws::span(d) * 0.02).then(|| LawOp::SetPolicy { policy: d.id.clone(), value })
}
pub fn answers(w: &World, data: &GameData, c: CountryId, issue: &str) -> Vec<LawOp> {
    let co = w.country(c);
    remedies(issue).iter().filter(|(k, _)| !settled(co, k, w.date)).filter_map(|(k, by)| step(data, co, data.find_policy(k)?, *by)).filter(|op| !ni_core::treaty::barred(w, data, c, std::slice::from_ref(op))).collect()
}
pub fn raise(data: &GameData, c: &Country, id: &str, by: f64) -> Option<LawOp> { data.find_policy(id).and_then(|p| step(data, c, p, by)) }
fn budgeted(c: &Country, data: &GameData, share: f64) -> Option<LawOp> {
    let p = data.policy("spend_military");
    let d = &data.policies[p.i()];
    let old = c.enacted(data, p);
    ((share / old.max(1e-4) - 1.0).abs() > 0.03).then(|| LawOp::SetPolicy { policy: d.id.clone(), value: laws::round(share, 4).clamp(d.min, d.max) })
}
fn settled(c: &Country, id: &str, now: Date) -> bool {
    let has = |ops: &[LawOp]| ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == id));
    c.politics.bills.iter().any(|b| has(&b.ops) && (b.stage == BillStage::Debate || now.months_since(b.vote_on) < 24)) || c.politics.laws.iter().rev().take_while(|l| now.months_since(l.date) < 18).any(|l| has(&l.ops))
}
fn discussed(c: &Country, data: &GameData, ops: &[LawOp], now: Date) -> bool {
    let Some(first) = ops.first() else { return true };
    if let LawOp::SetPolicy { policy, .. } = first { return settled(c, policy, now); }
    let key = reform::subject_key(data, first);
    let has = |v: &[LawOp]| v.iter().any(|o| if key.is_empty() { o == first } else { reform::subject_key(data, o) == key });
    c.politics.bills.iter().any(|b| has(&b.ops) && (b.stage == BillStage::Debate || now.months_since(b.vote_on) < 60)) || c.politics.laws.iter().rev().take_while(|l| now.months_since(l.date) < 60).any(|l| has(&l.ops))
}
const STAKES: [&str; 9] = ["power_coal", "power_nuclear", "finance_ind", "real_estate", "oil_refining", "telecom_ind", "steelmaking", "pharma_ind", "coal_mining"];
fn blueprints(c: &Country, data: &GameData, heat: f64) -> Vec<LawOp> {
    let handed = &crate::rules::rules(data).agenda.handed;
    let mut out = vec![];
    for d in &data.book.institutions {
        let Some(now) = c.institutions.list.get(&d.id).map(|i| i.now) else { continue };
        let mut plan = |provider: Provider, funding: Option<Funding>, months: i32, compensation: f64| if provider != now.provider || funding.is_some_and(|f| f != now.funding) { out.push(LawOp::Institution { institution: d.id.clone(), provider: Some(provider), funding: funding.filter(|f| *f != now.funding), access: None, scope: None, months, compensation }); };
        let bold = heat > 0.6 + 0.4 * d.essential;
        if bold || handed.get(&d.id) != Some(&0) {
            plan(Provider::Firms, Some(d.sold), 24, 0.0);
            plan(Provider::Firms, None, 24, 0.0);
            plan(Provider::Nonprofit, None, 24, 0.0);
        }
        plan(Provider::State, Some(d.funding), 12, 0.0);
        plan(Provider::Local, None, 12, 0.0);
        if bold { plan(Provider::Nobody, None, if d.guaranteed { 120 } else { 24 }, if d.guaranteed { 0.6 } else { 0.0 }); }
    }
    for m in &data.book.matters {
        if m.id == "other" || m.price.is_some() || matches!(m.id.as_str(), "wealth" | "immigrants") || m.constitutional && heat < 0.88 { continue; }
        let held = c.measures.iter().any(|x| reform::subject_key(data, &x.op) == format!("matter.{}.{}", m.kind, m.id));
        out.push(match m.kind.as_str() {
            "ban" => LawOp::Ban { subject: m.id.clone(), label: String::new(), on: !held, penalty: Penalty::Fine, enforcement: 0.5, months: if m.demand > 0.4 { 24 } else { 0 } },
            "limit" => { let v = if held { None } else { Some(m.default) }; LawOp::Limit { matter: m.id.clone(), label: String::new(), who: String::new(), min: v.filter(|_| m.side == "min"), max: v.filter(|_| m.side == "max"), on: !held, months: 0 } }
            "levy" => { let mean = Crowd::of(c).mean; LawOp::Levy { base: m.id.clone(), label: String::new(), who: String::new(), rate: if held { 0.0 } else { m.rate }, amount: if held || m.rate > 0.0 { 0.0 } else { m.amount * mean * 12.0 }, above: 0.0 } }
            "benefit" => LawOp::Benefit { who: m.id.clone(), label: String::new(), amount: if held { 0.0 } else { m.amount * Crowd::of(c).mean * if m.id == "all" { 0.4 } else { 1.0 } }, condition: String::new() },
            _ => continue,
        });
    }
    for good in ["alcohol", "cigarettes", "cannabis", "small_arms"] { if data.find_good(good).is_some() { let legal = c.measures.iter().rev().find_map(|m| match &m.op { LawOp::GoodLegality { good: g, legal } if g == good => Some(*legal), LawOp::Ban { subject, on, .. } if subject == good => Some(!on), _ => None }).unwrap_or(!reform::ILLICIT.contains(&good)); out.push(LawOp::Ban { subject: good.into(), label: String::new(), on: legal, penalty: Penalty::Fine, enforcement: 0.5, months: 0 }); } }
    for industry in STAKES {
        let firms = reform::firms_of(c, data, industry);
        if firms.iter().any(|f| f.ownership != Ownership::State) { out.push(LawOp::IndustryRule { industry: industry.into(), rule: Rule::State, compensation: 1.0, months: 0 }); }
        if firms.iter().any(|f| f.ownership == Ownership::State) { out.push(LawOp::IndustryRule { industry: industry.into(), rule: Rule::Private, compensation: 1.0, months: 0 }); }
    }
    out
}
fn domain_of(data: &GameData, op: &LawOp) -> &'static str {
    match op {
        LawOp::Institution { institution, .. } => match data.book.institution(institution).map(|d| d.office.as_str()) { Some("health") => "health", Some("education") => "education", Some("justice") => "rights", Some("economy") => "welfare", Some("finance") => "finance", _ => "security" },
        LawOp::Levy { .. } => "tax", LawOp::Benefit { .. } => "welfare", LawOp::IndustryRule { .. } => "industry", LawOp::Limit { .. } => "labor", _ => "rights",
    }
}
fn reforms(w: &World, data: &GameData, c: CountryId, views: &Views, party: Option<u8>, sense: f64, domain: Option<&str>) -> Vec<Idea> {
    let co = w.country(c);
    if !co.full() || co.institutions.list.is_empty() { return vec![]; }
    let heat = views.iter().map(|x| x.abs()).fold(0.0, f64::max);
    let center = co.politics.center;
    let pull = |v: Views| (0..4).map(|i| v[i] * (0.5 * views[i] + 0.5 * (views[i] - center[i]))).sum::<f64>();
    let mut list: Vec<(f64, LawOp, Option<issue::Live>)> = blueprints(co, data, heat).into_iter().filter(|o| domain.is_none_or(|d| d == domain_of(data, o))).map(|o| (pull(statute::axes(co, data, &o)), o)).filter(|x| x.0 > 0.16).map(|(x, o)| { let live = issue::live(w, data, c, &o); (x * live.as_ref().map_or(1.0, |l| l.share), o, live) }).filter(|x| x.0 > 0.0).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Idea> = vec![];
    for (_, op, live) in list {
        if out.len() >= 4 { break; }
        let ops = vec![op];
        if discussed(co, data, &ops, w.date) || out.iter().any(|x| std::mem::discriminant(&x.ops[0]) == std::mem::discriminant(&ops[0])) { continue; }
        let Ok(ops) = ni_core::laws::validate(w, data, c, &ops) else { continue };
        let ideology = parliament::ideology(w, data, c, &ops, views, party);
        let (share, weight) = live.as_ref().map_or((1.0, 0.0), |l| (l.share, l.weight));
        let score = weight * 1.6 * sense + 0.45 * ideology * share * (0.5 + 0.6 * heat) * (1.4 - 0.7 * sense) - laws::fiscal(co, data, &ops).max(0.0) * 12.0 * (0.4 + strain(co)) - 0.12 * laws::size(co, data, &ops);
        if score > 0.05 { out.push(Idea { ops, score, issue: live.and_then(|l| l.issue), weight, ideology, policy: PolicyId(u16::MAX) }); }
    }
    out
}
fn strain(c: &Country) -> f64 { let m = &c.econ.m; let g = m.gdp.max(1.0); let stake = c.econ.x.fiscal.procedure.as_ref().map_or(0.0, |p| p.stake); (((m.spending - m.revenue) / g + stake - 0.03).max(0.0) * 10.0 + (m.debt / g - 0.9).max(0.0) * 0.6).min(1.0) }

fn guard(w: &World, data: &GameData, c: CountryId, views: &Views, party: Option<u8>, sense: f64) -> Option<Idea> {
    let co = w.country(c);
    let on = |ops: &[LawOp]| ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == "spend_military"));
    if co.forces.plan.as_ref().is_some_and(|f| f.until > w.date) { return None; }
    if co.politics.bills.iter().any(|b| on(&b.ops) && (b.stage == BillStage::Debate || w.date.months_since(b.vote_on) < 6)) || co.politics.laws.iter().rev().take_while(|l| w.date.months_since(l.date) < 11).any(|l| on(&l.ops)) { return None; }
    let (op, weight) = defence(data, w, c)?;
    let ops = vec![op];
    let ideology = parliament::ideology(w, data, c, &ops, views, party);
    let score = weight * 1.6 * sense + ideology * (1.4 - 0.6 * sense) - laws::fiscal(co, data, &ops) * 40.0 * strain(co) * (0.3 + 0.7 * sense);
    Some(Idea { ops, score, issue: Some("issue.threat".into()), weight, ideology, policy: data.policy("spend_military") })
}
pub fn ideas(w: &World, data: &GameData, c: CountryId, views: &Views, party: Option<u8>, sense: f64, domain: Option<&str>) -> Vec<Idea> {
    let co = w.country(c);
    let tight = strain(co);
    let mut out: Vec<Idea> = vec![];
    let mut push = |p: PolicyId, by: f64, issue: Option<&(String, f64)>| {
        let d = &data.policies[p.i()];
        if domain.is_some_and(|x| x != d.domain) || out.iter().any(|x| x.policy == p) || settled(co, &d.id, w.date) { return; }
        let Some(op) = step(data, co, p, by) else { return };
        let ops = vec![op];
        if ni_core::treaty::barred(w, data, c, &ops) { return; }
        let ideology = parliament::ideology(w, data, c, &ops, views, party);
        let weight = issue.map_or(0.0, |x| x.1);
        let score = weight * 1.6 * sense + ideology * (1.4 - 0.6 * sense) - laws::fiscal(co, data, &ops) * 40.0 * tight * (0.3 + 0.7 * sense);
        out.push(Idea { ops, score, issue: issue.map(|x| x.0.clone()), weight, ideology, policy: p });
    };
    let r = prison_rules(data);
    let full = ("issue.prisons".to_string(), r.agenda[0] * (co.society.prisons.tension(r) + r.agenda_spare * co.society.prisons.needless(co.society.crime)).min(1.0));
    let fear = co.society.issues.iter().find(|i| i.0.trim_start_matches("issue.") == "crime").map_or(0.0, |i| i.1);
    if co.society.prisons.ready && full.1 > r.agenda[1] && full.1 > fear { if let Some(p) = data.find_policy("sentencing") { push(p, r.agenda[2], Some(&full)); } }
    let br = bureau_rules(data);
    let level = |k: &str| co.policy(data.policy(k));
    let [pay, office] = co.bureaus.need(br, level("public_wages"), level("spend_administration"));
    for (k, need, by) in [("public_wages", pay, br.agenda[3]), ("spend_administration", office, br.agenda[4])] { if need > br.agenda[2] { push(data.policy(k), by, Some(&("issue.officials".to_string(), need))); } }
    let ur = upkeep_rules(data);
    let worn = ("issue.works".to_string(), ur.agenda[0] * co.neglected()[0].max(0.0));
    if worn.1 > ur.agenda[1] { let (k, by) = if level("upkeep_share") < ur.agenda[4] { ("upkeep_share", ur.agenda[2]) } else { ("spend_infrastructure", ur.agenda[3]) }; push(data.policy(k), by, Some(&worn)); }
    let fr = folk_rules(data);
    let owners = party.map_or(1.0, |i| manifesto::owners(co, data, i));
    let hands = ("issue.hands".to_string(), (co.society.folk.door.case * owners).min(1.0));
    let worry = co.society.issues.iter().find(|i| i.0.trim_start_matches("issue.") == "migration").map_or(0.0, |i| i.1);
    if hands.1 > fr.hands_least && hands.1 > worry { if let Some(p) = data.find_policy("immigration") { if step(data, co, p, fr.hands_step).is_some_and(|op| parliament::ideology(w, data, c, &[op], views, party) > fr.hands_dislike) { push(p, fr.hands_step, Some(&hands)); } } }
    for i in &co.society.issues { for (k, by) in remedies(&i.0) { if let Some(p) = data.find_policy(k) { push(p, *by, Some(i)); } } }
    if tight > 0.1 {
        let deficit = ("issue.deficit".to_string(), tight);
        for (k, by) in remedies(&deficit.0) { if let Some(p) = data.find_policy(k) { push(p, *by, Some(&deficit)); } }
    }
    for (i, d) in data.policies.iter().enumerate() {
        if d.domain == "system" && domain.is_none() { continue; }
        let gap = (manifesto::wanted(co, data, i, views, party) - co.policies[i]) / laws::span(d);
        if gap.abs() * laws::axis_norm(&d.axes) > 0.05 { push(PolicyId(i as u16), gap.clamp(-0.3, 0.3), None); }
    }
    if domain.is_none_or(|x| x == "spending") { if let Some(idea) = guard(w, data, c, views, party, sense) { out.retain(|x| x.policy != idea.policy); out.push(idea); } }
    out.extend(reforms(w, data, c, views, party, sense, domain));
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.policy.cmp(&b.policy)));
    out
}
fn choice(list: Vec<Idea>, usual: usize, bold: usize) -> Vec<Idea> {
    let (mut a, mut b) = (0, 0);
    list.into_iter().filter(|x| { let n = if x.policy.0 == u16::MAX { b += 1; b <= bold } else { a += 1; a <= usual }; n }).collect()
}
pub fn title(w: &World, data: &GameData, ops: &[LawOp]) -> String {
    let lang = &w.settings.lang;
    let subject = match ops.first() {
        Some(LawOp::SetPolicy { policy, .. }) => data.find_policy(policy).map(|p| { let d = &data.policies[p.i()]; if lang == "pl" { d.name_pl.clone() } else { d.name_en.clone() } }).unwrap_or_default(),
        Some(LawOp::Program { name, .. }) => name.clone(),
        Some(op) if reform::is_brick(op) => { let t = laws::describe_ops_for(w, data, None, lang, &ops[..1]).remove(0); return t.trim_end_matches('.').to_string(); }
        Some(_) => return laws::describe_ops_for(w, data, None, lang, &ops[..1]).remove(0),
        None => String::new(),
    };
    data.text(lang, "law.title.change").replace("{policy}", &subject)
}
pub fn reaction(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], from: Option<u8>) -> f64 {
    let p = &w.country(c).politics;
    let l = government::lead(p);
    let own = from.is_some_and(|x| p.governing(x));
    (parliament::ideology(w, data, c, ops, &government::lead_views(p), l) * 1.5 + if own { 0.3 } else { -0.2 }).clamp(-0.95, 0.95)
}

pub fn parties(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let p = &co.politics;
    if p.seats_total == 0 || p.bills.iter().filter(|b| b.stage == BillStage::Debate).count() >= 4 { return; }
    let l = government::lead(p);
    let scale = if co.full() { 1.0 } else { 0.25 } * if p.regime.democratic() { 1.0 } else { 0.35 };
    let n = p.parties.len();
    let mut ready = vec![];
    for i in 0..n {
        let p = &mut w.country_mut(c).politics;
        let total = p.seats_total as f64;
        let q = &mut p.parties[i];
        if Some(i as u8) == l || q.banned || q.seats == 0 { continue; }
        let share = q.seats as f64 / total;
        q.initiative += scale * (0.03 + 0.14 * share + 0.03 * (-q.relation).max(0.0));
        if q.initiative >= 1.0 { q.initiative = 0.0; ready.push(i as u8); }
    }
    for i in ready {
        let v = w.country(c).politics.parties[i as usize].views;
        let list = ideas(w, ctx.data, c, &v, Some(i), 0.6, None);
        let best: Vec<Idea> = choice(list.into_iter().filter(|x| x.score > 0.05).collect(), 3, 3);
        let Some(k) = ctx.rng("politics.initiative", (c.0 as u64) << 8 | i as u64).weighted(&best.iter().map(|x| x.score).collect::<Vec<_>>()) else { continue };
        let ops = best[k].ops.clone();
        let stance = reaction(w, ctx.data, c, &ops, Some(i));
        let name = title(w, ctx.data, &ops);
        let text = laws::describe_ops_for(w, ctx.data, Some(c), &w.settings.lang, &ops).join(" ");
        parliament::introduce(w, ctx.data, c, name.clone(), text, ops, vec![], EntityRef::Party(c, i), stance, false);
        if w.country(c).full() { w.emit(Event::new("politics.bill_proposed", 24.0).country(c).entity(EntityRef::Party(c, i)).args(args! {"country" => EntityRef::Country(c), "party" => EntityRef::Party(c, i), "title" => name})); }
    }
}

pub fn office_for(domain: &str) -> Office {
    match domain { "tax" | "finance" | "spending" => Office::Finance, "trade" | "industry" | "labor" | "welfare" => Office::Economy, "education" => Office::Education, "health" => Office::Health, "rights" | "system" => Office::Justice, _ => Office::Interior }
}
fn handle(data: &GameData, op: &LawOp) -> String { match op { LawOp::SetPolicy { policy, .. } => format!("policy:{policy}"), _ => format!("law:{}", reform::subject_key(data, op)) } }
pub fn desk(data: &GameData, ops: &[LawOp]) -> Office {
    match ops.first() {
        Some(LawOp::SetPolicy { policy, .. }) => data.find_policy(policy).map_or(Office::Economy, |p| office_for(&data.policies[p.i()].domain)),
        Some(LawOp::Tariff { .. } | LawOp::Subsidy { .. } | LawOp::PriceControl { .. } | LawOp::ExportBan { .. }) => Office::Economy,
        Some(LawOp::Embargo { .. } | LawOp::Border { .. } | LawOp::Ratify { .. }) => Office::Foreign,
        Some(LawOp::Nationalize { .. } | LawOp::Privatize { .. } | LawOp::Program { .. } | LawOp::CancelProgram { .. }) => Office::Finance,
        Some(LawOp::ChangeRegime { .. } | LawOp::TermLength { .. } | LawOp::BanParty { .. } | LawOp::GoodLegality { .. } | LawOp::Declaration { .. } | LawOp::Amnesty { .. }) => Office::Justice,
        Some(op) => office_for(domain_of(data, op)),
        None => Office::Justice,
    }
}
struct Desk { office: Option<Office>, views: Views, party: Option<u8>, skill: f64 }
fn desks(w: &World, data: &GameData, c: CountryId, lead: u8) -> Vec<Desk> {
    let co = w.country(c);
    let p = &co.politics;
    let mine = government::lead_views(p);
    if !co.played() { return vec![Desk { office: None, views: mine, party: Some(lead), skill: government::cabinet_competence(w, data, c) }]; }
    let mut offices: Vec<Office> = vec![];
    for d in crate::actions::DOMAINS { let o = office_for(d); if !offices.contains(&o) && field_of(o).is_some_and(|f| co.steered(f)) { offices.push(o); } }
    offices.into_iter().map(|o| {
        let party = p.portfolio.iter().find(|x| x.0 == o).map(|x| x.1).or(Some(lead));
        let holder = government::valid(w, c, p.holder(o));
        let line = party.and_then(|i| p.parties.get(i as usize)).map_or(mine, |q| q.views);
        let views = holder.map_or(line, |h| { let x = w.person(h); let bow = 0.35 + 0.5 * x.traits.loyalty; std::array::from_fn(|i| bow * (0.6 * mine[i] + 0.4 * line[i]) + (1.0 - bow) * x.views[i]) });
        Desk { office: Some(o), views, party, skill: government::competence(w, data, c, o) }
    }).collect()
}

pub fn bill_cost(c: &Country, data: &GameData, ops: &[LawOp]) -> f64 { (5.0 + 14.0 * laws::size(c, data, ops)).round() }

fn goals(w: &World, data: &GameData, c: CountryId, idea: &Idea) -> BTreeMap<String, f64> {
    let co = w.country(c);
    let mut v: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |k: &str, x: f64| *v.entry(k.to_string()).or_insert(0.0) += x;
    add("ideology", idea.ideology * 0.6);
    add("stability", idea.weight * 0.6);
    add("survival", idea.weight * 0.35);
    add("wealth", -laws::fiscal(co, data, &idea.ops) * 12.0 * (0.4 + strain(co)));
    if idea.ops.iter().any(reform::is_brick) {
        let part = reform::outlooks(co, data, &idea.ops);
        let x = Crowd::of(co);
        let joy = part.mood.iter().zip(&x.size).map(|(m, s)| m * s).sum::<f64>() / x.all;
        add("survival", joy * if co.politics.regime.democratic() { 2.0 } else { 1.0 });
        add("stability", -reform::chaos(&part) * 0.8);
    }
    for (p, _, _, d) in laws::changes(co, data, &idea.ops) {
        match data.policies[p.i()].id.as_str() {
            "spend_infrastructure" | "spend_research" | "spend_education" | "engineering_focus" | "vocational_focus" | "subsidy_hightech" => add("growth", d * 0.5),
            "corporate_tax" | "business_regulation" | "labor_protection" | "tariff_general" | "capital_controls" => add("growth", -d * 0.35),
            "spend_military" | "conscription" => { add("security", d * 0.5); add("power", d * 0.4); }
            "spend_police" | "border_control" | "cyber_defense" | "organized_crime_focus" | "spend_intelligence" => add("security", d * 0.4),
            "press_freedom" | "judicial_independence" | "election_fairness" | "anticorruption" => { add("prestige", d * 0.3); if !co.politics.regime.democratic() { add("survival", -d * 0.6); } }
            _ => {}
        }
    }
    v
}

pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let (data, date) = (ctx.data, w.date);
    let co = w.country(c);
    let p = &co.politics;
    let mut out = vec![];
    let cand = |action: &str, params: Value, value: &[(&str, f64)], key: &str, args: Args| Candidate { action: action.into(), params, value: value.iter().map(|(k, v)| (k.to_string(), *v)).collect(), key: key.into(), args };
    let to_vote = p.next_election.map_or(99, |n| n.months_since(date));
    let Some(l) = government::lead(p) else { return out };
    let turn = (date.0 + c.0 as i32) % if co.full() { 1 } else { 4 } == 0;
    let own = p.bills.iter().filter(|b| b.stage == BillStage::Debate && b.government >= 1.0).count();

    if p.forming.is_none() && own < 2 && turn {
        let mut list: Vec<Idea> = vec![];
        for x in desks(w, data, c, l) {
            let mut own = ideas(w, data, c, &x.views, x.party, x.skill, None);
            if let Some(o) = x.office { own.retain(|i| desk(data, &i.ops) == o); }
            let most = match (x.office, co.full()) { (Some(_), _) | (None, false) => 2, _ => 4 };
            let barred: Vec<Idea>;
            (barred, own) = own.into_iter().partition(|i| i.ops.iter().any(|o| p.cabinet.shut(&handle(data, o), date)));
            own = choice(own, most, 1);
            own.extend(barred.into_iter().take(1));
            if let Some(op) = co.forces.plan.as_ref().filter(|f| f.until > date).and_then(|f| budgeted(co, data, f.due(date.plus(18).min(f.until)))).filter(|op| x.office.is_none_or(|o| desk(data, std::slice::from_ref(op)) == o) && !settled(co, "spend_military", date)) {
                let id = data.policy("spend_military");
                own.retain(|i| i.policy != id);
                let ideology = parliament::ideology(w, data, c, std::slice::from_ref(&op), &x.views, x.party);
                own.insert(0, Idea { ops: vec![op], score: 1.0, issue: Some("pledge".into()), weight: 0.55, ideology, policy: id });
            }
            if !own.iter().any(|i| i.policy == data.policy("spend_military")) && !p.cabinet.shut("policy:spend_military", date) && x.office.is_none_or(|o| o == office_for("spending")) {
                own.extend(guard(w, data, c, &x.views, x.party, x.skill).filter(|i| i.score > 0.0));
            }
            for g in p.pledges.iter().filter(|x| x.kept.is_none() && x.to.is_none_or(|i| p.governing(i) || p.tenure.accords.contains_key(&i) || p.tenure.backers.contains_key(&i))) {
                if let PledgeKind::Law { ops } = &g.what {
                    if x.office.is_some_and(|o| desk(data, ops) != o) { continue; }
                    let id = match ops.first() { Some(LawOp::SetPolicy { policy, .. }) => match data.find_policy(policy) { Some(p) => p, None => continue }, _ => PolicyId(u16::MAX) };
                    if discussed(co, data, ops, date) || own.len() > 5 || ops.iter().all(|o| parliament::in_force(co, data, o)) { continue; }
                    let ideology = parliament::ideology(w, data, c, ops, &x.views, x.party);
                    let late = 1.0 - (g.due.months_since(date).max(0) as f64 / 48.0).min(1.0);
                    let hold = g.to.filter(|i| p.governing(*i) && p.coalition_seats().saturating_sub(p.parties[*i as usize].seats) < government::majority(p)).or(g.to.filter(|i| p.tenure.backers.contains_key(i))).map_or(0.0, |_| 0.35);
                    own.retain(|i| !crate::once::decides(data, ops, &i.ops));
                    own.insert(0, Idea { ops: ops.clone(), score: 1.0, issue: Some("pledge".into()), weight: 0.2 + 0.4 * late + hold, ideology, policy: id });
                }
            }
            list.extend(own);
        }
        for idea in list {
            let mut decree = laws::decree_cost(co, data, date, &idea.ops);
            let sits = p.seats_total > 0 && p.regime != Regime::AbsoluteMonarchy && decree.is_some_and(|x| x > 0.0);
            let exposures = if co.full() && (decree.is_none() || sits) { ctx.exposure(w, c, &idea.ops) } else { vec![] };
            if sits && parliament::forecast(w, data, c, &idea.ops, Sponsor::GOVERNMENT, &[], &exposures).passes() { decree = None; }
            let hurt: f64 = exposures.iter().filter(|x| matches!(x.target, EntityRef::Group(..))).map(|x| x.magnitude).sum::<f64>() / 10.0;
            let chance = if decree.is_some() { 1.0 } else { parliament::forecast(w, data, c, &idea.ops, Sponsor::GOVERNMENT, &[], &exposures).chance(data, p.seats_total) };
            if chance < 0.2 { continue; }
            let mut value = goals(w, data, c, &idea);
            value.values_mut().for_each(|x| *x *= chance);
            *value.entry("survival".into()).or_insert(0.0) += hurt * 0.8 - decree.unwrap_or(0.0) * 6.0 - (1.0 - chance) * 0.15;
            let name = title(w, data, &idea.ops);
            let key = match idea.issue.as_deref() { Some("pledge") => "why.ai.pledge", Some(_) => "why.ai.issue", None => "why.ai.belief" };
            let a = args! {"title" => name.clone(), "issue" => idea.issue.as_ref().filter(|x| *x != "pledge").map_or(String::new(), |x| format!("#{x}"))};
            out.push(Candidate { action: if decree.is_some() { "politics.decree" } else { "politics.bill" }.into(), params: json!({"title": name, "text": "", "ops": idea.ops}), value, key: key.into(), args: a });
        }
    }
    for b in p.bills.iter().filter(|b| b.stage == BillStage::Debate && b.government >= 1.0) {
        let f = parliament::forecast(w, data, c, &b.ops, Sponsor::of(b), &b.support, &ctx.exposure(w, c, &b.ops));
        if f.passes() { continue; }
        let mut best: Option<(f64, u8)> = None;
        for s in f.parties.iter().filter(|s| s.share < 0.5 && p.parties[s.party as usize].seats > 0 && !b.support.iter().any(|x| x.0 == s.party)) {
            let k = p.parties[s.party as usize].seats as f64 / (0.3 + (0.12 - s.score).max(0.0));
            if best.is_none_or(|x| k > x.0) { best = Some((k, s.party)); }
        }
        let Some((_, party)) = best else { continue };
        if let Some((params, _)) = best_offer(w, ctx, c, b, party) {
            out.push(cand("politics.negotiate", params, &[("ideology", 0.25), ("stability", 0.15), ("survival", 0.15)], "why.ai.votes", args! {"party" => EntityRef::Party(c, party), "title" => b.title.clone()}));
        }
    }
    if p.approval < 0.42 && p.last_address.is_none_or(|d| date.months_since(d) >= 8) {
        let topic = if p.stability < 0.4 { "unity" } else { "reform" };
        out.push(cand("politics.address", json!({"topic": topic}), &[("stability", 0.25), ("survival", 0.3)], "why.ai.approval", args! {}));
    }
    let threat = power::threat(co);
    if threat.risk() > 0.12 {
        let i = (0..4).min_by(|a, b| (p.pillars[*a] - 0.4 * p.pillar_power[*a]).total_cmp(&(p.pillars[*b] - 0.4 * p.pillar_power[*b]))).unwrap_or(0);
        let name = power::pillar_key(p, i);
        let id = name.trim_start_matches("pillar.").to_string();
        out.push(cand("politics.favor", json!({"pillar": id, "budget": 0.002}), &[("survival", 0.5 + 0.4 * threat.risk()), ("wealth", -0.05)], "why.ai.pillar", args! {"pillar" => format!("#{name}")}));
        if let Some(plot) = p.plot.as_ref().filter(|x| x.exposure >= 0.45) {
            let k = power::pillar_key(p, plot.pillar as usize);
            out.push(cand("politics.purge", json!({"pillar": k.trim_start_matches("pillar.")}), &[("survival", 0.9)], "why.ai.plot", args! {"pillar" => format!("#{k}")}));
        }
    }
    if p.regime.needs_majority() && p.forming.is_none() {
        let total = p.seats_total.max(1) as f64;
        let polls: f64 = p.government.coalition.iter().map(|i| p.parties[*i as usize].polls).sum();
        let seats = p.coalition_seats() as f64 / total;
        let spent = p.coalition_seats() < government::majority(p) && (p.tenure.rolled || p.tenure.refused > 0) && to_vote > 6;
        if spent && ctx_ok(w, data, c) { out.push(cand("politics.early_election", json!({}), &[("stability", 0.45), ("power", 0.15 + crate::tenure::gain(p, l))], "why.ai.stuck", args! {})); }
        else if (8..40).contains(&to_vote) && date.months_since(p.government.since) > 12 && polls > seats + 0.05 && p.approval > 0.5 && ctx_ok(w, data, c) { out.push(cand("politics.early_election", json!({}), &[("power", 0.2 + (polls - seats)), ("survival", 0.2), ("stability", -0.15)], "why.ai.polls", args! {})); }
        if p.coalition_seats() < government::majority(p) {
            let ally = (0..p.parties.len()).filter(|i| { let q = &p.parties[*i]; !p.governing(*i as u8) && q.seats > 0 && !q.outcast && !q.banned }).max_by(|a, b| join_will(w, data, c, *a as u8).total_cmp(&join_will(w, data, c, *b as u8)).then(b.cmp(a)));
            let k = &crate::tenure::book(data).w;
            let need = if p.tenure.refused > 0 || crate::tenure::peril(w, data, c) { 1.0 } else if p.tenure.backers.values().any(|b| b.notice.is_none()) { 0.0 } else { k.calm };
            if let Some(i) = ally.filter(|i| need > 0.0 && join_will(w, data, c, *i as u8) > 0.0) { out.push(cand("politics.coalition", json!({"party": EntityRef::Party(c, i as u8), "join": true}), &[("stability", 0.5 * need), ("survival", 0.4 * need), ("ideology", -0.15), ("power", -k.share_out)], "why.ai.majority", args! {"party" => EntityRef::Party(c, i as u8)})); }
        }
    }
    if !p.regime.democratic() && p.revolt > 0.6 && p.emergency.is_none() { out.push(cand("politics.emergency", json!({"months": 6}), &[("survival", 0.6), ("prestige", -0.2)], "why.ai.revolt", args! {})); }
    let fair = co.policy(data.policy("election_fairness"));
    let vote = [Some(to_vote), p.presidency.as_ref().map(|x| x.next.months_since(date))].into_iter().flatten().filter(|x| *x >= 0).min().unwrap_or(99);
    if vote <= 2 && fair < 0.55 && p.regime != Regime::Junta && p.regime != Regime::OneParty && !p.anchors.contains_key("rig") {
        let polls: f64 = p.government.coalition.iter().map(|i| p.parties[*i as usize].polls).sum();
        if polls < 0.55 { out.push(cand("politics.rig", json!({"scale": 0.15}), &[("survival", 0.55), ("power", 0.2), ("prestige", -0.3)], "why.ai.rig", args! {})); }
    }
    out
}

fn ctx_ok(w: &World, data: &GameData, c: CountryId) -> bool { crate::tenure::dissolves(w, data, c).is_ok() }
pub fn join_will(w: &World, data: &GameData, c: CountryId, i: u8) -> f64 {
    let p = &w.country(c).politics;
    let q = &p.parties[i as usize];
    let d = view_distance(&q.views, &government::lead_views(p));
    let doomed = (p.approval - 0.42).min(0.0) * 1.5;
    let will = 0.42 - d * 1.6 + 0.4 * q.relation + doomed + if p.coalition_seats() + q.seats >= government::majority(p) { 0.12 } else { -0.05 };
    if p.regime.needs_majority() { will.min(-crate::tenure::case(w, data, c, i, None).value) } else { will }
}

pub fn wishes(w: &World, data: &GameData, c: CountryId, party: u8) -> Vec<Idea> {
    let v = w.country(c).politics.parties[party as usize].views;
    let mut l = ideas(w, data, c, &v, Some(party), 0.35, None);
    l.retain(|x| x.ideology > 0.0);
    l.sort_by(|a, b| b.ideology.total_cmp(&a.ideology).then(a.policy.cmp(&b.policy)));
    choice(l, 4, 1)
}
pub fn best_offer(w: &World, ctx: &Ctx, c: CountryId, b: &Bill, party: u8) -> Option<(Value, f64)> {
    let data = ctx.data;
    let exposures = ctx.exposure(w, c, &b.ops);
    let co = w.country(c);
    let p = &co.politics;
    let base = |kind: &str| json!({"bill": b.id, "party": EntityRef::Party(c, party), "offer": kind});
    let with = |mut v: Value, k: &str, x: Value| { v[k] = x; v };
    let mut list: Vec<(f64, Value, Offer)> = vec![];
    let views = government::lead_views(p);
    for i in wishes(w, data, c, party) {
        let pain = -parliament::ideology(w, data, c, &i.ops, &views, government::lead(p));
        list.push((pain.max(0.0) + 0.05, with(base("law"), "ops", json!(i.ops)), Offer::Law(i.ops)));
    }
    let share = |r: RegionId| crate::support::regional_share(co, party as usize, r);
    if let Some(r) = co.regions.iter().map(|r| r.id).max_by(|x, y| share(*x).total_cmp(&share(*y)).then(y.cmp(x))) {
        for part in [0.0005, 0.002] { let m = part * co.econ.m.gdp; list.push((0.05 + part * 60.0 * (0.5 + strain(co)), with(with(base("region"), "region", json!(EntityRef::Region(r))), "money", json!(m)), Offer::Region(r, m))); }
    }
    if p.regime.needs_majority() && !p.parties[party as usize].outcast { for o in [Office::Health, Office::Energy, Office::Economy] { list.push((0.35, with(base("office"), "office", json!(o.id())), Offer::Office(o))); } }
    list.into_iter().filter_map(|(pain, v, o)| { let (value, need) = parliament::appraise(w, data, c, b, party, &o, &exposures); (value >= need).then_some((pain, v)) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(x, v)| (v, x))
}
