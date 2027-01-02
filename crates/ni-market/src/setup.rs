use crate::{rules::{Rules, rules}, belief};
use ni_core::{model::market::*, prelude::*};
use ni_economy::{holdings, shares, stat::Stat};

pub fn all(st: &Stat, w: &mut World, ctx: &Ctx) {
    let rule = rules(ctx.data);
    if w.countries.iter().all(|c| c.market.ready || !c.alive()) { return; }
    if w.market.origins.is_empty() { shares::seed(st, w, ctx); }
    let names = w.market.origins.len();
    crate::month::kin(rule, w);
    let kin = std::mem::take(&mut w.market.kin);
    let worth = holdings::stakes(w).iter().zip(&w.countries).flat_map(|(line, c)| c.firms.iter().zip(line).map(|(f, v)| (f.id, ni_economy::act::value(f) - v))).collect();
    let first = w.date == Date::new(ctx.data.start, 1) && w.countries.iter().all(|c| !c.market.ready);
    for c in w.countries.iter_mut().filter(|c| c.alive() && !c.market.ready) { country(rule, c, names, ctx.data, w.date, &kin); }
    w.market.kin = kin;
    if first { owners(rule, st, w, ctx, worth); }
}

pub fn price(f: &mut Firm, l: &mut Listing, value: f64) {
    l.last = value.max(1e-9);
    f.share_price = l.last / f.shares.max(1e-12);
}

pub fn units(f: &mut Firm, value: f64) {
    let near = 10f64.powf((f.id.0 % 97) as f64 / 97.0 * 1.2 + 0.9);
    let k = (value / near).max(1e-9);
    f.shares = k;
    f.share_price = value / k;
}

pub type Kin = std::collections::BTreeMap<FirmId, f64>;
pub fn near(kin: &Kin, f: FirmId) -> f64 { kin.get(&f).copied().unwrap_or(0.0) }

fn guess(rule: &Rules, c: &Country, f: &Firm, kin: &Kin, got: &Kin) -> f64 {
    let capital = c.market.at(f.id.idx()).map(|n| c.market.list[n].capital).filter(|v| *v > 0.0).unwrap_or(rule.setup.heavy * f.revenue_y);
    let mut l = Listing { capital, flow: rule.setup.flow * f.profit_y.max(0.0) + near(got, f.id), earn: f.profit_y - rule.month.wear * capital + near(kin, f.id), last: capital, ..Default::default() };
    l.last = belief::fair(rule, c, &l, f).max(1e-9);
    belief::fair(rule, c, &l, f)
}

fn fit(rule: &Rules, d: &GameData, c: &mut Country, home: &[f64; BOOKS], names: usize, kin: &Kin, got: &Kin) {
    let goal = c.market.size * c.econ.m.gdp;
    let away = c.market.list.first().map_or(vec![0.0; names], |l| { let free = l.lines().max(1e-9); l.abroad.iter().map(|v| v / free).collect() });
    let value: Vec<f64> = c.firms.iter().map(|f| if f.bankrupt { 0.0 } else { guess(rule, c, f, kin, got) }).collect();
    let mut sum: f64 = c.market.list.iter().map(|l| value[l.firm as usize]).sum();
    let mut spare: Vec<usize> = c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::Private && f.profit_y > 0.0 && f.owners.iter().all(|o| !matches!(o.0, EntityRef::Firm(_)))).map(|f| f.id.idx()).collect();
    spare.sort_by(|a, b| value[*b].total_cmp(&value[*a]).then(a.cmp(b)));
    let since = c.market.list.first().map_or(Date(0), |l| l.since);
    for n in spare {
        if sum >= goal { break; }
        if sum + rule.setup.fit_half * value[n] > goal { continue; }
        sum += value[n];
        c.firms[n].ownership = Ownership::Listed;
        let mut l = Listing { firm: n as u32, since, ..Default::default() };
        shares::open_line(&mut l, home, &away, 1.0 - shares::blocks(&c.firms[n]));
        c.market.add(l);
    }
    let mut order: Vec<(u64, u32)> = c.market.list.iter().map(|l| (ni_core::rng::mix(l.firm as u64 ^ 0x9e37), l.firm)).collect();
    order.sort();
    for (_, n) in order {
        let v = value[n as usize];
        if sum <= rule.setup.fit_most * goal || c.market.list.len() <= rule.setup.fit_least { break; }
        if sum - v < rule.setup.fit_low * goal { continue; }
        sum -= v;
        c.market.list.retain(|l| l.firm != n);
        if c.firms[n as usize].ownership == Ownership::Listed { c.firms[n as usize].ownership = holdings::unlisted(&holdings::book(d).rules, &c.firms[n as usize]); }
    }
    c.market.mind.news = (goal / sum.max(1e-9)).ln().clamp(-rule.setup.mood, rule.setup.mood);
}

struct Streams { worth: Kin, own: Kin, got: Kin, net: Vec<f64>, shut: ni_economy::held::Shut }

impl Streams {
    fn new(rule: &Rules, w: &World, d: &GameData, worth: Kin) -> Self {
        let mut s = Streams { worth, own: Kin::new(), got: Kin::new(), net: vec![], shut: ni_economy::held::Shut::new(w, d) };
        for c in w.countries.iter().filter(|c| c.alive()) {
            for f in c.firms.iter().filter(|f| !f.bankrupt) { s.own.insert(f.id, rule.setup.flow * f.profit_y.max(0.0) / c.econ.m.fx.max(1e-12)); }
        }
        s.follow(w);
        for c in w.countries.iter().filter(|c| c.alive()) {
            for l in &c.market.list { let id = FirmId::new(c.id, l.firm as usize); s.own.insert(id, (l.flow / c.econ.m.fx.max(1e-12) - near(&s.got, id)).max(0.0)); }
        }
        s.follow(w);
        s
    }

    fn follow(&mut self, w: &World) {
        let mut paid = self.own.clone();
        let links: Vec<(FirmId, FirmId, f64)> = w.countries.iter().filter(|c| c.alive()).flat_map(|c| c.firms.iter().filter(|f| !f.bankrupt).flat_map(|f| f.owners.iter().filter_map(move |(o, s)| match o { EntityRef::Firm(p) if *p != f.id => Some((f.id, *p, *s)), _ => None }))).collect();
        loop {
            self.got.clear();
            for (child, parent, s) in &links { *self.got.entry(*parent).or_default() += s * near(&paid, *child); }
            let new: Kin = self.own.iter().map(|(f, v)| (*f, v + near(&self.got, *f))).collect();
            let same = new.iter().all(|(f, v)| (v - near(&paid, *f)).abs() <= 1e-9 * v.abs());
            paid = new;
            if same { break; }
        }
        self.net = vec![0.0; w.countries.len()];
        for (child, parent, s) in links.iter().filter(|x| x.0.country() != x.1.country() && !self.shut.between(x.0.country(), x.1.country())) {
            let v = s * near(&paid, *child);
            self.net[child.country().i()] -= v;
            self.net[parent.country().i()] += v;
        }
    }
}

fn owners(rule: &Rules, st: &Stat, w: &mut World, ctx: &Ctx, worth: Kin) {
    let limits = &holdings::book(ctx.data).rules;
    let mut streams = Streams::new(rule, w, ctx.data, worth);
    let before = streams.net.clone();
    for _ in 0..limits.rounds {
        holdings::assign(st, w, ctx.data);
        prices(rule, w, ctx, &mut streams, true);
    }
    for _ in 0..limits.rounds {
        holdings::agree(st, w, ctx.data);
        prices(rule, w, ctx, &mut streams, false);
    }
    for turn in 1..=limits.sweeps {
        if !holdings::trim(w, ctx.data, turn as i32) { break; }
        prices(rule, w, ctx, &mut streams, false);
    }
    let gifts = ni_economy::books::gifts(w);
    let date = w.date;
    for (c, (now, was)) in w.countries.iter_mut().zip(streams.net.iter().zip(&before)).filter(|x| x.0.alive()) {
        let x = &mut c.econ.x;
        let lack = x.capital_flow + x.cur.transfers[0] - (now - was) * c.econ.m.fx / x.gdp0.max(1e-9);
        ni_economy::month::steady(x, lack);
        c.market.kept.clear();
        crate::corporate::settle(rule, c, ctx.data, date);
    }
    ni_economy::books::resend(w, gifts);
    ni_economy::held::earnings(w);
}

fn prices(rule: &Rules, w: &mut World, ctx: &Ctx, streams: &mut Streams, refit: bool) {
    crate::month::kin(rule, w);
    streams.follow(w);
    let (names, kin) = (w.market.origins.len(), std::mem::take(&mut w.market.kin));
    for c in w.countries.iter_mut().filter(|c| c.alive()) {
        let (home, fx) = (c.market.roots, c.econ.m.fx);
        let got: Kin = c.firms.iter().filter_map(|f| streams.got.get(&f.id).map(|v| (f.id, v * fx))).collect();
        if refit && c.market.size > 0.0 { fit(rule, ctx.data, c, &home, names, &kin, &got); }
        let mut list = std::mem::take(&mut c.market.list);
        for l in &mut list {
            let id = FirmId::new(c.id, l.firm as usize);
            l.abroad.resize(names, 0.0);
            l.abase.resize(names, 0.0);
            if l.capital <= 0.0 { l.capital = rule.setup.heavy * c.firms[l.firm as usize].revenue_y; }
            l.kin = near(&kin, id);
            l.flow = near(&streams.own, id) * fx + near(&got, id);
            quote(rule, c, l);
        }
        c.market.cap = list.iter().map(|l| l.last).sum();
        c.market.cap0 = c.market.cap / c.econ.m.gdp.max(1e-9);
        c.market.list = list;
    }
    w.market.kin = kin;
    for _ in 0..holdings::book(ctx.data).rules.sweeps {
        let (held, mut same) = (holdings::stakes(w), true);
        for (c, line) in w.countries.iter_mut().zip(&held) {
            let Country { firms, market, .. } = c;
            for (f, v) in firms.iter_mut().zip(line).filter(|(f, _)| !f.bankrupt && market.at(f.id.idx()).is_none()) {
                let to = (near(&streams.worth, f.id) + v) / f.shares.max(1e-12);
                same &= (to - f.share_price).abs() <= 1e-9 * to.abs();
                f.share_price = to;
            }
        }
        if same { break; }
    }
}

fn quote(rule: &Rules, c: &mut Country, l: &mut Listing) {
    let f = &c.firms[l.firm as usize];
    l.earn = f.profit_y - rule.month.wear * l.capital + l.kin;
    l.dividend = rule.setup.dividend * l.flow;
    l.last = f.share_price * f.shares;
    l.var = rule.setup.var;
    l.fair = belief::fair(rule, c, l, f);
    l.last = l.fair;
    l.fair = belief::fair(rule, c, l, f);
    let v = l.fair * c.market.mind.news.exp();
    let f = &mut c.firms[l.firm as usize];
    units(f, v);
    price(f, l, v);
}

pub fn country(rule: &Rules, c: &mut Country, names: usize, d: &GameData, date: Date, kin: &Kin) {
    let home = shares::holders(c, d.start);
    let rich = (c.econ.m.gdp / c.econ.m.fx.max(1e-12) / c.population().max(1e-9) / rule.setup.rich).clamp(0.0, 1.0);
    c.market.roots = home;
    let real = belief::real_yield(rule, c);
    let vol = belief::first_vol(rule, rich);
    let growth = rule.setup.growth[0] * c.econ.m.growth.clamp(0.0, rule.setup.growth[1]) + rule.setup.growth[2];
    {
        let l = &mut c.econ.ledger;
        let m = &mut c.market;
        let mut open = |kind, over| Some(l.open(kind, over));
        m.pot = m.pot.or_else(|| open(AccKind::Other, false));
        m.hub = m.hub.or_else(|| open(AccKind::Other, true));
        for b in &mut m.books { if b.acc.is_none() { b.acc = open(AccKind::Fund, true); } }
        if m.world.acc.is_none() { m.world.acc = open(AccKind::Fund, true); }
        m.mind = Mind { chart: rule.setup.chart, calm: vol * vol / WEEKS_PER_YEAR, growth, long: vol * vol / WEEKS_PER_YEAR, quick: vol * vol / WEEKS_PER_YEAR, mid: vol * vol / WEEKS_PER_YEAR, usual: real, real, premium: belief::premium(rule, vol), normal: belief::premium(rule, vol), real_gdp: c.econ.m.growth, seen: [c.econ.x.panic, c.politics.stability, 0.0], ..Default::default() };
        m.index = 100.0;
        m.total = 100.0;
        m.peak = 100.0;
        m.ready = true;
        m.beat = date.0;
    }
    if c.market.size > 0.0 && c.market.index == 100.0 && c.market.trace.is_empty() { fit(rule, d, c, &home, names, kin, &Kin::new()); }
    let mut list = std::mem::take(&mut c.market.list);
    list.retain(|l| c.firms.get(l.firm as usize).is_some_and(|f| !f.bankrupt));
    for l in &mut list {
        let f = &c.firms[l.firm as usize];
        l.abroad.resize(names, 0.0);
        l.abase.resize(names, 0.0);
        if l.lines() <= 1e-9 { shares::open_line(l, &home, &vec![0.0; names], 1.0 - shares::blocks(f)); }
        if l.capital <= 0.0 { l.capital = rule.setup.heavy * f.revenue_y; }
        if l.flow <= 0.0 { l.flow = rule.setup.flow * f.profit_y.max(0.0); }
        l.kin = near(kin, f.id);
        quote(rule, c, l);
    }
    c.market.cap = list.iter().map(|l| l.last).sum();
    c.market.cap0 = c.market.cap / c.econ.m.gdp.max(1e-9);
    c.market.list = list;
    crate::corporate::settle(rule, c, d, date);
}

pub fn moved(w: &mut World, ctx: &Ctx, change: &Change) {
    let rule = rules(ctx.data);
    let (names, date) = (w.market.origins.len(), w.date);
    crate::month::kin(rule, w);
    let kin = std::mem::take(&mut w.market.kin);
    let index = w.country(change.from).market.index;
    for id in [change.from, change.to] {
        let c = w.country_mut(id);
        if !c.alive() { c.market.list.clear(); continue; }
        if !c.market.ready {
            let old = std::mem::take(&mut c.market.list);
            c.market = Floor { list: old, ..Default::default() };
            country(rule, c, names, ctx.data, date, &kin);
            if index > 0.0 { c.market.index = index; c.market.total = index; c.market.peak = index; }
            continue;
        }
        let Country { firms, market, .. } = c;
        market.list.retain(|l| firms.get(l.firm as usize).is_some_and(|f| !f.bankrupt));
        for l in &mut market.list {
            let now = firms[l.firm as usize].share_price * firms[l.firm as usize].shares;
            if l.last > 0.0 && now > 0.0 { let (k, pot, got) = (now / l.last, l.pot, l.got); l.money(k); l.pot = pot; l.got = got; }
        }
    }
}
