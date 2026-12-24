use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let show: Vec<&str> = args[3].split(',').collect();
    let data = Arc::new(GameData::load_start(&GameData::locate(), args.get(4).map_or(ni_core::genesis::START_YEAR, |y| y.parse().expect("start year"))).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    if std::env::var("NI_HEALTHY").is_ok() { e.world.plagues.ready = false; }
    e.paranoid = true;
    let ids: Vec<CountryId> = show.iter().map(|k| data.find_country(k).expect("country")).collect();
    let first: Vec<(f64, f64, f64)> = ids.iter().map(|c| { let c = e.world.country(*c); (c.econ.m.gdp, c.econ.m.gdp_real, c.econ.m.cpi) }).collect();
    if years == 0 {
        let mut rows: Vec<(f64, String)> = e.world.countries.iter().map(|c| {
            let (m, x) = (&c.econ.m, &c.econ.x);
            let def = &data.countries[c.id.i()];
            let y = m.gdp.max(1e-9);
            let find = |v: &[BudgetItem], k: &str| v.iter().find(|i| i.key == k).map_or(0.0, |i| i.year) / y * 100.0;
            let (rev, exp, want_rev, want_exp) = (m.revenue / y * 100.0, m.spending / y * 100.0, def.ind("gov_rev_gdp") * 100.0, def.ind("gov_exp_gdp") * 100.0);
            let miss = (rev - want_rev).abs().max((exp - want_exp).abs());
            (miss, format!("{} revenue {:.1} (data {:.1}) spending {:.1} (data {:.1}) balance {:.1} (data {:.1}) | fees {:.1} other transfers {:.1} dividends {:.1} interest {:.1} collection {:.2} cover {:.2} | debt {:.0} rate {:.1} infl {:.1} | GDP {:.1} (data {:.1}) bn USD, unemployment {:.1} (data {:.1})", c.iso3, rev, want_rev, exp, want_exp, rev - exp, want_rev - want_exp, find(&x.budget.revenue, "fees"), find(&x.budget.spending, "other_transfers"), find(&x.budget.revenue, "dividends"), find(&x.budget.spending, "bond_interest") + find(&x.budget.spending, "bond_interest_home"), x.tax_effort, x.welfare_cov, m.debt / y * 100.0, m.policy_rate * 100.0, m.inflation * 100.0, y / m.fx / 1e3, def.ind("gdp_musd") / 1e3, m.unemployment * 100.0, def.ind("unemployment") * 100.0))
        }).collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (miss, line) in rows { println!("{miss:5.1} {line}"); }
        return;
    }
    let quarters = std::env::var("NI_Q").is_ok();
    let mut harvest: Vec<Vec<f64>> = vec![vec![]; ids.len()];
    for month in 0..=years * 12 {
        if quarters && month % 3 == 0 {
            for id in &ids {
                let c = e.world.country(*id);
                let (m, x) = (&c.econ.m, &c.econ.x);
                let made: f64 = c.econ.plants.iter().map(|p| p.capacity * p.utilization).sum();
                let cap: f64 = c.econ.plants.iter().map(|p| p.capacity).sum();
                println!("Q {} {:3} fx {:.3} rate {:5.2} infl {:5.1} expect {:5.1} unempl {:5.1} util {:.3} growth {:5.1} export {:.1} import {:.1} reserves {:.1} wage {:.3}", c.iso3, month, m.fx, m.policy_rate * 100.0, m.inflation * 100.0, x.expected * 100.0, m.unemployment * 100.0, made / cap.max(1e-9), m.growth * 100.0, m.exports / m.gdp * 100.0, m.imports / m.gdp * 100.0, m.reserves / m.gdp * 100.0, m.wage / m.cpi);
            }
        }
        if month % 12 == 0 {
            for (n, id) in ids.iter().enumerate() {
                let c = e.world.country(*id);
                let (m, x) = (&c.econ.m, &c.econ.x);
                let y = m.gdp.max(1e-9);
                let p = |v: f64| format!("{:.1}", v / y * 100.0);
                let firm: f64 = c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.debt).sum::<f64>() + c.regions.iter().map(|r| r.econ.small_debt).sum::<f64>();
                let cash: f64 = c.firms.iter().map(|f| c.econ.ledger.balance(f.acc)).sum::<f64>() + c.regions.iter().filter_map(|r| r.econ.small_acc).map(|a| c.econ.ledger.balance(a)).sum::<f64>();
                let dep: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum();
                let use_: [f64; 5] = x.final_year.iter().fold([0.0; 5], |mut a, v| { for k in 0..5 { a[k] += v[k]; } a });
                let workers: f64 = c.econ.plants.iter().map(|p| p.workers).sum();
                let cap: f64 = c.econ.plants.iter().map(|p| p.capacity).sum();
                let made: f64 = c.econ.plants.iter().map(|p| p.capacity * p.utilization).sum();
                println!("== {} year {} | GDP nom {:.3} real {:.3} cpi {:.3} | growth {:.1} infl {:.1} expect {:.1} unempl {:.1} (nat {:.1}) | rate {:.2} credit {:.2} bonds {:.2} avg {:.2} | tfp {:.3} trend {:.2}", c.iso3, month / 12, y / first[n].0, m.gdp_real / first[n].1, m.cpi / first[n].2, m.growth * 100.0, m.inflation * 100.0, x.expected * 100.0, m.unemployment * 100.0, x.u_natural * 100.0, m.policy_rate * 100.0, m.loan_rate * 100.0, m.bond_yield * 100.0, x.avg_yield * 100.0, x.tfp_index, x.tfp_trend * 100.0);
                println!("   revenue {} spending {} balance {} debt {} | plan/GDP {:.3} cut {:.3} financ {:.2} | C {} G {} I {} X {} M {} | debt of firms {} households {} cash of firms {} deposits {} loans {} | jobs {:.3} capacity {:.3} util {:.3} real wage {:.3} profits {} wage share {}", p(m.revenue), p(m.spending), p(m.revenue - m.spending), p(m.debt), x.plan_gdp / x.plan_k.max(1e-9) / y, x.fiscal.held, x.funding, p(use_[0]), p(use_[1]), p(use_[2]), p(m.exports), p(m.imports), p(firm), p(x.hh_loans), p(cash), p(dep), p(c.econ.loans), workers / x.employed0.max(1e-9), cap, made / cap.max(1e-9), x.part_wage, p(x.profits * 12.0), p(workers * x.month_wages * 12.0));
                let line = |v: &[BudgetItem]| { let mut v: Vec<&BudgetItem> = v.iter().filter(|i| i.year / y > 0.002).collect(); v.sort_by(|a, b| b.year.total_cmp(&a.year)); v.iter().map(|i| format!("{} {}", i.key, p(i.year))).collect::<Vec<_>>().join(", ") };
                if std::env::var("NI_SEC").is_ok() {
                    let total: f64 = x.ind_avg.iter().map(|v| v.revenue).sum::<f64>().max(1e-9);
                    let mut v: Vec<(f64, usize)> = x.ind_avg.iter().enumerate().map(|(i, v)| (v.revenue / total, i)).collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    println!("   industries (output/start, load, margin, price, cost): {}", v.iter().take(26).map(|(_, i)| { let q = &data.industries[*i]; let g = q.outputs[0].0.i(); format!("{} {:.2}/{:.2}/{:.2}/{:.2}/{:.2}", q.id.trim_end_matches("_ind"), x.output[*i] / x.output0[*i].max(1e-12), x.busy[*i], x.margin[*i], x.pd[g] / m.cpi, x.cost[*i] / m.cpi) }).collect::<Vec<_>>().join(", "));
                    let raw = ["crude_oil", "natural_gas", "coal", "iron_ore", "cereals", "rice", "livestock", "fruit_veg"].map(|k| { let g = data.good(k).i(); let kept: f64 = c.regions.iter().map(|r| r.econ.stock[g]).sum(); let need = x.dem[g] + x.dem_ex[g]; format!("{k} world {:.2} home {:.2} available {:.2} import {:.2} stock {:.2} demand {:.2} export {:.2} output {:.2}", e.world.trade.world_price[g], c.econ.price[g] / x.price0[g].max(1e-9) / m.cpi, x.fill[g], x.mu[g], kept / need.max(1e-12), need / x.dem0[g].max(1e-12), x.dem_ex[g] / x.dem0[g].max(1e-12), x.book.made[g] / 4.0 / x.dem0[g].max(1e-12)) });
                    println!("   goods: {}", raw.join("; "));
                    let odd: Vec<String> = (0..data.goods.len()).filter(|g| x.dem[*g] * c.econ.price[*g] * 48.0 > 0.002 * y && (x.fill[*g] < 0.95 || x.norm[*g] < 0.7 || x.norm[*g] > 1.5)).map(|g| format!("{} {:.2}/{:.2}", data.goods[g].id, x.fill[g], x.norm[g])).collect();
                    println!("   shortages (available/normal): {}", odd.join(", "));
                    let folk: Vec<String> = (0..10).map(|k| { let (mut a, mut n, mut m0) = (0.0, 0.0, 0.0); for r in &c.regions { let g = &r.groups[k]; a += g.income * g.size; n += g.size; m0 += e.world.country(c.id).econ.ledger.balance(g.acc); } format!("{k}: {:.0}/{:.0}/{:.1}", n, a / n.max(1e-9), m0 / y * 100.0) }).collect();
                    println!("   groups (thousand people/income/savings % GDP): {} | dividends and inequality {:.4}", folk.join(" "), m.gini);
                    let flow = &e.world.trade.flow[c.id.i()];
                    let whole: f64 = flow.iter().map(|v| *v as f64).sum::<f64>().max(1e-9);
                    let mut from: Vec<(f64, usize)> = flow.iter().enumerate().map(|(k, v)| (*v as f64 / whole * 100.0, k)).collect();
                    from.sort_by(|a, b| b.0.total_cmp(&a.0));
                    println!("   imports from: {}", from.iter().take(8).map(|(v, k)| format!("{} {v:.1}%", e.world.countries[*k].iso3)).collect::<Vec<_>>().join(", "));
                    let q = &x.curb;
                    println!("   restrictions: contact {:.3} other {:.3} industry {:.3} sick {:.3} borders {:.2} harvest {:.3} | oil {:.2} gas {:.2}", q.contact, q.other, q.industry, q.absent, q.borders, harvest[n].iter().rev().take(12).sum::<f64>() / harvest[n].len().clamp(1, 12) as f64, e.world.trade.world_price[data.good("crude_oil").i()], e.world.trade.world_price[data.good("natural_gas").i()]);
                    println!("   catching up: gap {:.2} total {:.2} rebound {:.3} residual {:.2} parts {:?}", x.chase.gap, x.chase.catchup * 100.0, x.chase.rebound, x.growth_gap * 100.0, x.chase.parts.map(|v| (v * 1e4).round() / 100.0));
                }
                println!("   + {}", line(&x.budget.revenue));
                println!("   - {}", line(&x.budget.spending));
            }
        }
        if month < years * 12 { e.step_month(&[]); }
        for (n, i) in ids.iter().enumerate() {
            let (mut sum, mut all) = (0.0, 1e-9);
            for p in &e.world.country(*i).econ.plants { if ["grain_farming", "rice_farming", "horticulture", "cash_crops"].contains(&data.industries[p.industry.i()].id.as_str()) { let r = e.world.country(*i).regions[p.region as usize].id; let k = p.capacity * p.tfp; sum += k * e.world.climate.effect(r).crops as f64; all += k; } }
            harvest[n].push(sum / all);
        }
    }
}
