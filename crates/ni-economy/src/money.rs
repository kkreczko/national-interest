use crate::stat::*;
use ni_core::prelude::*;

fn shrink(p: &mut Pnl, k: f64) { for v in [&mut p.revenue, &mut p.inputs, &mut p.energy, &mut p.wages, &mut p.tax, &mut p.audit, &mut p.subsidy, &mut p.interest, &mut p.carbon, &mut p.other] { *v /= k; } }

pub fn rescale(w: &mut World, id: CountryId, k: f64) {
    if !(k.is_finite() && k > 0.0) || k == 1.0 { return; }
    for p in w.network.projects.iter_mut().filter(|p| p.owner == id) { for v in [&mut p.cost, &mut p.spent, &mut p.price] { *v /= k; } }
    let Country { regions, firms, econ, .. } = w.country_mut(id);
    let Econ { ledger, bank, plants, price, loans, bad_loans, bank_equity, m, x, .. } = econ;
    let last = ledger.open(AccKind::Bank, false);
    for n in 0..last.0 {
        let a = Acc(n);
        let gap = ledger.balance(a) * (1.0 / k - 1.0);
        if gap > 0.0 { ledger.issue(a, gap, Flow::Other); } else { ledger.retire(a, -gap, Flow::Other); }
    }
    let _ = bank;
    let cut = |v: &mut [f64]| v.iter_mut().for_each(|q| *q /= k);
    cut(price);
    for v in [loans, bad_loans, bank_equity, &mut m.gdp, &mut m.cpi, &mut m.wage, &mut m.fx, &mut m.exports, &mut m.imports, &mut m.revenue, &mut m.spending, &mut m.debt] { *v /= k; }
    for v in [&mut x.pd, &mut x.landed, &mut x.pool, &mut x.import_bill, &mut x.import_duty, &mut x.import_freight, &mut x.ex_paid, &mut x.cost, &mut x.capex_plan, &mut x.gov_plan, &mut x.program_goods, &mut x.price_prev, &mut x.gdp_months, &mut x.cpi_months] { cut(v); }
    cut(&mut x.wage);
    cut(&mut x.va_month);
    cut(&mut x.final_use);
    x.va_year.iter_mut().for_each(|v| cut(v));
    x.final_year.iter_mut().for_each(|v| cut(v));
    for v in [&mut x.month_imports, &mut x.month_exports, &mut x.hh_loans, &mut x.capital_in, &mut x.printed, &mut x.plan_gdp, &mut x.new_loans, &mut x.product_tax, &mut x.cpi_now, &mut x.month_wages, &mut x.profits, &mut x.index_base, &mut x.capex_goal, &mut x.vat_due, &mut x.excise_due, &mut x.ext_value, &mut x.cb_loss] { *v /= k; }
    x.freight_fill *= k;
    for v in [&mut x.bonds.bank, &mut x.bonds.central, &mut x.bonds.foreign, &mut x.bonds.domestic] { *v /= k; }
    for v in [&mut x.shadow.revenue, &mut x.shadow.laundered, &mut x.shadow.bribes, &mut x.shadow.seized, &mut x.shadow.value_added] { *v /= k; }
    for v in x.ind_pnl.iter_mut().chain(x.ind_avg.iter_mut()) { shrink(v, k); }
    for i in x.budget.revenue.iter_mut().chain(x.budget.spending.iter_mut()) { i.month /= k; i.year /= k; }
    for v in x.month_budget.iter_mut().chain(x.gov_keys.iter_mut()) { v.1 /= k; }
    for r in regions.iter_mut() {
        let e = &mut r.econ;
        cut(&mut e.price);
        for v in [&mut e.plan, &mut e.earned, &mut e.other_income, &mut e.steady, &mut e.spent] { cut(v); }
        cut(&mut e.small_by);
        for v in [&mut e.gdp_y, &mut e.gdp_m, &mut e.small_debt, &mut e.capex] { *v /= k; }
        shrink(&mut e.small_pnl, k);
        shrink(&mut e.small_avg, k);
        for g in &mut r.groups { g.debt /= k; }
    }
    for f in firms.iter_mut() {
        for v in [&mut f.debt, &mut f.share_price, &mut f.revenue_y, &mut f.profit_y, &mut f.hidden] { *v /= k; }
        f.profit_hist.iter_mut().for_each(|v| *v /= k as f32);
        shrink(&mut f.pnl, k);
        shrink(&mut f.pnl_avg, k);
    }
    for p in plants.iter_mut() { p.profit /= k; }
}

pub fn reforms(_st: &Stat, w: &mut World) {
    for n in 0..w.countries.len() {
        let id = CountryId(n as u16);
        let cpi = w.countries[n].econ.m.cpi;
        if cpi < 1000.0 { continue; }
        let zeros = cpi.log10().floor() as i32;
        redenominate(w, id, zeros, None);
    }
}

pub fn redenominate(w: &mut World, id: CountryId, zeros: i32, cause: Option<CauseId>) {
    rescale(w, id, 10f64.powi(zeros));
    let cause = cause.unwrap_or_else(|| w.cause(Some(id), "cause.price_spiral", args! {}, false));
    let x = &mut w.country_mut(id).econ.x;
    x.expected = 0.7 * x.expected;
    w.emit(Event::new("redenomination", 45.0).country(id).cause(cause).args(args! {"country" => EntityRef::Country(id), "zeros" => zeros as f64}));
}
