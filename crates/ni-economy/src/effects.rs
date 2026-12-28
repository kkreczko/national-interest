use crate::{firms::{self, Env, Note, Out}, stat::*, state::Quiet};
use ni_core::prelude::*;

pub fn track_policies(d: &GameData, c: &mut Country) {
    for i in 0..c.policies.len() {
        if (c.policies[i] - c.econ.x.policy_prev[i]).abs() < 1e-9 { continue; }
        let id = &d.policies[i].id;
        c.econ.x.policy_cause[i] = c.politics.laws.iter().rev().take(60).find(|l| l.ops.iter().any(|o| matches!(o, LawOp::SetPolicy { policy, .. } if policy == id))).map(|l| l.cause);
        c.econ.x.policy_prev[i] = c.policies[i];
    }
}

pub fn embargoes(d: &GameData, w: &mut World) {
    let mut last: Vec<Option<(Date, CauseId)>> = vec![None; w.countries.len()];
    let recent = w.date.plus(-24);
    for c in &w.countries {
        for m in &c.measures {
            if m.since < recent || m.since < w.settings.start { continue; }
            let other = match &m.op { LawOp::Embargo { country, on: true, .. } => d.find_country(country), LawOp::Tariff { country: Some(k), .. } => d.find_country(k), LawOp::ExportBan { on: true, .. } => None, _ => continue };
            for k in [Some(c.id), other].into_iter().flatten() { let l = &mut last[k.i()]; if l.is_none_or(|x| x.0 < m.since) { *l = Some((m.since, m.cause)); } }
        }
    }
    for o in w.borders.live().filter(|o| matches!(o.matter, Lane::Goods | Lane::Pipes | Lane::Transit | Lane::Ports) && o.since >= recent) {
        let Some(cause) = o.cause else { continue };
        for k in [Some(o.by), o.on].into_iter().flatten() { let l = &mut last[k.i()]; if l.is_none_or(|x| x.0 < o.since) { *l = Some((o.since, cause)); } }
    }
    for (c, l) in w.countries.iter_mut().zip(last) { c.econ.x.embargo = l.map(|x| x.1); }
}

pub fn watch(st: &Stat, d: &GameData, c: &mut Country, env: &Env, out: &mut Out) {
    let id = c.id;
    if c.econ.x.price_prev.len() == st.ng { let p = std::mem::take(&mut c.econ.x.price_prev); crate::state::explain(st, d, c, &p); c.econ.x.price_prev = p; }
    let x = &c.econ.x;
    let mut hits: Vec<(f64, Note)> = vec![];
    for f in c.firms.iter().filter(|f| !f.bankrupt && f.profit_hist.len() > 3) {
        let (now, avg) = (f.profit_hist.last().map_or(0.0, |v| *v as f64), f.pnl_avg.profit());
        let size = avg.abs().max(f.pnl_avg.revenue * 0.05).max(1e-9);
        let change = (now - avg) / size;
        if change.abs() < 0.1 { continue; }
        let magnitude = (change * 0.35).clamp(-0.8, 0.8);
        let (key, cause) = if change < 0.0 { firms::blame(st, x, &f.pnl, &f.pnl_avg) } else { praise(st, x, &f.pnl, &f.pnl_avg) };
        hits.push((magnitude.abs() * f.workers.max(0.01).powf(0.3), Note { cause, key, impacts: vec![(EntityRef::Firm(f.id), magnitude, now - avg)], ..Default::default() }));
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.notes.extend(hits.into_iter().take(if c.full() { 30 } else { 3 }).map(|h| h.1));
    for i in 0..st.ni {
        if x.ind_avg[i].revenue < 0.002 * c.econ.m.gdp / 12.0 { continue; }
        let (now, avg) = (x.ind_pnl[i], x.ind_avg[i]);
        let change = (now.profit() - avg.profit()) / avg.profit().abs().max(avg.revenue * 0.05);
        if change.abs() < 0.2 { continue; }
        let (key, cause) = if change < 0.0 { firms::blame(st, x, &now, &avg) } else { praise(st, x, &now, &avg) };
        out.notes.push(Note { cause, key, impacts: vec![(EntityRef::Industry(id, IndustryId(i as u16)), (change * 0.3).clamp(-0.7, 0.7), now.profit() - avg.profit())], ..Default::default() });
    }
    let mut income = [0.0; 10];
    let mut size = [0.0; 10];
    for r in &c.regions { for k in 0..10 { income[k] += r.groups[k].income * r.groups[k].size; size[k] += r.groups[k].size; } }
    let infl = c.econ.m.inflation;
    let mut refs = c.econ.x.group_ref;
    let changed = |k: &[usize]| k.iter().find_map(|p| c.econ.x.policy_cause[*p]);
    for k in 0..10 {
        if size[k] <= 0.0 { continue; }
        let now = income[k] / size[k];
        if refs[k] <= 0.0 { refs[k] = now; continue; }
        let change = now / refs[k] - 1.0;
        refs[k] += (now - refs[k]) / 18.0;
        if change.abs() < 0.05 { continue; }
        let p = &st.p;
        let law = match k { 8 => changed(&[p.pension_level, p.retirement_age]), 9 => changed(&[p.unemployment_benefit, p.social_assistance]), 5 => changed(&[p.public_wages]), 1 => changed(&[p.subsidy_farming]), 6 => changed(&[p.income_tax_high, p.capital_gains_tax, p.wealth_tax]), 3 | 4 => changed(&[p.income_tax_mid, p.income_tax_high, p.social_contributions]), _ => changed(&[p.income_tax_low, p.minimum_wage, p.child_benefit, p.social_contributions]) };
        let key = if change > 0.0 { "cause.better_income" } else if infl > 0.06 { "cause.prices" } else if c.econ.m.unemployment > c.econ.x.u_natural + 0.015 { "cause.jobs_lost" } else { "cause.worse_income" };
        out.notes.push(Note { cause: law, key: key.into(), impacts: vec![(EntityRef::Group(id, k as u8), (change * 2.0).clamp(-0.7, 0.7), (now - refs[k]) * size[k] / 1000.0)], ..Default::default() });
    }
    c.econ.x.group_ref = refs;
    let x = &mut c.econ.x;
    if x.shortage.len() != st.ng { x.shortage = vec![0; st.ng]; }
    for g in 0..st.ng {
        if st.illegal[g] || x.dem[g] * c.econ.price[g] * WEEKS_PER_YEAR < 0.0004 * c.econ.m.gdp { continue; }
        let grid = crate::carbon::grid(d);
        let power = g == st.id.electricity;
        let bad = x.fill[g] < if power { 1.0 - grid.dark } else { 0.9 };
        x.shortage[g] = if bad { x.shortage[g].saturating_add(1) } else { 0 };
        let good = &d.goods[g].id;
        if x.shortage[g] == 2 && x.quiet_ok(&format!("short.{good}"), env.date) {
            x.quiet.push((format!("short.{good}"), env.date.plus(9)));
            let vital = st.food[g] || st.energy[g] || good == "pharmaceuticals";
            let why = if x.embargo.is_some() && x.mu[g] > 0.2 { "cause.sanctions_shortage" } else if power && st.id.power[..2].iter().any(|i| x.output[*i] > 0.0 && x.infeed[*i] < 1.0 - grid.fuel) { "cause.no_fuel" } else if x.mu[g] > 0.4 { "cause.import_trouble" } else { "cause.shortage" };
            let hurt = (1.0 - x.fill[g]).min(0.6);
            out.notes.push(Note { cause: if x.mu[g] > 0.2 { x.embargo } else { None }, key: why.into(), event: Some(Event::new(if power { "blackout" } else { "shortage" }, if vital { 35.0 + 40.0 * hurt } else { 18.0 + 25.0 * hurt }).country(id).args(args! {"country" => EntityRef::Country(id), "good" => format!("#good.{good}"), "missing" => (100.0 * (1.0 - x.fill[g])).round() as i64})),
                impacts: if vital { (0..10).filter(|k| *k != 6).map(|k| (EntityRef::Group(id, k), -hurt * 0.4, 0.0)).collect() } else { vec![] }, ..Default::default() });
        }
        if x.price_prev.len() != st.ng { continue; }
        let jump = c.econ.price[g] / x.price_prev[g].max(1e-9) - 1.0;
        if jump > 0.18 && (st.energy[g] || st.food[g]) && x.beta[g] + x.gamma[g] > 0.0 && x.quiet_ok(&format!("spike.{good}"), env.date) {
            x.quiet.push((format!("spike.{good}"), env.date.plus(9)));
            out.notes.push(Note { cause: if x.mu[g] > 0.2 { x.embargo } else { None }, key: "cause.price_jump".into(), event: Some(Event::new("price_spike", 32.0 + (jump * 30.0).min(20.0)).country(id).args(args! {"country" => EntityRef::Country(id), "good" => format!("#good.{good}"), "rise" => (jump * 100.0).round() as i64})), ..Default::default() });
        }
    }
    x.quiet.retain(|q| q.1 > env.date);
}

fn praise(st: &Stat, x: &EconX, now: &Pnl, avg: &Pnl) -> (String, Option<CauseId>) {
    let k = |p: usize| x.policy_cause[p];
    let list = [("cause.subsidy", now.subsidy - avg.subsidy, k(st.p.subsidy_industry)), ("cause.lower_taxes", avg.tax - now.tax, k(st.p.corporate_tax)), ("cause.cheaper_energy", avg.energy - now.energy, None), ("cause.good_sales", now.revenue - avg.revenue, None), ("cause.fewer_audits", avg.audit - now.audit, k(st.p.audit_large)), ("cause.cheaper_inputs", avg.inputs - now.inputs, None)];
    list.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(("cause.good_sales".into(), None), |b| (b.0.to_string(), b.2))
}

pub fn publish(w: &mut World, outs: Vec<Out>) {
    let date = w.date;
    for (i, o) in outs.into_iter().enumerate() {
        let id = CountryId(i as u16);
        w.countries[i].econ.x.known.retain(|k| k.2 > date);
        for n in o.notes {
            let from = w.told();
            let cause = match n.cause {
                Some(c) => c,
                None => {
                    let old = if n.own || n.event.is_some() { None } else { w.countries[i].econ.x.known.iter().find(|k| k.0 == n.key).map(|k| k.1) };
                    old.unwrap_or_else(|| {
                        let mut a = n.args.clone();
                        a.insert("country".into(), serde_json::json!(EntityRef::Country(id)));
                        let c = w.cause(n.own.then_some(id), &n.key, a, false);
                        if n.event.is_none() { w.countries[i].econ.x.known.push((n.key.clone(), c, date.plus(12))); }
                        c
                    })
                }
            };
            if let Some(e) = n.event { w.emit(e.cause(cause)); }
            for (t, m, money) in n.impacts { w.impact(t, m, money, cause); }
            if let Some(d) = n.mind { w.mark(d, from); }
        }
    }
}
