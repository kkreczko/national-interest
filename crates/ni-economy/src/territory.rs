use crate::{money, net, stat::*, trade};
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
enum By { Pop, Out, Loan, Work, Dem, Make, Ind }

#[derive(Clone, Default)]
struct Size { pop: f64, out: f64, loan: f64, work: f64, dem: Vec<f64>, make: Vec<f64>, ind: Vec<f64> }
impl Size {
    fn of<'a>(st: &Stat, regions: impl Iterator<Item = &'a Region>, plants: impl Iterator<Item = (&'a Plant, f64)>, mix: &[Vec<f64>], firms: f64) -> Size {
        let mut s = Size { loan: firms, dem: vec![0.0; st.ng], make: vec![0.0; st.ng], ind: vec![0.0; st.ni], ..Default::default() };
        for r in regions {
            s.loan += r.econ.small_debt;
            if r.occupied_by.is_some() { continue; }
            s.pop += r.groups.iter().map(|g| g.size).sum::<f64>();
            s.out += r.econ.gdp_y;
            s.work += r.econ.labor;
            for (a, b) in s.dem.iter_mut().zip(&r.econ.demand) { *a += b; }
        }
        for (p, eff) in plants { s.ind[p.industry.i()] += p.capacity * eff; }
        for (g, list) in st.makers.iter().enumerate() { s.make[g] = list.iter().map(|(i, o)| s.ind[*i] * mix[*i].get(*o).copied().unwrap_or(0.0)).sum(); }
        s
    }
    fn get(&self, by: By, i: usize) -> f64 {
        let at = |v: &[f64]| v.get(i).copied().unwrap_or(0.0);
        match by { By::Pop => self.pop, By::Out => self.out, By::Loan => self.loan, By::Work => self.work, By::Dem => at(&self.dem), By::Make => at(&self.make), By::Ind => at(&self.ind) }
    }
}
fn part(a: &Size, b: &Size, by: By, i: usize) -> f64 {
    let (x, y) = (a.get(by, i).max(0.0), b.get(by, i).max(0.0));
    if x + y > 0.0 { return x / (x + y); }
    if a.out + b.out > 0.0 { a.out / (a.out + b.out) } else { 0.0 }
}

type Cells<'a> = Vec<(&'a mut [f64], By, bool)>;
macro_rules! cells { ($out:ident, $by:expr, $cash:expr; $($v:expr),* $(,)?) => { $( $out.push((($v) as &mut [f64], $by, $cash)); )* } }
fn one(v: &mut f64) -> &mut [f64] { std::slice::from_mut(v) }

fn stocks(e: &mut Econ) -> Cells<'_> {
    let Econ { supply, demand, imports, exports, loans, bad_loans, bank_equity, m, x, .. } = e;
    let mut o: Cells = vec![];
    cells!(o, By::Dem, true; &mut x.pool, &mut x.import_bill, &mut x.import_duty, &mut x.import_freight);
    cells!(o, By::Dem, false; &mut x.dem, &mut x.dem0, &mut x.import_qty, &mut x.order, demand, imports, &mut x.shadow.black_market, &mut x.own.market, &mut x.own.out);
    cells!(o, By::Out, true; &mut x.capex_plan, &mut x.gov_plan, &mut x.program_goods);
    for a in x.army.orders() { cells!(o, By::Out, true; &mut a.plan, one(&mut a.paid)); cells!(o, By::Out, false; &mut a.want, &mut a.got); }
    cells!(o, By::Make, false; &mut x.dem_ex, &mut x.ex_order, &mut x.ex_out, supply, exports);
    cells!(o, By::Make, true; &mut x.ex_paid);
    cells!(o, By::Ind, false; &mut x.output, &mut x.output0, &mut x.sales_ref);
    cells!(o, By::Out, true; one(&mut m.gdp), one(&mut m.exports), one(&mut m.imports), one(&mut m.revenue), one(&mut m.spending), one(&mut x.gdp0), one(&mut x.plan_gdp), one(&mut x.product_tax), one(&mut x.vat_due), one(&mut x.excise_due), one(&mut x.cb_loss), one(&mut x.capital_in), one(&mut x.printed), one(&mut x.month_imports), one(&mut x.month_exports), one(&mut x.capex_goal), one(&mut x.index_base), one(&mut x.profits));
    cells!(o, By::Out, true; &mut x.va_month, &mut x.final_use, &mut x.gdp_months, one(&mut x.shadow.revenue), one(&mut x.shadow.laundered), one(&mut x.shadow.bribes), one(&mut x.shadow.seized), one(&mut x.shadow.value_added), one(&mut x.shadow.banned), &mut x.own.year, &mut x.own.value);
    for v in &mut x.va_year { o.push((&mut v[..], By::Out, true)); }
    for v in &mut x.final_year { o.push((&mut v[..], By::Out, true)); }
    cells!(o, By::Out, false; one(&mut m.gdp_real), one(&mut x.real_month), one(&mut x.mining), one(&mut x.state_mining), one(&mut x.freight_abroad), one(&mut x.lng_in), one(&mut x.lng_out), &mut x.lng_need, one(&mut x.foreign_assets), one(&mut x.books.union), one(&mut x.cur.transfers[1]), &mut x.gdp_real_months, &mut x.real_years);
    cells!(o, By::Loan, true; one(loans), one(bad_loans), one(bank_equity), one(&mut x.new_loans), one(&mut x.books.owed));
    cells!(o, By::Loan, false; one(&mut x.books.owed0), one(&mut x.books.abroad));
    cells!(o, By::Pop, true; one(&mut x.hh_loans), one(&mut x.homes.lent), one(&mut x.homes.lost), one(&mut x.homes.taxed), one(&mut x.homes.covered));
    cells!(o, By::Pop, false; one(&mut x.mil0));
    cells!(o, By::Work, false; one(&mut x.labor_force), one(&mut x.employed0), one(&mut x.force0), one(&mut x.own.sellers));
    cells!(o, By::Out, false; &mut x.spoils, one(&mut x.arms.sold));
    cells!(o, By::Work, false; one(&mut x.force1));
    for b in x.budget.revenue.iter_mut().chain(x.budget.spending.iter_mut()) { o.push((one(&mut b.month), By::Out, true)); o.push((one(&mut b.year), By::Out, true)); o.push((&mut b.parts, By::Out, true)); o.push((&mut b.past, By::Out, true)); o.push((&mut b.months, By::Out, true)); for m in &mut b.split { o.push((&mut m[..], By::Out, true)); } }
    for b in &mut x.month_budget { o.push((one(&mut b.1), By::Out, true)); }
    for b in std::iter::once(&mut x.books.coupon).chain(&mut x.books.paid) { for v in b.cells() { o.push((one(v), By::Out, true)); } }
    for b in &mut x.books.past { for v in b.cells() { o.push((one(v), By::Out, true)); } }
    o
}
fn rates(e: &mut Econ) -> Cells<'_> {
    let Econ { price, m, x, .. } = e;
    let mut o: Cells = vec![];
    cells!(o, By::Dem, true; price, &mut x.landed, &mut x.price_prev);
    cells!(o, By::Make, true; &mut x.pd);
    cells!(o, By::Dem, false; &mut x.landed0, &mut x.price0, &mut x.fill, &mut x.rivals, &mut x.norm, &mut x.rise, &mut x.short);
    cells!(o, By::Make, false; &mut x.lift, &mut x.payout, &mut x.ex_fill, &mut x.load, &mut x.own.room);
    cells!(o, By::Pop, false; &mut x.own.plate, &mut x.gamma, &mut x.beta, &mut x.cpi_base, one(&mut m.gini), one(&mut x.homes.fixed), one(&mut x.homes.owners), one(&mut x.shadow.undeclared), one(&mut x.shadow.undeclared0), one(&mut x.shadow.organized0), one(&mut x.shadow.organized), one(&mut x.shadow.transit));
    cells!(o, By::Out, false; &mut x.intensity, &mut x.intensity0, one(&mut x.gasless), &mut x.invest_tilt, one(&mut x.welfare_cov), one(&mut x.other_exp), one(&mut x.logistics0), one(&mut x.haul), one(&mut x.gwh));
    cells!(o, By::Ind, false; &mut x.knowhow, &mut x.margin, &mut x.margin0, &mut x.outlook, &mut x.infeed, &mut x.cost0, &mut x.va_base, &mut x.busy, &mut x.run0, &mut x.lever);
    cells!(o, By::Ind, true; &mut x.cost);
    cells!(o, By::Ind, false; &mut x.ground, &mut x.legacy, &mut x.own.feed, &mut x.own.weight);
    cells!(o, By::Work, false; &mut x.own.unit, one(&mut x.own.loose), &mut x.own.idle, one(&mut x.own.drawn), &mut x.own.path);
    cells!(o, By::Dem, false; &mut x.own.part, &mut x.own.part0);
    cells!(o, By::Out, false; &mut x.adopt, one(&mut x.crowd), one(&mut x.arms.level), one(&mut x.arms.shift));
    cells!(o, By::Work, false; one(&mut x.u_base));
    cells!(o, By::Work, false; one(&mut x.u_natural), one(&mut x.friction), one(&mut x.participation));
    o
}
fn grow(p: &mut Pnl, k: f64) { for v in [&mut p.revenue, &mut p.inputs, &mut p.energy, &mut p.wages, &mut p.tax, &mut p.audit, &mut p.subsidy, &mut p.interest, &mut p.carbon, &mut p.other, &mut p.crime] { *v *= k; } }
fn scale(v: &mut [f64], k: f64) { v.iter_mut().for_each(|x| *x *= k); }

fn pledge(e: &mut Econ, k: f64) { if let Some(p) = &mut e.x.fiscal.procedure { for v in [&mut p.base, &mut p.path, &mut p.raised] { *v *= k; } } }

fn cut(e: &mut Econ, f: impl Fn(By, usize) -> f64) {
    pledge(e, f(By::Out, 0));
    for v in [&mut e.x.ahead.owed, &mut e.x.ahead.monthly] { *v *= f(By::Pop, 0); }
    for (v, by, _) in stocks(e) { for (i, x) in v.iter_mut().enumerate() { *x *= f(by, i); } }
    for (i, v) in e.x.ind_pnl.iter_mut().enumerate().chain(e.x.ind_avg.iter_mut().enumerate()) { grow(v, f(By::Ind, i)); }
}
fn late<T: Default>(a: &mut Vec<T>, b: &mut Vec<T>) { let n = a.len().max(b.len()); for v in [a, b] { while v.len() < n { v.insert(0, T::default()); } } }
fn tail(v: &mut Vec<f64>, n: usize) { while v.len() > n { v.remove(0); } while v.len() < n { let x = v.first().copied().unwrap_or(0.0); v.insert(0, x); } }
fn blend(to: &mut Econ, from: &mut Econ, mine: &Size, new: &Size, k: f64) {
    for key in [true, false] {
        let list = |e: &Econ| if key { e.x.budget.revenue.iter().map(|b| b.key.clone()).collect::<Vec<_>>() } else { e.x.budget.spending.iter().map(|b| b.key.clone()).collect() };
        let (a, b) = (list(to), list(from));
        let fill = |e: &mut Econ, keys: &[String]| { let v = if key { &mut e.x.budget.revenue } else { &mut e.x.budget.spending }; for k in keys { if !v.iter().any(|x| x.key == *k) { v.push(BudgetItem { key: k.clone(), ..Default::default() }); } } v.sort_by(|x, y| x.key.cmp(&y.key)); };
        fill(to, &b);
        fill(from, &a);
        let (a, b) = if key { (&mut to.x.budget.revenue, &mut from.x.budget.revenue) } else { (&mut to.x.budget.spending, &mut from.x.budget.spending) };
        let played = a.iter().chain(b.iter()).map(|i| i.past.len()).max().unwrap_or(0);
        for (a, b) in a.iter_mut().zip(b.iter_mut()) {
            let n = a.parts.len().max(b.parts.len());
            for i in [a, b] { if i.months.len() != 12 { i.months = vec![i.year / 12.0; 12]; } if i.split.len() != 12 { i.split = vec![i.parts.iter().map(|v| v / 12.0).collect(); 12]; } i.split.iter_mut().for_each(|m| m.resize(n, 0.0)); i.parts.resize(n, 0.0); while i.past.len() < played { i.past.insert(0, 0.0); } }
        }
    }
    from.x.month_budget.clear();
    to.x.month_budget.clear();
    late(&mut to.x.books.paid, &mut from.x.books.paid);
    late(&mut to.x.books.past, &mut from.x.books.past);
    from.x.month_parts.clear();
    to.x.month_parts.clear();
    for get in [|x: &mut EconX| &mut x.gdp_months, |x: &mut EconX| &mut x.gdp_real_months, |x: &mut EconX| &mut x.real_years] as [fn(&mut EconX) -> &mut Vec<f64>; 3] { let n = get(&mut to.x).len(); tail(get(&mut from.x), n); }
    let (n, z) = (to.x.va_year.len(), to.x.final_year.len());
    from.x.va_year.resize(n, [0.0; 6]);
    from.x.final_year.resize(z, [0.0; 5]);
    let w = |by: By, i: usize| part(new, mine, by, i);
    if to.m.gdp > 0.0 { let more = from.m.gdp * k / to.m.gdp; pledge(to, 1.0 + more); }
    for ((a, by, cash), (b, _, _)) in rates(to).into_iter().zip(rates(from)) { for (i, (x, y)) in a.iter_mut().zip(b.iter()).enumerate() { let y = y * if cash { k } else { 1.0 }; if y.is_finite() && (y != 0.0 || *x != 0.0) { *x += (y - *x) * if *x == 0.0 && cash { 1.0 } else { w(by, i) }; } } }
    for i in 0..to.x.mix.len() { let s = w(By::Ind, i); for (a, b) in to.x.mix[i].iter_mut().zip(&from.x.mix[i]) { *a += (b - *a) * s; } for (a, b) in to.x.mix0[i].iter_mut().zip(&from.x.mix0[i]) { *a += (b - *a) * s; } }
    for ((a, _, cash), (b, _, _)) in stocks(to).into_iter().zip(stocks(from)) { for (x, y) in a.iter_mut().zip(b.iter()) { *x += y * if cash { k } else { 1.0 }; } }
    for (a, b) in to.x.ind_pnl.iter_mut().zip(&from.x.ind_pnl).chain(to.x.ind_avg.iter_mut().zip(&from.x.ind_avg)) { let mut b = *b; grow(&mut b, k); a.add(&b); }
}

fn region_cash(r: &mut Region, k: f64) {
    if k == 1.0 { return; }
    let e = &mut r.econ;
    scale(&mut e.price, k);
    for v in [&mut e.plan, &mut e.earned, &mut e.other_income, &mut e.steady, &mut e.spent, &mut e.home.loans, &mut e.home.aided, &mut e.bonds] { scale(v, k); }
    scale(&mut e.small_by, k);
    scale(&mut e.own.cash, k);
    for v in [&mut e.gdp_y, &mut e.gdp_m, &mut e.small_debt, &mut e.capex, &mut e.home.base, &mut e.home.income0] { *v *= k; }
    grow(&mut e.small_pnl, k);
    grow(&mut e.small_avg, k);
    for g in &mut r.groups { g.debt *= k; }
}
fn firm_cash(f: &mut Firm, k: f64) {
    for v in [&mut f.debt, &mut f.revenue_y, &mut f.profit_y, &mut f.hidden] { *v *= k; }
    f.profit_hist.iter_mut().for_each(|v| *v *= k as f32);
    grow(&mut f.pnl, k);
    grow(&mut f.pnl_avg, k);
}
fn shift(from: &mut Ledger, a: Acc, to: &mut Ledger, b: Acc, v: f64, k: f64) {
    if v > 0.0 { let q = from.retire(a, v, Flow::Other); to.issue(b, q * k, Flow::Other); }
    if v < 0.0 { let q = from.issue(a, -v, Flow::Other); to.retire(b, q * k, Flow::Other); }
}
fn wage(d: &GameData, e: &Econ, i: usize) -> f64 { let s = &d.industries[i].skills; (s[0] * e.x.wage[0] + s[1] * e.x.wage[1] + s[2] * e.x.wage[2]) * e.x.pay[i] }

struct Yard { firms: Vec<Firm>, map: BTreeMap<FirmId, FirmId>, plants: Vec<Plant> }

#[allow(clippy::too_many_arguments)]
fn companies(d: &GameData, ch: &Change, now: &[Option<u16>], ea: &mut Econ, eb: &mut Econ, fa: &mut [Firm], fb: Vec<Firm>, seats: &[RegionId; 2], k: f64, same: bool) -> Yard {
    let mut y = Yard { firms: fb, map: BTreeMap::new(), plants: vec![] };
    let old = std::mem::take(&mut ea.plants);
    let mut all = vec![[0.0; 2]; fa.len()];
    for p in &old { if let Some(f) = p.owner { all[f.idx()][usize::from(now[p.region as usize].is_some())] += p.capacity; } }
    let public = |i: IndustryId| d.industries[i.i()].sector == "public";
    let mut target: Vec<Option<FirmId>> = vec![None; fa.len()];
    let iso = [&d.countries[ch.from.i()].iso3, &d.countries[ch.to.i()].iso3];
    for n in 0..fa.len() {
        let [left, gone] = all[n];
        let f = &mut fa[n];
        if f.bankrupt && gone <= 0.0 { continue; }
        let headed = ch.has(f.hq);
        let whole = left <= 0.0 && (gone > 0.0 || headed) || ch.ended;
        if !whole && gone <= 0.0 { if headed { f.hq = seats[0]; } continue; }
        let share = if whole { 1.0 } else { gone / (left + gone).max(1e-12) };
        let state = f.ownership == Ownership::State;
        let own = |o: &mut Vec<(EntityRef, f64)>| for x in o.iter_mut() { if x.0 == EntityRef::Country(ch.from) { x.0 = EntityRef::Country(ch.to); } };
        let twin = if state && public(f.industry) { y.firms.iter().position(|x| x.industry == f.industry && x.ownership == Ownership::State && !x.bankrupt) } else { None };
        let slot = twin.unwrap_or_else(|| {
            let id = FirmId::new(ch.to, y.firms.len());
            let mut g = f.clone();
            g.id = id;
            g.acc = eb.ledger.open(AccKind::Firm, false);
            g.workers = 0.0;
            for v in [&mut g.debt, &mut g.revenue_y, &mut g.profit_y, &mut g.hidden] { *v = 0.0; }
            g.pnl = Pnl::default();
            g.pnl_avg = Pnl::default();
            if state { own(&mut g.owners); }
            let moves = whole || !state && share >= 0.5 && headed;
            if !moves {
                g.ceo = None;
                if !state { g.ownership = Ownership::Foreign; g.owners = vec![(EntityRef::Firm(f.id), 1.0)]; }
                if !state { g.name = format!("{} ({})", f.name, iso[1]); }
                g.shares *= share;
            }
            if !ch.has(g.hq) || moves && !headed { g.hq = seats[1]; }
            y.firms.push(g);
            y.firms.len() - 1
        });
        let id = y.firms[slot].id;
        target[n] = Some(id);
        let held = ea.ledger.balance(f.acc) * share;
        shift(&mut ea.ledger, f.acc, &mut eb.ledger, y.firms[slot].acc, held, k);
        let mut piece = f.clone();
        firm_cash(&mut piece, share * k);
        let g = &mut y.firms[slot];
        for (a, b) in [(&mut g.debt, piece.debt), (&mut g.revenue_y, piece.revenue_y), (&mut g.profit_y, piece.profit_y), (&mut g.hidden, piece.hidden)] { *a += b; }
        g.pnl.add(&piece.pnl);
        g.pnl_avg.add(&piece.pnl_avg);
        if twin.is_none() { g.profit_hist = piece.profit_hist; g.share_price *= k; }
        firm_cash(f, 1.0 - share);
        if whole { f.bankrupt = true; f.debt = 0.0; f.workers = 0.0; f.ceo = None; y.map.insert(f.id, id); }
        else if !state && share >= 0.5 && headed { y.map.insert(f.id, id); f.ownership = Ownership::Foreign; f.owners = vec![(EntityRef::Firm(id), 1.0)]; f.name = format!("{} ({})", f.name, iso[0]); f.shares *= 1.0 - share; f.hq = seats[0]; f.ceo = None; }
        else { f.shares *= if state { 1.0 } else { 1.0 - share }; if headed { f.hq = seats[0]; } }
    }
    for mut p in old {
        let i = p.industry.i();
        match now[p.region as usize] {
            None => { p.region = ch.kept[p.region as usize].unwrap_or(0) as u16; ea.plants.push(p); }
            Some(r) => {
                p.region = r;
                if let Some(f) = p.owner { p.owner = target[f.idx()]; }
                if !same && ea.x.crew[i] > 0.0 && eb.x.crew[i] > 0.0 { p.tfp *= eb.x.crew[i] / ea.x.crew[i]; }
                p.profit *= k;
                y.plants.push(p);
            }
        }
    }
    for (list, plants) in [(&mut *fa, &ea.plants), (&mut y.firms[..], &y.plants)] {
        let mut men = vec![0.0; list.len()];
        for p in plants { if let Some(f) = p.owner { men[f.idx()] += p.workers; } }
        for (f, m) in list.iter_mut().zip(men) { if m > 0.0 || f.bankrupt { f.workers = if plants.is_empty() { 0.0 } else { m }; } }
    }
    y
}

fn widen(w: &mut World, st: &Stat) {
    let n = w.countries.len();
    let t = &mut w.trade;
    t.shares.resize(n, vec![vec![]; st.ng]);
    t.pref.resize(n, vec![vec![]; st.ng]);
    t.plan.resize(n, vec![vec![]; st.ng]);
    t.flow.resize(n, vec![0.0; n]);
    t.flow.iter_mut().for_each(|r| r.resize(n, 0.0));
}
fn put(v: &mut Vec<(CountryId, f32)>, c: CountryId, x: f64) { if x > 0.0 { match v.iter_mut().find(|e| e.0 == c) { Some(e) => e.1 += x as f32, None => v.push((c, x as f32)) } } }
fn drop_from(v: &mut Vec<(CountryId, f32)>, c: CountryId) -> f64 { match v.iter().position(|e| e.0 == c) { Some(i) => v.remove(i).1 as f64, None => 0.0 } }
fn unit(v: &mut [(CountryId, f32)]) { let s: f32 = v.iter().map(|x| x.1).sum(); if s > 0.0 { v.iter_mut().for_each(|x| x.1 /= s); } }

fn odds(x: f64) -> f64 { let x = x.clamp(1e-6, 0.999); x / (1.0 - x) }
fn open_to(x: &mut EconX, g: usize, need: f64, extra: f64, price: f64) {
    let total = x.dem[g] + x.dem_ex[g];
    let to = if total > 0.0 { (need / total).clamp(0.0, 1.0) } else { 0.0 };
    let was = x.mu[g];
    x.mu0[g] = if to <= 0.0 { x.mu0[g].min(was) } else if was <= 0.0 || x.mu0[g] <= 0.0 { to } else { let o = odds(x.mu0[g]) * odds(to) / odds(was); (o / (1.0 + o)).clamp(0.0, 1.0) };
    x.mu[g] = to;
    x.order[g] = need;
    if extra > 0.0 && price > 0.0 {
        let k = (extra / need.max(1e-12)).min(1.0);
        let old = x.landed[g];
        x.landed[g] = if old > 0.0 { old + (price - old) * k } else { price };
        x.landed0[g] = if old > 0.0 && x.landed0[g] > 0.0 { x.landed0[g] * x.landed[g] / old } else { x.landed[g] / x.pd[g].max(1e-9) };
    }
}

fn join(to: &mut Vec<Credit>, c: Credit) {
    if c.owed <= 0.0 { return; }
    let Some(x) = to.iter_mut().find(|x| x.kind == c.kind && x.tag == c.tag && x.senior == c.senior) else { to.push(c); return };
    let all = x.owed + c.owed;
    let k = c.owed / all;
    for l in &mut x.lenders { l.1 *= 1.0 - k; }
    for (who, part) in c.lenders { match x.lenders.iter_mut().find(|l| l.0 == who) { Some(l) => l.1 += part * k, None => x.lenders.push((who, part * k)) } }
    x.rate += (c.rate - x.rate) * k;
    x.total += c.total;
    x.drawn += c.drawn;
    x.owed = all;
    x.missed = x.missed.max(c.missed);
}
fn lender(k: &mut Credit, me: CountryId, gone: Option<(CountryId, CountryId)>) {
    if let Some((a, b)) = gone && let Some(n) = k.lenders.iter().position(|l| l.0 == a) {
        let part = k.lenders.remove(n).1;
        match k.lenders.iter_mut().find(|l| l.0 == b) { Some(l) => l.1 += part, None => k.lenders.push((b, part)) }
    }
    let Some(n) = k.lenders.iter().position(|l| l.0 == me) else { return };
    let part = k.lenders.remove(n).1.clamp(0.0, 1.0);
    for v in [&mut k.total, &mut k.drawn, &mut k.owed] { *v *= 1.0 - part; }
    if part < 1.0 { for l in &mut k.lenders { l.1 /= 1.0 - part; } }
}
fn duties(w: &mut World, ch: &Change, owed: f64, firms: &BTreeMap<FirmId, FirmId>, wires: [Vec<f64>; 4]) {
    let (a, b) = (ch.from, ch.to);
    let mut list = std::mem::take(&mut w.country_mut(a).econ.x.credits);
    let x = &mut w.country_mut(b).econ.x;
    if ch.founded {
        x.credits.clear();
        x.arms = Armoury { level: x.arms.level, shift: x.arms.shift, licences: std::mem::take(&mut x.arms.licences), ..Default::default() };
    }
    for c in &mut list {
        let mut part = c.clone();
        for (v, u) in [(&mut c.total, &mut part.total), (&mut c.drawn, &mut part.drawn), (&mut c.owed, &mut part.owed)] { *u = *v * owed; *v -= *u; }
        join(&mut x.credits, part);
    }
    list.retain(|c| c.owed > 1e-9);
    w.country_mut(a).econ.x.credits = list;
    let [grid_a, grid0_a, grid_b, grid0_b] = wires;
    for (old, own, pick) in [(grid_a, grid_b, 0), (grid0_a, grid0_b, 1)] {
        let at = |x: &mut EconX, v: Vec<f64>| if pick == 0 { x.grid = v } else { x.grid0 = v };
        if old.len() != ch.kept.len() { for c in [a, b] { at(&mut w.country_mut(c).econ.x, vec![]); } continue; }
        let calm = if pick == 0 { 1.0 } else { 0.0 };
        let mut left = vec![calm; w.country(a).regions.len()];
        for (r, k) in ch.kept.iter().enumerate() { if let Some(n) = k && let Some(v) = left.get_mut(*n) { *v = old[r]; } }
        let mut mine: Vec<f64> = if ch.founded { vec![] } else { own };
        mine.resize(w.country(b).regions.len(), calm);
        for m in &ch.moved { if let Some(v) = mine.get_mut(m.now) { *v = old[m.was]; } }
        at(&mut w.country_mut(a).econ.x, left);
        at(&mut w.country_mut(b).econ.x, mine);
    }
    if ch.ended {
        let old = std::mem::take(&mut w.country_mut(a).econ.x.arms);
        let to = &mut w.country_mut(b).econ.x.arms;
        for mut o in old.orders { to.next += 1; o.id = to.next; to.orders.push(o); }
        for (k, n) in old.depot { *to.depot.entry(k).or_default() += n; }
        for l in old.licences { if !to.licences.contains(&l) { to.licences.push(l); } }
    }
    let gone = ch.ended.then_some((a, b));
    for c in &mut w.countries {
        let me = c.id;
        for o in &mut c.econ.x.arms.orders {
            if let Some(f) = o.firm.and_then(|f| firms.get(&f)) { o.firm = Some(*f); o.seller = (f.country() != me).then_some(f.country()); }
            if ch.ended && o.seller == Some(a) { o.seller = Some(b); }
            if o.seller == Some(me) { o.seller = None; }
        }
        for k in &mut c.econ.x.credits { lender(k, me, gone); }
        c.econ.x.credits.retain(|k| k.owed > 1e-9);
        if ch.ended { c.econ.x.cur.swaps.retain(|s| s.from != a); }
    }
}
fn footing(w: &mut World, c: CountryId, people: f64, level: f64) {
    let c = w.country_mut(c);
    let now = c.population().max(1e-9);
    let pc = c.econ.m.gdp_real / now;
    let k = &mut c.econ.x.chase;
    if !k.known || pc <= 0.0 || level <= 0.0 { return; }
    let part = (people / now).clamp(0.0, 1.0);
    k.level += (level - k.level) * part;
    k.real0 = k.level0 * pc / k.level.max(1e-9);
}

struct Before { x: EconX, b: Option<EconX>, fx: [f64; 2] }

fn commerce(st: &Stat, w: &mut World, ch: &Change, old: &Before, moved: &Size, rest: &Size) {
    widen(w, st);
    let (a, b) = (ch.from, ch.to);
    let mut swap = [0.0; 2];
    for g in 0..st.ng {
        let e = if ch.ended { 1.0 } else { part(moved, rest, By::Make, g) };
        let ds = if ch.ended { 1.0 } else { part(moved, rest, By::Dem, g) };
        for c in 0..w.countries.len() {
            if c == a.i() || c == b.i() { continue; }
            let (s, p) = (&mut w.trade.shares[c][g], &mut w.trade.pref[c][g]);
            let Some(n) = s.iter().position(|x| x.0 == a) else { continue };
            let (vs, vp) = (s[n].1, p[n].1);
            if ch.ended { s.remove(n); p.remove(n); } else { if f64::from(vs) * e < 1e-4 { continue; } s[n].1 *= (1.0 - e) as f32; p[n].1 *= (1.0 - e) as f32; }
            match s.iter().position(|x| x.0 == b) { Some(n) => { s[n].1 += vs * e as f32; p[n].1 += vp * e as f32; } None => { s.push((b, vs * e as f32)); p.push((b, vp * e as f32)); } }
        }
        let volume = |x: &EconX| x.mu[g] * (x.dem[g] + x.dem_ex[g]);
        let (all, deep) = (volume(&old.x), old.x.dem[g]);
        let flow = if st.trad[g] <= 0.0 || ch.ended { 0.0 } else { (e - ds) * (deep - all).max(0.0) };
        let (out, back) = (flow.max(0.0), (-flow).max(0.0));
        let base = std::mem::take(&mut w.trade.shares[a.i()][g]);
        let mut theirs = if ch.founded { vec![] } else { std::mem::take(&mut w.trade.shares[b.i()][g]) };
        let own = old.b.as_ref().map_or(0.0, volume);
        theirs.iter_mut().for_each(|x| x.1 = (x.1 as f64 * own) as f32);
        for (c, v) in &base { put(&mut theirs, *c, *v as f64 * all * ds); }
        let inner = drop_from(&mut theirs, b);
        let left = if ch.ended { drop_from(&mut theirs, a) } else { let q = theirs.iter().find(|x| x.0 == a).map_or(0.0, |x| x.1 as f64) * e; if let Some(x) = theirs.iter_mut().find(|x| x.0 == a) { x.1 -= q as f32; } q };
        put(&mut theirs, a, back);
        theirs.retain(|x| x.1 > 0.0);
        let sum: f64 = theirs.iter().map(|x| x.1 as f64).sum();
        let mut mine: Vec<(CountryId, f32)> = if ch.ended { vec![] } else { base.iter().map(|(c, v)| (*c, (*v as f64 * all * (1.0 - ds)) as f32)).collect() };
        put(&mut mine, b, out);
        mine.retain(|x| x.1 > 0.0);
        let own: f64 = mine.iter().map(|x| x.1 as f64).sum();
        swap[0] += out * old.x.pd[g] / old.fx[0];
        swap[1] += back * old.x.pd[g] / old.fx[0];
        let (pa, pb) = (old.x.pd[g], old.x.pd[g] * old.fx[1] / old.fx[0]);
        if !ch.ended {
            let x = &mut w.country_mut(a).econ.x;
            x.dem_ex[g] += back;
            x.ex_order[g] += back;
            open_to(x, g, own, out, pa);
        }
        let x = &mut w.country_mut(b).econ.x;
        x.dem_ex[g] = (x.dem_ex[g] + out - inner - left).max(0.0);
        x.ex_order[g] = (x.ex_order[g] + out - inner - left).max(0.0);
        open_to(x, g, sum, back, pb);
        for (c, mut v) in [(a, mine), (b, theirs)] { unit(&mut v); w.trade.pref[c.i()][g] = v.clone(); w.trade.shares[c.i()][g] = v; }
    }
    let n = w.countries.len();
    let k = if ch.ended { 1.0 } else { ch.output as f32 };
    let f = &mut w.trade.flow;
    for c in 0..n { if c == a.i() || c == b.i() { continue; } let v = f[c][a.i()] * k; f[c][a.i()] -= v; f[c][b.i()] += v; let v = f[a.i()][c] * k; f[a.i()][c] -= v; f[b.i()][c] += v; }
    f[a.i()][b.i()] += (swap[0] * WEEKS_PER_YEAR) as f32;
    f[b.i()][a.i()] += (swap[1] * WEEKS_PER_YEAR) as f32;
    if ch.ended { f[a.i()][b.i()] = 0.0; f[b.i()][a.i()] = 0.0; }
    if ch.ended {
        for k in &mut w.trade.contracts { for c in [&mut k.from, &mut k.to] { if *c == a { *c = b; } } }
        w.trade.contracts.retain(|k| k.from != k.to);
    }
}
fn anchor(st: &Stat, d: &GameData, w: &mut World, bans: &trade::Bans, c: usize) {
    let t = w.countries[c].policy(d.policy("tariff_general"));
    for g in 0..st.ng {
        let raw: Vec<(CountryId, f64)> = w.trade.shares[c][g].iter().map(|(e, s)| (*e, *s as f64 / trade::score(st, d, w, bans, t, c, e.i(), g, 1.0).max(1e-9))).collect();
        let sum: f64 = raw.iter().map(|r| r.1).sum();
        if sum > 0.0 { w.countries[c].econ.x.import_ref[g] = sum.powf(1.0 / st.sigma[g]); }
        w.trade.pref[c][g] = raw.into_iter().map(|(e, v)| (e, v as f32)).collect();
    }
}

fn coinage(w: &mut World, ctx: &Ctx, ch: &Change) {
    let (code, fx) = { let c = w.country(ch.from); (c.currency.code.clone(), c.econ.m.fx) };
    let anchor = money::leader(w, &code).filter(|x| *x != ch.to).map_or(fx, |x| w.country(x).econ.m.fx);
    let known = ctx.data.dormant(&w.country(ch.to).iso3).and_then(|x| x.currency.clone());
    let joined = known.as_ref().filter(|_| ch.coin != Coin::Keep).and_then(|k| money::leader(w, &k.code)).filter(|x| *x != ch.to).map(|x| { let c = w.country(x); (c.currency.clone(), c.econ.m.fx, c.econ.x.expected) });
    let date = w.date;
    let c = w.country_mut(ch.to);
    let cur = &mut c.econ.x.cur;
    cur.since = Some(date);
    cur.cause = Some(ch.cause);
    cur.moving = None;
    cur.governor = None;
    cur.swaps.clear();
    cur.history.clear();
    cur.forced = None;
    cur.forced_left = 0;
    cur.blocked = [false; 5];
    cur.frozen = 0.0;
    cur.guide_until = None;
    if ch.coin == Coin::Keep { cur.regime = FxRegime::Adopted; cur.anchor = code; cur.parity = fx / anchor.max(1e-12); cur.fx_debt = cur.fx_debt.min(0.05); c.econ.x.books.part = 0.0; return; }
    if let Some((coin, rate, calm)) = joined {
        cur.regime = FxRegime::Adopted;
        cur.anchor = coin.code.clone();
        cur.parity = fx / rate.max(1e-12);
        cur.fx_debt = 0.05;
        cur.gap = 0.0;
        cur.jolt = 0.0;
        cur.credibility = cur.credibility.max(0.6);
        c.econ.x.books.part = 0.0;
        c.econ.x.expected = calm + 0.3 * (c.econ.x.expected - calm);
        c.currency = CurrencyDef { per_usd: coin.per_usd * rate / fx.max(1e-12), ..coin };
        return;
    }
    cur.regime = FxRegime::Float;
    cur.anchor = String::new();
    cur.credibility *= 0.55;
    cur.jolt += 0.12 + 0.12 * (1.0 - ch.support).clamp(0.0, 1.0);
    cur.fx_debt = cur.fx_debt.max(0.5);
    cur.dollar = (cur.dollar - 0.05).max(-0.12);
    let short: String = c.iso3.chars().take(2).chain("N".chars()).collect();
    c.currency = CurrencyDef { per_usd: c.currency.per_usd, ..known.unwrap_or(CurrencyDef { code: short, name_pl: ctx.data.text("pl", "currency.new").into(), name_en: ctx.data.text("en", "currency.new").into(), per_usd: 1.0 }) };
}

pub fn change(st: &Stat, w: &mut World, ctx: &Ctx, ch: &Change) {
    let d = ctx.data;
    let (a, b) = (ch.from, ch.to);
    if ch.ended { crate::held::part_ways(w, a, b); }
    let count = ch.kept.len();
    let mut now: Vec<Option<u16>> = vec![None; count];
    for m in &ch.moved { now[m.was] = Some(m.now as u16); }
    let mut ea = w.country(a).econ.clone();
    let mut fa = std::mem::take(&mut w.country_mut(a).firms);
    let fb = std::mem::take(&mut w.country_mut(b).firms);
    let eff: Vec<f64> = (0..count).map(|r| match (now[r], ch.kept[r]) { (Some(n), _) => w.country(b).regions[n as usize].econ.eff, (None, Some(n)) => w.country(a).regions[n].econ.eff, _ => 0.0 }).collect();
    let debts = |gone: bool| -> f64 { let mut cap = vec![[0.0; 2]; fa.len()]; for p in &ea.plants { if let Some(f) = p.owner { cap[f.idx()][usize::from(now[p.region as usize].is_some())] += p.capacity; } } fa.iter().zip(&cap).map(|(f, c)| { let s = c[1] / (c[0] + c[1]).max(1e-12); f.debt * if gone { s } else { 1.0 - s } }).sum() };
    let moved = Size::of(st, ch.moved.iter().map(|m| &w.country(b).regions[m.now]), ea.plants.iter().filter(|p| now[p.region as usize].is_some()).map(|p| (p, eff[p.region as usize])), &ea.x.mix, debts(true));
    let rest = Size::of(st, w.country(a).regions.iter(), ea.plants.iter().filter(|p| now[p.region as usize].is_none()).map(|p| (p, eff[p.region as usize])), &ea.x.mix, debts(false));
    let mine = if ch.founded { Size::default() } else { let c = w.country(b); let list: Vec<&Region> = c.regions.iter().filter(|r| !ch.has(r.id)).collect(); Size::of(st, list.iter().copied(), c.econ.plants.iter().map(|p| (p, c.regions[p.region as usize].econ.eff)), &c.econ.x.mix, fb.iter().map(|f| f.debt).sum()) };
    let share = |by: By, i: usize| if ch.ended { 1.0 } else { part(&moved, &rest, by, i) };
    let mut eb = w.country(b).econ.clone();
    let before = Before { x: ea.x.clone(), b: (!ch.founded).then(|| eb.x.clone()), fx: [ea.m.fx, if ch.founded { ea.m.fx } else { eb.m.fx }] };
    let k = if ch.founded { 1.0 } else { let k = eb.m.fx / ea.m.fx; if k.is_finite() && k > 0.0 { k } else { 1.0 } };
    if ch.founded {
        eb = ea.clone();
        let mut l = Ledger::new();
        (eb.gov, eb.central_bank, eb.bank, eb.fx_dealer) = (l.open(AccKind::Gov, true), l.open(AccKind::CentralBank, true), l.open(AccKind::Bank, true), l.open(AccKind::FxDealer, true));
        let (other, crime) = ([l.open(AccKind::Other, false), l.open(AccKind::Other, false)], l.open(AccKind::Gang, false));
        eb.ledger = l;
        eb.plants.clear();
        eb.reserves.iter_mut().for_each(|x| *x = 0.0);
        let x = &mut eb.x;
        (x.merchant, x.capex, x.crime) = (Some(other[0]), Some(other[1]), Some(crime));
        x.reserve_plan.clear();
        x.known.clear();
        x.embargo = None;
        x.locked = None;
        x.quiet.clear();
        x.state_mining = 0.0;
        x.fiscal = Fiscal::default();
        x.union = 0.0;
        x.cb_loss = 0.0;
        x.default_months = 0;
    }
    let out = if ch.ended { 1.0 } else { part(&moved, &rest, By::Out, 0) };
    let level = ea.x.chase.level;
    let wires = [ea.x.grid.clone(), ea.x.grid0.clone(), eb.x.grid.clone(), eb.x.grid0.clone()];
    let real = if ch.founded { 1.0 } else { let r = k * ea.m.cpi / eb.m.cpi.max(1e-12); if r.is_finite() && r > 0.0 { r } else { k } };
    let owed = if ch.ended { 1.0 } else { (out * ch.debt).clamp(0.0, 0.95) };
    let wealth = if ch.ended { 1.0 } else if ch.founded { owed } else { 0.0 };
    let (debt, bonds, reserves, fund) = (ea.m.debt * owed, ea.x.bonds, ea.m.reserves * wealth, [ea.x.fund * wealth, ea.x.fund_assets * wealth]);
    for m in &ch.moved {
        let r = &mut w.country_mut(b).regions[m.now];
        for g in &mut r.groups { let to = eb.ledger.open(AccKind::Group, false); let v = ea.ledger.balance(g.acc); shift(&mut ea.ledger, g.acc, &mut eb.ledger, to, v, k); g.acc = to; }
        if let Some(s) = r.econ.small_acc { let to = eb.ledger.open(AccKind::SmallFirms, false); let v = ea.ledger.balance(s); shift(&mut ea.ledger, s, &mut eb.ledger, to, v, k); r.econ.small_acc = Some(to); }
        region_cash(r, k);
    }
    if !ch.founded {
        let level = |e: &Econ| { let (mut a, mut b) = (0.0, 0.0); for p in ea.plants.iter().filter(|p| now[p.region as usize].is_some()) { let i = p.industry.i(); if e.x.crew[i] > 0.0 { a += p.workers * wage(d, e, i); b += p.workers; } } if b > 0.0 { a / b } else { 0.0 } };
        let (was, to) = (level(&ea) * k, level(&eb));
        if was > 0.0 && to > 0.0 { for m in &ch.moved { let e = &mut w.country_mut(b).regions[m.now].econ; e.wage_rel = (e.wage_rel * was / to).clamp(0.05, 20.0); } }
    }
    let seat = |w: &World, c: CountryId, skip: RegionId| { let x = w.country(c); if x.regions.iter().any(|r| r.id == x.capital) { x.capital } else { x.regions.first().map_or(skip, |r| r.id) } };
    let seats = [seat(w, a, ch.old_capital), if ch.founded { seat(w, b, ch.old_capital) } else { ch.moved.first().map_or(w.country(b).capital, |m| m.region) }];
    let yard = companies(d, ch, &now, &mut ea, &mut eb, &mut fa, fb, &seats, k, ch.founded);
    let mut piece = ea.clone();
    piece.x = before.x.clone();
    let mut lot = 0.0;
    cut(&mut piece, share);
    for v in [&mut piece.m.gdp_real].into_iter().chain(piece.x.gdp_real_months.iter_mut()).chain(piece.x.real_years.iter_mut()) { *v *= real; }
    cut(&mut ea, |by, i| 1.0 - share(by, i));
    for v in &piece.x.pool { lot += v.max(0.0); }
    let tallies = [ea.ledger.take_treasury(), eb.ledger.take_treasury()];
    let pay = |ea: &mut Econ, eb: &mut Econ, from: Acc, to: Acc, v: f64| { let (x, y) = (&mut ea.ledger, &mut eb.ledger); shift(x, from, y, to, v, k); };
    let held = |e: &Econ, x: Acc| e.ledger.balance(x);
    if let (Some(x), Some(y)) = (ea.x.merchant, eb.x.merchant) { let v = if ch.ended { held(&ea, x) } else { lot.min(held(&ea, x)) }; pay(&mut ea, &mut eb, x, y, v); }
    if let (Some(x), Some(y)) = (ea.x.capex, eb.x.capex) { let v = held(&ea, x) * out; pay(&mut ea, &mut eb, x, y, v); }
    if let (Some(x), Some(y)) = (ea.x.crime, eb.x.crime) { let v = held(&ea, x) * share(By::Pop, 0); pay(&mut ea, &mut eb, x, y, v); }
    let cash = if ch.founded { out } else if ch.ended { 1.0 } else { 0.0 };
    for (x, y, s) in [(ea.gov, eb.gov, cash), (ea.central_bank, eb.central_bank, cash), (ea.bank, eb.bank, share(By::Loan, 0)), (ea.fx_dealer, eb.fx_dealer, if ch.ended { 1.0 } else { 0.0 })] { let v = held(&ea, x) * s; pay(&mut ea, &mut eb, x, y, v); }
    if ch.founded { let keep = (eb.ledger.clone(), eb.gov, eb.central_bank, eb.bank, eb.fx_dealer, eb.x.merchant, eb.x.capex, eb.x.crime, eb.reserves.clone(), eb.x.fiscal.clone()); let own = eb.x.clone(); eb = piece; (eb.ledger, eb.gov, eb.central_bank, eb.bank, eb.fx_dealer) = (keep.0, keep.1, keep.2, keep.3, keep.4); eb.reserves = keep.8; let x = &mut eb.x; (x.merchant, x.capex, x.crime) = (keep.5, keep.6, keep.7); x.fiscal = keep.9; x.reserve_plan = own.reserve_plan; x.known.clear(); x.embargo = None; x.locked = None; x.quiet.clear(); x.state_mining = 0.0; x.union = 0.0; x.default_months = 0; eb.m.debt = 0.0; eb.x.bonds = Bonds::default(); eb.m.reserves = 0.0; eb.x.cur.assets = [0.0; 5]; eb.x.cur.frozen = 0.0; eb.x.fund = 0.0; eb.x.fund_assets = 0.0; eb.plants = yard.plants; } else { blend(&mut eb, &mut piece, &mine, &moved, k); eb.plants.extend(yard.plants); }
    if ch.ended { for (x, y) in eb.reserves.iter_mut().zip(ea.reserves.iter_mut()) { *x += *y; *y = 0.0; } eb.x.cur.gold += ea.x.cur.gold; }
    ea.m.debt -= debt;
    eb.m.debt += debt * k;
    for (e, t) in [(&mut ea, &tallies[0]), (&mut eb, &tallies[1])] {
        e.ledger.take_treasury();
        e.ledger.put_treasury(t);
        e.x.owing.known = false;
        e.x.books.seen = 0.0;
        e.x.books.known = false;
    }
    for (from, to, v) in [(&mut ea.x.bonds.bank, &mut eb.x.bonds.bank, bonds.bank), (&mut ea.x.bonds.central, &mut eb.x.bonds.central, bonds.central), (&mut ea.x.bonds.foreign, &mut eb.x.bonds.foreign, bonds.foreign), (&mut ea.x.bonds.domestic, &mut eb.x.bonds.domestic, bonds.domestic)] { *from -= v * owed; *to += v * owed * k; }
    ea.x.fund -= fund[0];
    ea.x.fund_assets -= fund[1];
    eb.x.fund += fund[0];
    eb.x.fund_assets += fund[1];
    if ch.ended { ea.x.merchant = None; ea.x.capex = None; ea.x.crime = None; ea.plants.clear(); }
    let source = w.country_mut(a);
    source.econ = ea;
    source.firms = fa;
    let target = w.country_mut(b);
    target.econ = eb;
    target.firms = yard.firms;
    duties(w, ch, owed, &yard.map, wires);
    if !ch.founded { footing(w, b, ch.moved.iter().map(|m| w.country(b).regions[m.now].pop.total()).sum(), level); }
    if reserves > 0.0 { money::change_reserves(w.country_mut(a), -reserves); money::change_reserves(w.country_mut(b), reserves); }
    if ch.founded { coinage(w, ctx, ch); crate::books::renamed(st, w.country_mut(b)); }
    if ch.price > 0.0 && !ch.ended && !ch.founded {
        let e = &mut w.country_mut(b).econ;
        let usd = e.ledger.pay(e.gov, e.fx_dealer, ch.price * e.m.fx, Flow::AssetSale) / e.m.fx;
        let e = &mut w.country_mut(a).econ;
        e.ledger.pay(e.fx_dealer, e.gov, usd * e.m.fx, Flow::AssetSale);
    }
    if ch.ended {
        for n in 0..w.gangs.len() {
            if w.gangs[n].home != a { continue; }
            let to = w.country_mut(b).econ.ledger.open(AccKind::Gang, false);
            let v = w.country(a).econ.ledger.balance(w.gangs[n].acc);
            let mut l = std::mem::take(&mut w.country_mut(a).econ.ledger);
            shift(&mut l, w.gangs[n].acc, &mut w.country_mut(b).econ.ledger, to, v, k);
            w.country_mut(a).econ.ledger = l;
            w.gangs[n].acc = to;
            w.gangs[n].home = b;
        }
        let (code, new) = (w.country(a).currency.code.clone(), w.country(b).currency.code.clone());
        let fx = w.country(b).econ.m.fx;
        if code != new && money::leader(w, &code).is_none() { for c in &mut w.countries { let x = &mut c.econ.x.cur; if x.anchor == code && c.id != a { x.anchor = new.clone(); x.parity = c.econ.m.fx / fx; if x.regime == FxRegime::Adopted || x.regime == FxRegime::Union { c.currency.code = new.clone(); } } } }
    }
    for p in &mut w.network.projects { if !p.done && !p.cancelled && p.owner == a && (ch.ended || ch.has(p.region)) { p.owner = b; for v in [&mut p.cost, &mut p.spent, &mut p.price] { *v *= k; } } }
    w.rename_firms(&yard.map);
    commerce(st, w, ch, &before, &moved, &rest);
    let risk = crate::lanes::Risk::new(w);
    net::reroute(st, w, net::Scope::All, &risk);
    let bans = trade::Bans::new(d, w);
    for c in [a, b] { if w.country(c).alive() { anchor(st, d, w, &bans, c.i()); } }
    trade::order(st, d, w, &bans, false);
}
