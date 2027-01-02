use crate::{loss::*, money, stat::*, weather::*};
use ni_core::{model::climate::*, prelude::*};
use DisasterKind::*;
use EntityRef as E;

pub fn place(w: &World, d: &GameData, r: RegionId, evacuated: f64) -> Place {
    let c = w.country(w.region_loc[r.i()].0);
    let x = w.region(r);
    let (care, works) = (&w.climate.care[c.id.i()], &w.climate.works[r.i()]);
    let farmers = x.groups[GroupKind::Farmers.i()].size / x.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
    Place { pop: x.pop.total(), old: x.pop.ages.iter().skip(13).flatten().sum(), dev: dev(c, d, care), levees: works.levees.level, reservoirs: works.reservoirs.level, rescue: (care.rescue.level * x.ward.rescue()).min(1.0), evacuated, rural: farmers * 1.6 }
}
pub fn guess_force(kind: DisasterKind, x: &Weather, z: &Zone, p: &Place) -> f64 {
    match kind {
        Flood => x.flood as f64 - guard(p),
        Hurricane => if x.storm >= 64.0 { (x.storm as f64 - 64.0) / 25.0 + 0.05 } else { -1.0 },
        HeatWave => x.heat as f64 - 0.3,
        ColdWave => x.cold as f64 - 0.3,
        Wildfire => (x.fire as f64 / z.fire - 1.0) * 2.5,
        Drought => (x.dry as f64 - 1.35) * if z.p.iter().sum::<f64>() < 120.0 { 0.0 } else { 1.0 },
        _ => -1.0,
    }
}
pub const WEATHER: [DisasterKind; 6] = [Flood, Hurricane, HeatWave, ColdWave, Wildfire, Drought];

pub fn evacuated(w: &World, r: RegionId, kind: DisasterKind, date: Date) -> f64 {
    if !matches!(kind, Flood | Hurricane | Wildfire) { return 0.0; }
    let c = w.region_loc[r.i()].0;
    let care = &w.climate.care[c.i()];
    let seen = w.climate.warnings.iter().find(|x| x.region == r && x.kind == kind && x.date == date).map_or(0.0, |x| x.chance as f64);
    let ordered = w.climate.evacuations.iter().filter(|x| x.region == r && date.months_since(x.date) <= 1).map(|x| x.share).fold(0.0, f64::max);
    (ordered * compliance(w, r)).max(0.6 * care.warning.level * seen).min(0.95)
}
pub fn compliance(w: &World, r: RegionId) -> f64 {
    let c = w.region_loc[r.i()].0;
    let seen = w.climate.traces[r.i()].iter().any(|t| t.dead > 20.0 && w.date.months_since(t.date) < 120);
    (0.3 + 0.45 * w.climate.care[c.i()].trust + 0.2 * w.country(c).society.trust + if seen { 0.12 } else { 0.0 }).clamp(0.1, 0.97)
}

pub fn begin(w: &mut World, d: &GameData, st: &Stat, now: Date) {
    let mut hits: Vec<(CountryId, DisasterKind, RegionId, f64)> = vec![];
    for (i, z) in st.zones.iter().enumerate() {
        let r = RegionId(i as u16);
        let c = w.region_loc[i].0;
        let p = place(w, d, r, 0.0);
        for k in WEATHER {
            let f = guess_force(k, &w.climate.now[i], z, &p);
            if f > 0.0 { hits.push((c, k, r, f)); }
        }
    }
    hits.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.3.total_cmp(&a.3)).then(a.2.cmp(&b.2)));
    let mut fresh: Vec<u32> = vec![];
    for (c, k, r, f) in hits {
        let near = |d: &Disaster| matches!(k, Drought | HeatWave | ColdWave) || d.sites.iter().any(|s| km(&st.zones[s.region.i()], &st.zones[r.i()]) < 1000.0);
        let same = |x: &Disaster| x.active() && x.country == c && x.kind == k;
        let at = w.climate.disasters.iter().position(|x| same(x) && x.site(r).is_some()).or_else(|| w.climate.disasters.iter().position(|x| same(x) && now.months_since(x.started) < 12 && near(x)));
        let share = evacuated(w, r, k, now);
        let t = toll(k, f, 1.0, &st.zones[r.i()], &place(w, d, r, share));
        match at {
            Some(i) if w.climate.disasters[i].site(r).is_some() => {
                let again = matches!(k, Flood | Hurricane) && now.months_since(w.climate.disasters[i].started) > 0;
                if again { strike(w, i, r, f, t, share); } else if let Some(s) = w.climate.disasters[i].sites.iter_mut().find(|s| s.region == r) { s.force = s.force.max(f); }
            }
            Some(i) => strike(w, i, r, f, t, share),
            None => if worth(w, r, k, f, &t) {
                let i = open(w, c, k, r, now, None);
                strike(w, i, r, f, t, share);
                fresh.push(w.climate.disasters[i].id);
            },
        }
    }
    announce(w, d, &fresh);
}
fn worth(w: &World, r: RegionId, k: DisasterKind, f: f64, t: &Toll) -> bool {
    match k { Drought => f > 0.0 && w.region(r).pop.total() > 30.0, HeatWave | ColdWave => t.dead >= 10.0, _ => t.dead >= 5.0 || t.displaced >= 2.0 }
}
pub fn open(w: &mut World, c: CountryId, kind: DisasterKind, r: RegionId, now: Date, source: Option<IndustryId>) -> usize {
    let cause = w.cause(None, &format!("cause.climate.{}", kind.id()), args! {"region" => E::Region(r)}, false);
    let warned = w.climate.warnings.iter().any(|x| x.region == r && x.kind == kind && x.date == now && x.chance > 0.3);
    let id = w.climate.next_id;
    w.climate.next_id += 1;
    w.climate.disasters.push(Disaster { id, kind, country: c, started: now, ended: None, cause, sites: vec![], force: 0.0, peak: 0.0, dead: 0.0, displaced: 0.0, loss: 0.0, loss_crops: 0.0, warned, source, strain: None, need: 0.0, stock: 0.0, met: 0.0, spent: 0.0, foreign: 0.0, stolen: 0.0, thief: None, probed: None,
        troops: 0.0, measures: 0.0, food: 0.0, acted: None, appeal: None, offers: vec![], tone: None, op: None, revealed: false, grade: 0.5, blame: None, praise: None, told: 0.0 });
    w.climate.disasters.len() - 1
}
pub fn strike(w: &mut World, i: usize, r: RegionId, force: f64, t: Toll, share: f64) {
    let kind = w.climate.disasters[i].kind;
    let x = w.region_mut(r);
    let hit = t.damage * (1.0 - x.damage);
    x.damage = (x.damage + hit).min(1.0);
    kill(x, t.dead, matches!(kind, HeatWave | ColdWave));
    x.ward.admit(1, t.hurt);
    let loss = hit * 2.8 * x.econ.gdp_y;
    if hit > 0.004 { let k = (hit * 2.5).min(0.6); let n = w.network.regions; for e in w.network.edges.iter_mut().filter(|e| e.a < n && e.b < n && (e.a == r.0 || e.b == r.0) && !matches!(e.mode, Mode::Sea)) { e.damage = (e.damage + k * (1.0 - e.damage)).min(0.85); } }
    let g = &mut w.climate.disasters[i];
    match g.sites.iter_mut().find(|s| s.region == r) {
        Some(s) => { s.force = s.force.max(force); s.dead += t.dead; s.hurt += t.hurt; s.displaced = s.displaced.max(t.displaced); s.damage += hit; s.exposed = s.exposed.max(t.exposed); s.evacuated = s.evacuated.max(share); s.crops = s.crops.max(t.crops); }
        None => g.sites.push(Site { region: r, force, exposed: t.exposed, dead: t.dead, hurt: t.hurt, displaced: t.displaced, damage: hit, evacuated: share, immune: 0.0, sick: 0.0, crops: t.crops }),
    }
    g.loss += loss;
    total(g);
}
fn total(g: &mut Disaster) {
    g.dead = g.sites.iter().map(|s| s.dead).sum();
    g.displaced = g.sites.iter().map(|s| s.displaced).sum();
    g.force = g.sites.iter().map(|s| s.force).fold(-9.0, f64::max);
    g.peak = g.peak.max(g.force);
}
pub fn importance(w: &World, g: &Disaster) -> f64 {
    let c = w.country(g.country);
    let slow = match g.kind { Drought => 14.0 + 10.0 * (g.sites.iter().map(|s| s.exposed).sum::<f64>() / c.population().max(1e-9)).min(1.0) + 3.0 * g.force.min(3.0), Epidemic => 14.0, _ => 0.0 };
    (size(g.official(), g.displaced, g.loss / c.econ.m.gdp.max(1e-9)) + slow).min(84.0)
}
pub fn facts(g: &Disaster) -> Args {
    let r = worst(g).map_or(E::Country(g.country), |s| E::Region(s.region));
    let mut a = args! {"country" => E::Country(g.country), "region" => r, "dead" => whole(tidy(g.official())), "displaced" => whole(tidy(g.displaced * 1000.0)), "loss" => whole(tidy(g.loss + g.loss_crops)), "regions" => g.sites.len()};
    if let Some(i) = g.source { a.insert("industry".into(), json!(E::Industry(g.country, i))); }
    if g.kind == Earthquake { a.insert("magnitude".into(), json!((g.peak * 10.0).round() / 10.0)); }
    a
}
pub fn worst(g: &Disaster) -> Option<&Site> { g.sites.iter().max_by(|a, b| a.dead.total_cmp(&b.dead).then(a.displaced.total_cmp(&b.displaced)).then(a.force.total_cmp(&b.force)).then(b.region.cmp(&a.region))) }
pub fn report(w: &mut World, i: usize, key: &str, importance: f64, more: Args) {
    let g = &w.climate.disasters[i];
    let mut a = facts(g);
    a.extend(more);
    let e = Event::new(key, importance).country(g.country).cause(g.cause).args(a);
    let e = match worst(g) { Some(s) => e.region(s.region).entity(E::Region(s.region)), None => e };
    w.emit(e);
}
pub fn announce(w: &mut World, d: &GameData, ids: &[u32]) {
    for id in ids {
        let Some(i) = w.climate.disasters.iter().position(|g| g.id == *id) else { continue };
        let g = &w.climate.disasters[i];
        let (kind, how) = (g.kind, importance(w, g));
        w.climate.disasters[i].told = w.climate.disasters[i].dead.max(30.0);
        let mine = kind == Accident && w.climate.disasters[i].source.is_some_and(|x| d.industries[x.i()].id.ends_with("_mining"));
        report(w, i, &format!("climate.start.{}", if mine { "mine" } else { kind.id() }), how, args! {});
        verdict(w, i);
    }
}
fn verdict(w: &mut World, i: usize) {
    let g = &w.climate.disasters[i];
    let c = g.country;
    let (care, works) = (&w.climate.care[c.i()], worst(g).map(|s| w.climate.works[s.region.i()]).unwrap_or_default());
    let ready = match g.kind { Flood => works.levees.level, Drought => works.reservoirs.level, Earthquake | Accident => care.rescue.level, _ => 0.5 * (care.warning.level + care.rescue.level) };
    let people = w.country(c).population().max(1e-9);
    let weight = (g.dead / 1000.0 / people * 4000.0 + g.displaced / people * 4.0).min(1.0) * if g.kind == Epidemic { 0.0 } else { 1.0 };
    if weight < 0.02 { return; }
    let good = ready > 0.62;
    let key = if good { "cause.climate.prepared" } else { "cause.climate.unprepared" };
    let a = args! {"disaster" => format!("#disaster.{}", g.kind.id()), "region" => worst(g).map_or(E::Country(c), |s| E::Region(s.region))};
    let cause = w.cause(Some(c), key, a, false);
    let m = weight * if good { 0.12 } else { -0.35 * (0.75 - ready).max(0.1) };
    for k in 0..10 { w.impact(E::Group(c, k), m, 0.0, cause); }
}

fn power(z: &Zone) -> f64 { 1.0 - 10f64.powf(-(z.quake_max - 6.0)) }
pub fn ground(w: &mut World, ctx: &Ctx, st: &Stat, now: Date) {
    let mut fresh = vec![];
    for (i, z) in st.zones.iter().enumerate() {
        w.climate.quake[i].built += z.quake / 12.0;
        if w.climate.quake[i].built < w.climate.quake[i].limit { continue; }
        let mut rng = ctx.rng("climate.quake", i as u64);
        w.climate.quake[i] = Hazard { built: 0.0, limit: -(1.0 - rng.f()).ln() };
        let m = 6.0 - (1.0 - rng.f() * power(z)).log10();
        let aim = (2.1 * rng.normal() - 4.1).exp().min(3.0);
        let near: Vec<(usize, f64)> = z.near.iter().filter(|n| n.1 < 10f64.powf(0.5 * m - 1.85) * 1.6).map(|n| (n.0, 0.35)).collect();
        let r = RegionId(i as u16);
        let t = toll(Earthquake, m, aim, z, &place(w, ctx.data, r, 0.0));
        if t.dead < 5.0 && t.displaced < 2.0 { continue; }
        let c = w.region_loc[i].0;
        let g = open(w, c, Earthquake, r, now, None);
        strike(w, g, r, m, t, 0.0);
        fresh.push(w.climate.disasters[g].id);
        for (j, k) in near {
            let rj = RegionId(j as u16);
            let t = toll(Earthquake, m - 0.5, aim * k, &st.zones[j], &place(w, ctx.data, rj, 0.0));
            if t.dead < 5.0 { continue; }
            let cj = w.region_loc[j].0;
            let at = if cj == c { g } else { match w.climate.disasters.iter().position(|x| x.kind == Earthquake && x.started == now && x.country == cj && x.sites.iter().all(|s| km(&st.zones[s.region.i()], z) < 1500.0)) { Some(k) => k, None => { let k = open(w, cj, Earthquake, rj, now, None); fresh.push(w.climate.disasters[k].id); k } } };
            strike(w, at, rj, m - 0.5, t, 0.0);
        }
    }
    announce(w, ctx.data, &fresh);
}

const RISKY: [(&str, f64, f64); 13] = [("coal_mining", 1.0, 0.0), ("oil_refining", 1.2, 0.8), ("petrochemicals", 1.5, 1.2), ("fertilizer_plants", 1.3, 1.6), ("oil_extraction", 0.5, 0.3), ("gas_extraction", 0.5, 0.4), ("steelmaking", 0.4, 0.1), ("nonferrous_mining", 0.4, 0.3), ("iron_mining", 0.25, 0.3), ("gold_mining", 0.3, 0.2), ("textile_mills", 0.12, 0.0), ("clothing_ind", 0.12, 0.0), ("power_nuclear", 0.1, 25.0)];
pub fn industry(w: &mut World, ctx: &Ctx, now: Date) {
    let d = ctx.data;
    let risky: Vec<(IndustryId, f64, f64)> = RISKY.iter().filter_map(|x| Some((d.find_industry(x.0)?, x.1, x.2))).collect();
    let (rules, green) = (d.policy("business_regulation"), d.policy("environment_regulation"));
    let mut fresh = vec![];
    for c in w.country_ids() {
        let co = w.country(c);
        let lax = (1.55 - 0.7 * co.policy(rules) - 0.25 * co.honesty() - 0.25 * co.policy(green)).max(0.25) * (1.8 - 1.4 * dev(co, d, &w.climate.care[c.i()]));
        let mut load = vec![0.0; co.regions.len()];
        for p in &co.econ.plants { if let Some(k) = risky.iter().find(|k| k.0 == p.industry) { load[p.region as usize] += k.1 * (p.workers.max(0.0) / 30.0).powf(0.6).min(6.0) * (0.4 + p.utilization * p.utilization) * lax; } }
        for (n, l) in load.into_iter().enumerate() {
            let r = &w.country(c).regions[n];
            let i = r.id.i();
            let shaken = 1.0 + 6.0 * r.damage + 0.3 * (w.climate.now[i].flood.max(0.0) as f64);
            let h = &mut w.climate.wear[i];
            h.built += l * shaken * 0.0021;
            if h.built < h.limit { continue; }
            let mut rng = ctx.rng("climate.accident", i as u64);
            *h = Hazard { built: 0.0, limit: -(1.0 - rng.f()).ln() };
            let co = w.country(c);
            let pick: Vec<(IndustryId, f64, f64)> = co.econ.plants.iter().filter(|p| p.region as usize == n && p.capacity > 0.0).filter_map(|p| risky.iter().find(|k| k.0 == p.industry).map(|k| (k.0, k.1 * (p.workers.max(0.0) / 30.0).powf(0.6).min(6.0) * (0.4 + p.utilization * p.utilization), k.2))).collect();
            let Some(k) = rng.weighted(&pick.iter().map(|x| x.1).collect::<Vec<_>>()) else { continue };
            let force = (-(1.0 - rng.f()).ln() * 0.9 * lax.powf(0.3)).min(5.5);
            let r = co.regions[n].id;
            let t = toll(Accident, force, pick[k].2, st_zone(ctx, r), &place(w, d, r, 0.0));
            if t.dead < 10.0 && t.displaced < 5.0 { continue; }
            let g = open(w, c, Accident, r, now, Some(pick[k].0));
            strike(w, g, r, force, t, 0.0);
            fresh.push(w.climate.disasters[g].id);
            blame_owner(w, ctx.data, g, r, pick[k].0);
        }
    }
    announce(w, ctx.data, &fresh);
}
fn st_zone<'a>(ctx: &'a Ctx, r: RegionId) -> &'a Zone { &crate::stat(ctx.data).zones[r.i()] }
fn blame_owner(w: &mut World, d: &GameData, g: usize, r: RegionId, k: IndustryId) {
    let (c, n) = w.region_loc[r.i()];
    let co = w.country(c);
    let owner = co.econ.plants.iter().filter(|p| p.region == n && p.industry == k).filter_map(|p| p.owner).next();
    let Some(ceo) = owner.and_then(|f| w.firm(f).ceo).filter(|p| w.person(*p).active()) else { return };
    let cause = w.climate.disasters[g].cause;
    w.impact(E::Firm(owner.unwrap_or(FirmId::new(c, 0))), -0.4, 0.0, cause);
    if let Some(s) = w.person(ceo).secrets.iter().position(|s| s.key == "safety_fraud" && !s.public) {
        if let Some((mc, m, j)) = ni_people::leak::any_journalist(w, ceo, ni_people::rules::rules(d)) { ni_people::press::open(w, mc, m, j, E::Person(ceo), Some(s as u16), None, 0.55, None, ni_people::rules::rules(d)); }
    }
}

pub fn germs(w: &mut World, ctx: &Ctx, st: &Stat, now: Date) {
    let care = ctx.data.policy("public_health");
    let mut fresh = vec![];
    for i in 0..st.zones.len() {
        let c = w.region_loc[i].0;
        let co = w.country(c);
        let r = w.region(RegionId(i as u16));
        let pop = r.pop.total();
        let homeless: f64 = w.climate.active().flat_map(|g| &g.sites).filter(|s| s.region.i() == i).map(|s| s.displaced).sum::<f64>() / pop.max(1e-9);
        let dense = (pop / st.zones[i].area * 1000.0 / 100.0).clamp(0.05, 20.0).powf(0.3);
        let x = &w.climate.now[i];
        let season = 1.0 + 0.4 * ((x.temp - 22.0) as f64 / 8.0).clamp(0.0, 1.0) + 0.3 * ((4.0 - x.temp) as f64 / 10.0).clamp(0.0, 1.0);
        let weak = (1.15 - co.society.health - 0.15 * co.policy(care)).clamp(0.05, 1.0);
        let push = 0.0065 * (pop / 5000.0).min(8.0).powf(0.5) * dense * season * weak.powf(1.5) * (1.0 + 25.0 * homeless);
        let h = &mut w.climate.germs[i];
        h.built += push;
        if h.built < h.limit { continue; }
        let mut rng = ctx.rng("climate.germs", i as u64);
        *h = Hazard { built: 0.0, limit: -(1.0 - rng.f()).ln() };
        let catch = 1.05 + (rng.normal() * 0.8 - 1.5).exp();
        let lethal = (10f64.powf(rng.range(-4.2, -1.7)) / catch.powi(2) * 1.5).min(0.05);
        let id = w.climate.next_id;
        seed(w, RegionId(i as u16), (id, catch, lethal), 0.02, now, &mut fresh);
    }
    announce(w, ctx.data, &fresh);
}
pub fn seed(w: &mut World, r: RegionId, strain: (u32, f64, f64), sick: f64, now: Date, fresh: &mut Vec<u32>) {
    let c = w.region_loc[r.i()].0;
    let at = w.climate.disasters.iter().position(|g| g.active() && g.country == c && g.strain.is_some_and(|s| s.0 == strain.0));
    let i = at.unwrap_or_else(|| { let i = open(w, c, Epidemic, r, now, None); w.climate.disasters[i].strain = Some(strain); fresh.push(w.climate.disasters[i].id); i });
    let pop = w.region(r).pop.total();
    let g = &mut w.climate.disasters[i];
    if g.site(r).is_none() { g.sites.push(Site { region: r, force: strain.1, exposed: pop, dead: 0.0, hurt: 0.0, displaced: 0.0, damage: 0.0, evacuated: 0.0, immune: 0.0, sick, crops: 0.0 }); total(g); }
}

pub fn care(w: &World, g: &Disaster, d: &GameData) -> f64 {
    let c = &w.climate.care[g.country.i()];
    let exposed: f64 = g.sites.iter().map(|s| s.exposed).sum();
    let army = (g.troops / (0.4 + 0.004 * exposed)).min(1.0) * 0.3;
    let abroad = (g.foreign / g.need.max(1e-9)).min(1.0) * 0.1;
    (0.12 + 0.2 * dev(w.country(g.country), d, c) + 0.35 * c.rescue.level + army + abroad + 0.12 * g.met).min(1.0)
}
pub fn hygiene(w: &World, c: CountryId) -> f64 { 0.12 + 0.16 * w.country(c).society.health + 0.1 * w.climate.care[c.i()].rescue.level }
pub fn need(w: &World, g: &Disaster) -> f64 {
    let c = w.country(g.country);
    let head = c.econ.m.gdp / c.population().max(1e-9);
    let hungry: f64 = if g.kind == Drought { g.sites.iter().map(|s| s.exposed * 0.012 * s.force.min(3.0)).sum() } else { 0.0 };
    let sick: f64 = g.sites.iter().map(|s| s.sick).sum::<f64>() * 0.15;
    (g.displaced * 0.05 + g.sites.iter().map(|s| s.hurt).sum::<f64>() / 1000.0 * 0.3 + hungry + sick) * head
}
fn fight(w: &World, g: &Disaster, d: &GameData) -> f64 { (care(w, g, d) + 0.25 * g.troops.min(20.0) / 20.0).min(1.0) }

pub struct Course { pub dead: Vec<f64>, pub crops: f64, help: f64, hits: Vec<(RegionId, f64)>, spread: Vec<(RegionId, (u32, f64, f64), f64)> }
pub fn course(w: &World, d: &GameData, st: &Stat, g: &mut Disaster) -> Course {
    let now = w.date;
    let (mut hits, mut spread) = (vec![], vec![]);
    let c = g.country;
    let p0 = place(w, d, g.sites[0].region, 0.0);
    let help = care(w, g, d);
    let push = fight(w, g, d);
    g.need = need(w, g);
    let used = g.stock.min(g.need);
    let fed = g.food.min(1.0) * if g.kind == Drought { 0.6 } else { 0.25 };
    g.stock -= used;
    g.food = (g.food - 0.5).max(0.0);
    let own = 0.15 + 0.45 * p0.dev;
    g.met = if g.need > 0.0 { (own + fed + (1.0 - own) * used / g.need).min(1.0) } else { 1.0 };
    let tone = g.tone.map_or(0.0, |t| match t { Tone::Truth => 0.1, Tone::Calm => -0.08, Tone::Silence => -0.2 });
    let mut dead_now = vec![0.0; g.sites.len()];
    let mut crops = 0.0;
    for (n, s) in g.sites.iter_mut().enumerate() {
        let z = &st.zones[s.region.i()];
        let x = w.climate.now[s.region.i()];
        let v = p0.weak();
        let mut dead = s.hurt * 0.14 * (1.1 - help) * (0.4 + v);
        s.hurt *= 0.4;
        dead += s.displaced * 1000.0 * 2.5e-4 * (0.05 + v * v) * (1.0 - g.met);
        let p = place(w, d, s.region, s.evacuated);
        let back = 0.2 + 0.35 * g.met;
        match g.kind {
            Drought => {
                let f = guess_force(Drought, &x, z, &p);
                s.force = if f > s.force { f } else { s.force + (f - s.force) * 0.5 };
                let lack = (1.0 - g.met) * s.force.max(0.0);
                dead += s.exposed * 1000.0 * 1.4e-3 * v.powi(5) * lack.powf(1.3);
                s.displaced = s.displaced * 0.92 + s.exposed * 0.01 * lack * v;
                crops += farm(w, st, s.region) / 12.0 * (1.0 - w.climate.effects[s.region.i()].crops as f64).max(0.0);
            }
            Wildfire => {
                let dry = guess_force(Wildfire, &x, z, &p);
                let grow = (0.55 + 0.35 * dry.clamp(-1.0, 2.0) - 0.75 * push).clamp(0.05, 1.5);
                let next = s.force * grow;
                let t = toll(Wildfire, next, 1.0, z, &p);
                if next > 0.25 { dead += t.dead * 0.6; s.displaced = s.displaced.max(t.displaced * 0.8); let r = w.region(s.region); let hit = t.damage * 0.5 * (1.0 - r.damage); hits.push((s.region, hit)); s.damage += hit; g.loss += hit * 2.8 * r.econ.gdp_y; }
                s.force = next;
                s.displaced *= 1.0 - back;
            }
            HeatWave | ColdWave => {
                let f = guess_force(g.kind, &x, z, &p);
                let started = g.started == now;
                if f > 0.0 && !started { dead += toll(g.kind, f, 1.0, z, &p).dead * (0.8 - 0.4 * help - tone); }
                s.force = if f > 0.0 { f } else { s.force * 0.3 };
            }
            Epidemic => {
                let (id, catch, lethal) = g.strain.unwrap_or((0, 1.0, 0.0));
                let pop = w.region(s.region).pop.total();
                let hygiene = hygiene(w, c) + 0.08 * g.met + 0.5 * tone;
                let r = catch * (1.0 - s.immune / pop.max(1e-9)).max(0.0) * (1.0 - hygiene).max(0.2) * (1.0 - 0.62 * g.measures);
                let r = r * (1.0 - (0.07 * now.months_since(g.started) as f64 * (0.6 + w.climate.care[c.i()].rescue.level)).min(0.55));
                let new = (s.sick * (r + r * r + r * r * r + r.powi(4)) / 2.0).min((pop - s.immune) * 0.35).max(0.0);
                dead += new * 1000.0 * lethal * (0.4 + 1.2 * v) * (1.35 - 0.6 * help) * (1.0 + 2.0 * (new / pop.max(1e-9)));
                s.immune = (s.immune + new).min(pop);
                s.sick = if new < 0.002 { 0.0 } else { new * 0.5 };
                s.force = s.sick / pop.max(1e-9) * 1000.0;
                if s.sick > 0.5 { for k in &z.near { let far = s.sick * 2e-4 * (600.0 / (k.1 + 200.0)) * (1.0 - 0.8 * g.measures); if far > 0.002 { spread.push((RegionId(k.0 as u16), (id, catch, lethal), far.min(0.5))); } } }
            }
            _ => {
                let f = if g.kind == Flood { guess_force(Flood, &x, z, &p).max(0.0) } else { 0.0 };
                s.force = (s.force * 0.45).max(f);
                s.displaced *= 1.0 - back * (1.0 - 0.5 * w.region(s.region).damage.min(1.0));
                if g.kind == Earthquake { s.force = (s.force - 1.0).max(0.0); }
            }
        }
        s.crops *= 0.85;
        s.dead += dead;
        dead_now[n] = dead;
    }
    g.loss_crops += crops;
    Course { dead: dead_now, crops, help, hits, spread }
}
pub struct NextMonth { pub dead: f64, pub displaced: f64, pub met: f64 }
pub fn ahead(w: &World, d: &GameData, st: &Stat, mut g: Disaster) -> NextMonth {
    let x = course(w, d, st, &mut g);
    NextMonth { dead: x.dead.iter().sum(), displaced: g.sites.iter().map(|s| s.displaced).sum(), met: g.met }
}
pub fn ongoing(w: &mut World, ctx: &Ctx, st: &Stat) {
    let now = w.date;
    let travel: Vec<f64> = w.countries.iter().map(|c| (c.econ.m.gdp / c.econ.m.fx.max(1e-9)).max(0.0).sqrt()).collect();
    let mut fresh = vec![];
    let mut spread: Vec<(RegionId, (u32, f64, f64), f64)> = vec![];
    for i in 0..w.climate.disasters.len() {
        if !w.climate.disasters[i].active() || w.climate.disasters[i].started > now { continue; }
        let mut g = w.climate.disasters[i].clone();
        let x = course(w, ctx.data, st, &mut g);
        for (r, hit) in x.hits { w.region_mut(r).damage += hit; }
        spread.extend(x.spread);
        let (dead_now, crops, help) = (x.dead, x.crops, x.help);
        for (s, dead) in g.sites.iter().zip(&dead_now) { let old = matches!(g.kind, HeatWave | ColdWave); kill(w.region_mut(s.region), *dead, old); }
        if let Some(strain) = g.strain {
            let away = g.sites.iter().map(|s| s.sick).sum::<f64>() * 2e-5 * (1.0 - 0.8 * g.measures);
            if away > 0.002 { let mut rng = ctx.rng("climate.travel", g.id as u64); for _ in 0..3 { if let Some(k) = rng.weighted(&travel) { spread.push((w.countries[k].capital, strain, away.min(0.5))); } } }
        }
        total(&mut g);
        w.climate.disasters[i] = g;
        judge(w, ctx, i, help);
        shelter(w, st, i);
        if crops > 0.0 { money::insurance(w, st, i); }
        news(w, i);
        close(w, i, now);
    }
    for (r, s, sick) in spread {
        if w.climate.disasters.iter().any(|g| g.strain.is_some_and(|x| x.0 == s.0) && g.sites.iter().any(|x| x.region == r)) { continue; }
        let guarded = w.climate.disasters.iter().filter(|g| g.country == w.region_loc[r.i()].0 && g.strain.is_some_and(|x| x.0 == s.0)).map(|g| g.measures).fold(0.0, f64::max);
        seed(w, r, s, sick * (1.0 - 0.7 * guarded), now, &mut fresh);
    }
    announce(w, ctx.data, &fresh);
}
pub const FARMS: [&str; 5] = ["grain_farming", "rice_farming", "horticulture", "cash_crops", "livestock_farming"];
pub fn farm(w: &World, st: &Stat, r: RegionId) -> f64 {
    let (c, n) = w.region_loc[r.i()];
    let e = &w.country(c).econ;
    let ids = &st.farms;
    e.plants.iter().filter(|p| p.region == n && ids.iter().any(|x| x.0 == p.industry)).map(|p| p.capacity * p.utilization * ids.iter().find(|x| x.0 == p.industry).map_or(0.0, |x| x.1.iter().map(|(g, q)| q * e.price[g.i()]).sum::<f64>())).sum::<f64>() * WEEKS_PER_YEAR
}

pub fn expected(w: &World, d: &GameData, c: CountryId) -> f64 { 0.42 + 0.22 * dev(w.country(c), d, &w.climate.care[c.i()]) }
fn judge(w: &mut World, ctx: &Ctx, i: usize, help: f64) {
    let g = &w.climate.disasters[i];
    let c = g.country;
    let age = w.date.months_since(g.started);
    let speed = match g.acted { Some(a) => 1.0 - 0.25 * a.months_since(g.started).max(0) as f64, None => if age > 0 || g.kind != Drought { 0.15 } else { 0.4 } }.clamp(0.0, 1.0);
    let honest = match g.tone { Some(Tone::Truth) => 1.0, None => 0.6, _ => if g.revealed { 0.0 } else { 0.55 } };
    let now = 0.4 * g.met + 0.25 * help + 0.2 * speed + 0.15 * honest;
    let grade = g.grade + (now - g.grade) * 0.5;
    let people = w.country(c).population().max(1e-9);
    let serious = (g.dead / 1000.0 / people * 5000.0 + g.displaced / people * 6.0 + g.loss / w.country(c).econ.m.gdp.max(1e-9) * 6.0 + if g.kind == Drought { 0.25 * g.force * g.sites.iter().map(|s| s.exposed).sum::<f64>() / people } else { 0.0 }).min(1.0);
    let expected = expected(w, ctx.data, c);
    w.climate.disasters[i].grade = grade;
    if serious < 0.02 { return; }
    let (gap, a) = (grade - expected, args! {"disaster" => format!("#disaster.{}", w.climate.disasters[i].kind.id()), "region" => worst(&w.climate.disasters[i]).map_or(E::Country(c), |s| E::Region(s.region))});
    let old = if gap > 0.0 { w.climate.disasters[i].praise } else { w.climate.disasters[i].blame };
    let cause = old.unwrap_or_else(|| {
        let mut a = a;
        if gap <= 0.0 && let Some(m) = responsible(w, c) { a.insert("by".into(), json!(E::Person(m))); }
        w.cause(Some(c), if gap > 0.0 { "cause.climate.help" } else { "cause.climate.neglect" }, a, false)
    });
    { let g = &mut w.climate.disasters[i]; if gap > 0.0 { g.praise = Some(cause); } else { g.blame = Some(cause); } }
    let m = (gap * serious * if gap > 0.0 { 0.5 } else { 0.9 }).clamp(-0.4, 0.2);
    for k in 0..10 { w.impact(E::Group(c, k), m, 0.0, cause); }
    let sites: Vec<(RegionId, f64)> = w.climate.disasters[i].sites.iter().map(|s| (s.region, (s.dead / 1000.0 + s.displaced) / w.region(s.region).pop.total().max(1e-9))).collect();
    for (r, k) in sites { if k > 0.002 { w.impact(E::Region(r), m * 1.5, 0.0, cause); if gap < 0.0 { let to = (w.region(r).unrest - gap * (k * 4.0).min(0.3)).min(1.0); w.stir(r, to, "why.unrest.disaster", Some(cause)); } } }
}
pub fn responsible(w: &World, c: CountryId) -> Option<PersonId> { let p = &w.country(c).politics; p.holder(Office::Interior).or_else(|| p.holder(Office::HeadOfGovernment)).filter(|x| *x != p.leader()) }

fn shelter(w: &mut World, st: &Stat, i: usize) {
    let g = &w.climate.disasters[i];
    let c = g.country;
    let moves: Vec<(RegionId, f64)> = g.sites.iter().filter(|s| s.displaced > 1.0).filter_map(|s| host(w, st, c, s.region).map(|h| (h, s.displaced * (1.0 - g.met)))).collect();
    for (h, n) in moves { let x = w.region(h); let k = n / x.pop.total().max(1e-9); let to = (x.unrest + (0.6 * k).min(0.06)).min(1.0); w.stir(h, to, "why.unrest.displaced", None); }
}
pub fn host(w: &World, st: &Stat, c: CountryId, r: RegionId) -> Option<RegionId> {
    let hurt = |x: &Region| w.climate.active().any(|g| g.sites.iter().any(|s| s.region == x.id && s.displaced > 1.0));
    w.country(c).regions.iter().filter(|x| x.id != r && x.occupied_by.is_none() && !hurt(x)).min_by(|a, b| km(&st.zones[a.id.i()], &st.zones[r.i()]).total_cmp(&km(&st.zones[b.id.i()], &st.zones[r.i()]))).map(|x| x.id)
}
fn news(w: &mut World, i: usize) {
    let g = &w.climate.disasters[i];
    if g.dead < 100.0 || g.dead < g.told * 3.0 { return; }
    let how = importance(w, g);
    let key = if g.kind == Epidemic { "climate.epidemic_grows" } else { "climate.toll" };
    let kind = format!("#disaster.{}", g.kind.id());
    w.climate.disasters[i].told = w.climate.disasters[i].dead;
    report(w, i, key, how, args! {"disaster" => kind});
}
fn close(w: &mut World, i: usize, now: Date) {
    let g = &w.climate.disasters[i];
    let age = now.months_since(g.started);
    let people = w.country(g.country).population().max(1e-9);
    let calm = match g.kind { Drought => g.force < -0.25, Epidemic => g.sites.iter().all(|s| s.sick <= 0.0), Wildfire => g.force < 0.25, HeatWave | ColdWave => g.force < 0.5 && g.sites.iter().all(|s| s.force < 0.5), _ => g.force < 0.5 };
    let home = g.displaced < (0.001 * people).clamp(3.0, 120.0);
    if !(calm && home || calm && age > 14 || age > 90) || age < 1 { return; }
    let (id, kind, how, grade, dead) = (g.id, g.kind, importance(w, g) * 0.6, g.grade, g.dead);
    let leader = w.country(g.country).politics.leader();
    let traces: Vec<(RegionId, Trace)> = g.sites.iter().map(|s| (s.region, Trace { disaster: id, kind, date: now, dead: s.dead, displaced: s.displaced, grade, leader })).collect();
    for (r, t) in traces { let v = &mut w.climate.traces[r.i()]; v.push(t); if v.len() > 10 { v.remove(0); } }
    let g = &mut w.climate.disasters[i];
    g.ended = Some(now);
    g.troops = 0.0;
    if dead >= 50.0 || how > 18.0 { report(w, i, "climate.end", how, args! {"disaster" => format!("#disaster.{}", kind.id())}); }
}
pub fn forget(w: &mut World) {
    let now = w.date;
    w.climate.disasters.retain(|g| g.ended.is_none_or(|e| now.months_since(e) < 24 || (now.months_since(e) < 240 && (g.dead > 300.0 || g.thief.is_some()))));
    w.climate.evacuations.retain(|e| now.months_since(e.date) < 2);
}
