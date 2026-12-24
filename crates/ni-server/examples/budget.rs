use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("ziarno"), args[2].parse().expect("lata"));
    let show: Vec<&str> = args[3].split(',').collect();
    let data = Arc::new(GameData::load_start(&GameData::locate(), args.get(4).map_or(ni_core::genesis::START_YEAR, |y| y.parse().expect("rok startu"))).expect("dane"));
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    e.paranoid = true;
    let ids: Vec<CountryId> = show.iter().map(|k| data.find_country(k).expect("kraj")).collect();
    let first: Vec<(f64, f64, f64)> = ids.iter().map(|c| { let c = e.world.country(*c); (c.econ.m.gdp, c.econ.m.gdp_real, c.econ.m.cpi) }).collect();
    if years == 0 {
        let mut rows: Vec<(f64, String)> = e.world.countries.iter().map(|c| {
            let (m, x) = (&c.econ.m, &c.econ.x);
            let def = &data.countries[c.id.i()];
            let y = m.gdp.max(1e-9);
            let find = |v: &[BudgetItem], k: &str| v.iter().find(|i| i.key == k).map_or(0.0, |i| i.year) / y * 100.0;
            let (rev, exp, want_rev, want_exp) = (m.revenue / y * 100.0, m.spending / y * 100.0, def.ind("gov_rev_gdp") * 100.0, def.ind("gov_exp_gdp") * 100.0);
            let miss = (rev - want_rev).abs().max((exp - want_exp).abs());
            (miss, format!("{} dochody {:.1} (dane {:.1}) wydatki {:.1} (dane {:.1}) saldo {:.1} (dane {:.1}) | fees {:.1} inne transfery {:.1} dywidendy {:.1} odsetki {:.1} pobór {:.2} pokrycie {:.2} | dług {:.0} stopa {:.1} infl {:.1} | PKB {:.1} (dane {:.1}) mld USD, bezrobocie {:.1} (dane {:.1})", c.iso3, rev, want_rev, exp, want_exp, rev - exp, want_rev - want_exp, find(&x.budget.revenue, "fees"), find(&x.budget.spending, "other_transfers"), find(&x.budget.revenue, "dividends"), find(&x.budget.spending, "bond_interest") + find(&x.budget.spending, "bond_interest_home"), x.tax_effort, x.welfare_cov, m.debt / y * 100.0, m.policy_rate * 100.0, m.inflation * 100.0, y / m.fx / 1e3, def.ind("gdp_musd") / 1e3, m.unemployment * 100.0, def.ind("unemployment") * 100.0))
        }).collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (miss, line) in rows { println!("{miss:5.1} {line}"); }
        return;
    }
    let quarters = std::env::var("NI_Q").is_ok();
    for month in 0..=years * 12 {
        if quarters && month % 3 == 0 {
            for id in &ids {
                let c = e.world.country(*id);
                let (m, x) = (&c.econ.m, &c.econ.x);
                let made: f64 = c.econ.plants.iter().map(|p| p.capacity * p.utilization).sum();
                let cap: f64 = c.econ.plants.iter().map(|p| p.capacity).sum();
                println!("Q {} {:3} kurs {:.3} stopa {:5.2} infl {:5.1} oczek {:5.1} bezr {:5.1} wykorz {:.3} wzrost {:5.1} eksport {:.1} import {:.1} rezerwy {:.1} płaca {:.3}", c.iso3, month, m.fx, m.policy_rate * 100.0, m.inflation * 100.0, x.expected * 100.0, m.unemployment * 100.0, made / cap.max(1e-9), m.growth * 100.0, m.exports / m.gdp * 100.0, m.imports / m.gdp * 100.0, m.reserves / m.gdp * 100.0, m.wage / m.cpi);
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
                println!("== {} rok {} | PKB nom {:.3} real {:.3} cpi {:.3} | wzrost {:.1} infl {:.1} oczek {:.1} bezr {:.1} (nat {:.1}) | stopa {:.2} kredyt {:.2} obligacje {:.2} śr {:.2} | tfp {:.3} trend {:.2}", c.iso3, month / 12, y / first[n].0, m.gdp_real / first[n].1, m.cpi / first[n].2, m.growth * 100.0, m.inflation * 100.0, x.expected * 100.0, m.unemployment * 100.0, x.u_natural * 100.0, m.policy_rate * 100.0, m.loan_rate * 100.0, m.bond_yield * 100.0, x.avg_yield * 100.0, x.tfp_index, x.tfp_trend * 100.0);
                println!("   dochody {} wydatki {} saldo {} dług {} | plan/PKB {:.3} cięcie {:.3} finans {:.2} | C {} G {} I {} X {} M {} | dług firm {} gosp {} kasa firm {} depozyty {} kredyty {} | praca {:.3} zdolność {:.3} wykorz {:.3} płaca real {:.3} zyski {}", p(m.revenue), p(m.spending), p(m.revenue - m.spending), p(m.debt), x.plan_gdp / x.plan_k.max(1e-9) / y, x.fiscal.held, x.funding, p(use_[0]), p(use_[1]), p(use_[2]), p(m.exports), p(m.imports), p(firm), p(x.hh_loans), p(cash), p(dep), p(c.econ.loans), workers / x.employed0.max(1e-9), cap, made / cap.max(1e-9), x.part_wage, p(x.profits * 12.0));
                let line = |v: &[BudgetItem]| { let mut v: Vec<&BudgetItem> = v.iter().filter(|i| i.year / y > 0.002).collect(); v.sort_by(|a, b| b.year.total_cmp(&a.year)); v.iter().map(|i| format!("{} {}", i.key, p(i.year))).collect::<Vec<_>>().join(", ") };
                println!("   + {}", line(&x.budget.revenue));
                println!("   - {}", line(&x.budget.spending));
            }
        }
        if month < years * 12 { e.step_month(&[]); }
    }
}
