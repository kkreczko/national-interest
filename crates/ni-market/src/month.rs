use crate::{belief, corporate, funds};
use ni_core::{model::market::*, prelude::*};
use ni_economy::{firms::{Note, Out, Remit}, shares, stat::Stat};
use rayon::prelude::*;
use std::collections::BTreeMap;

const SMOOTH: f64 = 0.03;
pub const WEAR: f64 = 0.055;
const PAYOUT: f64 = 0.5;
const REACT: f64 = 0.12;
const KEPT: usize = 60;

pub fn month(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let origins = w.market.origins.clone();
    let date = w.date;
    for (f, v, cause) in std::mem::take(&mut w.market.news) {
        let market = &mut w.country_mut(f.country()).market;
        let Some(n) = market.at(f.idx()) else { continue };
        let l = &mut market.list[n];
        let k = REACT * v.clamp(-1.0, 1.0);
        l.shock += k;
        l.news.push((String::new(), k, Some(cause)));
    }
    kin(w);
    tidings(w);
    w.market.fills.retain(|x| matches!(x.who, EntityRef::Person(_)));
    if w.market.fills.len() > 5000 { let n = w.market.fills.len() - 5000; w.market.fills.drain(..n); }
    let mut outs: Vec<Out> = w.countries.par_iter_mut().map(|c| {
        let mut out = Out { date, origins: origins.clone(), ..Default::default() };
        c.market.beat = date.0;
        if !c.alive() { return out; }
        c.market.roots = shares::holders(c, date.year());
        crate::act::law(st, c);
        let before = c.econ.ledger.balance(c.econ.fx_dealer);
        gather(st, d, c, &mut out);
        c.market.abroad[1] += c.econ.ledger.balance(c.econ.fx_dealer) - before;
        crate::act::aid(c);
        funds::gains(st, c);
        funds::minds(c);
        value(c);
        funds::month(st, c);
        out
    }).collect();
    corporate::month(st, w, ctx, &mut outs);
    settle(w, &mut outs);
    for c in &mut w.countries { explain(c, date); }
    for (c, o) in w.countries.iter_mut().zip(&mut outs) { alarm(c, o, date); close(c, date); }
    let m = &mut w.market;
    m.trace.push([m.index as f32, m.fear as f32, m.month as f32]);
    m.month = 0.0;
    if m.trace.len() > 1300 { m.trace.remove(0); }
    ni_economy::effects::publish(w, outs);
}

pub fn opening(st: &Stat, w: &mut World) {
    crate::exchange::gauge(w);
    w.countries.par_iter_mut().filter(|c| c.alive()).for_each(|c| {
        crate::act::law(st, c);
        corporate::rate(c);
        let row = figures(c);
        c.market.trace.push(row);
    });
}

pub fn kin(w: &mut World) {
    let mut earned: BTreeMap<FirmId, f64> = BTreeMap::new();
    for c in w.countries.iter().filter(|c| c.alive()) {
        let fx = c.econ.m.fx.max(1e-12);
        for f in c.firms.iter().filter(|f| !f.bankrupt) {
            for (o, s) in &f.owners { if let EntityRef::Firm(p) = o && *s > 0.2 && *p != f.id { *earned.entry(*p).or_default() += s * (f.profit_y - WEAR * 0.8 * f.revenue_y) / fx; } }
        }
    }
    for (p, v) in &mut earned { *v *= w.country(p.country()).econ.m.fx; }
    for c in &mut w.countries { for l in &mut c.market.list { l.kin = earned.get(&FirmId::new(c.id, l.firm as usize)).copied().unwrap_or(0.0); } }
    w.market.kin = earned;
}

const INVADED: f64 = 0.3;
const WALKOUT: f64 = 0.1;

fn tidings(w: &mut World) {
    let date = w.date;
    let size: Vec<f64> = w.countries.iter().map(|c| if c.alive() { c.econ.m.gdp / c.econ.m.fx.max(1e-12) } else { 0.0 }).collect();
    let all: f64 = size.iter().sum::<f64>().max(1e-9);
    let mut news: Vec<(usize, f64, CauseId)> = vec![];
    for war in w.wars.iter().filter(|x| date.months_since(x.since) == 1) {
        let sum = |v: &[CountryId]| v.iter().map(|c| size[c.i()]).sum::<f64>().max(1e-9);
        let (a, b) = (sum(&war.attackers), sum(&war.defenders));
        let far = 0.6 * ((a + b) / all).min(0.2);
        for n in 0..w.countries.len() {
            let id = w.countries[n].id;
            let k = if war.attackers.contains(&id) { INVADED * (b / a).powf(0.4).min(1.0) } else if war.defenders.contains(&id) { INVADED * (a / b).powf(0.4).min(1.0) } else { far };
            if k > 0.002 { news.push((n, -k, war.cause)); }
        }
    }
    for n in 0..w.countries.len() {
        let c = &w.countries[n];
        let (now, old) = (c.society.strikes, c.market.strikes);
        if !c.market.list.is_empty() && now > 0.12 && now - old > 0.05 {
            let id = c.id;
            let cause = w.events.iter().rev().take(4000).find(|e| e.key == "strike_wave" && e.countries.contains(&id) && date.months_since(e.date) <= 6).and_then(|e| e.cause);
            if let Some(cause) = cause { news.push((n, -WALKOUT * (now - old), cause)); }
        }
        w.countries[n].market.strikes = now;
    }
    for c in &mut w.countries { c.market.tidings.clear(); }
    for (n, v, cause) in news {
        let m = &mut w.countries[n].market;
        m.mind.news = (m.mind.news + v).max(-1.2);
        m.tidings.push((v, cause));
    }
}

fn settle(w: &mut World, outs: &mut [Out]) {
    for o in outs {
        for (t, usd) in std::mem::take(&mut o.remit) {
            match t {
                Remit::People(c) => { let c = w.country_mut(c); shares::inherit(c, usd * c.econ.m.fx, Flow::Dividend); }
                Remit::Country(c) => { let c = w.country_mut(c); let e = &mut c.econ; e.ledger.pay(e.fx_dealer, e.gov, usd * e.m.fx, Flow::Dividend); }
                Remit::Firm(f) => { arrive(w.country_mut(f.country()), f, usd, Flow::Dividend); }
                Remit::Sale(f) => { let c = w.country_mut(f.country()); let v = arrive(c, f, usd, Flow::AssetSale); c.market.windfall(f.idx(), v); }
            }
        }
    }
}

fn arrive(c: &mut Country, f: FirmId, usd: f64, flow: Flow) -> f64 {
    let to = c.firms.get(f.idx()).filter(|x| !x.bankrupt).map_or(c.econ.bank, |x| x.acc);
    let e = &mut c.econ;
    e.ledger.pay(e.fx_dealer, to, usd * e.m.fx, flow)
}

pub fn gather(st: &Stat, d: &GameData, c: &mut Country, out: &mut Out) {
    let (h, all) = funds::heads(c);
    let law = ni_economy::laws::read(st, d, c, out.date);
    let tax = c.policies[st.p.capital_gains_tax] * c.econ.x.tax_effort * 0.8;
    let id = c.id;
    let Country { regions, firms, econ, market, .. } = c;
    let pace = ni_economy::state::pace(&econ.x);
    let Econ { ledger, gov, fx_dealer, m, x, .. } = econ;
    let Some(pot) = market.pot else { return };
    let accs: Vec<Acc> = firms.iter().map(|f| f.acc).collect();
    let mut state = 0.0;
    let origins = std::mem::take(&mut out.origins);
    let mut paid_all = 0.0;
    let mut gone = vec![];
    let mut failed = 0;
    for l in market.list.iter_mut() {
        let f = &firms[l.firm as usize];
        let hand = |v: f64, l: &Listing, ledger: &mut ni_core::ledger::Ledger, regions: &mut [Region], out: &mut Out| shares::hand_out(ledger, regions, &h, all, f, pot, (id, *gov, *fx_dealer, m.fx), &accs, Some(l), &origins, v, tax, law.staff, out);
        if f.bankrupt { let v = l.pot; state += hand(v, l, ledger, regions, out); gone.push(l.firm); failed += 1; continue; }
        if shares::blocks(f) > 0.97 { ledger.pay(pot, f.acc, l.pot, Flow::Other); gone.push(l.firm); continue; }
        l.flow = l.flow * (1.0 + pace) + (l.got * 12.0 - l.flow) / 10.0;
        l.got = 0.0;
        l.earn = f.profit_y - WEAR * l.capital + l.kin;
        let goal = PAYOUT * l.flow;
        l.dividend = l.dividend * (1.0 + pace) + (goal - l.dividend) * SMOOTH;
        if l.dividend / 12.0 > l.pot { l.dividend *= 0.97; }
        let extra = (l.pot - 0.9 * l.flow.max(l.dividend)).max(0.0) * 0.25;
        let v = (l.dividend / 12.0 + extra).min(l.pot);
        l.due = l.due.min(l.pot);
        if v > 0.0 { state += hand(v, l, ledger, regions, out); l.due *= 1.0 - v / l.pot; l.pot -= v; paid_all += v; }
        l.paid.push(v as f32);
        if l.paid.len() > 60 { l.paid.remove(0); }
        let spare = l.pot - 0.3 * l.flow;
        if spare > 0.0 { l.back = l.back.max(0.2 * spare); }
        l.hist.push((l.last / f.shares.max(1e-12)) as f32);
        if l.hist.len() > 600 { l.hist.remove(0); }
    }
    market.month.dividends += paid_all;
    market.month.delisted += failed as f64;
    if !gone.is_empty() { market.list.retain(|l| !gone.contains(&l.firm)); }
    if market.cap > 0.0 { market.total *= 1.0 + paid_all / market.cap; }
    if state > 0.0 { x.enter("dividends", state, Flow::Dividend); }
}

pub fn value(c: &mut Country) {
    let mut list = std::mem::take(&mut c.market.list);
    for l in &mut list { let v = belief::fair(c, l, &c.firms[l.firm as usize]); l.fair = v; }
    let n = c.econ.x.ind_avg.len();
    let mut sum = vec![(0.0, 0.0); n];
    for l in &list { let i = c.firms[l.firm as usize].industry.i(); if i < n { let v = (l.last / l.fair.max(1e-9)).max(1e-6).ln().clamp(-1.5, 1.5); sum[i].0 += l.capital * v; sum[i].1 += l.capital; } }
    let all: Vec<f64> = { let mut v = vec![0.0; n]; for f in c.firms.iter().filter(|f| !f.bankrupt) { if f.industry.i() < n { v[f.industry.i()] += f.revenue_y; } } v };
    let sold: Vec<f64> = { let mut v = vec![0.0; n]; for l in &list { let f = &c.firms[l.firm as usize]; if f.industry.i() < n { v[f.industry.i()] += f.revenue_y; } } v };
    c.econ.x.equity = (0..n).map(|i| if sum[i].1 > 0.0 { sum[i].0 / sum[i].1 * (sold[i] / (c.econ.x.ind_avg[i].revenue * 12.0).max(all[i]).max(1e-9)).clamp(0.0, 1.0) } else { 0.0 }).collect();
    c.market.list = list;
}

fn figures(c: &Country) -> [f32; TRACE] {
    let gdp = c.econ.m.gdp.max(1e-9);
    let m = &c.market;
    let cap: f64 = m.list.iter().map(|l| l.last).sum();
    let (div, earn): (f64, f64) = m.list.iter().fold((0.0, 0.0), |a, l| (a.0 + l.dividend, a.1 + l.earn));
    let away: f64 = m.list.iter().map(|l| l.foreign() * l.last).sum();
    [m.index as f32, m.total as f32, (cap / gdp) as f32, (cap / earn.max(1e-3 * cap).max(1e-9)) as f32, (div / cap.max(1e-9)) as f32, (m.lent / gdp) as f32, (away / cap.max(1e-9)) as f32, if cap > 1e-6 * gdp { (m.month.traded / cap) as f32 } else { 0.0 }, m.mind.news as f32, m.mind.chart as f32]
}

fn close(c: &mut Country, date: Date) {
    if !c.alive() { return; }
    let row = figures(c);
    let m = &mut c.market;
    m.cap = m.list.iter().map(|l| l.last).sum();
    let r = (m.index / m.trace.last().map_or(100.0, |t| t[0] as f64).max(1e-9)).max(0.05).ln();
    m.trace.push(row);
    if m.trace.len() > 1300 { m.trace.remove(0); }
    m.mind.year += r - m.mind.year / 12.0;
    for v in &mut m.abroad { *v *= 11.0 / 12.0; }
    let push = m.list.iter().map(|l| l.parts[5] * l.last).sum::<f64>() / m.cap.max(1e-9);
    m.mind.lean += (push - m.mind.lean) / 24.0;
    if m.index > m.peak { m.peak = m.index; m.peaked = date; }
    let month = std::mem::take(&mut m.month);
    m.year.add(&month);
    m.ever.add(&month);
    if date.month() == 12 { m.year = Counts::default(); }
    if m.closed > 0 { m.closed -= 1; }
    if m.short_ban > 0 { m.short_ban -= 1; }
    m.rebase();
    if !m.list.is_empty() { c.econ.m.stock_index = m.index; }
}

const CRASH: f64 = -0.16;

fn alarm(c: &mut Country, out: &mut Out, date: Date) {
    let Some(last) = c.market.trace.last().copied() else { return };
    if c.market.list.is_empty() { return; }
    let id = c.id;
    let me = EntityRef::Country(id);
    let m = &mut c.market;
    let r = m.index / (last[0] as f64).max(1e-9) - 1.0;
    let big = (m.cap / c.econ.m.gdp.max(1e-9)).min(1.5);
    let usual = (m.mind.long * 4.0).sqrt();
    if r < CRASH.min(-2.5 * usual) && date.months_since(m.alarm) >= 6 {
        m.alarm = date;
        let top = m.parts.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0);
        let mut n = note("cause.market.crash", args! {"country" => me}, Event::new("market.crash", 44.0 + 22.0 * big + 40.0 * (-r - 0.16).clamp(0.0, 0.3)).country(id).args(args! {"country" => me, "fall" => (-r * 100.0).round() as i64, "total" => ((1.0 - m.index / m.peak.max(1e-9)) * 100.0).round() as i64, "why" => format!("#why.market.{}", belief::PART[top])}));
        n.impacts = [(6u8, -0.5), (3, -0.2), (8, -0.25), (4, -0.15)].iter().map(|(g, v)| (EntityRef::Group(id, *g), v * (0.3 + big), 0.0)).collect();
        out.notes.push(n);
    } else if m.mind.year > 0.3 && m.index >= m.peak && last[3] > 24.0 && date.months_since(m.alarm) >= 24 {
        m.alarm = date;
        out.notes.push(note("cause.market.boom", args! {"country" => me}, Event::new("market.boom", 28.0 + 14.0 * big).country(id).args(args! {"country" => me, "pe" => (last[3] as f64).round() as i64, "rise" => ((m.mind.year.exp() - 1.0) * 100.0).round() as i64})));
    }
    let lost = m.lost;
    m.lost = 0.0;
    if lost > 1e-4 * c.econ.m.gdp { out.notes.push(note("cause.market.margin", args! {"country" => me}, Event::new("market.margin", 30.0 + (lost / c.econ.m.gdp * 4000.0).min(30.0)).country(id).args(args! {"country" => me, "amount" => lost.round()}))); }
}

pub fn note(key: &str, args: Args, event: Event) -> Note { Note { key: key.into(), args, event: Some(event), own: true, ..Default::default() } }

fn explain(c: &mut Country, date: Date) {
    if !c.alive() || c.market.list.is_empty() { return; }
    let common = belief::parts(c);
    let m = &mut c.market;
    let mut sum = [0.0; PARTS];
    let mut all = 0.0;
    for l in &mut m.list {
        let now = belief::split(&common, l);
        let news = std::mem::take(&mut l.news);
        if l.parts.iter().any(|v| *v != 0.0) {
            let d: [f64; PARTS] = std::array::from_fn(|k| now[k] - l.parts[k]);
            for (s, v) in sum.iter_mut().zip(&d) { *s += v * l.last; }
            all += l.last;
            let change: f64 = d.iter().sum();
            let loud = change.abs() > 1.8 * (l.var * 4.0).sqrt().max(0.05) || news.iter().any(|n| n.1.abs() > 0.03);
            if loud {
                let mut why: Vec<(String, f64, Option<CauseId>)> = belief::PART.iter().zip(&d).filter(|v| v.1.abs() > 0.004).map(|(k, v)| (k.to_string(), *v, None)).collect();
                if let Some(x) = why.iter_mut().find(|x| x.0 == "firm") { x.1 -= news.iter().map(|n| n.1).sum::<f64>(); }
                why.extend(news.into_iter().map(|n| ("news".to_string(), n.1, n.2)));
                why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                why.truncate(6);
                l.marks.push(Jolt { date, change: change.exp() - 1.0, why });
                if l.marks.len() > KEPT { let n = l.marks.iter().enumerate().take(KEPT - 12).min_by(|a, b| a.1.change.abs().total_cmp(&b.1.change.abs())).map_or(0, |x| x.0); l.marks.remove(n); }
            }
        }
        l.parts = now;
    }
    if all > 0.0 {
        let d = sum.map(|v| v / all);
        m.parts = d;
        for (k, v) in belief::PART.iter().zip(d) { c.explain.add("stock_index", &format!("why.market.{k}"), v, None); }
        if d.iter().sum::<f64>().abs() > 0.08 { 
            let told: f64 = m.tidings.iter().map(|t| t.0).sum();
            let mut why: Vec<(String, f64, Option<CauseId>)> = belief::PART.iter().zip(d).map(|(k, v)| (k.to_string(), if *k == "outlook" { v - told } else { v }, None)).chain(m.tidings.iter().map(|t| ("news".to_string(), t.0, Some(t.1)))).filter(|v| v.1.abs() > 0.004).collect();
            why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            m.marks.push(Jolt { date, change: d.iter().sum::<f64>().exp() - 1.0, why }); if m.marks.len() > 200 { m.marks.remove(0); } }
    }
}
