use ni_core::{model::climate::DisasterKind, prelude::*};
use EntityRef as E;

pub const TB: usize = 0;
pub const MALARIA: usize = 1;
pub const HIV: usize = 2;
pub const MEASLES: usize = 3;
pub const CHOLERA: usize = 4;
pub const FLU: usize = 5;
pub const POLIO: usize = 6;
pub const PLAGUE: usize = 7;
const HELD: f64 = 0.045;
const CHILDHOOD: f64 = 15.0;
const PRICE: [f64; 8] = [4.0, 6.0, 9.0, 1.5, 3.0, 2.0, 1.0, 0.3];

fn wild(iso: &str, year: i32) -> bool {
    match iso { "PAK" | "AFG" => true, "NGA" => year < 2016, "IND" => year < 2011, "NER" | "EGY" | "SOM" | "SDN" | "TCD" | "COD" | "AGO" | "BGD" | "NPL" | "ETH" => year < 2002, _ => false }
}
fn focus(iso: &str) -> f64 {
    match iso { "MDG" => 1.0, "COD" => 0.8, "UGA" | "TZA" | "PER" => 0.3, "MNG" | "CHN" | "KAZ" | "BOL" | "ZMB" | "MOZ" | "MWI" | "VNM" | "MMR" | "IND" => 0.08, "USA" | "RUS" | "DZA" | "LBY" | "KGZ" | "UZB" | "IRN" | "ZWE" | "BWA" | "ZAF" => 0.03, _ => 0.0 }
}
fn ready(c: &Country) -> f64 { crate::plague::ready(c) }

pub struct Around { pub near: Vec<Vec<usize>>, pub flood: Vec<f64>, pub level: [Vec<f64>; 8], pub mean: [f64; 8], pub warming: f64 }
pub fn around(w: &World) -> Around {
    let n = w.countries.len();
    let mut near: Vec<Vec<usize>> = vec![vec![]; n];
    for e in &w.network.edges {
        let (Some(a), Some(b)) = (w.region_loc.get(e.a as usize), w.region_loc.get(e.b as usize)) else { continue };
        let (a, b) = (a.0.i(), b.0.i());
        if a != b && matches!(e.mode, Mode::Road | Mode::Rail) { if !near[a].contains(&b) { near[a].push(b); } if !near[b].contains(&a) { near[b].push(a); } }
    }
    let mut flood = vec![0.0; n];
    for g in w.climate.active().filter(|g| matches!(g.kind, DisasterKind::Flood | DisasterKind::Hurricane)) { let c = g.country.i(); flood[c] = (flood[c] + g.displaced / w.countries[c].population().max(1.0) * 8.0).min(1.0); }
    let level: [Vec<f64>; 8] = std::array::from_fn(|d| w.countries.iter().map(|c| c.society.ills.known.get(d).map_or(0.0, |s| s.cases / c.population().max(1e-9))).collect());
    let all: f64 = w.countries.iter().map(Country::population).sum::<f64>().max(1e-9);
    let mean = std::array::from_fn(|d| level[d].iter().zip(&w.countries).map(|(x, c)| x * c.population()).sum::<f64>() / all);
    Around { near, flood, level, mean, warming: if w.climate.calm || w.climate.now.is_empty() { 1.3 } else { w.climate.warming } }
}

fn found(c: &Country, year: i32) -> Vec<Scourge> {
    let b = &c.society.ills.body;
    let f = |k: &str| b.fact(k);
    let births = c.regions.iter().map(|r| r.pop.births_y).sum::<f64>() / c.population().max(1e-9);
    let k = ready(c);
    let shot = f("measles").clamp(0.1, 0.995);
    let held = (births * (1.0 - guard(shot, k)) * CHILDHOOD).min(herd(births) * 0.95);
    let mut v = vec![Scourge::default(); 8];
    v[TB] = Scourge { level: f("tb"), cover: f("tbfound").clamp(0.1, 1.0), ..Default::default() };
    v[MALARIA] = Scourge { level: f("malaria"), cover: 0.5, ..Default::default() };
    v[HIV] = Scourge { level: f("hiv") * 0.62, cover: if f("hiv") <= 0.0011 && f("art") <= 0.41 && year < 2004 { 0.2 } else { f("art") }, ..Default::default() };
    v[MEASLES] = Scourge { level: held, cover: shot, ..Default::default() };
    v[CHOLERA] = Scourge { cover: f("water") * f("toilets"), ..Default::default() };
    v[FLU] = Scourge { level: 1.0, cover: 0.55 * k * k, ..Default::default() };
    v[POLIO] = Scourge { level: f64::from(u8::from(wild(&c.iso3, year))), cover: f("dpt").clamp(0.05, 0.995), ..Default::default() };
    v[PLAGUE] = Scourge { level: focus(&c.iso3), cover: k, ..Default::default() };
    for s in &mut v { (s.level0, s.cover0, s.usual) = (s.level, s.cover, -1.0); }
    v
}
fn herd(births: f64) -> f64 { HELD * CHILDHOOD * births }
fn guard(shot: f64, k: f64) -> f64 { let one = 0.94 * shot; one + (1.0 - one) * 0.85 * (shot * k).min(1.0) }

pub fn month(c: &mut Country, ctx: &Ctx, a: &Around, now: Date, gifts: f64, ended: &[bool; 8]) -> Vec<Event> {
    let mut out = vec![];
    if c.society.ills.body.rates.is_empty() { return out; }
    if c.society.ills.known.len() < 8 { c.society.ills.known = found(c, now.year()); }
    let i = c.id.i();
    let people = c.population().max(1e-9);
    let k = ready(c);
    let damage = c.regions.iter().map(|r| r.damage * r.pop.total()).sum::<f64>() / people;
    let moved = crate::body::uprooted(c);
    let births = c.regions.iter().map(|r| r.pop.births_y).sum::<f64>() / people;
    let old = c.regions.iter().map(|r| r.pop.aged(65, 85)).sum::<f64>() / people;
    let (rules, doubt) = (c.institutions.effect("vaccines"), c.society.response.doubt);
    let (lock, cells) = (c.society.response.lockdown, crate::prison::germs(c, prison_rules(ctx.data)));
    let strike = (1.0 + 0.12 * (a.warming - 1.3)).clamp(0.6, 1.4);
    let mut rng = ctx.rng("society.known", c.id.0 as u64);
    let b = &c.society.ills.body;
    let (poor, care, starving) = (b.now[4], 1.0 / b.now[5].max(0.1), crate::hunger::excess(c));
    let shots = (b.fact("dpt") + 0.9 * (b.tools[1] - b.tools0[1]) + rules - 0.5 * (doubt - 0.05).max(0.0) - 0.9 * moved - 1.2 * damage + 0.25 * (care - 1.0).clamp(-0.6, 0.3) + 0.3 * gifts).clamp(0.05, 0.99);
    let (id, full) = (c.id, c.full());
    let resist = c.society.ills.resistance;
    let list = &mut c.society.ills.known;
    let effort: [f64; 8] = std::array::from_fn(|d| if list[d].until > now { list[d].effort } else { 0.0 } + 0.5 * gifts);
    for (d, s) in list.iter_mut().enumerate() {
        if ended[d] { (s.level, s.open, s.cases, s.dead) = (0.0, 0.0, 0.0, 0.0); continue; }
        let (cases, dead) = match d {
            TB => {
                let aim = (s.cover0 * care.powf(0.6) + 0.3 * effort[d]).clamp(0.05, 0.97);
                s.cover += (aim - s.cover) / 24.0;
                let goal = s.level0 * cells * poor.powf(0.8) * (1.0 + 1.5 * moved + 0.6 * starving) * (s.cover0.max(0.1) / s.cover.max(0.05)).powf(0.6) * (1.0 - 0.35 * effort[d]) * (1.0 + 0.3 * (resist - 0.2));
                s.level += (goal - s.level) / 84.0;
                (s.level, s.level * (s.cover * (0.035 + 0.05 * resist) + (1.0 - s.cover) * 0.35))
            }
            MALARIA => {
                let goal = s.level0 * poor.powf(0.5) * (1.0 + 1.5 * damage + moved) * (-1.6 * effort[d]).exp() * care.powf(-0.4) * strike;
                s.level += (goal - s.level) / 24.0;
                if s.level < 0.02 && s.level0 > 0.0 { s.level = 0.0; }
                (s.level, s.level * 0.0025 * care.powf(-0.7))
            }
            HIV => {
                let aim = (0.35 + 0.65 * k + 0.3 * effort[d]).min(0.96) * if now.year() < 2003 { 0.35 } else { 1.0 };
                s.cover += (aim - s.cover).clamp(-0.02, 0.05 * (0.5 + k) + 0.05 * effort[d]) / 12.0;
                let fresh = s.level * 0.11 * (1.0 - 0.92 * s.cover) * (1.0 - 0.3 * effort[d]) * (1.0 - s.level * 4.0).max(0.1);
                let gone = s.level * ((1.0 - s.cover) * 0.055 + s.cover * 0.007);
                s.level = (s.level + (fresh - gone - 0.02 * s.level) / 12.0).max(0.0);
                (fresh * 1000.0, gone * 1000.0)
            }
            MEASLES => {
                s.cover += ((shots + 0.2 * effort[d]).min(0.99) - s.cover) / 12.0;
                s.level = (s.level + (births * (1.0 - guard(s.cover, k)) - s.level / CHILDHOOD) / 12.0).clamp(0.0, 0.6);
                let bring = (0.02 + 60.0 * a.mean[d] + 250.0 * a.near[i].iter().map(|o| a.level[d][*o]).fold(0.0, f64::max)).min(0.8);
                if s.open <= 0.0 && s.level > herd(births) && rng.chance(bring * (1.0 - 0.6 * lock)) { s.open = (s.level - 0.8 * herd(births)).max(0.0005); }
                let hit = if s.open > 0.0 { let x = s.open * 0.35 * (1.0 - 0.6 * lock); s.open -= x; s.level = (s.level - x).max(0.0); if s.open < 2e-5 { s.open = 0.0; } x } else { s.level * 0.0004 * (1.0 + 20.0 * a.mean[d]).min(3.0) };
                let lethal = 0.0015 + 0.025 * (1.0 - k).powi(2) * (1.0 + starving * 3.0);
                (hit * 12_000.0, hit * 12_000.0 * lethal)
            }
            CHOLERA => {
                let unsafe_ = (1.0 - s.cover0 * poor.powf(-0.15).min(1.2) + (1.2 - 0.7 * s.cover0) * damage + (1.0 - 0.8 * s.cover0) * (1.5 * moved + a.flood[i])).clamp(0.0, 1.0);
                s.cover = 1.0 - unsafe_;
                let hazard = 0.02 * unsafe_.powi(2) * (1.0 + 12.0 * damage + 10.0 * moved + 8.0 * (1.0 - s.cover0) * a.flood[i]) * (1.0 + 400.0 * a.near[i].iter().map(|o| a.level[d][*o] / 1000.0).fold(0.0, f64::max)).min(3.0) * (1.0 - 0.7 * effort[d]);
                if s.open <= 0.0 && unsafe_ > 0.12 && rng.chance(hazard.min(0.3)) { s.open = 0.02 * unsafe_.powi(2) * (10_000.0 / people).min(1.0).sqrt() * (rng.normal() * 0.9).exp().min(4.0) * (1.0 - 0.6 * effort[d]); }
                let hit = if s.open > 0.0 { let x = s.open * 0.2; s.open -= x; if s.open < 3e-6 { s.open = 0.0; } x } else { 0.0 };
                (hit * 12_000.0, hit * 12_000.0 * (0.006 + 0.035 * (1.0 - k).powi(2)))
            }
            FLU => {
                if now.month() == 10 || s.usual < 0.0 { s.level = (rng.normal() * 0.35 - 0.06).exp(); }
                s.cover += ((s.cover0 + 0.4 * (c.society.ills.body.tools[1] - c.society.ills.body.tools0[1]) + rules - 0.2 * doubt).clamp(0.0, 0.85) - s.cover) / 12.0;
                let catch = 0.08 * s.level * (1.0 - 0.7 * lock);
                (catch * 1000.0, s.level * (1.0 - 0.7 * lock) * (0.04 + 6.0 * old * 0.09) * (1.0 - 0.45 * s.cover) * (1.0 + 0.8 * (1.0 - k)) * 0.11)
            }
            PLAGUE => {
                s.cover = k;
                let bring = 100.0 * a.near[i].iter().map(|o| a.level[d][*o] / 1000.0).fold(0.0, f64::max);
                let hazard = 0.06 * (s.level * poor.sqrt() + bring.min(0.3)) * (1.0 + 3.0 * damage + 3.0 * moved) * (1.1 - k).max(0.03) * (1.0 - 0.7 * effort[d]);
                if s.open <= 0.0 && rng.chance(hazard.clamp(0.0, 0.3)) { s.open = 1.5e-5 * (30_000.0 / people).min(1.0).sqrt() * (1.15 - k).max(0.05) * (rng.normal() * 1.1).exp().min(12.0) * (1.0 + 2.0 * (resist - 0.25).max(0.0)); }
                let hit = if s.open > 0.0 { let x = s.open * 0.4; s.open -= x; if s.open < 1e-8 { s.open = 0.0; } x } else { s.level * 3e-7 * poor.sqrt() / 12.0 };
                (hit * 12_000.0, hit * 12_000.0 * (0.08 + 0.12 * (1.0 - k) + 0.6 * (resist - 0.25).clamp(0.0, 0.6)))
            }
            _ => {
                s.cover += ((shots + 0.25 * effort[d]).min(0.99) - s.cover) / 12.0;
                let near = a.near[i].iter().any(|o| a.level[d][*o] > 0.0);
                if s.level > 0.0 { let quit = (0.012 * (s.cover - 0.45).max(0.0) * (1.0 - 2.0 * damage - 2.0 * moved).max(0.05) * (1.0 + 4.0 * effort[d])).min(0.2); if rng.chance(quit) { s.level = 0.0; } } else if near && s.cover < 0.7 && rng.chance(0.02 * (0.7 - s.cover) * (1.0 + 3.0 * damage)) { s.level = 1.0; }
                let x = if s.level > 0.0 { 0.0004 * births / 0.03 * (1.1 - s.cover) } else { 0.0 };
                (x, x * 0.03)
            }
        };
        (s.cases, s.dead) = (cases * people / 1000.0, dead * people / 1000.0);
        if s.usual < 0.0 { s.usual = dead; s.dead0 = dead; }
        s.sum[0] += s.cases / 12.0;
        s.sum[1] += s.dead / 12.0;
        let share = s.cases / people;
        let loud = match d { MEASLES => share > 0.003 && s.cases > 20.0, CHOLERA => share > 0.004 && s.cases > 10.0, PLAGUE => s.cases > 1.5, _ => false };
        if loud && s.since.is_none() {
            s.since = Some(now);
            s.sum = [0.0; 2];
            out.push(Event::new(match d { MEASLES => "disease.measles", CHOLERA => "disease.cholera", _ => "disease.plague" }, if full { 52.0 } else { 40.0 }).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "cover" => (s.cover * 100.0).round(), "cases" => (s.cases / 12.0 * 1000.0).round()}));
        } else if s.open <= 0.0 && let Some(d0) = s.since {
            out.push(Event::new("disease.over", 26.0).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "disease" => format!("#disease.{}", KNOWN[d]), "cases" => (s.sum[0] * 1000.0).round(), "dead" => (s.sum[1] * 1000.0).round(), "months" => now.months_since(d0)}));
            s.since = None;
        }
        if s.level0 > 0.0 && s.level <= 0.0 && s.gone.is_none() && matches!(d, MALARIA | POLIO) {
            s.gone = Some(now);
            out.push(Event::new("disease.free", 38.0).country(id).entity(E::Country(id)).args(args! {"country" => E::Country(id), "disease" => format!("#disease.{}", KNOWN[d])}));
        } else if s.level > 0.0 { s.gone = None; }
    }
    out
}
pub fn germs(c: &Country) -> [f64; 2] {
    let list = &c.society.ills.known;
    if list.len() < 8 { return [0.0, 0.0]; }
    let people = c.population().max(1e-9);
    (0..8).fold([0.0, 0.0], |v, d| [v[0] + list[d].dead0, v[1] + list[d].dead / people * 1000.0])
}
pub fn campaign(w: &mut World, c: CountryId, d: usize, usd: f64, until: Date) {
    let co = w.country_mut(c);
    let need = PRICE[d] * co.population() / 1000.0;
    if let Some(s) = co.society.ills.known.get_mut(d) { s.effort = 1.0 - (-usd / need.max(1e-9)).exp(); s.until = until; }
}
pub fn ended(w: &World) -> [bool; 8] { std::array::from_fn(|d| w.plagues.gone.contains_key(KNOWN[d])) }
pub fn price(d: usize) -> f64 { PRICE[d] }

pub fn world(w: &mut World) {
    for (d, id) in KNOWN.iter().enumerate() {
        if !matches!(d, MALARIA | POLIO | MEASLES) || w.plagues.gone.contains_key(*id) { continue; }
        let left = w.countries.iter().any(|c| c.society.ills.known.get(d).is_none_or(|s| if d == MEASLES { s.open > 0.0 || s.cover < 0.93 } else { s.level > 0.0 }));
        if left { w.plagues.gone.remove(&format!("{id}.watch")); continue; }
        let since = *w.plagues.gone.entry(format!("{id}.watch")).or_insert(w.date);
        if w.date.months_since(since) < 36 { continue; }
        w.plagues.gone.insert(id.to_string(), w.date);
        let mut e = Event::new("disease.eradicated", 84.0).args(args! {"disease" => format!("#disease.{id}")});
        e.countries = w.country_ids().collect();
        w.emit(e);
    }
}
pub fn wipe(w: &mut World, d: usize) {
    let now = w.date;
    for c in &mut w.countries { if let Some(s) = c.society.ills.known.get_mut(d) { (s.level, s.open, s.cases, s.dead, s.since) = (0.0, 0.0, 0.0, 0.0, None); s.level0 = 0.0; s.gone = Some(now); } }
    w.plagues.gone.insert(KNOWN[d].into(), now);
}
pub fn ignite(c: &mut Country, d: usize, share: f64) { if let Some(s) = c.society.ills.known.get_mut(d) { if d == POLIO { s.level = 1.0; } else if d == PLAGUE { s.open = s.open.max(share.min(0.002)); } else { s.open = s.open.max(share); s.level = s.level.max(share * 1.05); } } }
