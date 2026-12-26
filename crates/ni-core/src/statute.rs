use crate::{data::GameData, laws::LawOp, model::*};
use std::collections::BTreeMap;

pub fn start(data: &GameData, iso: &str, policies: &[f64], since: Date) -> Institutions {
    let mut out = Institutions::default();
    for d in &data.book.institutions {
        let mut s = Setup { provider: d.provider, funding: d.funding, access: d.access, scope: 1.0 };
        if let Some(x) = d.countries.get(iso) { s = Setup { provider: x.provider.unwrap_or(s.provider), funding: x.funding.unwrap_or(s.funding), access: x.access.unwrap_or(s.access), scope: 1.0 }; }
        let known = d.countries.get(iso).is_some_and(|x| x.provider.is_some());
        if d.id == "health" && !known && data.find_policy("private_healthcare").is_some_and(|p| policies[p.i()] >= 0.6) { s.provider = Provider::Firms; }
        out.list.insert(d.id.clone(), Institution { now: s, since, service: 0.0, morale: 0.6, vested: if d.guaranteed { 1.0 } else { 0.4 }, quality: 1.0, ..Default::default() });
    }
    for (policy, sum) in links(data, &out.list) { if let Some(p) = data.find_policy(&policy) { out.base.insert(policy, policies[p.i()] / sum.max(0.05)); } }
    out
}

fn links(data: &GameData, list: &BTreeMap<String, Institution>) -> BTreeMap<String, f64> {
    let mut sum: BTreeMap<String, f64> = BTreeMap::new();
    let mut rest: BTreeMap<String, f64> = BTreeMap::new();
    for d in &data.book.institutions {
        let Some(s) = list.get(&d.id).map(|i| i.now) else { continue };
        if let Some((p, k)) = &d.spend { *sum.entry(p.clone()).or_default() += k * s.public(); *rest.entry(p.clone()).or_insert(1.0) -= k; }
        if d.contributions > 0.0 { *sum.entry("social_contributions".into()).or_default() += d.contributions * s.contributes(); *rest.entry("social_contributions".into()).or_insert(1.0) -= d.contributions; }
    }
    for (k, r) in rest { *sum.entry(k).or_default() += r.max(0.0); }
    sum
}
pub fn linked(d: &InstitutionDef) -> Vec<String> {
    let mut v: Vec<String> = d.spend.iter().map(|x| x.0.clone()).chain(d.private.clone()).collect();
    if d.contributions > 0.0 { v.push("social_contributions".into()); }
    v
}
fn apart(d: &InstitutionDef, s: &Setup, now: f64) -> f64 {
    let state = matches!(s.provider, Provider::State | Provider::Local);
    if d.id == "universities" {
        if s.funding == Funding::Pocket || s.provider == Provider::Nobody { 1.0 } else if s.funding == Funding::Insurance { now.max(0.6) } else if state && matches!(s.access, Access::All | Access::Citizens) { 0.0 } else { now }
    } else if s.provider == Provider::Nobody || s.provider == Provider::Firms { 1.0 } else if s.funding == Funding::Pocket || s.funding == Funding::Insurance { now.max(0.7) } else if s.provider == Provider::Nonprofit { now.max(0.5) } else { now.min(0.25) }
}

pub fn change(s: Setup, op: &LawOp) -> Setup {
    let LawOp::Institution { provider, funding, access, scope, .. } = op else { return s };
    Setup { provider: provider.unwrap_or(s.provider), funding: funding.unwrap_or(s.funding), access: access.unwrap_or(s.access), scope: scope.unwrap_or(if s.provider == Provider::Nobody { 1.0 } else { s.scope }) }
}

pub fn expand(co: &Country, data: &GameData, ops: Vec<LawOp>) -> Vec<LawOp> {
    let mut out: Vec<LawOp> = vec![];
    for op in ops {
        match &op {
            LawOp::Limit { matter, max, on, .. } => if let Some(good) = data.book.matter("limit", matter).and_then(|m| m.price.clone()) { out.push(LawOp::PriceControl { good, max_price: if *on { Some(max.unwrap_or(1.0)) } else { None } }); continue; },
            LawOp::Levy { base, rate, .. } if base == "wealth" => { out.push(LawOp::SetPolicy { policy: "wealth_tax".into(), value: rate.min(0.05) }); continue; }
            _ => {}
        }
        out.push(op);
    }
    let goal = |p: crate::prelude::PolicyId| co.enacted(data, p);
    let fixed = |v: &[LawOp], id: &str| v.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == id));
    let mut extra: Vec<LawOp> = vec![];
    let set = |extra: &mut Vec<LawOp>, id: &str, value: f64| {
        let Some(p) = data.find_policy(id) else { return };
        let d = &data.policies[p.i()];
        let value = (value.clamp(d.min, d.max) * 1e4).round() / 1e4;
        if !fixed(&out, id) && !fixed(extra, id) && ((value - co.policies[p.i()]).abs() > 2e-4 || (value - goal(p)).abs() > 2e-4) { extra.push(LawOp::SetPolicy { policy: id.into(), value }); }
    };
    let mut list = co.institutions.list.clone();
    let before = links(data, &list);
    let mut touched: Vec<String> = vec![];
    for op in &out {
        if let LawOp::Institution { institution, .. } = op {
            let (Some(i), Some(d)) = (list.get_mut(institution), data.book.institution(institution)) else { continue };
            let new = change(i.now, op);
            let moved = new != i.now;
            i.now = new;
            if !moved { continue; }
            touched.extend(d.spend.iter().map(|x| x.0.clone()));
            if d.contributions > 0.0 { touched.push("social_contributions".into()); }
            if let Some(p) = &d.private { if let Some(id) = data.find_policy(p) { set(&mut extra, p, apart(d, &new, co.policies[id.i()])); } }
        }
    }
    touched.sort();
    touched.dedup();
    let after = links(data, &list);
    for id in touched {
        let Some(p) = data.find_policy(&id) else { continue };
        let (a, b) = (before.get(&id).copied().unwrap_or(1.0), after.get(&id).copied().unwrap_or(1.0));
        if (a - b).abs() < 1e-6 { continue; }
        let now = goal(p);
        let usual = co.institutions.base.get(&id).copied().unwrap_or(now);
        set(&mut extra, &id, if a < 0.12 || now < usual * a * 0.05 { usual * b } else { now * b / a });
    }
    for op in &out {
        match op {
            LawOp::Ban { subject, on, .. } => {
                if data.find_good(subject).is_some() { if !out.iter().any(|o| matches!(o, LawOp::GoodLegality { good, .. } if good == subject)) { extra.push(LawOp::GoodLegality { good: subject.clone(), legal: !on }); } }
                else if let Some(m) = data.book.matter("ban", subject) { for (p, v) in &m.links { if let Some(d) = data.find_policy(p).map(|i| &data.policies[i.i()]) {
                    let now = co.policy(data.policy(p));
                    let v = if *v < 0.0 { (now + v).max(0.0) } else { *v };
                    set(&mut extra, p, if *on { v } else if (v > d.default) == (now > d.default) && now != d.default { d.default } else { now });
                } } }
            }
            LawOp::Limit { matter, on, .. } => if let Some(m) = data.book.matter("limit", matter) { for (p, v) in &m.links { if m.unit != "people" {
                match p.strip_prefix('~') {
                    Some(q) => if let Some(i) = data.find_policy(q) {
                        let held = co.measures.iter().find_map(|x| match &x.op { LawOp::Limit { matter: k, on: true, .. } if k == matter => Some(strength(m, &x.op)), _ => None }).unwrap_or(0.0);
                        let more = if *on { strength(m, op) } else { 0.0 } - held;
                        if more.abs() > 1e-9 { set(&mut extra, q, goal(i) + v * more); }
                    },
                    None => if *on { set(&mut extra, p, co.policy(data.policy(p)).max(*v)) },
                }
            } } },
            _ => {}
        }
    }
    out.extend(extra);
    out
}

fn strength(m: &MatterDef, op: &LawOp) -> f64 {
    let LawOp::Limit { min, max, .. } = op else { return 1.0 };
    if m.unit == "none" || (m.free - m.strict).abs() < 1e-9 { return 1.0; }
    ((min.or(*max).unwrap_or(m.default) - m.free) / (m.strict - m.free)).clamp(0.0, 1.0)
}

pub fn axes(co: &Country, data: &GameData, op: &LawOp) -> Views {
    let sign = |on: bool| if on { 1.0 } else { -1.0 };
    let times = |v: Views, k: f64| v.map(|x| x * k);
    match op {
        LawOp::Institution { institution, .. } => {
            let (Some(i), Some(d)) = (co.institutions.list.get(institution), data.book.institution(institution)) else { return [0.0; 4] };
            let new = change(i.now, op);
            let gone = i.now.presence() - new.presence();
            let econ = (new.market() - i.now.market()) * 0.75;
            [econ * d.weight, d.axes[0] * gone * d.weight, d.axes[1] * gone * d.weight, d.axes[2] * gone * d.weight]
        }
        LawOp::IndustryRule { rule, .. } => match rule { Rule::Normal => [0.0; 4], Rule::Open => [0.45, 0.0, -0.1, 0.0], Rule::Licensed => [-0.35, 0.05, 0.15, 0.1], Rule::Monopoly => [-1.0, 0.0, 0.35, 0.35], Rule::State => [-1.0, 0.0, 0.2, 0.3], Rule::Private => [0.9, 0.0, 0.0, -0.2], Rule::Closed => [-0.6, 0.0, 0.5, 0.0] },
        LawOp::Ban { subject, on, penalty, .. } => match data.book.matter("ban", subject) { Some(m) => times(m.axes, 0.8 * sign(*on)), None => times([0.0, 0.1, 0.4, 0.0], penalty.weight() * sign(*on)) },
        LawOp::Levy { base, rate, amount, .. } => data.book.matter("levy", base).map_or([0.0; 4], |m| { let k = if *rate <= 0.0 && *amount <= 0.0 { -0.6 } else if m.rate > 0.0 { (rate / m.rate).clamp(0.2, 2.0).sqrt() * 0.7 } else { 0.7 }; times(m.axes, k) }),
        LawOp::Benefit { who, amount, condition, .. } => data.book.matter("benefit", who).map_or([0.0; 4], |m| { let mut v = times(m.axes, if *amount > 0.0 { 0.8 } else { -0.8 }); if condition == "work" { v[0] += 0.3; } v }),
        LawOp::Limit { matter, on, .. } => data.book.matter("limit", matter).map_or([0.0; 4], |m| times(m.axes, 0.8 * sign(*on))),
        LawOp::Border { level, matter, .. } => { let k = crate::model::Bar::parse(level).map_or(0.0, |l| if l == crate::model::Bar::Open { -0.5 } else { l.weight() }); if matter == "people" { times([0.0, -0.3, 0.35, 0.8], 0.6 * k) } else { times([-0.3, 0.0, 0.1, 0.7], 0.6 * k) } }
        LawOp::Declaration { matter, on, .. } => data.book.matter("declaration", matter).map_or([0.0; 4], |m| times(m.axes, 0.4 * sign(*on))),
        LawOp::Amnesty { who, share, .. } => { let r = crate::model::prison_rules(data); if who == "political" { times(r.views_political, *share) } else { times(r.views_other, r.views_share + (1.0 - r.views_share) * share) } },
        _ => [0.0; 4],
    }
}
