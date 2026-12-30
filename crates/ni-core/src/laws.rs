use crate::{args, data::GameData, ids::*, model::{Access, Bar, BorderOrder, Country, Date, Event, FREED, Funding, LifeStatus, Ownership, Penalty, Phase, Provider, Regime, Rule, World, insurer_rules, prison_rules}, statute};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LawOp {
    SetPolicy { policy: String, value: f64 },
    Tariff { country: Option<String>, good: Option<String>, rate: f64 },
    Embargo { country: String, good: Option<String>, on: bool },
    ExportBan { good: String, on: bool },
    Border { #[serde(default)] country: Option<String>, matter: String, level: String, #[serde(default)] rate: f64, #[serde(default)] quota: f64 },
    Subsidy { industry: String, rate: f64 },
    GoodLegality { good: String, legal: bool },
    PriceControl { good: String, max_price: Option<f64> },
    Nationalize { firm: FirmId, compensation: f64 },
    Privatize { firm: FirmId, share: f64 },
    Program { name: String, kind: String, target: String, budget: f64, months: i32 },
    CancelProgram { name: String },
    ChangeRegime { regime: Regime },
    TermLength { months: i32 },
    BanParty { party: u8, on: bool },
    Institution { institution: String, #[serde(default)] provider: Option<Provider>, #[serde(default)] funding: Option<Funding>, #[serde(default)] access: Option<Access>, #[serde(default)] scope: Option<f64>, #[serde(default)] months: i32, #[serde(default)] compensation: f64 },
    IndustryRule { industry: String, rule: Rule, #[serde(default = "whole")] compensation: f64, #[serde(default)] months: i32 },
    Ban { subject: String, #[serde(default)] label: String, #[serde(default = "yes")] on: bool, #[serde(default)] penalty: Penalty, #[serde(default = "half")] enforcement: f64, #[serde(default)] months: i32 },
    Levy { base: String, #[serde(default)] label: String, #[serde(default)] who: String, #[serde(default)] rate: f64, #[serde(default)] amount: f64, #[serde(default)] above: f64 },
    Benefit { who: String, #[serde(default)] label: String, #[serde(default)] amount: f64, #[serde(default)] condition: String },
    Limit { matter: String, #[serde(default)] label: String, #[serde(default)] who: String, #[serde(default)] min: Option<f64>, #[serde(default)] max: Option<f64>, #[serde(default = "yes")] on: bool, #[serde(default)] months: i32 },
    Declaration { matter: String, #[serde(default)] label: String, #[serde(default = "yes")] on: bool },
    Amnesty { #[serde(default = "everyone")] who: String, #[serde(default = "whole")] share: f64, #[serde(default)] months: i32 },
}
fn yes() -> bool { true }
fn half() -> f64 { 0.5 }
fn whole() -> f64 { 1.0 }
fn everyone() -> String { "all".into() }
pub const CONDITIONS: [&str; 7] = ["", "work", "school", "children", "poor", "vaccinated", "resident"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Measure { pub op: LawOp, pub since: Date, pub until: Option<Date>, pub cause: CauseId }

pub fn validate(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Result<Vec<LawOp>, String> {
    let good = |g: &String| data.find_good(g).map(|_| ()).ok_or(format!("unknown good {g}"));
    let country = |k: &String| data.find_country(k).filter(|x| *x != c).map(|_| ()).ok_or(format!("unknown country {k}"));
    let finite = |x: f64, lo: f64, hi: f64| if x.is_finite() { Ok(x.clamp(lo, hi)) } else { Err("the value is not a number".to_string()) };
    let co = w.country(c);
    let brick = |kind: &str, id: &String| data.book.matter(kind, id).map(|_| ()).ok_or(format!("unknown subject of the law {id}"));
    let short = |s: &mut String| { let t: String = s.trim().chars().filter(|c| !c.is_control()).take(80).collect(); *s = t; };
    let span = |m: &mut i32| *m = (*m).clamp(0, 480);
    let ops: Vec<LawOp> = ops.iter().cloned().map(|mut op| {
        match &mut op {
            LawOp::SetPolicy { policy, value } => { let p = &data.policies[data.find_policy(policy).ok_or(format!("unknown parameter {policy}"))?.i()]; *value = finite(*value, p.min, p.max)?; if p.unit == "bool" { *value = value.round(); } }
            LawOp::Tariff { country: k, good: g, rate } => { if let Some(k) = k { country(k)?; } if let Some(g) = g { good(g)?; } *rate = finite(*rate, 0.0, 5.0)?; }
            LawOp::Embargo { country: k, good: g, .. } => { country(k)?; if let Some(g) = g { good(g)?; } }
            LawOp::Border { country: k, matter, level, rate, quota } => {
                if let Some(k) = k { country(k)?; }
                *rate = finite(*rate, 0.0, 0.3)?;
                *quota = finite(*quota, 0.0, 5000.0)?;
                let o = w.border_law(data, c, k.as_deref(), matter, level, *rate, *quota)?;
                *rate = o.rate;
                *quota = o.quota;
            }
            LawOp::ExportBan { good: g, .. } | LawOp::GoodLegality { good: g, .. } => good(g)?,
            LawOp::PriceControl { good: g, max_price } => { good(g)?; if let Some(p) = max_price { *p = finite(*p, 0.01, 1e6)?; } }
            LawOp::Subsidy { industry, rate } => { data.find_industry(industry).ok_or(format!("unknown industry {industry}"))?; *rate = finite(*rate, -0.9, 0.9)?; }
            LawOp::Nationalize { firm, compensation: x } | LawOp::Privatize { firm, share: x } => { if firm.country() != c || w.country(c).firms.get(firm.idx()).is_none() { return Err("unknown company".into()); } *x = finite(*x, 0.0, 1.0)?; }
            LawOp::Program { budget, months, .. } => { *budget = finite(*budget, 0.0, 0.2)?; *months = (*months).clamp(1, 480); }
            LawOp::TermLength { months } => *months = (*months).clamp(12, 240),
            LawOp::BanParty { party, .. } => { w.country(c).politics.parties.get(*party as usize).filter(|p| p.dissolved.is_none()).ok_or("unknown party")?; }
            LawOp::CancelProgram { .. } | LawOp::ChangeRegime { .. } => {}
            LawOp::Institution { institution, provider, funding, access, scope, months, compensation } => {
                if !co.institutions.list.contains_key(institution) || data.book.institution(institution).is_none() { return Err(format!("unknown institution {institution}")); }
                if provider.is_none() && funding.is_none() && access.is_none() && scope.is_none() { return Err("the law changes nothing in this institution".into()); }
                if let Some(s) = scope { *s = finite(*s, 0.0, 2.0)?; }
                *compensation = finite(*compensation, 0.0, 1.0)?;
                span(months);
            }
            LawOp::IndustryRule { industry, compensation, months, .. } => { data.find_industry(industry).ok_or(format!("unknown industry {industry}"))?; *compensation = finite(*compensation, 0.0, 1.0)?; span(months); }
            LawOp::Ban { subject, label, enforcement, months, .. } => { if data.find_good(subject).is_none() { brick("ban", subject)?; } short(label); *enforcement = finite(*enforcement, 0.0, 1.0)?; span(months); }
            LawOp::Levy { base, label, who, rate, amount, above } => { brick("levy", base)?; short(label); short(who); *rate = finite(*rate, 0.0, 1.0)?; *amount = finite(*amount, 0.0, 1e7)?; *above = finite(*above, 0.0, 1e12)?; }
            LawOp::Benefit { who, label, amount, condition } => { brick("benefit", who)?; short(label); *amount = finite(*amount, 0.0, 1e6)?; if !CONDITIONS.contains(&condition.as_str()) { return Err(format!("unknown condition {condition}")); } }
            LawOp::Limit { matter, label, who, min, max, months, .. } => { brick("limit", matter)?; short(label); short(who); for x in [min, max].into_iter().flatten() { *x = finite(*x, 0.0, 1e12)?; } span(months); }
            LawOp::Declaration { matter, label, .. } => { brick("declaration", matter)?; short(label); }
            LawOp::Amnesty { who, share, months } => { if !FREED.contains(&who.as_str()) { return Err(format!("unknown group of prisoners {who}")); } *share = finite(*share, 0.0, 1.0)?; *months = (*months).clamp(0, 480); }
        }
        Ok(op)
    }).collect::<Result<Vec<LawOp>, String>>()?;
    Ok(statute::expand(co, data, handover(co, data, ops)))
}
fn handover(co: &Country, data: &GameData, mut ops: Vec<LawOp>) -> Vec<LawOp> {
    for op in &mut ops {
        let LawOp::Institution { institution, months, .. } = &*op else { continue };
        let Some(old) = co.institutions.list.get(institution).filter(|_| institution == "health" && *months == 0).map(|i| i.now) else { continue };
        let market = |x: &crate::model::Setup| x.funding == Funding::Insurance;
        if market(&old) != market(&statute::change(old, op)) && let LawOp::Institution { months, .. } = op { *months = insurer_rules(data).handover; }
    }
    ops
}

pub fn enact(w: &mut World, data: &GameData, c: CountryId, ops: &[LawOp], cause: CauseId) -> Vec<LawOp> {
    let date = w.date;
    let co = w.country_mut(c);
    let mut undo = vec![];
    let slow: Vec<(String, i32)> = ops.iter().filter_map(|o| match o { LawOp::Institution { institution, months, .. } if *months > 0 => data.book.institution(institution).map(|d| (statute::linked(d), *months)), _ => None }).flat_map(|(v, m)| v.into_iter().map(move |p| (p, m))).collect();
    for op in ops {
        let same = |m: &Measure| match (&m.op, op) {
            (LawOp::Tariff { country: a, good: b, .. }, LawOp::Tariff { country: x, good: y, .. }) => a == x && b == y,
            (LawOp::Embargo { country: a, good: b, .. }, LawOp::Embargo { country: x, good: y, .. }) => a == x && b == y,
            (LawOp::Border { country: a, matter: b, .. }, LawOp::Border { country: x, matter: y, .. }) => a == x && b == y,
            (LawOp::ExportBan { good: a, .. }, LawOp::ExportBan { good: b, .. }) | (LawOp::PriceControl { good: a, .. }, LawOp::PriceControl { good: b, .. }) | (LawOp::GoodLegality { good: a, .. }, LawOp::GoodLegality { good: b, .. }) => a == b,
            (LawOp::Subsidy { industry: a, .. }, LawOp::Subsidy { industry: b, .. }) => a == b,
            (LawOp::Program { name: a, .. }, LawOp::Program { name: b, .. } | LawOp::CancelProgram { name: b }) => a == b,
            (LawOp::IndustryRule { industry: a, .. }, LawOp::IndustryRule { industry: b, .. }) => a == b,
            (LawOp::Ban { subject: a, label: x, .. }, LawOp::Ban { subject: b, label: y, .. }) | (LawOp::Limit { matter: a, label: x, .. }, LawOp::Limit { matter: b, label: y, .. }) => a == b && (x == y || a != "other" && (x.is_empty() || y.is_empty())),
            (LawOp::Declaration { matter: a, label: x, .. }, LawOp::Declaration { matter: b, label: y, .. }) => a == b && x == y,
            (LawOp::Levy { base: a, label: x, who: g, .. }, LawOp::Levy { base: b, label: y, who: h, .. }) => a == b && g == h && (a != "other" || x == y),
            (LawOp::Benefit { who: a, label: x, .. }, LawOp::Benefit { who: b, label: y, .. }) => a == b && x == y,
            _ => false,
        };
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = data.find_policy(policy) {
                undo.push(LawOp::SetPolicy { policy: policy.clone(), value: co.enacted(data, p) });
                co.politics.delivery.forget(policy);
                match slow.iter().find(|x| x.0 == *policy) {
                    Some((_, months)) => {
                        let from = co.institutions.phases.iter().rev().find(|x| x.policy == *policy).map_or(co.policies[p.i()], |x| x.to);
                        co.institutions.phases.push(Phase { policy: policy.clone(), from, to: *value, since: date, months: *months, cause });
                    }
                    None => { co.institutions.phases.retain(|x| x.policy != *policy); co.policies[p.i()] = *value; }
                }
            },
            LawOp::Institution { institution, months, .. } => if let Some(i) = co.institutions.list.get_mut(institution) {
                let old = i.now;
                undo.push(LawOp::Institution { institution: institution.clone(), provider: Some(old.provider), funding: Some(old.funding), access: Some(old.access), scope: Some(old.scope), months: 0, compensation: 0.0 });
                i.now = statute::change(old, op);
                if i.now != old { i.before = Some(old); i.since = date; i.until = (*months > 0).then(|| date.plus(*months)); i.cause = Some(cause); }
            },
            LawOp::Amnesty { .. } => {}
            LawOp::Nationalize { .. } | LawOp::Privatize { .. } => co.pending_ops.push((op.clone(), cause)),
            LawOp::ChangeRegime { regime } => { undo.push(LawOp::ChangeRegime { regime: co.politics.regime }); co.politics.regime = *regime; }
            LawOp::TermLength { months } => { undo.push(LawOp::TermLength { months: co.politics.term_months }); co.politics.term_months = *months; }
            LawOp::BanParty { party, on } => { undo.push(LawOp::BanParty { party: *party, on: !on }); co.politics.parties[*party as usize].banned = *on; }
            _ => {
                let old: Vec<LawOp> = co.measures.iter().filter(|m| same(m)).map(|m| co.politics.delivery.full(m)).collect();
                co.measures.retain(|m| !same(m));
                if let LawOp::IndustryRule { industry, rule, compensation, .. } = op { if let Some(id) = data.find_industry(industry) {
                    let take = matches!(rule, Rule::State | Rule::Monopoly);
                    if take || *rule == Rule::Private { for f in co.firms.iter().filter(|f| f.industry == id && !f.bankrupt && (f.ownership == Ownership::State) != take) { co.pending_ops.push((if take { LawOp::Nationalize { firm: f.id, compensation: *compensation } } else { LawOp::Privatize { firm: f.id, share: 1.0 } }, cause)); } }
                } }
                let (lifted, off) = match op.clone() {
                    LawOp::Tariff { country, good, rate } => (rate <= 0.0, LawOp::Tariff { country, good, rate: 0.0 }),
                    LawOp::Embargo { country, good, on } => (!on, LawOp::Embargo { country, good, on: false }),
                    LawOp::Border { country, matter, level, .. } => (level == "open", LawOp::Border { country, matter, level: "open".into(), rate: 0.0, quota: 0.0 }),
                    LawOp::ExportBan { good, on } => (!on, LawOp::ExportBan { good, on: false }),
                    LawOp::PriceControl { good, max_price } => (max_price.is_none(), LawOp::PriceControl { good, max_price: None }),
                    LawOp::Subsidy { industry, rate } => (rate == 0.0, LawOp::Subsidy { industry, rate: 0.0 }),
                    LawOp::GoodLegality { good, legal } => (false, LawOp::GoodLegality { good, legal: !legal }),
                    LawOp::Program { name, .. } => (false, LawOp::CancelProgram { name }),
                    LawOp::IndustryRule { industry, rule, .. } => (matches!(rule, Rule::Normal | Rule::Private), LawOp::IndustryRule { industry, rule: Rule::Normal, compensation: 1.0, months: 0 }),
                    LawOp::Ban { subject, label, on, penalty, enforcement, .. } => (!on, LawOp::Ban { subject, label, on: !on, penalty, enforcement, months: 0 }),
                    LawOp::Levy { base, label, who, rate, amount, .. } => (rate <= 0.0 && amount <= 0.0, LawOp::Levy { base, label, who, rate: 0.0, amount: 0.0, above: 0.0 }),
                    LawOp::Benefit { who, label, amount, .. } => (amount <= 0.0, LawOp::Benefit { who, label, amount: 0.0, condition: String::new() }),
                    LawOp::Limit { matter, label, who, on, .. } => (!on, LawOp::Limit { matter, label, who, min: None, max: None, on: false, months: 0 }),
                    LawOp::Declaration { matter, label, on } => (!on, LawOp::Declaration { matter, label, on: false }),
                    o => (true, o),
                };
                if old.is_empty() { undo.push(off); } else { undo.extend(old); }
                let until = if let LawOp::Program { months, .. } = op { Some(date.plus(*months)) } else { None };
                if !lifted { co.measures.push(Measure { op: op.clone(), since: date, until, cause }); }
            }
        }
    }
    for op in ops {
        let LawOp::Border { country, matter, level, rate, quota } = op else { continue };
        if let Ok(o) = w.border_law(data, c, country.as_deref(), matter, level, *rate, *quota) { if o.level != Bar::Open || w.borders.get(o.by, o.on, o.matter).is_some() { w.order_border(BorderOrder { cause: Some(cause), ..o }, "law"); } }
    }
    for op in ops { if let LawOp::Amnesty { who, share, months } = op { amnesty(w, data, c, who, *share, *months, cause); } }
    undo.reverse();
    undo
}

pub fn amnesty(w: &mut World, data: &GameData, c: CountryId, who: &str, share: f64, months: i32, cause: CauseId) -> f64 {
    let r = prison_rules(data);
    let now = w.date;
    let home = EntityRef::Country(c);
    let people = w.country(c).population();
    let before = w.country(c).society.prisons.total();
    let freed = w.country_mut(c).society.prisons.free(r, who, share, months, now);
    let named: Vec<PersonId> = if (who == "political" || who == "all" && months == 0) && share > r.named_share { w.people.iter().filter(|p| p.country == c && p.status == LifeStatus::Arrested).map(|p| p.id).collect() } else { vec![] };
    for id in &named { w.person_mut(*id).status = LifeStatus::Active; }
    let part = freed / before.max(1e-9);
    if freed > 1e-9 {
        let mut e = Event::new("society.amnesty", r.news_amnesty[0] + r.news_amnesty[1] * part.min(1.0)).country(c).entity(home).cause(cause).args(args! {"country" => home, "who" => format!("#freed.{who}"), "freed" => (freed * people / 100.0).round(), "share" => (part * 100.0).round()});
        if let Some(id) = named.first() { e = e.entity(EntityRef::Person(*id)); }
        w.emit(e);
    }
    freed
}
