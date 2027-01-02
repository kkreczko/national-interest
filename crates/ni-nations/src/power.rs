use ni_core::prelude::*;
use std::collections::BTreeSet;

pub fn strength(c: &Country) -> f64 { c.military.strength() }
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
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let d = (la.sin() * lb.sin() + la.cos() * lb.cos() * (a.1 - b.1).to_radians().cos()).clamp(-1.0, 1.0);
    d.acos() * 6371.0
}
pub fn capital(c: &Country) -> (f64, f64) { let r = c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()); r.map_or((0.0, 0.0), |r| (r.lat, r.lon)) }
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
pub fn cover(w: &World, near: &[BTreeSet<CountryId>], me: CountryId, by: CountryId) -> f64 {
    let shield: f64 = w.country_ids().filter(|x| *x != by && allied(w, me, *x)).map(|x| strength(w.country(x)) * reach(w, near, x, me)).sum();
    let more = strength(w.country(by)) * reach(w, near, by, me);
    more / (strength(w.country(me)) + shield + more).max(1e-9)
}
pub fn drawn(w: &World, near: &[BTreeSet<CountryId>], me: CountryId, by: CountryId) -> f64 {
    let mine = strength(w.country(me));
    w.country_ids().filter(|x| *x != me && *x != by).map(|x| { let f = strength(w.country(x)) * reach(w, near, x, me); (w.diplomacy.threat(by, x) - w.diplomacy.threat(me, x)).max(0.0) * f / (mine + f).max(1e-9) }).fold(0.0, f64::max)
}
pub const FEAR: f64 = 0.25;
pub fn neutral(w: &World, near: &[BTreeSet<CountryId>], c: CountryId) -> bool { w.diplomacy.neutral.contains(&c) && wars_of(w, c).next().is_none() && !near[c.i()].iter().any(|x| w.diplomacy.threat(c, *x) > FEAR) }
pub fn supplies(w: &World, from: CountryId, to: CountryId) -> bool { w.diplomacy.treaties.iter().any(|t| t.kind == TreatyKind::Aid && t.members.len() == 2 && t.members.contains(&from) && t.members.contains(&to) && (t.pays.is_none() || t.members[0] == from)) }
pub fn arms(w: &World, from: CountryId, to: CountryId) -> bool { w.diplomacy.treaties.iter().any(|t| t.kind == TreatyKind::Aid && t.pays.is_none() && t.members.len() == 2 && t.members.contains(&from) && t.members.contains(&to)) }
pub fn given(w: &World, from: CountryId, to: CountryId) -> f64 { w.diplomacy.treaties.iter().filter_map(Treaty::support).filter(|s| s.0 == from && s.1 == to).map(|s| s.2.share).sum::<f64>() * crate::barter::gdp(w, from) }
pub fn supports(w: &World, from: CountryId, to: CountryId) -> bool { w.diplomacy.treaties.iter().filter_map(Treaty::support).any(|(a, b, _)| a == from && b == to) }
pub fn umbrella(w: &World, c: CountryId) -> bool { w.countries.iter().any(|x| x.military.nukes > 0 && (x.id == c || allied(w, c, x.id))) }

pub fn intel(w: &World, me: CountryId, about: CountryId) -> f64 { if me == about { 1.0 } else { w.country(me).services.intel.get(about.i()).copied().unwrap_or(0.2) as f64 } }
pub fn known_strength(w: &World, d: &GameData, me: CountryId, about: CountryId) -> f64 { ni_people::estimate(w, me, about, "military", ni_people::rules::rules(d)).map_or(0.0, |e| e.value) }
pub fn nuke_belief(w: &World, d: &GameData, me: CountryId, about: CountryId) -> f64 {
    let m = &w.country(about).military;
    let i = intel(w, me, about);
    let told = ni_people::estimate(w, me, about, "nuke_reliability", ni_people::rules::rules(d)).map_or(0.0, |e| e.value);
    let proof = m.tested.is_some_and(|d| w.date.months_since(d) < 36);
    if m.nukes == 0 { return if proof { 0.9 } else { (0.5 * m.nuke_program * (1.0 - i)).max(told) }; }
    let guess = told;
    if proof { guess.max(0.95) } else { guess }
}
pub fn guardians(w: &World, d: &GameData, near: &[BTreeSet<CountryId>], me: CountryId, foe: CountryId) -> (f64, f64) {
    let ally = |a: CountryId, b: CountryId| w.diplomacy.treaty(a, b, TreatyKind::Alliance) || w.diplomacy.treaty(a, b, TreatyKind::DefensePact);
    let (mut force, mut dread) = (0.0, 0.0f64);
    for x in w.country_ids().filter(|x| *x != me && *x != foe) {
        if ally(x, foe) { force += 0.7 * known_strength(w, d, me, x) * reach(w, near, x, foe); continue; }
        if ally(x, me) || w.diplomacy.score(x, me) >= 0.0 { continue; }
        let k = 0.4 * ((w.diplomacy.score(x, foe) - 30.0) / 70.0).clamp(0.0, 1.0);
        if k > 0.0 { force += k * known_strength(w, d, me, x) * reach(w, near, x, foe); dread = dread.max(k * ni_military::nuclear::fear(w, me, x)); }
    }
    (force, dread)
}
pub fn aggression(w: &World, c: CountryId) -> f64 {
    let x = w.country(c);
    let lead = w.people.get(x.politics.leader().i()).map_or(0.4, |p| p.traits.aggression);
    let regime = match x.politics.regime { r if r.democratic() => 0.12, Regime::OneParty | Regime::AbsoluteMonarchy => 0.4, _ => 0.6 };
    0.5 * lead + 0.5 * regime
}
pub fn usd(c: &Country, local: f64) -> f64 { local / c.econ.m.fx.max(1e-9) }
pub fn trade_share(w: &World, c: CountryId, with: CountryId) -> f64 { trade_shares(w, c)(with) }
pub fn trade_shares(w: &World, c: CountryId) -> impl Fn(CountryId) -> f64 + '_ {
    let (f, i) = (&w.trade.flow, c.i());
    let total = f.get(i).map_or(0.0, |row| row.iter().map(|x| *x as f64).sum::<f64>() + f.iter().map(|r| r.get(i).copied().unwrap_or(0.0) as f64).sum::<f64>());
    move |with| {
        if total <= 0.0 { return 0.0; }
        (f[i].get(with.i()).copied().unwrap_or(0.0) as f64 + f.get(with.i()).and_then(|r| r.get(i)).copied().unwrap_or(0.0) as f64) / total
    }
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
    crate::menace::settle(w, ctx.data);
}
pub fn goals(c: &Country, d: &CountryDef) -> std::collections::BTreeMap<String, f64> {
    let free = c.politics.regime.democratic();
    let size = (d.ind("gdp_musd") / 25e6).sqrt().min(1.0);
    let poor = (1.0 - d.ind("gdp_pc_ppp") / 50_000.0).clamp(0.0, 1.0);
    [("growth", 0.7 + 0.3 * poor), ("stability", 0.6 + 0.2 * (1.0 - d.ind("stability"))), ("power", if free { 0.15 } else { 0.55 } + 0.4 * size), ("security", 0.55), ("prestige", 0.25 + 0.4 * size), ("ideology", if free { 0.4 } else { 0.5 }), ("survival", if free { 0.75 } else { 0.95 }), ("wealth", 0.45 + 0.4 * (1.0 - c.clean()))]
        .into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
