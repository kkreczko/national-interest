use crate::{pact, plague::{race_months, ready}};
use ni_core::prelude::*;
use EntityRef as E;

pub const MARKS: [(f64, &str); 4] = [(0.04, "genome"), (0.10, "test"), (0.30, "trial"), (1.0, "vaccine")];

pub fn sharing(w: &World, c: &Country) -> bool { let q = &c.society.response; w.plagues.accord.members.contains(&c.id) && q.secrecy < 0.2 && q.hoard < 0.5 }
pub fn bias(g: &Plague) -> f64 { ((g.luck - 1.2) * 0.9).clamp(-0.45, 0.6) * (1.0 - g.lore) }
pub fn study(g: &mut Plague, now: Date, funds: f64) {
    if g.known.is_none() { return; }
    let months = now.months_since(g.known.unwrap_or(now)).max(0) as f64;
    let seen = (1.0 + g.cases * 1000.0 * (1.0 - g.hidden)).ln() / 26.0 + 0.035 * months + 0.12 * funds.min(1.5) + if g.genome.is_some() { 0.08 } else { 0.0 } + if g.test.is_some() { 0.12 } else { 0.0 };
    g.lore = g.lore.max((seen.min(1.0) - g.lore) * 0.35 + g.lore).min(1.0);
}

pub fn race(w: &mut World, g: &mut Plague, now: Date) {
    if g.known.is_none() { return; }
    let gdp: Vec<f64> = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-9)).collect();
    let top = gdp.iter().copied().fold(1e-9, f64::max);
    let team: Vec<bool> = w.countries.iter().map(|c| sharing(w, c)).collect();
    let funds: f64 = w.countries.iter().map(|c| c.society.response.research * gdp[c.id.i()]).sum::<f64>() / top / 0.0015;
    study(g, now, funds);
    if g.vaccine.is_some() && g.drug.is_some() { return; }
    let teeth = w.plagues.accord.teeth;
    let mut lead = 0.0f64;
    let labs = w.countries.iter().filter(|c| team[c.id.i()] && gdp[c.id.i()] > 0.02 * top).count() as f64;
    let pooled = 1.0 + 0.09 * (1.0 + labs).ln() * (0.4 + 0.6 * teeth);
    let trials = (0.35 + g.cases / 60.0 * 0.4 + g.new / 50.0).min(1.15);
    let limit = if g.kind == "influenza" { 1.3 } else { 1.0 };
    let mut best = (0.0, None);
    for c in &w.countries {
        if g.killed <= 0.0 && c.society.response.research <= 0.0 { continue; }
        let push = 1.0 + 1.6 * (c.society.response.research / 0.0015).sqrt().min(1.3);
        let own = (gdp[c.id.i()] / top).powf(0.16) * push / (race_months(c) * g.luck) * if team[c.id.i()] { pooled } else { 1.0 };
        if own < 0.006 { continue; }
        lead = lead.max(own);
        if g.vaccine.is_some() { continue; }
        let x = g.progress.entry(c.id).or_default();
        let (stage, most) = if *x < 0.3 { (0.75 + 0.5 * g.lore, 0.15) } else if *x < 0.75 { (trials, 0.09) } else { (1.0, 0.16) };
        *x = (*x + (own * stage).min(most * limit * ((c.tech.year("biotech") - 1995.0) / 25.0).clamp(0.4, 1.4))).min(1.0);
    }
    if g.vaccine.is_none() {
        let common = g.progress.iter().filter(|(c, _)| team[c.i()]).map(|(_, x)| *x).fold(0.0, f64::max);
        for (c, x) in g.progress.iter_mut().filter(|(c, _)| team[c.i()]) { let _ = c; *x += (common - *x) * (0.1 + 0.3 * teeth); }
        for (c, x) in &g.progress { if *x > best.0 { best = (*x, Some(*c)); } }
        if let (x, Some(c)) = best {
            for (at, key) in MARKS {
                let slot = match key { "genome" => &mut g.genome, "test" => &mut g.test, "trial" => &mut g.trial, _ => &mut g.vaccine };
                if x < at || slot.is_some() { continue; }
                *slot = Some(now);
                if key == "vaccine" { finish(w, g, c); continue; }
                let mut e = Event::new(&format!("plague.{key}"), 46.0).country(c).entity(E::Country(c)).args(args! {"plague" => g.name.clone(), "country" => E::Country(c), "months" => now.months_since(g.since)});
                e.countries.extend(w.country_ids().filter(|o| *o != c));
                w.emit(e);
            }
        }
    }
    if g.drug.is_none() {
        g.cure += lead * 0.62 * (0.6 + 0.6 * g.lore);
        if g.cure >= 1.0 {
            g.drug = Some(now);
            g.relief = Rng::derive(w.seed, g.id as u64, "plague.drug", 0).range(0.12, 0.55);
            let mut e = Event::new("plague.drug", 58.0).args(args! {"plague" => g.name.clone(), "power" => (g.relief * 100.0).round(), "months" => now.months_since(g.since)});
            e.countries = w.country_ids().collect();
            w.emit(e);
        }
    }
}
fn finish(w: &mut World, g: &mut Plague, c: CountryId) {
    g.maker = Some(c);
    for o in &mut w.countries { o.society.response.dosed = 0.0; o.society.response.stock = 0.0; }
    let co = w.country_mut(c);
    co.tech.prestige += 1.0;
    for r in co.regions.iter_mut().flat_map(|r| &mut r.groups) { r.shock = (r.shock + 0.04).min(0.4); }
    let mut e = Event::new("plague.vaccine", 74.0).country(c).entity(E::Country(c)).args(args! {"plague" => g.name.clone(), "country" => E::Country(c)});
    e.countries.extend(w.country_ids().filter(|o| *o != c));
    w.emit(e);
}

pub fn makers(w: &World) -> Vec<f64> {
    let v: Vec<f64> = w.countries.iter().map(|c| (c.econ.m.gdp / c.econ.m.fx.max(1e-9)).max(0.0) * ((c.tech.year("biotech") - 1998.0) / 25.0).clamp(0.0, 1.5).powi(2) * (1.0 + 2.5 * c.society.response.plant)).collect();
    let all = v.iter().sum::<f64>().max(1e-9);
    v.into_iter().map(|x| x / all).collect()
}
pub fn split(w: &World, room: &[f64], cash: &[f64], made: f64) -> Vec<f64> {
    let part = makers(w);
    let mut got = vec![0.0; room.len()];
    let mut left = made;
    for (i, c) in w.countries.iter().enumerate() {
        let own = (made * part[i] * c.society.response.hoard).min(room[i]).max(0.0);
        got[i] += own;
        left -= own;
    }
    let promised = left.max(0.0) * pact::doses(w);
    let poor: Vec<f64> = w.countries.iter().map(|c| if pact::needy(c) > 0.0 && w.plagues.accord.members.contains(&c.id) { (room[c.id.i()] - got[c.id.i()]).max(0.0) * pact::needy(c) } else { 0.0 }).collect();
    for (stock, want) in [(promised, &poor), (0.0, &poor)] {
        let sum: f64 = want.iter().sum();
        if stock <= 0.0 || sum <= 0.0 { continue; }
        for i in 0..room.len() { let x = (stock * want[i] / sum).min((room[i] - got[i]).max(0.0)); got[i] += x; left -= x; }
    }
    for _ in 0..3 {
        let want: Vec<f64> = (0..room.len()).map(|i| (room[i] - got[i]).max(0.0) * cash[i]).collect();
        let sum: f64 = want.iter().sum();
        if left <= 1e-9 || sum <= 0.0 { break; }
        let stock = left;
        for i in 0..room.len() { let x = (stock * want[i] / sum).min((room[i] - got[i]).max(0.0)); got[i] += x; left -= x; }
    }
    got
}
pub fn soothe(g: &Plague, c: &Country, now: Date) -> f64 { g.drug.map_or(1.0, |d| 1.0 - g.relief * ready(c) * (now.months_since(d) as f64 / 6.0).min(1.0)) }

pub fn simmer(w: &mut World, g: &mut Plague, rng: &mut Rng) -> bool {
    let now = w.date;
    let month = now.month() as f64;
    let dosed = w.countries.iter().map(|c| c.society.response.dosed * c.population()).sum::<f64>() / w.countries.iter().map(Country::population).sum::<f64>().max(1e-9);
    g.level *= 1.0 - 0.018 * (1.0 + dosed);
    let (mut cases, mut dead) = (0.0, 0.0);
    for c in &mut w.countries {
        let care = (1.6 - 0.95 * ready(c)).max(0.55);
        let soft = soothe(g, c, now);
        let mut by = [0.0; AGE_BANDS];
        for r in &mut c.regions {
            let tilt = (r.lat / 40.0).clamp(-1.0, 1.0);
            let hit = g.level * (1.0 + 2.0 * g.season * tilt * ((month - 0.5) / 12.0 * std::f64::consts::TAU).cos()).max(0.05);
            let shield = 1.0 - 0.96 * g.spots[r.id.i()].primed;
            let (mut gone, n) = (0.0, r.pop.total());
            for ((a, l), b) in r.pop.ages.iter_mut().zip(&g.lethal).zip(&mut by) { let k = (hit * crate::plague::fatal(*l, care * soft) * shield).min(0.05); for x in a.iter_mut() { let d = *x * k; *x -= d; gone += d; *b += d; } }
            r.pop.deaths_y += gone;
            cases += hit * n;
            dead += gone;
        }
        for (k, d) in c.society.ills.body.killed.iter_mut().zip(by) { *k += d; }
    }
    (g.new, g.killed) = (cases, dead);
    g.cases += cases;
    g.dead += dead;
    if dosed > 0.75 && g.mutation < 0.8 && g.level < 0.002 || g.level < 1e-5 { g.endemic = false; g.gone = Some(now); return false; }
    g.built += g.mutation * 0.011;
    if g.built < g.limit { return false; }
    g.built = 0.0;
    g.limit = -(1.0 - rng.f()).ln() + 0.5;
    g.strain += 1;
    let dodge = rng.range(0.35, 0.8);
    let pops: Vec<f64> = g.spots.iter().enumerate().map(|(i, _)| w.region(RegionId(i as u16)).pop.total()).collect();
    for (s, n) in g.spots.iter_mut().zip(pops) { s.r = (0.85 * (1.0 - dodge)).max(0.0); s.v = 0.0; s.e = 0.0; s.i = if rng.chance(0.1) { 0.03 / n.max(1.0) } else { 0.0 }; }
    (g.over, g.endemic, g.back) = (None, false, Some(now));
    g.peak = 0.0;
    true
}
