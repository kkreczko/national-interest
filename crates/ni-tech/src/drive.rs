use crate::{start::*, stat::*};
use ni_core::prelude::*;
use rayon::prelude::*;

const YIELD: f64 = 0.4;
const NICHE: f64 = 0.35;
const HARDER: f64 = 0.017;
const DEFENSE: [f64; N] = [0.0, 0.03, 0.02, 0.04, 0.04, 0.0, 0.0, 0.0, 0.05, 0.15, 0.22, 0.14, 0.1, 0.03, 0.07, 0.11];

pub struct Labs { pub public: f64, pub firms: f64, pub army: f64, pub minds: f64, pub state: f64, pub open: f64, pub speed: f64, pub size: f64, pub field: [f64; N] }

fn real(c: &Country) -> f64 { (c.econ.m.gdp_real / c.econ.m.gdp.max(1e-9)).clamp(1e-6, 1e6) }
pub fn deflator(c: &Country) -> f64 { 1.0 / real(c) }
pub fn industrial(st: &Stat, c: &Country) -> (f64, [f64; N]) {
    let x = &c.econ.x;
    let mut mix = [0.0; N];
    let mut sum = 0.0;
    for (i, t) in st.trades.iter().enumerate() {
        let v = x.output.get(i).copied().unwrap_or(0.0).max(0.0) * t.research * x.knowhow.get(i).copied().unwrap_or(1.0);
        sum += v;
        for (f, w) in &t.mix { mix[*f] += v * w; }
    }
    if sum > 0.0 { mix.iter_mut().for_each(|m| *m /= sum); } else { mix = [1.0 / N as f64; N]; }
    (sum, mix)
}
pub fn labs(st: &Stat, d: &GameData, c: &Country) -> Labs {
    let def = &d.countries[c.id.i()];
    let p = |k: PolicyId| c.policies[k.i()];
    let gdp = c.econ.m.gdp_real / price(def);
    let t = &c.tech;
    let paid = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let public = p(st.p.research) * gdp * paid;
    let (now, mix) = industrial(st, c);
    let growth = if t.private0[0] > 0.0 { (now / t.private0[0]).clamp(0.1, 2.5 * (c.econ.m.gdp_real / def.ind("gdp_musd").max(1e-9)).clamp(0.2, 12.0)) } else { 1.0 };
    let extra = if t.private0[0] > 0.0 { p(st.p.hightech) - t.private0[1] } else { 0.0 };
    let firms = (0.65 * science(def) * def.ind("gdp_musd") / price(def) * growth + 1.2 * extra * gdp).max(0.0);
    let arms = def.specialties.get("advanced_arms").copied().unwrap_or(0.3).clamp(0.05, 6.0);
    let army = 0.05 * arms.powf(0.6) * p(st.p.military) * gdp * paid;
    let tech = c.society.graduates[0];
    let minds = ((c.society.education.clamp(0.05, 1.0)) * (0.72 + 0.28 * (tech / 0.13).min(1.7))).clamp(0.05, 1.3) * (1.0 + 0.03 * t.prestige.min(4.0));
    let state = (0.45 * c.politics.stability + 0.3 * p(st.p.anticorruption) + 0.25 * (1.0 - p(st.p.regulation))).clamp(0.05, 1.0);
    let digital = c.regions.iter().map(|r| r.econ.digital).sum::<f64>() / c.regions.len().max(1) as f64;
    let open = (0.5 * p(st.p.foreign) + 0.5 * digital.min(1.0)).clamp(0.0, 1.0);
    let mut field = [0.0; N];
    for f in 0..N { field[f] = public * t.focus.get(TECH_FIELDS[f]).copied().unwrap_or(0.0) + firms * mix[f] + army * DEFENSE[f]; }
    for v in &t.ventures {
        let yearly = v.monthly * 12.0 * real(c) / price(def);
        let list: Vec<(usize, f64)> = if v.mega { st.mega(&v.what).map(|m| m.boost.clone()) } else { st.find(&v.what).map(|b| b.needs.iter().map(|n| (n.0, 1.0)).collect()) }.unwrap_or_default();
        let all: f64 = list.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        for (f, w) in list { field[f] += 0.5 * yearly * w / all; }
    }
    Labs { public, firms, army, minds, state, open, speed: t.effect("research.speed"), size: gdp, field }
}
fn raw(l: &Labs, f: usize) -> f64 { l.field[f].max(0.01).powf(YIELD) * (l.field[f] / l.size.max(1.0)).max(1e-6).powf(NICHE) * (0.35 + 0.65 * l.minds) * (0.55 + 0.45 * l.state) }
fn grasp(l: &Labs) -> f64 { 0.015 + 0.22 * l.minds.powf(1.6) * (0.35 + 0.65 * l.state) * (0.4 + 0.6 * l.open) }

pub struct Ways { n: usize, pub open: Vec<f32>, pub buy: Vec<f32>, pub ally: Vec<bool> }
impl Ways {
    pub fn at(&self, me: CountryId, from: CountryId) -> f64 { self.open[me.i() * self.n + from.i()] as f64 }
    pub fn build(w: &World, d: &GameData) -> Ways {
        let st = crate::stat(d);
        let n = w.countries.len();
        let (mut ally, mut free) = (vec![false; n * n], vec![false; n * n]);
        for t in &w.diplomacy.treaties {
            let m = match t.kind { TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::IntelSharing => &mut ally, TreatyKind::FreeTrade | TreatyKind::CustomsUnion => &mut free, _ => continue };
            for a in &t.members { for b in &t.members { if a != b { m[a.i() * n + b.i()] = true; } } }
        }
        let mut block = vec![0f32; n * n];
        for c in &w.countries {
            for m in &c.measures {
                if let LawOp::Embargo { country, good, on: true } = &m.op && let Some(to) = d.find_country(country) {
                    let k = match good { None => 1.0, Some(g) => if d.find_good(g).is_some_and(|g| st.tech_goods.contains(&g)) { 1.0 / st.tech_goods.len() as f32 } else { 0.0 } };
                    let x = &mut block[to.i() * n + c.id.i()];
                    *x = (*x + k).min(1.0);
                }
            }
        }
        let mut fight = vec![false; n * n];
        for x in w.wars.iter().filter(|x| x.until.is_none()) { for a in &x.attackers { for b in &x.defenders { fight[a.i() * n + b.i()] = true; fight[b.i() * n + a.i()] = true; } } }
        let mut buy = vec![0f32; n * n];
        for (c, row) in w.trade.flow.iter().enumerate() { let sum: f32 = row.iter().sum(); if sum > 0.0 { for (e, x) in row.iter().enumerate() { buy[c * n + e] = x / sum; } } }
        let mut open = vec![0f32; n * n];
        for me in w.country_ids() {
            for from in w.country_ids() {
                if me == from { continue; }
                let i = me.i() * n + from.i();
                let seller = w.country(from);
                let mut x = 0.26 + 0.34 * (buy[i] as f64).sqrt() + 0.17 * f64::from(ally[i]) + 0.07 * f64::from(free[i]) + 0.0012 * w.diplomacy.score(me, from);
                if !ally[i] { x *= 1.0 - 0.35 * seller.policies[st.p.controls.i()]; }
                x *= 1.0 - 0.72 * block[i] as f64;
                if fight[i] { x *= 0.5; }
                if let Some(k) = seller.tech.controls.iter().find(|k| k.country == me) { x *= 1.0 - 0.8 * k.level; }
                open[i] = x.clamp(0.02, 1.0) as f32;
            }
        }
        Ways { n, open, buy, ally }
    }
    pub fn channel(&self, f: usize, me: CountryId, from: CountryId) -> f64 {
        let i = me.i() * self.n + from.i();
        let x = self.open[i] as f64;
        match f { 13 => x * if self.ally[i] { 0.35 } else { 0.22 }, 8 | 9 | 10 | 11 | 12 | 14 | 15 => x * if self.ally[i] { 0.85 } else { 0.45 }, _ => x }
    }
    pub fn source(&self, w: &World, levels: &[[f64; N]], me: CountryId, f: usize) -> (f64, Option<CountryId>) {
        let mine = levels[me.i()][f];
        let (mut best, mut from, mut sum) = (0.0, None, 0.0);
        let licences: Vec<CountryId> = w.country(me).tech.licences.iter().filter(|l| l.field == TECH_FIELDS[f] && l.until >= w.date).map(|l| l.from).collect();
        for j in w.country_ids() {
            let ahead = levels[j.i()][f] - mine;
            if ahead <= 0.0 || j == me { continue; }
            let x = ahead * if licences.contains(&j) { self.channel(f, me, j).max(0.5) * 2.2 } else { self.channel(f, me, j) };
            sum += x * self.buy[me.i() * self.n + j.i()] as f64;
            if x > best { best = x; from = Some(j); }
        }
        (0.7 * best + 0.3 * sum, from)
    }
}
pub fn table(w: &World) -> Vec<[f64; N]> { w.countries.iter().map(|c| TECH_FIELDS.map(|k| c.tech.year(k))).collect() }

pub fn survey(w: &mut World) {
    let all = table(w);
    for (f, k) in TECH_FIELDS.iter().enumerate() {
        let (i, best) = all.iter().enumerate().map(|(i, l)| (i, l[f])).fold((0, f64::MIN), |a, b| if b.1 > a.1 + 1e-9 { b } else { a });
        w.progress.frontier.insert(k.to_string(), best);
        w.progress.leader.insert(k.to_string(), CountryId(i as u16));
    }
    w.progress.ranking = crate::ranking(w);
}
fn calibrate(w: &mut World, st: &Stat, labs: &[Labs], ways: &Ways) {
    let all = table(w);
    for c in &mut w.countries { c.tech.private0 = [industrial(st, c).0, c.policies[st.p.hightech.i()]]; }
    let year = w.settings.start.0 as f64 / 12.0;
    for (f, k) in TECH_FIELDS.iter().enumerate() {
        let front = all.iter().map(|l| l[f]).fold(f64::MIN, f64::max);
        let top = labs.iter().zip(&all).filter(|(_, l)| front - l[f] < 6.0).map(|(l, _)| raw(l, f)).fold(1e-6, f64::max);
        w.progress.top.insert(k.to_string(), top);
        let habit: Vec<f64> = w.countries.par_iter().map(|c| {
            let l = &labs[c.id.i()];
            let need = (1.0 - raw(l, f) / top + trend(st, c.id, year)).clamp(0.03, 2.5);
            let (gap, _) = ways.source(w, &all, c.id, f);
            if gap < 0.15 { 0.0 } else { (need / (grasp(l) * gap)).ln().clamp(-1.8, 2.6) }
        }).collect();
        for (c, h) in w.countries.iter_mut().zip(habit) { c.tech.habit.insert(k.to_string(), h); }
    }
    w.progress.ready = true;
}

pub fn advance(w: &mut World, ctx: &Ctx) {
    let st = crate::stat(ctx.data);
    let labs: Vec<Labs> = w.countries.par_iter().map(|c| labs(st, ctx.data, c)).collect();
    let ways = Ways::build(w, ctx.data);
    if !w.progress.ready { calibrate(w, st, &labs, &ways); }
    let all = table(w);
    let begin = w.settings.start.0 as f64 / 12.0;
    let top = TECH_FIELDS.map(|k| w.progress.top.get(k).copied().unwrap_or(1.0).max(1e-6));
    let steps: Vec<[[f64; 3]; N]> = w.countries.par_iter().map(|c| {
        let l = &labs[c.id.i()];
        let learn = grasp(l);
        std::array::from_fn(|f| {
            let mine = all[c.id.i()][f];
            let own = (raw(l, f) / top[f] * (-HARDER * (mine - begin)).exp() * l.speed).min(2.0);
            let (gap, _) = ways.source(w, &all, c.id, f);
            let habit = c.tech.habit.get(TECH_FIELDS[f]).copied().unwrap_or(0.0);
            let catch = (learn * habit.exp() * gap).min(4.0);
            let state = l.public * c.tech.focus.get(TECH_FIELDS[f]).copied().unwrap_or(0.0) / l.field[f].max(1e-9);
            [own * state.min(1.0), own * (1.0 - state.min(1.0)), catch]
        })
    }).collect();
    let fade = (-1.0f64 / 480.0).exp();
    for (c, s) in w.countries.iter_mut().zip(steps) {
        for (f, k) in TECH_FIELDS.iter().enumerate() {
            *c.tech.level.entry(k.to_string()).or_insert(begin) += s[f].iter().sum::<f64>() / 12.0;
            c.tech.pace.insert(k.to_string(), s[f]);
            if let Some(h) = c.tech.habit.get_mut(*k) { *h *= fade; }
        }
        let mean = |i: usize| s.iter().map(|x| x[i]).sum::<f64>() / N as f64 / 12.0;
        for (i, k) in ["why.tech.public", "why.tech.firms", "why.tech.abroad"].into_iter().enumerate() { c.explain.add("tech", k, mean(i), None); }
        c.tech.prestige *= 0.9975;
        let v = average(c);
        c.history.entry("tech".into()).or_default().push(v as f32);
    }
}

pub fn effects(w: &mut World, st: &Stat) {
    let (begin, now) = (w.settings.start, (w.date.0 - w.settings.start.0) as f64 / 12.0);
    w.countries.par_iter_mut().for_each(|c| {
        let t = &mut c.tech;
        let gain = TECH_FIELDS.map(|k| t.level.get(k).copied().unwrap_or(0.0) - t.start.get(k).copied().unwrap_or(0.0) - now);
        let mut e: std::collections::BTreeMap<String, f64> = Default::default();
        for (k, x) in st.keys.iter().zip(&st.trades) { if x.gain > 0.0 { e.insert(k.clone(), (x.gain * x.mix.iter().map(|(f, w)| w * gain[*f]).sum::<f64>()).exp()); } }
        for (k, v) in [("energy.efficiency", 0.008 * gain[0] + 0.003 * gain[2]), ("energy.nuclear", 0.008 * gain[13]), ("energy.renewable", 0.012 * gain[0]), ("health", 0.006 * gain[5]), ("agri.yield", 0.008 * gain[6] + 0.002 * gain[5]), ("transport.cost", -0.007 * gain[7]), ("space.launch", 0.02 * gain[8]), ("research.speed", 0.004 * gain[4]), ("energy.emissions", -0.003 * gain[0])] { e.insert(k.into(), v.clamp(-0.6, 0.6).exp()); }
        let mut add = |list: &[(String, f64)], fresh: bool| for (k, v) in list { if fresh || k.starts_with("military.") || k.starts_with("defense.") { *e.entry(k.clone()).or_insert(1.0) *= 1.0 + v; } };
        for (id, date) in &t.done { if let Some(b) = st.find(id) { add(&b.effects, *date >= begin); } }
        for id in t.built.keys() { if let Some(m) = st.mega(id) { add(&m.effects, true); } }
        for v in e.values_mut() { *v = v.clamp(0.4, 4.0); }
        t.effects = e;
    });
}
