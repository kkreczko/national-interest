use crate::{rules::DriveRules, start::*, stat::*, theft};
use ni_core::prelude::*;
use rayon::prelude::*;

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
    let rule = &st.r.drive;
    let def = &d.countries[c.id.i()];
    let p = |k: PolicyId| c.policies[k.i()];
    let gdp = c.econ.m.gdp_real / price(st, def);
    let t = &c.tech;
    let paid = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let public = p(st.p.research) * gdp * paid;
    let (now, mix) = industrial(st, c);
    let growth = if t.private0[0] > 0.0 { (now / t.private0[0]).clamp(rule.growth[0], rule.growth[1] * (c.econ.m.gdp_real / def.ind("gdp_musd").max(1e-9)).clamp(rule.growth[2], rule.growth[3])) } else { 1.0 };
    let extra = if t.private0[0] > 0.0 { p(st.p.hightech) - t.private0[1] } else { 0.0 };
    let firms = (rule.firms_own * science(st, def) * def.ind("gdp_musd") / price(st, def) * growth + rule.firms_aid * extra * gdp).max(0.0);
    let arms = def.specialties.get("advanced_arms").copied().unwrap_or(rule.arms_none).clamp(rule.arms_range[0], rule.arms_range[1]);
    let army = rule.army * arms.powf(rule.army_power) * p(st.p.military) * gdp * paid;
    let tech = c.society.graduates[0];
    let minds = ((c.society.education.clamp(rule.minds_school[0], rule.minds_school[1])) * (rule.minds[0] + rule.minds[1] * (tech / rule.minds_tech[0]).min(rule.minds_tech[1]))).clamp(rule.minds_range[0], rule.minds_range[1]) * (1.0 + rule.minds_fame[0] * t.prestige.min(rule.minds_fame[1]));
    let state = (rule.state[0] * c.politics.stability + rule.state[1] * c.honesty() + rule.state[2] * (1.0 - p(st.p.regulation))).clamp(rule.state_least, 1.0);
    let digital = c.regions.iter().map(|r| r.econ.digital).sum::<f64>() / c.regions.len().max(1) as f64;
    let open = (rule.open[0] * p(st.p.foreign) + rule.open[1] * digital.min(1.0)).clamp(0.0, 1.0);
    let mut field = [0.0; N];
    for f in 0..N { field[f] = public * t.focus.get(TECH_FIELDS[f]).copied().unwrap_or(0.0) + firms * mix[f] + army * rule.defense.0[f]; }
    for v in &t.ventures {
        let yearly = v.monthly * 12.0 * real(c) / price(st, def);
        let list: Vec<(usize, f64)> = if v.mega { st.mega(&v.what).map(|m| m.boost.clone()) } else { st.find(&v.what).map(|b| b.needs.iter().map(|n| (n.0, 1.0)).collect()) }.unwrap_or_default();
        let all: f64 = list.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        for (f, w) in list { field[f] += rule.spill * yearly * w / all; }
    }
    Labs { public, firms, army, minds, state, open, speed: t.effect("research.speed"), size: gdp, field }
}
fn raw(rule: &DriveRules, l: &Labs, f: usize) -> f64 { l.field[f].max(rule.field_least).powf(rule.yields) * (l.field[f] / l.size.max(1.0)).max(1e-6).powf(rule.niche) * (rule.own_minds[0] + rule.own_minds[1] * l.minds) * (rule.own_state[0] + rule.own_state[1] * l.state) }
fn grasp(rule: &DriveRules, l: &Labs) -> f64 { rule.grasp[0] + rule.grasp[1] * l.minds.powf(rule.grasp_power) * (rule.grasp_state[0] + rule.grasp_state[1] * l.state) * (rule.grasp_open[0] + rule.grasp_open[1] * l.open) }

pub struct Ways { rule: &'static DriveRules, n: usize, pub open: Vec<f32>, pub buy: Vec<f32>, pub ally: Vec<bool> }
impl Ways {
    pub fn at(&self, me: CountryId, from: CountryId) -> f64 { self.open[me.i() * self.n + from.i()] as f64 }
    pub fn build(w: &World, d: &GameData) -> Ways {
        let st = crate::stat(d);
        let rule = &st.r.drive;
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
                let mut x = rule.access[0] + rule.access[1] * (buy[i] as f64).sqrt() + rule.access[2] * f64::from(ally[i]) + rule.access[3] * f64::from(free[i]) + rule.access[4] * w.diplomacy.score(me, from);
                if !ally[i] { x *= 1.0 - rule.access_controls * seller.policies[st.p.controls.i()]; }
                x *= 1.0 - rule.access_embargo * block[i] as f64;
                if fight[i] { x *= rule.access_war; }
                if let Some(k) = seller.tech.controls.iter().find(|k| k.country == me) { x *= 1.0 - rule.control * k.level; }
                open[i] = x.clamp(rule.access_least, 1.0) as f32;
            }
        }
        Ways { rule, n, open, buy, ally }
    }
    pub fn channel(&self, f: usize, me: CountryId, from: CountryId) -> f64 {
        let rule = self.rule;
        let i = me.i() * self.n + from.i();
        let x = self.open[i] as f64;
        match f { 13 => x * if self.ally[i] { rule.channel_nuclear[0] } else { rule.channel_nuclear[1] }, 8 | 9 | 10 | 11 | 12 | 14 | 15 => x * if self.ally[i] { rule.channel_arms[0] } else { rule.channel_arms[1] }, _ => x }
    }
    pub fn source(&self, w: &World, levels: &[[f64; N]], me: CountryId, f: usize) -> (f64, Option<CountryId>) {
        let rule = self.rule;
        let mine = levels[me.i()][f];
        let (mut best, mut from, mut sum) = (0.0, None, 0.0);
        let licences: Vec<CountryId> = w.country(me).tech.licences.iter().filter(|l| l.field == TECH_FIELDS[f] && l.until >= w.date).map(|l| l.from).collect();
        for j in w.country_ids() {
            let ahead = levels[j.i()][f] - mine;
            if ahead <= 0.0 || j == me { continue; }
            let x = ahead * if licences.contains(&j) { self.channel(f, me, j).max(rule.licence_least) * rule.licence_gain } else { self.channel(f, me, j) };
            sum += x * self.buy[me.i() * self.n + j.i()] as f64;
            if x > best { best = x; from = Some(j); }
        }
        (rule.source[0] * best + rule.source[1] * sum, from)
    }
}
pub fn table(w: &World) -> Vec<[f64; N]> { w.countries.iter().map(|c| TECH_FIELDS.map(|k| c.tech.year(k))).collect() }

pub fn survey(w: &mut World, d: &GameData) {
    let all = table(w);
    for (f, k) in TECH_FIELDS.iter().enumerate() {
        let (i, best) = all.iter().enumerate().map(|(i, l)| (i, l[f])).fold((0, f64::MIN), |a, b| if b.1 > a.1 + 1e-9 { b } else { a });
        w.progress.frontier.insert(k.to_string(), best);
        w.progress.leader.insert(k.to_string(), CountryId(i as u16));
    }
    w.progress.ranking = crate::ranking(w, crate::stat(d));
}
fn calibrate(w: &mut World, st: &Stat, labs: &[Labs], ways: &Ways) {
    let rule = &st.r.drive;
    let all = table(w);
    for c in &mut w.countries { c.tech.private0 = [industrial(st, c).0, c.policies[st.p.hightech.i()]]; }
    let year = w.settings.start.0 as f64 / 12.0;
    for (f, k) in TECH_FIELDS.iter().enumerate() {
        let front = all.iter().map(|l| l[f]).fold(f64::MIN, f64::max);
        let top = labs.iter().zip(&all).filter(|(_, l)| front - l[f] < rule.top_gap).map(|(l, _)| raw(rule, l, f)).fold(1e-6, f64::max);
        w.progress.top.insert(k.to_string(), top);
        let habit: Vec<f64> = w.countries.par_iter().map(|c| {
            let l = &labs[c.id.i()];
            let need = (1.0 - raw(rule, l, f) / top + trend(st, c.id, year)).clamp(rule.need[0], rule.need[1]);
            let (gap, _) = ways.source(w, &all, c.id, f);
            if gap < rule.habit_gap { 0.0 } else { (need / (grasp(rule, l) * gap)).ln().clamp(rule.habit[0], rule.habit[1]) }
        }).collect();
        for (c, h) in w.countries.iter_mut().zip(habit) { c.tech.habit.insert(k.to_string(), h); }
    }
    w.progress.ready = true;
}

pub fn advance(w: &mut World, ctx: &Ctx) {
    let st = crate::stat(ctx.data);
    let rule = &st.r.drive;
    let labs: Vec<Labs> = w.countries.par_iter().map(|c| labs(st, ctx.data, c)).collect();
    let ways = Ways::build(w, ctx.data);
    if !w.progress.ready { calibrate(w, st, &labs, &ways); }
    let all = table(w);
    let begin = w.settings.start.0 as f64 / 12.0;
    let top = TECH_FIELDS.map(|k| w.progress.top.get(k).copied().unwrap_or(1.0).max(1e-6));
    let steps: Vec<[[f64; 3]; N]> = w.countries.par_iter().map(|c| {
        let l = &labs[c.id.i()];
        let learn = grasp(rule, l);
        std::array::from_fn(|f| {
            let mine = all[c.id.i()][f];
            let own = (raw(rule, l, f) / top[f] * (-rule.harder * (mine - begin)).exp() * l.speed).min(rule.own_most);
            let (gap, _) = ways.source(w, &all, c.id, f);
            let habit = c.tech.habit.get(TECH_FIELDS[f]).copied().unwrap_or(0.0);
            let catch = (learn * habit.exp() * gap).min(rule.catch_most);
            let state = l.public * c.tech.focus.get(TECH_FIELDS[f]).copied().unwrap_or(0.0) / l.field[f].max(1e-9);
            [own * state.min(1.0), own * (1.0 - state.min(1.0)), catch]
        })
    }).collect();
    let stolen = theft::gather(w, ctx.data);
    let fade = (-1.0f64 / rule.habit_fade).exp();
    for ((c, s), taken) in w.countries.iter_mut().zip(steps).zip(stolen) {
        for (f, k) in TECH_FIELDS.iter().enumerate() {
            *c.tech.level.entry(k.to_string()).or_insert(begin) += s[f].iter().sum::<f64>() / 12.0 + taken.gain[f] - taken.faded[f];
            c.tech.pace.insert(k.to_string(), s[f]);
            if let Some(h) = c.tech.habit.get_mut(*k) { *h *= fade; }
        }
        let mean = |i: usize| s.iter().map(|x| x[i]).sum::<f64>() / N as f64 / 12.0;
        for (i, k) in ["why.tech.public", "why.tech.firms", "why.tech.abroad"].into_iter().enumerate() { c.explain.add("tech", k, mean(i), None); }
        let mean = |x: &[f64; N]| x.iter().sum::<f64>() / N as f64;
        for (k, x) in [("why.tech.stolen", mean(&taken.gain)), ("why.tech.stolen_aged", -mean(&taken.faded))] { if x != 0.0 { c.explain.add("tech", k, x, None); } }
        c.tech.prestige *= rule.fame_fade;
        let v = average(c);
        c.history.entry("tech".into()).or_default().push(v as f32);
    }
}

pub fn effects(w: &mut World, st: &Stat) {
    let rule = &st.r.drive;
    let (begin, now) = (w.settings.start, (w.date.0 - w.settings.start.0) as f64 / 12.0);
    w.countries.par_iter_mut().for_each(|c| {
        let t = &mut c.tech;
        let gain = TECH_FIELDS.map(|k| t.level.get(k).copied().unwrap_or(0.0) - t.start.get(k).copied().unwrap_or(0.0) - now);
        let mut e: std::collections::BTreeMap<String, f64> = Default::default();
        for (k, x) in st.keys.iter().zip(&st.trades) { if x.gain > 0.0 { e.insert(k.clone(), (x.gain * x.mix.iter().map(|(f, w)| w * gain[*f]).sum::<f64>()).exp()); } }
        for (k, x) in &rule.gains { e.insert(k.clone(), x.0.iter().map(|(f, y)| y * gain[*f]).sum::<f64>().clamp(-rule.gains_most, rule.gains_most).exp()); }
        let mut add = |list: &[(String, f64)], fresh: bool| for (k, v) in list { if fresh || k.starts_with("military.") || k.starts_with("defense.") { *e.entry(k.clone()).or_insert(1.0) *= 1.0 + v; } };
        for (id, date) in &t.done { if let Some(b) = st.find(id) { add(&b.effects, *date >= begin); } }
        for id in t.built.keys() { if let Some(m) = st.mega(id) { add(&m.effects, true); } }
        for v in e.values_mut() { *v = v.clamp(rule.effect_range[0], rule.effect_range[1]); }
        t.effects = e;
    });
}
