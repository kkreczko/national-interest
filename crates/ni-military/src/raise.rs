use crate::book::*;
use ni_core::prelude::*;

pub fn unit_id(c: &mut Country) -> u32 { c.forces.next += 1; (c.id.0 as u32) << 16 | c.forces.next }

pub fn era(c: &Country, i: usize) -> f64 { c.tech.year(ERA[i]) }
fn robots(year: i32) -> f64 { ((year - 2012) as f64 / 14.0).clamp(0.0, 1.3) }

pub fn shares(b: &Book, iso: &str) -> [f64; 10] {
    let o = b.orders.get(iso);
    let m = o.and_then(|o| b.mixes.get(&o.mix)).or_else(|| b.mixes.get("light")).copied().unwrap_or([10.0; 10]);
    let n: f64 = m.iter().sum();
    m.map(|x| x / f64::max(n, 1e-9))
}

pub fn split(n: usize, shares: &[f64; 10]) -> Vec<Arm> {
    let mut have = [0.0; 10];
    let mut v = vec![];
    for k in 1..=n {
        let i = (0..10).max_by(|a, b| (shares[*a] * k as f64 - have[*a]).total_cmp(&(shares[*b] * k as f64 - have[*b])).then(b.cmp(a))).unwrap_or(0);
        have[i] += 1.0;
        v.push(Arm::ALL[i]);
    }
    v
}

pub fn blank(b: &Book, c: &mut Country, arm: Arm, scale: f64, region: RegionId, year: i32) -> Unit {
    let a = &b.arms[arm.i()];
    let number = 1 + c.forces.units.iter().filter(|u| u.arm == arm).map(|u| u.number).max().unwrap_or(0);
    let mut need = a.need.map(|x| (x * scale).round());
    need[5] *= robots(year);
    Unit { id: unit_id(c), number, arm, size: if scale > 1.7 { Echelon::Division } else { Echelon::Brigade }, full: a.men * scale, need, region, org: 0.85, supply: 1.0, ammo: 1.0, fuel: 1.0, year: std::array::from_fn(|i| era(c, i)), ..Default::default() }
}

pub struct Post { pub region: RegionId, pub home: f64, pub line: f64 }

pub fn posts(w: &World, b: &Book, c: CountryId) -> Vec<Post> {
    let (co, r) = (w.country(c), &b.plans.posts);
    let free: Vec<&Region> = co.regions.iter().filter(|r| r.occupied_by.is_none()).collect();
    if free.is_empty() { return vec![Post { region: co.capital, home: 1.0, line: 0.0 }]; }
    let line: Vec<f64> = free.iter().map(|q| b.borders[q.id.i()].iter().map(|x| (holder(w, x.to), x.km)).filter(|x| x.0 != c).map(|(x, km)| w.diplomacy.threat(c, x) * km).sum()).collect();
    let fear = free.iter().flat_map(|q| &b.borders[q.id.i()]).map(|x| holder(w, x.to)).filter(|x| *x != c).map(|x| w.diplomacy.threat(c, x)).fold(0.0, f64::max);
    let home: Vec<f64> = free.iter().map(|q| q.pop.total().max(0.0).sqrt()).collect();
    let (near, far) = (line.iter().sum::<f64>(), home.iter().sum::<f64>().max(1e-9));
    let ahead = if near > 0.0 { r.forward * fear / (fear + r.half) } else { 0.0 };
    let seat = if free.iter().any(|q| q.id == co.capital) { r.reserve } else { 0.0 };
    let mut left: Vec<Post> = free.iter().zip(home).zip(line).map(|((q, h), l)| Post { region: q.id, home: (1.0 - seat) * h / far + if q.id == co.capital { seat } else { 0.0 }, line: if near > 0.0 { ahead * l / near } else { 0.0 } }).collect();
    let mut chain: Vec<Post> = vec![];
    while !left.is_empty() {
        let from = chain.last().map_or(co.capital, |p| p.region);
        let i = (0..left.len()).min_by(|x, y| apart(w, from, left[*x].region).total_cmp(&apart(w, from, left[*y].region)).then(left[*x].region.cmp(&left[*y].region))).unwrap_or(0);
        chain.push(left.remove(i));
    }
    chain
}
pub fn place(posts: &[Post], n: usize) -> Vec<RegionId> {
    let mut end = 0.0;
    let ends: Vec<f64> = posts.iter().map(|p| { end += p.line * n as f64; end }).collect();
    let mut at: Vec<RegionId> = (0..n).map_while(|k| ends.iter().position(|x| k as f64 + 0.5 < *x)).map(|i| posts[i].region).collect();
    let mut held = vec![0.0; posts.len()];
    let mut guards = vec![];
    for _ in at.len()..n {
        let i = (0..posts.len()).max_by(|a, b| (posts[*a].home / (held[*a] + 0.5)).total_cmp(&(posts[*b].home / (held[*b] + 0.5))).then(b.cmp(a))).unwrap_or(0);
        held[i] += 1.0;
        guards.push(posts[i].region);
    }
    at.extend(guards.into_iter().rev());
    at
}
fn corps(posts: &[Post], at: &[RegionId]) -> Vec<u16> {
    let along = |k: &usize| posts.iter().position(|p| p.region == at[*k]);
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by_key(|k| (along(k), *k));
    let mut out = vec![0; at.len()];
    for (n, k) in order.into_iter().enumerate() { out[k] = (n / 8) as u16; }
    out
}

pub fn organize(c: &mut Country) {
    let f = &mut c.forces;
    let n = f.units.len().div_ceil(8);
    while f.corps.len() < n { let id = f.corps.len() as u16; f.corps.push(Corps { id, ..Default::default() }); }
    let k = f.corps.len().max(1);
    let mut load = vec![0usize; k];
    for u in &f.units { if let Some(x) = load.get_mut(u.corps as usize) { *x += 1; } }
    for u in &mut f.units {
        if (u.corps as usize) < k { continue; }
        let i = (0..k).min_by_key(|i| (load[*i], *i)).unwrap_or(0);
        u.corps = i as u16;
        load[i] += 1;
    }
}

pub fn build(w: &mut World, d: &GameData, b: &Book, id: CountryId) {
    let spots = posts(w, b, id);
    let fighting = fights(w, id).next().is_some();
    let year = w.date.year();
    let def = &d.countries[id.i()];
    let c = w.country_mut(id);
    let m = c.military.clone();
    let plain = Order { land: 0.62, ..Default::default() };
    let o = b.orders.get(&c.iso3).unwrap_or(&plain).clone();
    let per_head = def.ind("gdp_musd") * def.ind("mil_gdp") * 1e6 / m.personnel.max(100.0);
    let rich = (per_head / 3000.0).max(0.4).ln();
    let lag = if o.lag > 0.0 { o.lag } else { (34.0 - 7.0 * rich).clamp(9.0, 40.0) };
    let mix = shares(b, &c.iso3);
    let line = m.personnel * o.land * 0.78;
    let average: f64 = (0..10).map(|i| mix[i] * b.arms[i].men).sum();
    let most = if c.full() { 100.0 } else { 14.0 };
    let n = if m.personnel < 400.0 { 0 } else { (line / average).round().clamp(1.0, most) as usize };
    let arms = split(n, &mix);
    let scale = line / arms.iter().map(|a| b.arms[a.i()].men).sum::<f64>().max(1.0);
    let crew = if fighting { 0.9 } else { 0.94 };
    let at = place(&spots, arms.len());
    let group = corps(&spots, &at);
    let mut units = vec![];
    let mut numbers = [0u16; 10];
    for (k, arm) in arms.into_iter().enumerate() {
        let mut u = blank(b, c, arm, scale, at[k], year);
        numbers[arm.i()] += 1;
        u.number = numbers[arm.i()];
        u.corps = group[k];
        u.men = u.full * crew;
        u.training = (m.training + if matches!(arm, Arm::Airborne | Arm::Marine | Arm::Special) { 0.12 } else { 0.0 }).min(0.95);
        u.experience = if b.fresh && o.experience > 0.0 { o.experience } else if fighting { 0.4 } else { 0.12 };
        u.morale = m.morale;
        u.supply = if fighting { m.supplies } else { 0.95 };
        u.org = if fighting { 0.78 } else { 0.9 };
        u.year = std::array::from_fn(|i| era(c, i) - lag * if i == 5 { 0.4 } else { 1.0 });
        units.push(u);
    }
    let f = &mut c.forces;
    let fill = (0.38 + 0.17 * rich).clamp(0.18, 1.0);
    for (i, g) in b.gear.iter().enumerate() {
        let need: f64 = units.iter().map(|u| u.need[i]).sum();
        let real = b.fresh.then(|| o.fleet.get(&g.id)).flatten();
        let have = match (real, i) { (Some(x), _) => *x, (_, 5) => need * if fighting { 0.9 } else { 0.35 }, (_, 6 | 7) => need * (fill * 1.2).clamp(0.4, 1.0), _ => need * fill };
        let k = if need > 0.0 { (have / need).min(1.0) } else { 0.0 };
        for u in &mut units { u.gear[i] = u.need[i] * k; }
        f.stock[i] = (have - need * k).max(0.0) + if b.fresh { o.stock.get(&g.id).copied().unwrap_or(0.0) } else { 0.0 };
        f.stock_year[i] = c.tech.year(ERA[i]) - lag - 12.0;
    }
    f.units = units;
    f.other = (m.personnel - f.units.iter().map(|u| u.men).sum::<f64>()).max(0.0);
    f.school = vec![0.0; 4];
    f.reservists = m.reserves;
    f.funded = m.personnel;
    f.fuel = 0.85;
    f.ammo = f.units.len() as f64 * scale * 1.6 * m.supplies;
    let land: f64 = f.units.iter().map(|u| worth(b, &u.gear, &u.year)).sum::<f64>() + worth(b, &f.stock, &f.stock_year) * 0.3;
    let part = match o.mix.as_str() { "naval" => 0.35, "western" => 0.45, _ => 0.6 };
    f.scale = if land > 0.0 { m.equipment * part / land } else { 1.0 };
    f.other_gear = m.equipment - if land > 0.0 { m.equipment * part } else { 0.0 };
    f.ready = true;
    organize(c);
    c.forces.norm = (c.military.personnel / crate::upkeep::wanted(c, d).max(1.0)).clamp(0.3, 3.0);
}
