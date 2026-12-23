use ni_core::prelude::*;
use std::collections::BTreeSet;

pub fn strength(c: &Country) -> f64 {
    let m = &c.military;
    (m.personnel / 1000.0).max(0.05).powf(0.45) * (m.equipment / 1000.0).max(0.02).powf(0.55) * (0.5 + 0.5 * m.training) * (0.4 + 0.6 * m.morale) * (0.5 + 0.5 * m.supplies) * (0.6 + 0.4 * m.readiness)
}
pub fn neighbors(w: &World) -> Vec<BTreeSet<CountryId>> {
    let mut out = vec![BTreeSet::new(); w.countries.len()];
    let n = w.network.regions;
    for e in &w.network.edges {
        if e.a >= n || e.b >= n || !matches!(e.mode, Mode::Road | Mode::Rail) { continue; }
        let (a, b) = (w.region_loc[e.a as usize].0, w.region_loc[e.b as usize].0);
        if a != b { out[a.i()].insert(b); out[b.i()].insert(a); }
    }
    out
}
pub fn adjacent_regions(w: &World, r: RegionId) -> Vec<RegionId> {
    let n = w.network.regions;
    let mut v: Vec<RegionId> = w.network.edges.iter().filter(|e| e.a < n && e.b < n && matches!(e.mode, Mode::Road | Mode::Rail)).filter_map(|e| if e.a == r.0 { Some(RegionId(e.b)) } else if e.b == r.0 { Some(RegionId(e.a)) } else { None }).collect();
    v.sort();
    v.dedup();
    v
}
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let d = (la.sin() * lb.sin() + la.cos() * lb.cos() * (a.1 - b.1).to_radians().cos()).clamp(-1.0, 1.0);
    d.acos() * 6371.0
}
pub fn capital(c: &Country) -> (f64, f64) { let r = c.regions.iter().find(|r| r.id == c.capital).unwrap_or(&c.regions[0]); (r.lat, r.lon) }
pub fn reach(w: &World, near: &[BTreeSet<CountryId>], a: CountryId, b: CountryId) -> f64 {
    if a == b || near[a.i()].contains(&b) { return 1.0; }
    let (x, y) = (w.country(a), w.country(b));
    let d = km(capital(x), capital(y));
    let coast = if y.regions.iter().any(|r| r.coastal) { 1.0 } else { 0.35 };
    (x.military.projection * coast * (-d / 9000.0).exp()).clamp(0.01, 0.9)
}
pub fn wars_of(w: &World, c: CountryId) -> impl Iterator<Item = &War> { w.wars.iter().filter(move |x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))) }
pub fn at_war(w: &World, a: CountryId, b: CountryId) -> bool { wars_of(w, a).any(|x| x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a)) }
pub fn allied(w: &World, a: CountryId, b: CountryId) -> bool { w.diplomacy.treaty(a, b, TreatyKind::Alliance) || w.diplomacy.treaty(a, b, TreatyKind::DefensePact) }
pub fn umbrella(w: &World, c: CountryId) -> bool { w.countries.iter().any(|x| x.military.nukes > 0 && (x.id == c || allied(w, c, x.id))) }

pub fn intel(w: &World, me: CountryId, about: CountryId) -> f64 { if me == about { 1.0 } else { w.country(me).services.intel.get(about.i()).copied().unwrap_or(0.2) as f64 } }
pub fn known_strength(w: &World, ctx: &Ctx, me: CountryId, about: CountryId) -> f64 {
    let error = Rng::derive(ctx.seed, w.date.year() as u64, "nations.intel", ((me.0 as u64) << 16) | about.0 as u64).normal().clamp(-2.0, 2.0);
    strength(w.country(about)) * (0.45 * (1.0 - intel(w, me, about)) * error).exp()
}
pub fn nuke_belief(w: &World, me: CountryId, about: CountryId) -> f64 {
    let m = &w.country(about).military;
    let i = intel(w, me, about);
    let proof = m.tested.is_some_and(|d| w.date.months_since(d) < 36);
    if m.nukes == 0 { return if proof { 0.9 } else { 0.5 * m.nuke_program * (1.0 - i) }; }
    let guess = 0.9 * (1.0 - i) + m.nuke_reliability * i;
    if proof { guess.max(0.95) } else { guess }
}
pub fn aggression(w: &World, c: CountryId) -> f64 {
    let x = w.country(c);
    let lead = w.people.get(x.politics.leader().i()).map_or(0.4, |p| p.traits.aggression);
    let regime = match x.politics.regime { r if r.democratic() => 0.12, Regime::OneParty | Regime::AbsoluteMonarchy => 0.4, _ => 0.6 };
    0.5 * lead + 0.5 * regime
}
pub fn usd(c: &Country, local: f64) -> f64 { local / c.econ.m.fx.max(1e-9) }
pub fn trade_share(w: &World, c: CountryId, with: CountryId) -> f64 {
    let f = &w.trade.flow;
    let (Some(row), i, j) = (f.get(c.i()), c.i(), with.i()) else { return 0.0 };
    let total: f64 = row.iter().map(|x| *x as f64).sum::<f64>() + f.iter().map(|r| r.get(i).copied().unwrap_or(0.0) as f64).sum::<f64>();
    let ours = row.get(j).copied().unwrap_or(0.0) as f64 + f.get(j).and_then(|r| r.get(i)).copied().unwrap_or(0.0) as f64;
    if total > 0.0 { ours / total } else { 0.0 }
}
pub fn embargoed(w: &World, by: CountryId, on: CountryId) -> usize {
    let k = &w.country(on).iso3;
    w.country(by).measures.iter().filter(|m| matches!(&m.op, LawOp::Embargo { country, on: true, .. } if country == k)).count()
}

pub fn init(w: &mut World, ctx: &Ctx) {
    let setup = ctx.data.extra("nations/setup.json").unwrap_or_default();
    for c in &mut w.countries {
        let d = &ctx.data.countries[c.id.i()];
        let budget = d.ind("gdp_musd") * d.ind("mil_gdp");
        let nominal = d.ind("gdp_musd") * 1e6 / d.ind("population").max(1.0);
        let ppp = (d.ind("gdp_pc_ppp") / nominal.max(1.0)).clamp(0.8, 4.0).sqrt();
        let per_head = budget * 1e6 / d.ind("mil_personnel").max(100.0);
        let o = &setup["military"][&c.iso3];
        let get = |k: &str, x: f64| o[k].as_f64().unwrap_or(x);
        let nuke = &setup["nukes"][&c.iso3];
        let m = &mut c.military;
        m.regular = m.personnel;
        m.spend0 = d.ind("mil_gdp");
        m.equipment = o["equipment"].as_f64().map_or(budget * 2.2 * ppp, |x| x * 1000.0);
        m.training = get("training", (0.18 + 0.13 * (per_head / 3000.0).max(1.0).ln()).clamp(0.15, 0.85));
        m.morale = get("morale", (0.45 + 0.3 * d.ind("stability")).clamp(0.3, 0.8));
        m.readiness = 0.55;
        m.supplies = get("supplies", 0.75);
        m.reserves = d.ind("population") * 0.006;
        m.mobilization = o["mobilization"].as_u64().unwrap_or(0) as u8;
        if m.mobilization > 0 { m.regular = m.personnel / [1.0, 1.4, 2.6][m.mobilization.min(2) as usize]; }
        m.projection = (0.02 + (budget / 1e6).sqrt() * 0.9).clamp(0.02, 0.9);
        m.nukes = nuke[0].as_u64().unwrap_or(0) as u32;
        m.nuke_reliability = nuke[1].as_f64().unwrap_or(0.0);
        c.ai.goals = goals(c, d);
    }
    for r in &mut w.diplomacy.rel { let t = 0.5 + r.score / 220.0; r.trust = [t, t]; }
    let near = neighbors(w);
    let power: Vec<f64> = w.countries.iter().map(strength).collect();
    for a in w.country_ids() { for b in w.country_ids() { if a != b { let t = danger(w, &near, &power, a, b); *w.diplomacy.threat_mut(a, b) = t; } } }
}
fn goals(c: &Country, d: &CountryDef) -> std::collections::BTreeMap<String, f64> {
    let free = c.politics.regime.democratic();
    let size = (d.ind("gdp_musd") / 25e6).sqrt().min(1.0);
    let poor = (1.0 - d.ind("gdp_pc_ppp") / 50_000.0).clamp(0.0, 1.0);
    [("growth", 0.7 + 0.3 * poor), ("stability", 0.6 + 0.2 * (1.0 - d.ind("stability"))), ("power", if free { 0.15 } else { 0.55 } + 0.4 * size), ("security", 0.55), ("prestige", 0.25 + 0.4 * size), ("ideology", if free { 0.4 } else { 0.5 }), ("survival", if free { 0.75 } else { 0.95 }), ("wealth", 0.45 + 0.4 * (1.0 - d.ind("corruption")))]
        .into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
pub fn danger(w: &World, near: &[BTreeSet<CountryId>], power: &[f64], a: CountryId, b: CountryId) -> f64 {
    let s = w.diplomacy.score(a, b);
    if s > 25.0 { return 0.0; }
    let hostile = ((25.0 - s) / 110.0).clamp(0.0, 1.0);
    let ratio = power[b.i()] * reach(w, near, b, a) / power[a.i()].max(1e-6);
    let able = ratio / (0.7 + ratio);
    let m = &w.country(b).military;
    let war = if at_war(w, a, b) { 0.5 } else { 0.0 };
    (hostile * able * (0.8 + 0.2 * m.mobilization as f64) * (0.6 + 0.8 * aggression(w, b)) + war).clamp(0.0, 1.0)
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let arms: Vec<usize> = ["small_arms", "military_vehicles", "advanced_weapons", "drones"].iter().map(|g| ctx.data.good(g).i()).collect();
    let (spend, conscription) = (ctx.data.policy("spend_military"), ctx.data.policy("conscription"));
    let fighting: Vec<bool> = w.country_ids().map(|c| wars_of(w, c).next().is_some()).collect();
    for c in &mut w.countries {
        let i = c.id.i();
        let share = c.policies[spend.i()];
        let gdp = c.econ.m.gdp / c.econ.m.fx.max(1e-9);
        let d = &ctx.data.countries[i];
        let ppp = (d.ind("gdp_pc_ppp") * d.ind("population") / (d.ind("gdp_musd") * 1e6)).clamp(0.8, 4.0).sqrt();
        let fill = arms.iter().map(|g| c.econ.x.fill.get(*g).copied().unwrap_or(1.0).clamp(0.0, 1.0)).sum::<f64>() / arms.len() as f64;
        let people = c.population() * 1000.0;
        let (approval, cohesion, pay) = (c.politics.approval, c.society.cohesion, share / c.military.spend0.max(1e-4));
        let draft = c.policies[conscription.i()];
        let m = &mut c.military;
        m.equipment = m.equipment * (1.0 - 0.0114) + gdp * share / 12.0 * 0.3 * ppp * (0.35 + 0.65 * fill);
        let peace = m.regular * pay.clamp(0.1, 6.0).powf(0.5) * (0.92 + 0.8 * draft * (1.0 - m.regular / people.max(1.0) * 40.0).clamp(0.0, 1.0));
        let want = (peace * [1.0, 1.4, 2.6][m.mobilization.min(2) as usize]).min(people * [0.02, 0.03, 0.05][m.mobilization.min(2) as usize]);
        m.personnel += (want - m.personnel) * if want > m.personnel { 0.08 } else { 0.05 };
        m.reserves += (people * (0.004 + 0.02 * draft) - m.reserves) * 0.01;
        let train = (0.2 + 0.13 * (gdp * share * 1e6 / m.personnel.max(100.0) / 3000.0).max(1.0).ln()).clamp(0.12, 0.88);
        m.training += (train.max(if fighting[i] { 0.6 } else { 0.0 }) - m.training) * 0.02;
        let mood = (0.25 + 0.35 * approval + 0.3 * cohesion + 0.1 * pay.min(1.5)).clamp(0.05, 0.95);
        m.morale += (mood - m.morale) * 0.06;
        m.readiness += (0.45 + 0.2 * pay.min(1.5) + 0.15 * m.mobilization as f64 - m.readiness) * 0.08;
        if !fighting[i] { m.supplies += (0.5 + 0.4 * fill * pay.min(1.2) - m.supplies) * 0.05; }
        m.projection += ((0.02 + (gdp * share / 1e6).sqrt() * 0.9).clamp(0.02, 0.9) - m.projection) * 0.02;
        if m.nukes > 0 { m.nuke_reliability += ((0.45 + 0.35 * pay.min(1.5)).min(0.97) - m.nuke_reliability) * 0.004; }
    }
}
