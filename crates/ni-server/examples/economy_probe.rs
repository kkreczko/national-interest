use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start = |x: i32| Arc::new(GameData::load_start(&GameData::locate(), x).expect("data"));
    if args[1] == "defence" {
        for y in [2027, 2000, 2008, 2014, 2022] {
            let d = start(y);
            let e = ni_server::new_engine(d.clone(), 1, "en");
            let mut v: Vec<&Country> = e.world.countries.iter().filter(|c| c.alive()).collect();
            v.sort_by(|a, b| d.countries[b.id.i()].ind("gdp_musd").total_cmp(&d.countries[a.id.i()].ind("gdp_musd")));
            for c in v.iter() {
                let def = &d.countries[c.id.i()];
                let p = |k: &str| 100.0 * c.policy(d.policy(k));
                println!("F {y} {} defence {:.2} {:.2} health {:.2} {:.2} education {:.2} {:.2} consumption {:.2} administration {:.2} police {:.2} infrastructure {:.2} spending {:.1} {:.1}", c.iso3, 100.0 * def.ind("mil_gdp"), p("spend_military"), 100.0 * def.ind("health_gdp"), p("spend_health"), 100.0 * def.ind("edu_gdp"), p("spend_education"), 100.0 * def.ind("gov_cons"), p("spend_administration"), p("spend_police"), p("spend_infrastructure"), 100.0 * def.ind("gov_exp_gdp"), 100.0 * c.econ.m.spending / c.econ.m.gdp);
            }
        }
        return;
    }
    if args[1] == "pace" {
        let seed: u64 = args[2].parse().unwrap();
        let d = start(ni_core::genesis::START_YEAR);
        let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), seed, "pl");
        let watch: Vec<CountryId> = args[3].split(',').filter_map(|k| d.find_country(k)).collect();
        for m in 0..=36 {
            if m > 0 {
                for c in &mut e.world.countries { let def = &d.countries[c.id.i()]; let k = 1.0 + (def.ind("birth_rate") - def.ind("death_rate") + def.ind("net_migration") / def.ind("population").max(1.0)).clamp(-0.01, 0.03) / 12.0; for r in &mut c.regions { for a in r.pop.ages.iter_mut().flatten() { *a *= k; } for g in &mut r.groups { g.size *= k; } } }
                e.step_month(&[]);
            }
            if m % 6 != 0 && m != 1 { continue; }
            for id in &watch {
                let c = e.world.country(*id); let (q, x) = (&c.econ.m, &c.econ.x); let y = q.gdp / 100.0;
                let real = x.gdp_real_months.last().copied().unwrap_or(1.0);
                println!("G {m} {} real {real:.4} tfp {:.4} jobless {:.2} inflation {:.2} policy {:.2} loan {:.2} yield {:.2} own {:.2} revenue {:.2} spending {:.2} debt {:.1} cash {:.2} now {:.2} limit {:.2} cut {:.2} relief {:.3} funding {:.3} fx {:.4}", c.iso3, if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 }, 100.0 * q.unemployment, 100.0 * q.inflation, 100.0 * q.policy_rate, 100.0 * q.loan_rate, 100.0 * q.bond_yield, 100.0 * x.avg_yield, q.revenue / y, q.spending / y, q.debt / y, c.econ.ledger.balance(c.econ.gov) / y, 100.0 * x.fiscal.now, 100.0 * x.fiscal.limit, 100.0 * x.fiscal.cut, x.fiscal.relief, x.funding, q.fx);
                let line = |v: &[BudgetItem]| { let mut v: Vec<(f64, &str)> = v.iter().map(|i| (1200.0 * i.month / q.gdp, i.key.as_str())).filter(|i| i.0 > 0.005).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.iter().map(|i| format!("{} {:.2}", i.1, i.0)).collect::<Vec<_>>().join(", ") };
                println!("R {m} {} {}", c.iso3, line(&x.budget.revenue)); println!("S {m} {} {}", c.iso3, line(&x.budget.spending));
            }
        }
        return;
    }
    if args[1] == "lines" {
        let (seed, years): (u64, i32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
        let d = start(ni_core::genesis::START_YEAR);
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        let mut sum = std::collections::BTreeMap::<(bool, String), [f64; 3]>::new();
        let eye = args.get(4).and_then(|k| d.find_country(k));
        for _ in 0..years * 12 {
            e.step_month(&[]);
            let world: f64 = e.world.countries.iter().filter(|c| c.alive()).map(|c| c.econ.m.gdp / c.econ.m.fx).sum();
            for c in e.world.countries.iter().filter(|c| c.alive()) {
                for (r, list) in [(true, &c.econ.x.budget.revenue), (false, &c.econ.x.budget.spending)] { for i in list { let k = sum.entry((r, i.key.clone())).or_default(); k[0] += 100.0 * i.month / c.econ.m.fx / world / years as f64; k[1] = k[1].max(100.0 * i.month / c.econ.m.gdp.max(1e-9)); if Some(c.id) == eye { k[2] += 100.0 * i.month / c.econ.m.gdp.max(1e-9) / years as f64; } } }
            }
        }
        for ((r, k), v) in sum { println!("L {} {k} world {:.4} largest month {:.2} own {:.3}", if r { "revenue" } else { "spending" }, v[0], v[1], v[2]); }
        return;
    }
    let (seed, months): (u64, i32) = (args[1].parse().unwrap(), args[2].parse().unwrap());
    let mut e = ni_server::new_engine(start(ni_core::genesis::START_YEAR), seed, "en");
    for m in 0..=months {
        if m > 0 { e.step_month(&[]); }
        let mut h = 0xcbf29ce484222325u64;
        for c in &e.world.countries { let x = &c.econ.m; for v in [x.gdp, x.gdp_real, x.cpi, x.fx, x.unemployment, x.debt, x.revenue, x.spending, x.policy_rate, c.politics.approval] { h = (h ^ v.to_bits()).wrapping_mul(0x100000001b3); } }
        println!("{m} {h:016x}");
    }
}
