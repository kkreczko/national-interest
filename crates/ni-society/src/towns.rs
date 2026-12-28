use crate::{P, folk};
use ni_core::model::towns::{TownRules, logit, share, town_book, town_rules};
use ni_core::prelude::*;

const WORKING: std::ops::Range<usize> = 3..13;
pub const WHY: [&str; 7] = ["usual", "own", "wage", "jobs", "hunger", "ruins", "homes"];

pub fn urban(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.townspeople()).sum::<f64>() / c.population().max(1e-9) }
pub fn slums(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.slums() * r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
pub fn poor(c: &Country) -> f64 { slums(c) / urban(c).max(1e-9) }
pub fn overview(c: &Country) -> Value {
    let t = &c.society.towns;
    json!({"urban": urban(c), "slums": poor(c), "slum_people": slums(c) * c.population(), "moved": t.moved, "why": t.why,
        "ages": (0..AGE_BANDS).map(|i| { let (a, b) = c.regions.iter().fold((0.0, 1e-12), |s, r| { let n = r.pop.ages[i].iter().sum::<f64>(); (s.0 + n * r.pop.town.get(i).copied().unwrap_or(0.0), s.1 + n) }); a / b }).collect::<Vec<f64>>()})
}
pub fn crowding(c: &Country, r: &TownRules) -> f64 { let all = c.population().max(1e-9); let was = c.regions.iter().map(|x| x.pop.slum0 * x.pop.total()).sum::<f64>() / all; ((1.0 + r.slum_ill * slums(c)) / (1.0 + r.slum_ill * was)).ln() }
pub fn contacts(x: &Region, r: &TownRules) -> f64 { (1.0 + r.slum_plague * x.pop.slums()) / (1.0 + r.slum_plague * r.slum_world) }
pub fn crime(c: &Country, r: &TownRules) -> f64 { r.slum_crime * slums(c) + r.town_crime * urban(c) }
pub fn mood(x: &Region, r: &TownRules) -> f64 { -r.slum_mood * (x.pop.slums() - x.pop.slum0) }

fn settle(pop: &mut Population, town: f64, r: &TownRules) {
    if town >= 0.985 || town <= 0.0 { pop.town = vec![town.clamp(0.0, 1.0); AGE_BANDS]; return; }
    let n: Vec<f64> = pop.ages.iter().map(|a| a.iter().sum()).collect();
    let all = n.iter().sum::<f64>().max(1e-12);
    let of = |t: f64| (0..AGE_BANDS).map(|i| share(logit(town) + r.lean[i] + t)).collect::<Vec<f64>>();
    let (mut lo, mut hi) = (-3.0, 3.0);
    for _ in 0..50 { let mid = 0.5 * (lo + hi); if of(mid).iter().zip(&n).map(|(s, n)| s * n).sum::<f64>() / all < town { lo = mid; } else { hi = mid; } }
    pop.town = of(lo);
}
fn gap(x: &Region) -> f64 {
    let of = |g: GroupKind| (x.groups[g.i()].income, x.groups[g.i()].size);
    let (f, (w, n), (s, m)) = (of(GroupKind::Farmers).0, of(GroupKind::Workers), of(GroupKind::ServiceWorkers));
    if f <= 0.0 || n + m <= 0.0 { 0.0 } else { ((w * n + s * m) / (n + m) / f).clamp(0.05, 50.0).ln() }
}

fn dear(x: &Region) -> f64 { x.econ.home.strain }
fn unhoused(x: &Region, r: &TownRules) -> f64 { (r.slum_homes * dear(x)).clamp(0.0, 1.0) }

pub fn keep(c: &mut Country, d: &GameData, p: &P, now: Date) {
    let r = town_rules(d);
    let year = if c.society.towns.since.is_none() && now.year() != d.start { now.year() } else { d.start };
    let own = town_book(d).of(&c.iso3, year).or_else(|| d.countries[c.id.i()].kin.as_deref().and_then(|k| town_book(d).of(k, year)));
    for x in &mut c.regions {
        if x.pop.town.len() != AGE_BANDS {
            settle(&mut x.pop, d.regions[x.id.i()].urban, r);
            x.pop.slum = own.map_or(0.0, |o| o[2]);
            x.pop.slum0 = x.pop.slums();
        }
        if x.pop.gap.is_none() && x.groups[GroupKind::Farmers.i()].income > 0.0 { x.pop.gap = Some([gap(x), x.econ.unemployment, dear(x)]); }
    }
    if c.society.towns.since.is_none() {
        let town = urban(c);
        let excess = own.map_or(0.0, |o| (o[1] - r.usual[0] - r.usual[1] * logit(town)).clamp(-r.own_bound, r.own_bound));
        c.society.towns = Towns { since: Some(now), excess, spend: p.get(c, "spend_housing"), wealth: folk::wealth(c), ..Default::default() };
    }
}

pub struct Passage { was: [f64; AGE_BANDS], up: [f64; AGE_BANDS], born: f64 }
impl Passage {
    pub fn new(was: [f64; AGE_BANDS], up: [f64; AGE_BANDS], born: f64) -> Self { Passage { was, up, born } }
    pub fn pass(&self, pop: &mut Population, children: f64, r: &TownRules) {
        let more = 1.0 + r.country_births * (children - 1.0).max(0.0);
        let (mut town, mut land) = (0.0, 0.0);
        for (i, s) in pop.town.iter().enumerate().take(10).skip(3) { town += self.was[i] * s; land += self.was[i] * (1.0 - s); }
        let newborn = if town + land > 0.0 { town / (town + more * land) } else { pop.urban() };
        let old = pop.town.clone();
        for i in 0..AGE_BANDS {
            let (come, from) = if i == 0 { (self.born, newborn) } else { (self.was[i - 1] * self.up[i - 1], old[i - 1]) };
            let stay = self.was[i] * (1.0 - self.up[i]);
            if stay + come > 1e-12 { pop.town[i] = ((stay * old[i] + come * from) / (stay + come)).clamp(0.0, 1.0); }
        }
    }
}

pub fn month(c: &mut Country, d: &GameData, p: &P, before: &[f64], now: Date) {
    let (r, movers) = (town_rules(d), &folk_rules(d).movers);
    let years = c.society.towns.since.map_or(0.0, |s| now.months_since(s) as f64 / 12.0).max(0.0);
    let rich = folk::wealth(c);
    let t = &mut c.society.towns;
    let growth = if t.wealth > 0.0 { (rich / t.wealth).clamp(0.3, 3.0).ln() } else { 0.0 };
    t.wealth += (rich - t.wealth) / 12.0;
    let left = t.excess * (-years / r.own_years).exp();
    let fall = r.slum_fall[0] + r.slum_fall[1] * growth + r.slum_money * (p.get(c, "spend_housing") - c.society.towns.spend);
    let (mut moved, mut why, mut all) = (0.0, [0.0; 7], 0.0);
    for (x, was) in c.regions.iter_mut().zip(before) {
        let n = x.pop.total().max(1e-12);
        all += n;
        let town = x.pop.urban();
        let g = gap(x);
        let short = crate::hunger::short(x);
        let homes = dear(x);
        let base = x.pop.gap.get_or_insert([g, x.econ.unemployment, homes]);
        let parts = [r.wage * (g - base[0]), -r.jobs * (x.econ.unemployment - base[1]), r.hunger * short, -r.damage * x.damage, -r.homes * (homes - base[2]).clamp(-1.0, 1.0)];
        for (b, v) in base.iter_mut().zip([g, x.econ.unemployment, homes]) { *b += (v - *b) / (12.0 * r.wage_years); }
        let mut step = 0.0;
        if (0.02..0.985).contains(was) {
            let usual = r.usual[0] + r.usual[1] * logit(*was);
            let pace = usual + left + parts.iter().sum::<f64>().clamp(-r.push_bound, r.push_bound);
            for (w, v) in why.iter_mut().zip([usual, left].iter().chain(&parts)) { *w += v * n; }
            step = (share(logit(*was) + pace / 12.0) - town) * n;
        }
        let a: Vec<f64> = x.pop.ages.iter().map(|a| a.iter().sum()).collect();
        let side = |s: f64| if step >= 0.0 { 1.0 - s } else { s };
        let ready: f64 = (0..AGE_BANDS).map(|i| a[i] * side(x.pop.town[i]) * movers[i]).sum::<f64>().max(1e-12);
        let k = step.abs() / ready;
        let (mut gone, mut hands) = (0.0, 0.0);
        let rural: f64 = (3..AGE_BANDS).map(|i| a[i] * (1.0 - x.pop.town[i])).sum::<f64>().max(1e-9);
        for i in 0..AGE_BANDS {
            let m = a[i] * side(x.pop.town[i]) * (movers[i] * k).min(r.move_most);
            if a[i] > 1e-12 { x.pop.town[i] = (x.pop.town[i] + m * step.signum() / a[i]).clamp(0.0, 1.0); }
            gone += m;
            if WORKING.contains(&i) { hands += m; }
        }
        let farm = x.groups[GroupKind::Farmers.i()].size;
        let shift = (hands * (farm / rural).min(1.0) * step.signum()).clamp(-0.02 * farm, 0.02 * farm);
        let (w, s) = (x.groups[GroupKind::Workers.i()].size, x.groups[GroupKind::ServiceWorkers.i()].size);
        x.groups[GroupKind::Farmers.i()].size -= shift;
        x.groups[GroupKind::Workers.i()].size += shift * w / (w + s).max(1e-9);
        x.groups[GroupKind::ServiceWorkers.i()].size += shift * s / (w + s).max(1e-9);
        crate::demography::moved(x, shift, shift * s / (w + s).max(1e-9));
        let people = (town * n).max(1e-12);
        let mut poor = x.pop.slum * people * (1.0 - fall / 12.0);
        if step > 0.0 { poor += gone * (x.pop.slum + (1.0 - x.pop.slum) * unhoused(x, r)); } else { poor -= gone * x.pop.slum; }
        x.pop.slum = (poor / (people + gone * step.signum()).max(1e-12)).clamp(0.0, 0.98);
        moved += gone * step.signum();
        x.pop.moved_y += (gone * step.signum() * 12.0 - x.pop.moved_y) / 12.0;
    }
    let t = &mut c.society.towns;
    t.moved += (moved * 12.0 - t.moved) / 12.0;
    t.why = WHY.iter().zip(why).map(|(k, v)| (k.to_string(), v / all.max(1e-12))).collect();
}
