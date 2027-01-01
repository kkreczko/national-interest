use crate::{agenda, government, laws, powers::regions};
use ni_core::{prelude::*, statute};
use EntityRef as E;

pub const HARD: f64 = 14.0;
pub type Heads = Vec<[Option<PersonId>; 8]>;

pub fn heads(w: &World) -> Heads {
    let mut out: Heads = vec![[None; 8]; w.countries.len()];
    for p in w.people.iter().filter(|p| p.active()) {
        let Some(E::Agency(c, a)) = p.employer else { continue };
        let Some(slot) = out.get_mut(c.i()).and_then(|x| x.get_mut(a as usize)) else { continue };
        if slot.is_none_or(|o| w.person(o).influence < p.influence) { *slot = Some(p.id); }
    }
    out
}
fn agency_of(o: Office) -> Option<usize> { match o { Office::Finance => Some(4), Office::Interior => Some(3), Office::Defense => Some(6), _ => None } }

pub fn difficulty(c: &Country, data: &GameData, op: &LawOp) -> f64 {
    match op {
        LawOp::SetPolicy { policy, value } => {
            let Some(p) = data.find_policy(policy) else { return 0.0 };
            let d = &data.policies[p.i()];
            let by = (value - c.policy(p)) / laws::span(d);
            let k = by.abs().min(1.0);
            if k < 1e-4 { return 0.0; }
            match d.unit.as_str() {
                "rate" | "wage" => 0.05 + 0.14 * k,
                "years" => 0.12 + 0.2 * k,
                "gdp" => (0.12 + 0.38 * k) * if by < 0.0 { 0.55 } else { 1.0 },
                "bool" => 0.3,
                _ => match d.id.as_str() {
                    "propaganda" | "state_media" | "press_freedom" | "assembly_rights" | "executive_power" | "party_restrictions" | "fx_intervention" | "export_conversion" => 0.06 + 0.26 * k,
                    "anticorruption" | "judicial_independence" | "decentralization" | "integration_programs" | "digital_currency" | "engineering_focus" | "vocational_focus" | "public_health" | "audit_large" | "audit_small" => 0.2 + 0.6 * k,
                    _ => 0.12 + 0.42 * k,
                },
            }
        }
        LawOp::Tariff { .. } => 0.1,
        LawOp::Subsidy { rate, .. } => 0.12 + 0.2 * rate.abs().min(1.0),
        LawOp::Program { budget, .. } => (0.28 + budget * 18.0).min(0.7),
        LawOp::Levy { rate, .. } => 0.24 + 0.12 * rate.min(1.0),
        LawOp::Benefit { .. } => 0.26,
        LawOp::Ban { on: true, penalty, .. } => 0.2 + 0.14 * penalty.weight(),
        LawOp::Limit { on: true, .. } => 0.24,
        LawOp::Institution { months: 0, .. } => 0.34,
        LawOp::Institution { .. } => 0.5,
        _ => 0.0,
    }
}
pub fn need(d: f64) -> f64 { if d <= 0.0 { 0.0 } else { HARD * d.powf(1.4) } }

fn office_of(c: &Country, data: &GameData, ops: &[LawOp]) -> Office {
    let mut votes: std::collections::BTreeMap<Office, f64> = Default::default();
    for op in ops {
        let o = match op {
            LawOp::SetPolicy { policy, .. } => data.find_policy(policy).map_or(Office::Interior, |p| match data.policies[p.i()].id.as_str() { "spend_military" | "conscription" => Office::Defense, "nuclear_power" | "subsidy_energy" | "subsidy_renewables" | "carbon_tax" => Office::Energy, "spend_foreign_aid" => Office::Foreign, "spend_health" => Office::Health, "spend_education" | "spend_research" => Office::Education, "spend_police" => Office::Interior, "spend_infrastructure" | "spend_housing" => Office::Economy, _ => agenda::office_for(&data.policies[p.i()].domain) }),
            LawOp::Levy { .. } => Office::Finance,
            LawOp::Program { kind, .. } => match kind.as_str() { "health" | "anti_drug" => Office::Health, "stem" | "stem_women" | "vocational" | "culture" | "patriotism" => Office::Education, _ => Office::Economy },
            LawOp::Tariff { .. } | LawOp::Subsidy { .. } | LawOp::Benefit { .. } | LawOp::Embargo { .. } | LawOp::ExportBan { .. } | LawOp::PriceControl { .. } | LawOp::IndustryRule { .. } | LawOp::Nationalize { .. } | LawOp::Privatize { .. } => Office::Economy,
            LawOp::Institution { institution, .. } => data.book.institution(institution).and_then(|d| Office::parse(&d.office)).unwrap_or(Office::Interior),
            LawOp::Limit { .. } => Office::Justice,
            LawOp::Border { matter, .. } if matter != "people" => Office::Foreign,
            LawOp::Ratify { .. } => Office::Foreign,
            _ => Office::Interior,
        };
        *votes.entry(o).or_default() += 0.05 + difficulty(c, data, op);
    }
    votes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map_or(Office::Interior, |x| x.0)
}
fn axes_of(c: &Country, data: &GameData, ops: &[LawOp]) -> Views {
    let mut v = [0.0; 4];
    for op in ops {
        let x = match op {
            LawOp::SetPolicy { policy, value } => match data.find_policy(policy) { Some(p) => { let d = &data.policies[p.i()]; let by = (value - c.policy(p)) / laws::span(d); std::array::from_fn(|i| d.axes[i] * by * 1.6) } None => [0.0; 4] },
            _ => statute::axes(c, data, op).map(|x| x * 0.55),
        };
        for i in 0..4 { v[i] += x[i]; }
    }
    v.map(|x| x.clamp(-1.0, 1.0))
}

fn undone(c: &Country, op: &LawOp, date: Date) -> f64 {
    let LawOp::SetPolicy { policy, value } = op else { return 1.0 };
    c.politics.delivery.list.iter().find(|r| r.steps.iter().any(|s| matches!(s, RollStep::Policy { policy: p, from, .. } if p == policy && (from - value).abs() < 1e-9))).map_or(1.0, |r| if r.since >= date { 0.0 } else { r.done })
}

pub struct Draft { practice: Vec<f64>, measures: Vec<Measure>, office: Office, axes: Views, needs: Vec<f64>, cost: f64 }
pub fn draft(c: &Country, data: &GameData, ops: &[LawOp], date: Date) -> Draft {
    Draft { practice: c.policies.clone(), measures: c.measures.clone(), office: office_of(c, data, ops), axes: axes_of(c, data, ops), needs: ops.iter().map(|o| need(difficulty(c, data, o)) * undone(c, o, date)).collect(), cost: 0.00006 * (1.0 + 20.0 * laws::fiscal(c, data, ops).abs()) }
}

pub fn start(w: &mut World, data: &GameData, c: CountryId, title: &str, ops: &[LawOp], d: Draft, exposures: &[Exposure], cause: CauseId) {
    if ops.iter().any(|o| matches!(o, LawOp::ChangeRegime { .. })) { return; }
    let date = w.date;
    let touch: f64 = exposures.iter().filter(|x| x.magnitude < 0.0).map(|x| match x.target { E::Group(k, g) if k == c && g as usize == GroupKind::PublicServants.i() => -x.magnitude * 0.8, E::Agency(k, _) if k == c => -x.magnitude * 0.35, _ => 0.0 }).sum::<f64>().min(1.0);
    let co = w.country_mut(c);
    let mut steps = vec![];
    for (op, need) in ops.iter().zip(&d.needs) {
        if *need <= 0.0 { continue; }
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = data.find_policy(policy) {
                if co.institutions.phases.iter().any(|f| f.policy == *policy) { continue; }
                let from = d.practice[p.i()];
                if (from - value).abs() > 1e-9 { steps.push(RollStep::Policy { policy: policy.clone(), from, to: *value, set: *value, need: *need }); }
            },
            LawOp::Institution { institution, .. } => if co.institutions.list.get(institution).is_some_and(|i| i.since == date && i.cause == Some(cause)) { steps.push(RollStep::Institution { institution: institution.clone(), need: *need }); },
            _ => if let Some(m) = co.measures.iter().find(|m| m.cause == cause && m.op == *op) {
                let bare = scaled(None, &m.op, 0.0);
                let was = d.measures.iter().find(|x| std::mem::discriminant(&x.op) == std::mem::discriminant(&m.op) && alike(&scaled(None, &x.op, 0.0), &bare)).map(|x| x.op.clone());
                steps.push(RollStep::Measure { full: m.op.clone(), was, need: *need });
            },
        }
    }
    if steps.is_empty() { return; }
    let weight = steps.iter().map(|s| s.need()).fold(0.0, f64::max);
    let mut r = Rollout { law: cause, title: title.into(), since: date, office: Some(d.office), steps, weight: (weight / HARD).powf(1.0 / 1.4), touch, axes: d.axes, cost: d.cost * co.econ.m.gdp.max(1.0), ..Default::default() };
    if co.politics.delivery.capacity <= 0.0 { let (v, parts) = capacity(co); co.politics.delivery.capacity = v; co.politics.delivery.parts = parts; }
    let none = [None; 8];
    let (speed, ceiling, drags) = pace(w, data, c, &r, &none);
    r.work = speed;
    r.speed = speed;
    r.ceiling = ceiling;
    r.drags = drags;
    r.done = r.total();
    r.told = r.done;
    let co = w.country_mut(c);
    for s in &r.steps { if let RollStep::Institution { institution, need } = s { stretch(co, data, institution, date, (need / speed.max(0.1)).ceil() as i32); } }
    settle(co, data, &mut r);
    if !finished(&r, co) { co.politics.delivery.list.push(r); }
}
pub fn sketch(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Option<Rollout> {
    let d = draft(w.country(c), data, ops, w.date);
    let steps: Vec<RollStep> = ops.iter().zip(&d.needs).filter(|x| *x.1 > 0.0).map(|(op, need)| RollStep::Measure { full: op.clone(), was: None, need: *need }).collect();
    (!steps.is_empty()).then(|| Rollout { since: w.date, office: Some(d.office), steps, axes: d.axes, cost: d.cost * w.country(c).econ.m.gdp.max(1.0), ..Default::default() })
}
pub(crate) fn alike(a: &LawOp, b: &LawOp) -> bool {
    match (a, b) {
        (LawOp::Tariff { country: a, good: b, .. }, LawOp::Tariff { country: x, good: y, .. }) => a == x && b == y,
        (LawOp::Subsidy { industry: a, .. }, LawOp::Subsidy { industry: b, .. }) => a == b,
        (LawOp::Program { name: a, .. }, LawOp::Program { name: b, .. }) => a == b,
        (LawOp::Levy { base: a, who: x, .. }, LawOp::Levy { base: b, who: y, .. }) => a == b && x == y,
        (LawOp::Benefit { who: a, label: x, .. }, LawOp::Benefit { who: b, label: y, .. }) => a == b && x == y,
        (LawOp::Ban { subject: a, on: x, .. }, LawOp::Ban { subject: b, on: y, .. }) => a == b && x == y,
        _ => false,
    }
}
fn stretch(co: &mut Country, data: &GameData, id: &str, date: Date, months: i32) {
    let linked = data.book.institution(id).map(statute::linked).unwrap_or_default();
    if let Some(i) = co.institutions.list.get_mut(id) { if i.until.is_none() && i.before.is_some() && months > 1 { i.until = Some(date.plus(months)); } }
    for f in co.institutions.phases.iter_mut().filter(|f| f.since == date && linked.contains(&f.policy)) { f.months = f.months.max(months); }
}
fn settle(co: &mut Country, data: &GameData, r: &mut Rollout) {
    let (work, ceiling, law, theft) = (r.work, r.ceiling, r.law, r.theft);
    let view = Rollout { work, ceiling, ..Default::default() };
    r.steps.retain_mut(|s| match s {
        RollStep::Policy { policy, from, to, set, need } => {
            let Some(p) = data.find_policy(policy) else { return false };
            let now = co.policies[p.i()];
            if (now - *set).abs() > 1e-9 { return false; }
            let t = view.reach(*need);
            let v = if t >= 0.995 { *to } else { *from + (*to - *from) * t };
            co.policies[p.i()] = v;
            *set = v;
            true
        }
        RollStep::Measure { full, was, need } => {
            let bare = scaled(None, full, 0.0);
            let Some(m) = co.measures.iter_mut().find(|m| m.cause == law && scaled(None, &m.op, 0.0) == bare) else { return false };
            let t = view.reach(*need);
            m.op = scaled(was.as_ref(), full, if t >= 0.995 { 1.0 } else { t });
            if let LawOp::Program { budget, .. } = &mut m.op { *budget *= 1.0 - theft; }
            true
        }
        RollStep::Institution { institution, .. } => co.institutions.list.get(institution).is_some_and(|i| i.cause == Some(law)),
    });
}
fn lasting(r: &Rollout) -> bool { r.steps.iter().any(|s| matches!(s, RollStep::Measure { full: LawOp::Program { .. }, .. })) }
fn finished(r: &Rollout, co: &Country) -> bool {
    r.steps.is_empty() || !lasting(r) && r.done >= 0.995 && r.steps.iter().all(|s| !matches!(s, RollStep::Institution { institution, .. } if co.institutions.list.get(institution).is_some_and(|i| i.until.is_some())))
}
pub fn finish(w: &mut World, data: &GameData, c: CountryId, law: CauseId) {
    let co = w.country_mut(c);
    let Some(i) = co.politics.delivery.list.iter().position(|r| r.law == law) else { return };
    let mut r = co.politics.delivery.list.remove(i);
    (r.work, r.ceiling, r.theft) = (1e6, 1.0, 0.0);
    settle(co, data, &mut r);
    for s in &r.steps { if let RollStep::Institution { institution, .. } = s { if let Some(x) = co.institutions.list.get_mut(institution) { x.until = None; } } }
}

pub fn digital(c: &Country, date: Date) -> f64 { (0.55 + (c.tech.year("computing") - date.year() as f64) / 40.0).clamp(0.05, 1.0) * ((date.year() - 1965) as f64 / 55.0).clamp(0.0, 1.0) }
pub fn capacity(co: &Country) -> (f64, Vec<(String, f64)>) {
    let d = &co.politics.delivery;
    let n = co.regions.iter().map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    let ruin = co.regions.iter().map(|r| (r.damage + 0.6 * r.unrest) * r.pop.total()).sum::<f64>() / n;
    let net = if d.digital > 0.0 { d.digital } else { 0.4 };
    let parts = vec![
        ("tradition", 0.52 * co.able()), ("honesty", 0.12 * co.honesty()), ("network", 0.1 * net), ("built", d.built),
        ("hands", 0.17 * (co.bureaus.work(MINISTRIES) * co.bureaus.work(REGIONS)).sqrt().clamp(0.2, 1.4)),
        ("trust", 0.12 * co.politics.legitimacy), ("ruin", -0.35 * ruin.min(1.0)), ("wound", -d.wound),
    ];
    (parts.iter().map(|x| x.1).sum::<f64>().clamp(0.05, 1.0), parts.into_iter().map(|(k, x)| (k.to_string(), x)).collect())
}
pub fn measure(co: &mut Country, date: Date) {
    co.politics.delivery.digital = digital(co, date);
    let (v, parts) = capacity(co);
    let d = &mut co.politics.delivery;
    if d.capacity <= 0.0 { d.capacity = v; }
    d.parts = parts;
}
fn dread(w: &World, data: &GameData, c: CountryId, boss: Option<PersonId>) -> f64 {
    let co = w.country(c);
    let shut = 1.0 - co.policy(data.policy("press_freedom"));
    let fear = boss.map_or(0.1, |p| w.person(p).fear);
    ((0.75 * (shut - 0.35).max(0.0) + if co.politics.regime.democratic() { 0.0 } else { 0.18 }) * (0.7 + 0.6 * fear) + 0.25 * fear * shut).clamp(0.0, 0.9)
}
fn against(w: &World, c: CountryId, p: PersonId, axes: &Views, dread: f64) -> f64 {
    let x = w.person(p);
    let views: f64 = -x.views.iter().zip(axes).map(|(a, b)| a * b).sum::<f64>();
    let grudge = -x.opinion_of(E::Country(c));
    ((0.55 * views + 0.6 * grudge.max(-0.25) - 0.25 * (x.traits.loyalty - 0.4)) * (1.0 - 0.55 * dread) * (1.0 - 0.4 * x.fear)).clamp(0.0, 0.6)
}

pub fn pace(w: &World, data: &GameData, c: CountryId, r: &Rollout, heads: &[Option<PersonId>; 8]) -> (f64, f64, Vec<Drag>) {
    let co = w.country(c);
    let p = &co.politics;
    let d = &p.delivery;
    let office = r.office.unwrap_or(Office::Interior);
    let minister = government::valid(w, c, p.holder(office));
    let envoy = government::valid(w, c, r.envoy);
    let fear = dread(w, data, c, minister);
    let base = 0.12 + 1.3 * d.capacity.powf(1.15);
    let mut drags: Vec<Drag> = vec![];
    let mut add = |key: &str, value: f64, who: Option<E>| if value.abs() > 0.015 { drags.push(Drag { key: format!("why.rollout.{key}"), value, who }); };
    let usual = 0.25 + 0.5 * co.able();
    let own = minister.map_or(-0.12, |x| 0.7 * (w.person(x).ability(office) - usual));
    let share = if envoy.is_some() { 0.35 } else { 1.0 };
    add(if own < 0.0 { "minister_weak" } else { "minister_good" }, own.clamp(-0.3, 0.25) * share, minister.map(E::Person));
    let block = minister.map_or(0.0, |x| against(w, c, x, &r.axes, fear));
    add("minister_against", -block * share, minister.map(E::Person));
    if let Some(e) = envoy { let x = w.person(e); add("envoy", 0.12 + 0.35 * (x.skill(Skill::Organisation) - 0.4) + 0.15 * x.opinion_of(E::Country(c)) - 0.7 * against(w, c, e, &r.axes, fear), Some(E::Person(e))); }
    let head = agency_of(office).and_then(|a| heads[a]).filter(|h| minister != Some(*h));
    let blocked = head.map_or(0.0, |h| 0.6 * against(w, c, h, &r.axes, fear));
    add("head_against", -blocked, head.map(E::Person));
    let sour = co.regions.iter().find(|x| x.id == co.capital).and_then(|x| x.groups.get(GroupKind::PublicServants.i())).map_or(0.5, |g| g.approval);
    let staff = (0.55 * r.touch + 0.35 * (0.4 - sour).max(0.0)) * (1.0 - 0.5 * fear);
    add("civil_service", -bureau_rules(data).resist * (co.bureaus.strain.min(1.0) + co.bureaus.strike) * (1.0 - fear), None);
    add("staff", -staff, Some(E::Group(c, GroupKind::PublicServants.i() as u8)));
    let regional = regions::resistance(co, data, r.law);
    let rebel = p.powers.governors.iter().find(|g| g.refuses.contains(&r.law) && g.forced.is_none()).map(|g| g.person.map_or(E::Region(g.region), E::Person));
    add("regions", -regional * if r.local { 1.3 } else { 1.0 }, rebel);
    let trial = p.powers.court.as_ref().is_some_and(|k| k.cases.iter().any(|x| x.law == r.law && x.state == CaseState::Pending));
    if trial { add("court", -0.2, None); }
    let open = d.list.iter().filter(|x| x.done < 0.9 && x.weight > 0.2).count() as f64;
    add("overload", -(0.035 * (open - 4.0).max(0.0)).min(0.4) * if r.priority { 0.3 } else { 1.0 }, None);
    let honest = 0.5 * co.clean() + 0.5 * co.honesty();
    add("corruption", -0.22 * (0.75 - honest).max(0.0), None);
    let deficit = (co.econ.m.spending - co.econ.m.revenue) / co.econ.m.gdp.max(1.0);
    let broke = (co.econ.m.bond_yield - 0.12).clamp(0.0, 0.2) + (deficit - 0.09).clamp(0.0, 0.2);
    add("money", -broke, None);
    if p.succession.acting.is_some() || p.succession.contest.is_some() { add("no_leader", -0.08, None); }
    if r.priority { add("priority", 0.3, None); }
    if r.extra > 0.0 { add("funds", 0.45 * (1.0 - (-r.extra / r.cost.max(1e-9)).exp()), None); }
    if r.local {
        let k = co.policy(data.policy("decentralization")).max(p.powers.federal);
        add("local", 0.35 * k - 0.1, None);
        let able = regions::able(w, data, c);
        add(if able < 0.5 { "governors_weak" } else { "governors_good" }, 0.7 * k * (able - 0.5), None);
    }
    if p.emergency.is_some_and(|e| e >= w.date) { add("emergency", 0.3, None); }
    if r.audited.is_some_and(|a| w.date.months_since(a) < 9) { add("audit", 0.1, None); }
    let sum: f64 = drags.iter().map(|x| x.value).sum();
    let hold = block * share + blocked + staff;
    let ceiling = (0.5 + 0.72 * d.capacity + 0.5 * (sum + hold).max(0.0).min(0.4) * (1.0 - d.capacity) - 0.55 * hold - 0.7 * regional - 0.2 * (0.6 - honest).max(0.0)).clamp(0.2, 1.0);
    drags.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
    (base * (1.0 + sum).clamp(0.12, 2.2), ceiling, drags)
}
pub fn pilfer(w: &World, data: &GameData, c: CountryId, r: &Rollout) -> f64 {
    let co = w.country(c);
    let rot = 1.0 - (0.55 + 0.45 * USUAL) * (1.0 - co.bureaus.theft(bureau_rules(data)));
    let keeper = government::valid(w, c, r.envoy.or(co.politics.holder(r.office.unwrap_or(Office::Interior)))).map_or(0.5, |p| w.person(p).traits.integrity);
    let watched = r.audited.map_or(1.0, |a| { let m = w.date.months_since(a) as f64; 0.3 + 0.7 * (m / 24.0).min(1.0) });
    (0.75 * rot * rot * (1.45 - keeper) * watched * if r.local { 1.15 } else { 1.0 }).clamp(0.0, 0.55)
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId, heads: &[Option<PersonId>; 8]) {
    let (data, date) = (ctx.data, w.date);
    let co = w.country_mut(c);
    let net = digital(co, date);
    let d = &mut co.politics.delivery;
    d.digital = net;
    d.wound = (d.wound * 0.97 - 0.0005).max(0.0);
    d.built = (d.built - 0.0004).max(0.0);
    d.built = (d.built + d.boost * 0.12).min(0.3);
    d.boost *= 0.88;
    let (aim, parts) = capacity(co);
    let d = &mut co.politics.delivery;
    d.capacity = if d.capacity <= 0.0 { aim } else { d.capacity + (aim - d.capacity) * 0.15 };
    d.parts = parts;
    if d.list.is_empty() { return; }
    let mut list = std::mem::take(&mut d.list);
    let quiet = co.steered("interior") && !(co.played() && co.politics.cabinet.pins.iter().any(|p| p.lever.starts_with("rollout:")));
    if quiet {
        let best = (0..list.len()).filter(|i| list[*i].done < 0.9 && list[*i].weight > 0.25).max_by(|a, b| (list[*a].weight * (1.0 - list[*a].done)).total_cmp(&(list[*b].weight * (1.0 - list[*b].done))).then(b.cmp(a)));
        for (i, r) in list.iter_mut().enumerate() { r.priority = Some(i) == best; }
    }
    co.politics.delivery.list = list.clone();
    let mut news = vec![];
    for r in &mut list {
        let (speed, ceiling, drags) = pace(w, data, c, r, heads);
        r.work = (r.work + speed).min(1e4);
        (r.speed, r.ceiling, r.drags) = (speed, ceiling.max(r.ceiling - 0.03), drags);
        r.theft = if lasting(r) { pilfer(w, data, c, r) } else { 0.0 };
        let co = w.country_mut(c);
        settle(co, data, r);
        let slow = (0.8 - speed).max(0.0);
        r.lag += slow;
        if r.lag >= 1.0 {
            r.lag -= 1.0;
            for s in &r.steps { if let RollStep::Institution { institution, .. } = s {
                let linked = data.book.institution(institution).map(statute::linked).unwrap_or_default();
                if let Some(u) = co.institutions.list.get_mut(institution).and_then(|i| i.until.as_mut()) { *u = u.plus(1); for f in co.institutions.phases.iter_mut().filter(|f| f.cause == r.law && linked.contains(&f.policy)) { f.months += 1; } }
            } }
        }
        let before = r.done;
        r.done = r.total();
        let gdp = co.econ.m.gdp;
        let lost: f64 = r.steps.iter().filter_map(|s| match s { RollStep::Measure { full: LawOp::Program { budget, .. }, need, .. } => Some(budget * r.reach(*need) * r.theft * gdp / 12.0), _ => None }).sum();
        if lost > 0.0 {
            let to = co.regions.iter().find(|x| x.id == co.capital).or(co.regions.first()).map(|x| x.groups[GroupKind::Entrepreneurs.i()].acc);
            let gov = co.econ.gov;
            if let Some(to) = to { let got = co.econ.ledger.pay(gov, to, lost, Flow::Bribe); r.stolen += got; co.politics.delivery.stolen += got; }
        }
        r.stuck = if r.done < 0.9 && r.done - before < 0.012 { r.stuck + 1 } else { 0 };
        let boss = government::valid(w, c, w.country(c).politics.holder(r.office.unwrap_or(Office::Interior)));
        let fear = dread(w, data, c, boss);
        let months = date.months_since(r.since) as f64 + 1.0;
        let planned = r.steps.iter().map(|s| (months * 0.9 / s.need().max(0.05)).min(1.0) * s.need().max(0.05)).sum::<f64>() / r.steps.iter().map(|s| s.need().max(0.05)).sum::<f64>().max(1e-9);
        let fresh = r.audited.is_some_and(|a| date.months_since(a) < 6);
        r.told = if fresh { r.done } else { (r.done + (planned - r.done).max(0.0) * fear * 1.4).clamp(r.done, 1.0) };
        let gap = r.told - r.done;
        if gap > 0.15 {
            let honest = boss.map_or(0.5, |p| { let t = &w.person(p).traits; t.integrity * t.courage });
            let press = w.country(c).policy(data.policy("press_freedom"));
            r.gossip += gap * (0.04 + 0.3 * press + 0.12 * honest);
            if r.gossip >= 1.0 { r.gossip = 0.0; r.audited = Some(date); r.told = r.done; news.push(("politics.rollout_exposed", 34.0 + 30.0 * gap + 14.0 * r.weight, r.clone(), gap)); }
        }
        if quiet { continue; }
        if r.stuck >= 3 && !r.noted { r.noted = true; news.push(("politics.rollout_stuck", 26.0 + 22.0 * r.weight, r.clone(), 0.0)); }
        if before < 0.95 && r.done >= 0.95 && r.weight > 0.24 { news.push(("politics.rollout_done", 14.0 + 18.0 * r.weight, r.clone(), 0.0)); }
    }
    let co = w.country_mut(c);
    list.retain(|r| !finished(r, co) && !(quiet && !lasting(r) && r.stuck > 18));
    co.politics.delivery.list = list;
    let k = government::weight(co);
    for (key, importance, r, gap) in news {
        let why = r.drags.iter().find(|x| x.value < 0.0);
        let mut e = Event::new(key, importance * k).country(c).cause(r.law).args(args! {"country" => E::Country(c), "title" => r.title.clone(), "done" => (r.done * 100.0).round(), "told" => ((r.done + gap) * 100.0).round(), "why" => why.map_or("#why.rollout.capacity".to_string(), |x| format!("#{}", x.key)), "who" => why.and_then(|x| x.who).map_or(json!(format!("#office.{}", r.office.unwrap_or(Office::Interior).id())), |x| json!(x))});
        if let Some(E::Person(p)) = why.and_then(|x| x.who) { e = e.entity(E::Person(p)); }
        if key == "politics.rollout_exposed" { let co = w.country_mut(c); let s = &mut co.services.pressure.scandal; *s = (*s + 0.25 * gap).min(1.0); co.politics.legitimacy = (co.politics.legitimacy - 0.02 * gap).max(0.0); co.explain.add("legitimacy", "why.legitimacy.false_reports", -0.02 * gap, Some(r.law)); } else { e = e.secret(vec![c]); }
        w.emit(e);
    }
}
