use crate::{rules::{Rules, rules}, belief};
use ni_core::{model::market::*, prelude::*};
use ni_economy::shares;
use rayon::prelude::*;


#[derive(Clone, Debug, Default)]
pub struct Air { pub date: Date, pub news: f64, pub fear: f64, pub tilts: Vec<f64>, pub names: usize }
#[derive(Clone, Debug, Default)]
pub struct Net { pub away: Vec<f64>, pub change: f64, pub drift: f64, pub cap: f64, pub fills: Vec<Fill> }

pub fn attention(rule: &Rules, quick: f64, long: f64) -> f64 { (rule.exchange.attention[0] + rule.exchange.attention[1] * (quick / long.max(1e-12)).max(0.0).powf(rule.exchange.attention[2])).sqrt().clamp(rule.exchange.attention[3], rule.exchange.attention[4]) }

fn burst(rule: &Rules, rng: &mut Rng) -> f64 { let c: f64 = (0..rule.exchange.burst).map(|_| rng.normal().powi(2)).sum(); rng.normal() * ((f64::from(rule.exchange.burst) - 2.0) / c.max(1e-6)).sqrt() }
fn worth(c: &Country) -> f64 { (c.econ.m.cpi / c.econ.x.ext_value.max(1e-12)).max(1e-9).ln() - c.econ.x.chase.worth }
fn felt(rule: &Rules, r: f64) -> f64 { if r < 0.0 { 1.0 + rule.exchange.falls } else { 1.0 - rule.exchange.falls } }

fn long(rule: &Rules) -> f64 { (rule.belief.world_vol * rule.belief.world_vol) / WEEKS_PER_YEAR }
fn calm(rule: &Rules, m: &mut Market) { if m.usual <= 0.0 { m.usual = long(rule); m.fear = long(rule); } }
fn par(m: &mut Market) { if m.index <= 0.0 { m.index = 100.0; m.total = 100.0; } }
pub fn gauge(rule: &Rules, w: &mut World) { calm(rule, &mut w.market); par(&mut w.market); }

pub fn week(w: &mut World, ctx: &Ctx) {
    let rule = rules(ctx.data);
    let mut rng = ctx.rng("market.world", 0);
    let long = long(rule);
    calm(rule, &mut w.market);
    if w.market.mid <= 0.0 { w.market.mid = w.market.fear; }
    let dread = (w.market.mid / w.market.usual).max(rule.exchange.dread_least).ln().clamp(rule.exchange.dread[0], rule.exchange.dread[1]);
    for o in w.market.origins.clone() { let t = &mut w.country_mut(o).market.world.tilt; *t += (-rule.exchange.flight * dread - *t) * rule.exchange.flight_pace; }
    let air = Air { date: w.date, news: burst(rule, &mut rng) * rule.exchange.news_world * attention(rule, w.market.fear, rule.belief.usual_mix[0] * w.market.usual + rule.belief.usual_mix[1] * long), fear: (w.market.fear / w.market.usual).max(rule.exchange.dread_least).ln(), tilts: w.market.origins.iter().map(|o| w.country(*o).market.world.tilt).collect(), names: w.market.origins.len() };
    let (level, all) = w.countries.iter().filter(|c| c.alive()).fold((0.0, 0.0), |a, c| { let y = c.econ.m.gdp_real; (a.0 + y * worth(c).clamp(rule.exchange.worth[0], rule.exchange.worth[1]), a.1 + y) });
    let level = level / f64::max(all, 1e-9);
    for c in w.countries.iter_mut().filter(|c| c.alive()) { c.market.mind.cheap = (level - worth(c)).clamp(rule.exchange.cheap[0], rule.exchange.cheap[1]); }
    let nets: Vec<Net> = w.countries.par_iter_mut().map(|c| {
        let mut rng = ctx.rng("market.week", c.id.0 as u64);
        if !c.alive() || c.market.list.is_empty() { return Net::default(); }
        trade(rule, c, &air, &mut rng)
    }).collect();
    let (mut cap, mut gain, mut drift) = (0.0, 0.0, 0.0);
    let origins = w.market.origins.clone();
    let mut bill = vec![0.0; origins.len()];
    for n in &nets { cap += n.cap; gain += n.cap * n.change; drift += n.cap * n.drift; for (b, v) in bill.iter_mut().zip(&n.away) { *b += v; } }
    for (o, v) in origins.iter().zip(bill) {
        let c = w.country_mut(*o);
        let (dealer, fx) = (c.econ.fx_dealer, c.econ.m.fx);
        let Some(acc) = c.market.world.acc else { continue };
        if v > 0.0 { c.econ.ledger.pay(acc, dealer, v * fx, Flow::AssetSale); } else { c.econ.ledger.pay(dealer, acc, -v * fx, Flow::AssetSale); }
        c.market.abroad[0] += v * fx;
    }
    let r = if cap > 0.0 { gain / cap } else { 0.0 };
    let m = &mut w.market;
    for n in nets { m.fills.extend(n.fills); }
    par(m);
    let all = if cap > 0.0 { (1.0 + r) * (drift / cap).exp() - 1.0 } else { 0.0 };
    m.index *= 1.0 + all;
    while m.index > 1e9 {
        m.index /= 1000.0;
        for t in &mut m.trace { t[0] /= 1000.0; }
    }
    m.month = (1.0 + m.month) * (1.0 + all) - 1.0;
    m.fear += (r * r * felt(rule, r) - m.fear) / rule.exchange.memory;
    m.mid += (r * r * felt(rule, r) - m.mid) / rule.exchange.episode;
    m.usual += (r * r - m.usual) / rule.exchange.usual_weeks;
    m.usual = m.usual.max(rule.exchange.usual_least * long);
}

struct Line { own: f64, target: f64, value: f64, value_at: f64, speed: f64, linear: bool, floor: f64, stretch: f64 }
impl Line {
    fn want(&self, x: f64) -> (f64, f64) {
        if self.linear {
            let t = self.target * (1.0 + self.value * (self.value_at - x));
            if t <= self.floor { (self.speed * (self.floor - self.own), 0.0) } else { (self.speed * (t - self.own), -self.speed * self.target * self.value) }
        } else {
            let gap = self.value_at - x;
            let t = self.target * (self.value * (gap + self.stretch * gap * gap.abs())).clamp(-30.0, 12.0).exp();
            (self.speed * (t - self.own), -self.speed * t * self.value * (1.0 + 2.0 * self.stretch * gap.abs()))
        }
    }
}
fn crossed(lines: &[Line], orders: &[(bool, f64, f64)], x: f64) -> (f64, f64) {
    let (mut sum, mut slope) = (0.0, 0.0);
    for l in lines { let (q, s) = l.want(x); sum += q; slope += s; }
    for (buy, q, limit) in orders { if *buy && x <= *limit { sum += q; } if !*buy && x >= *limit { sum -= q; } }
    (sum, slope)
}
fn clear(lines: &[Line], orders: &[(bool, f64, f64)], from: f64, band: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (from - band, from + band);
    if crossed(lines, orders, hi).0 >= 0.0 { return (hi, crossed(lines, orders, hi).0); }
    if crossed(lines, orders, lo).0 <= 0.0 { return (lo, crossed(lines, orders, lo).0); }
    let mut x = from;
    for _ in 0..40 {
        let (f, s) = crossed(lines, orders, x);
        if f.abs() < 1e-11 { return (x, f); }
        if f > 0.0 { lo = x; } else { hi = x; }
        let next = if s < -1e-12 { x - f / s } else { 0.5 * (lo + hi) };
        x = if next > lo && next < hi { next } else { 0.5 * (lo + hi) };
        if hi - lo < 1e-9 { break; }
    }
    let f = crossed(lines, orders, x).0;
    (x, f)
}

pub fn news(rule: &Rules, c: &mut Country, air: &Air, rng: &mut Rng) {
    let rich = (c.econ.m.gdp / c.econ.m.fx.max(1e-12) / c.population().max(1e-9) / rule.setup.rich).clamp(0.0, 1.0);
    let m = &mut c.market.mind;
    let heat = attention(rule, m.quick, belief::usual_var(rule, m));
    let shock = (rule.exchange.news_home + rule.exchange.news_small * (1.0 - rich)) * heat * burst(rule, rng) + air.news;
    m.news += shock - m.news * (1.0 / rule.exchange.fade_news);
    m.news = m.news.clamp(rule.exchange.news[0], rule.exchange.news[1]);
}

fn trade(rule: &Rules, c: &mut Country, air: &Air, rng: &mut Rng) -> Net {
    news(rule, c, air, rng);
    let common = belief::shift(rule, c);
    let me = c.id;
    let Country { firms, econ, market, .. } = c;
    let Econ { ledger, fx_dealer, gov, m, x: xs, .. } = econ;
    let (dealer, fx) = (*fx_dealer, m.fx.max(1e-12));
    let Floor { list, books, mind, hub, short_ban, closed, month, foreign, abroad, roots, code, .. } = market;
    let Some(hub) = *hub else { return Net::default() };
    let mut net = Net { away: vec![0.0; air.names], ..Default::default() };
    if mind.rate > 0.0 { net.drift = (mind.rate / fx).max(1e-9).ln().clamp(rule.exchange.drift[0], rule.exchange.drift[1]); }
    mind.rate = fx;
    let heat = attention(rule, mind.quick, belief::usual_var(rule, mind));
    let before: f64 = list.iter().map(|l| l.last).sum();
    if *closed > 0 { net.cap = before / fx; for l in list.iter_mut() { l.belief += rule.exchange.news_firm * heat * burst(rule, rng) - l.belief * (1.0 / rule.exchange.fade_firm); } return net; }
    let year_vol = (mind.quick.max(1e-9) * WEEKS_PER_YEAR).sqrt();
    let push = (mind.trend / (rule.exchange.trend_market * year_vol)).tanh();
    let mut cost = [0.0; BOOKS];
    let mut away_cost = vec![0.0; air.names];
    let (mut turned, mut after) = (0.0, 0.0);
    for l in list.iter_mut() {
        let f = &mut firms[l.firm as usize];
        if f.bankrupt || l.last <= 0.0 { continue; }
        shares::sync(f, l);
        let outside = f.share_price * f.shares;
        if outside > 0.0 && (outside / l.last).ln().abs() > 1e-6 { l.last = outside; }
        l.belief += rule.exchange.news_firm * heat * burst(rule, rng) - l.belief * (1.0 / rule.exchange.fade_firm) + l.shock;
        l.shock = 0.0;
        let from = l.last.ln();
        let core = l.fair.max(1e-9).ln() + common;
        let mine = (l.trend / rule.exchange.trend_firm).tanh();
        let follow = rule.exchange.follow[0] * push + rule.exchange.follow[1] * mine;
        let lend = rule.exchange.lend * (l.own[Holder::Index.i()] + l.own[Holder::Pension.i()] + l.own[Holder::Insurer.i()]);
        let mut lines: [Line; BOOKS + 1] = std::array::from_fn(|k| {
            if k == BOOKS {
                let t: f64 = l.abase.iter().zip(&air.tilts).map(|(b, z)| b * z.exp()).sum();
                return Line { own: l.abroad.iter().sum(), target: t * books_tilt(rule, mind.pull), value: rule.exchange.away_value, value_at: core + l.belief + rule.exchange.parity * mind.cheap, speed: rule.exchange.away_speed, linear: false, floor: 0.0, stretch: rule.exchange.stretch };
            }
            let chart = mind.chart;
            let hedge = k == Holder::Hedge.i();
            let value = if k == Holder::Active.i() { rule.exchange.value[k] * rule.exchange.active * (1.0 - chart) } else { rule.exchange.value[k] };
            Line {
                own: l.own[k], target: l.base[k] * (books[k].tilt + rule.exchange.trend[k] * chart * follow).exp(), value: value.max(rule.exchange.value_least),
                value_at: core + if hedge { rule.exchange.hedge_belief * l.belief + mind.lean } else { l.belief }, speed: rule.exchange.speed[k] / if hedge { 1.0 + code.levy / rule.exchange.levy_hedge } else { 1.0 }, linear: hedge, floor: if hedge { if *short_ban > 0 || code.shorts { 0.0 } else { -lend } } else { 0.0 }, stretch: rule.exchange.stretch,
            }
        });
        if mind.shut > 0.0 && lines[BOOKS].want(from).0 < 0.0 { lines[BOOKS].speed *= 1.0 - mind.shut; }
        if books[Holder::Hedge.i()].reach < 0.0 { let h = &mut lines[Holder::Hedge.i()]; h.speed = 1.0; h.value = 0.0; h.target = h.own * (1.0 + books[Holder::Hedge.i()].reach).max(0.0); }
        let mut orders: Vec<(bool, f64, f64)> = vec![];
        let back = if l.back > 0.0 { (l.back / l.last).min(rule.exchange.back_most * l.lines().clamp(0.0, 1.0)).min(l.pot / l.last) } else { 0.0 };
        if back > 0.0 { orders.push((true, back, from + rule.exchange.back_limit)); }
        let first = orders.len();
        for o in &l.orders { let had = if o.buy { l.own.iter().chain(&l.abroad).map(|v| v.max(0.0)).sum::<f64>() * rule.exchange.order_most } else { holding(f, o.who) }; orders.push((o.buy, ((o.share - o.done) / o.weeks.max(1) as f64).min(had).max(0.0), (o.limit * f.shares).max(1e-9).ln())); }
        let halted = l.halted > 0 || l.lines() < rule.exchange.empty;
        let (x, gap) = if halted { l.halted = (l.halted - 1).max(0); (from, 0.0) } else { clear(&lines, &orders, from, rule.exchange.band) };
        if halted { after += l.last; age(l, air.date); continue; }
        let p = x.exp();
        let mut q: [f64; BOOKS + 1] = std::array::from_fn(|k| lines[k].want(x).0);
        let filled = back > 0.0 && x <= from + rule.exchange.back_limit;
        let taken = if filled { back } else { 0.0 };
        let mut hits: Vec<f64> = orders[first..].iter().map(|(buy, v, limit)| if *buy && x <= *limit { *v } else if !*buy && x >= *limit { -*v } else { 0.0 }).collect();
        if gap.abs() > 1e-10 {
            let plus = q.iter().chain(&hits).filter(|v| **v > 0.0).sum::<f64>() + taken;
            let minus = -q.iter().chain(&hits).filter(|v| **v < 0.0).sum::<f64>();
            let (up, k) = if gap > 0.0 { (true, minus / plus.max(1e-12)) } else { (false, plus / minus.max(1e-12)) };
            q.iter_mut().chain(&mut hits).filter(|v| **v != 0.0 && (**v > 0.0) == up).for_each(|v| *v *= k.min(1.0));
        }
        let slack: f64 = q.iter().chain(&hits).sum::<f64>() + taken;
        q[0] -= slack;
        l.depth = -lines.iter().map(|l| l.want(x).1).sum::<f64>();
        let mut moved = taken;
        for k in 0..BOOKS { l.own[k] += q[k]; cost[k] += q[k] * p; moved += q[k].abs(); l.base[k] += (l.own[k].max(0.0) - l.base[k]) * rule.exchange.habit; }
        let (free, away_now) = (l.lines().max(0.0), l.abase.iter().sum::<f64>());
        for k in 0..BOOKS { if k != Holder::Hedge.i() && k != Holder::Sovereign.i() { l.base[k] += (roots[k] * (1.0 - *foreign) * free - l.base[k]) * rule.exchange.roots; } }
        if away_now > 1e-9 { let k = 1.0 + (*foreign * free / away_now - 1.0).clamp(rule.exchange.roots_range[0], rule.exchange.roots_range[1]) * rule.exchange.roots; l.abase.iter_mut().for_each(|b| *b *= k); }
        let away = q[BOOKS];
        moved += away.abs();
        if away != 0.0 {
            let k = if away > 0.0 { let t: f64 = l.abase.iter().sum(); if t > 0.0 { l.abase.iter().map(|b| b / t).collect::<Vec<f64>>() } else { vec![0.0; l.abase.len()] } } else { let t: f64 = l.abroad.iter().sum::<f64>().max(1e-12); l.abroad.iter().map(|b| b / t).collect() };
            for (n, s) in k.iter().enumerate() { l.abroad[n] += away * s; away_cost[n] += away * s * p; }
        }
        for (b, a) in l.abase.iter_mut().zip(&l.abroad) { *b += (a - *b) * rule.exchange.habit; }
        for (n, v) in hits.iter().enumerate() {
            if *v == 0.0 { continue; }
            moved += v.abs();
            let o = &mut l.orders[n];
            let Some(who) = o.who else { continue };
            let sum = v.abs() * p;
            let purse = match who { EntityRef::Country(k) if k == me => *gov, _ => books[0].acc.unwrap_or(hub) };
            if o.buy { ledger.pay(purse, hub, sum, Flow::AssetSale); } else { ledger.pay(hub, purse, sum, Flow::AssetSale); }
            if purse == *gov { xs.enter("shares", if o.buy { -sum } else { sum }, Flow::AssetSale); }
            o.done += v.abs();
            o.paid += sum;
            match f.owners.iter_mut().find(|x| x.0 == who) { Some(x) => x.1 = (x.1 + v).max(0.0), None => f.owners.push((who, v.max(0.0))) }
            net.fills.push(Fill { who, firm: f.id, share: *v, money: sum, inside: o.inside, done: o.done >= o.share - 1e-9 });
        }
        if !hits.is_empty() { f.owners.retain(|x| x.1 > 1e-9); }
        age(l, air.date);
        if taken > 0.0 {
            let paid = ledger.pay(market.pot.unwrap_or(hub), hub, taken * p, Flow::AssetSale);
            l.pot -= paid;
            l.back = (l.back - paid).max(0.0);
            month.buybacks += paid;
            let k = 1.0 / (1.0 - taken);
            l.scale(k);
            for o in &mut f.owners { o.1 *= k; }
            f.shares *= 1.0 - taken;
        }
        let r = (x - from).clamp(-rule.exchange.band, rule.exchange.band);
        l.trend += r - l.trend / rule.exchange.firm_weeks;
        l.var += (r * r - l.var) / rule.exchange.firm_weeks;
        if gap.abs() > 1e-10 { month.halts += 1.0; }
        l.volume = moved * 0.5 + market.turnover / (1.0 + code.levy / rule.exchange.levy_turnover) / WEEKS_PER_YEAR * heat * (rule.exchange.turnover[0] + rule.exchange.turnover[1] * (l.var.sqrt() / rule.exchange.turnover[2]).min(rule.exchange.turnover[3]));
        turned += l.volume * p;
        l.last = p * (1.0 - taken);
        f.share_price = l.last / f.shares.max(1e-12);
        after += p;
    }
    for (k, v) in cost.iter().enumerate() { if let Some(a) = books[k].acc { if *v > 0.0 { ledger.pay(a, hub, *v, Flow::AssetSale); } else { ledger.pay(hub, a, -v, Flow::AssetSale); } } }
    for (n, v) in away_cost.iter().enumerate() {
        if *v > 0.0 { ledger.pay(dealer, hub, *v, Flow::AssetSale); } else { ledger.pay(hub, dealer, -v, Flow::AssetSale); }
        net.away[n] = v / fx;
        month.foreign += v;
        abroad[0] -= v;
    }
    let left = ledger.balance(hub);
    if let Some(a) = books[0].acc { if left > 0.0 { ledger.pay(hub, a, left, Flow::AssetSale); } else { ledger.pay(a, hub, -left, Flow::AssetSale); } }
    month.traded += turned;
    let r = if before > 0.0 { after / before - 1.0 } else { 0.0 };
    market.index *= 1.0 + r;
    market.total *= 1.0 + r;
    market.weeks.push(market.index as f32);
    if market.weeks.len() > 104 { market.weeks.remove(0); }
    market.cap = list.iter().map(|l| l.last).sum();
    let lr = (1.0 + r).max(0.2).ln();
    choose(rule, mind, lr, push);
    mind.trend += lr - mind.trend / rule.exchange.trend_weeks;
    mind.quick += (lr * lr * felt(rule, lr) - mind.quick) / rule.exchange.memory;
    mind.mid += (lr * lr * felt(rule, lr) - mind.mid) / rule.exchange.episode;
    mind.long += (lr * lr - mind.long) / rule.exchange.usual_weeks;
    belief::nerves(rule, mind);
    net.change = r;
    net.cap = before / fx;
    net
}

fn holding(f: &Firm, who: Option<EntityRef>) -> f64 { f.owners.iter().filter(|o| Some(o.0) == who).map(|o| o.1).sum() }
fn age(l: &mut Listing, date: Date) { for o in &mut l.orders { o.weeks -= 1; } l.orders.retain(|o| o.done < o.share - 1e-9 && o.weeks > 0 && o.until.0 >= date.0 - 1); }

pub fn ladder(c: &Country, l: &Listing) -> Vec<(f64, f64, f64)> {
    let price = c.firms[l.firm as usize].share_price;
    [-0.2, -0.1, -0.05, -0.02, 0.02, 0.05, 0.1, 0.2].iter().map(|k: &f64| {
        let step = (1.0 + k).ln();
        let at = price * (1.0 + k);
        let waiting: f64 = l.orders.iter().filter(|o| o.buy == (*k < 0.0) && (o.buy && o.limit >= at || !o.buy && o.limit <= at)).map(|o| (o.share - o.done) / o.weeks.max(1) as f64).sum();
        let q = l.depth * step.abs() + waiting;
        if *k < 0.0 { (*k, q, 0.0) } else { (*k, 0.0, q) }
    }).collect()
}

pub fn books_tilt(rule: &Rules, v: f64) -> f64 { v.clamp(rule.exchange.tilt[0], rule.exchange.tilt[1]).exp() }

fn choose(rule: &Rules, m: &mut Mind, r: f64, push: f64) {
    let unit = belief::usual_var(rule, m).sqrt().max(1e-4);
    m.score[0] = rule.exchange.score_keep * m.score[0] + m.past * r / unit;
    m.score[1] = rule.exchange.score_keep * m.score[1] + push * r / unit;
    let gap = -m.news * rule.exchange.gap_seen;
    m.past = (gap / rule.exchange.gap_unit).tanh();
    let stretch = rule.exchange.stretched[0] * (m.news / rule.exchange.stretched[1]).powi(2);
    let pull = rule.exchange.switch[0] * (m.score[1] - m.score[0]) + rule.exchange.switch[1] * (m.chart - rule.exchange.switch[2]) - rule.exchange.switch[3] * stretch;
    let aim = 1.0 / (1.0 + (-pull).exp());
    m.chart += (aim.clamp(rule.exchange.chart[0], rule.exchange.chart[1]) - m.chart) * rule.exchange.chart_pace;
}
