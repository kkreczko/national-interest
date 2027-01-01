use ni_core::{engine::{Engine, Idle}, prelude::*};
use std::{collections::BTreeMap, sync::Arc};

struct Shot { used: Vec<f64>, all: Vec<f64>, flow: Vec<(&'static str, f64)>, now: Vec<(&'static str, f64)>, purse: (f64, Vec<(String, f64)>) }

fn shot(e: &Engine, k: &str) -> Shot {
    let first = { let x = &e.world.country(e.data.find_country(k).unwrap()).econ.x; x.gdp0 / 12.0  };
    let c = e.world.country(e.data.find_country(k).unwrap());
    let (x, m, d) = (&c.econ.x, &c.econ.m, &e.data);
    let (mut used, mut all) = (vec![0.0; d.industries.len()], vec![0.0; d.industries.len()]);
    for p in &c.econ.plants { let v = p.capacity * d.industries[p.industry.i()].labor; used[p.industry.i()] += v * p.utilization; all[p.industry.i()] += v; }
    let real = |v: &[f64]| v.iter().zip(&x.price0).map(|(q, p)| q * p).sum::<f64>();
    let units = |v: &[f64]| v.iter().zip(&c.econ.price).zip(&x.price0).map(|((q, p), o)| q / p * o).sum::<f64>();
    let uses = x.final_year.last().copied().unwrap_or_default().map(|v| v / m.cpi);
    let hands = c.econ.plants.iter().map(|p| p.workers).sum::<f64>();
    let whole = c.econ.plants.iter().map(|p| p.capacity * p.tfp).sum::<f64>() / c.econ.plants.iter().map(|p| p.capacity).sum::<f64>();
    let over = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>() / m.cpi;
    let flow = vec![
        ("capacity", all.iter().sum()), ("made", used.iter().sum()), ("gdp", x.gdp_real_months.last().copied().unwrap_or(1.0)), ("force", x.labor_force), ("hands", hands), ("tfp", whole),
        ("homes", uses[0]), ("state", uses[1]), ("invest", uses[2]), ("abroad", real(&x.dem_ex)), ("imports", real(&x.import_qty)), ("stock", c.regions.iter().map(|r| real(&r.econ.stock)).sum()),
        ("income", over(&|r| r.econ.steady.iter().sum())), ("plan", over(&|r| r.econ.plan.iter().sum())), ("gov_plan", units(&x.gov_plan)), ("plan_gdp", x.plan_gdp / m.cpi), ("gdp_now", x.gdp_months.last().copied().unwrap_or(1.0) / m.cpi), ("capex", units(&x.capex_plan)),
        ("wage", x.wage.iter().sum::<f64>() / 3.0 / m.cpi), ("pay", x.month_wages / m.cpi), ("cpi", m.cpi), ("fx", m.fx), ("savings", c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum::<f64>() / m.cpi),
    ];
    let now = vec![("expected", x.expected), ("trend", x.tfp_trend), ("vacant", x.vacancies), ("jobless", m.unemployment), ("natural", x.u_natural), ("rate", m.policy_rate), ("inflation", m.inflation), ("crowd", x.crowd), ("rate_gap", x.rate_gap), ("done", x.capex_done), ("cut", x.fiscal.now), ("real_wage", x.part_wage), ("deficit", (m.spending - m.revenue) / m.gdp)];
    let trend = if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 } * x.labor_force * m.cpi;
    let g = 1.0 / first;
    let sum = |f: fn(&Pnl) -> f64| (0..d.industries.len()).filter(|i| d.industries[*i].sector != "illegal").map(|i| f(&x.ind_avg[i])).sum::<f64>() * g;
    let purse = (trend, x.budget.revenue.iter().map(|i| (format!("+{}", i.key), i.month * g)).chain(x.budget.spending.iter().map(|i| (format!("-{}", i.key), i.month * g))).chain([("pay".to_string(), x.month_wages * hands * g), ("profits".to_string(), x.profits * g), ("steady".to_string(), c.regions.iter().map(|r| r.econ.steady.iter().sum::<f64>()).sum::<f64>() * g), ("avg_revenue".to_string(), sum(|p| p.revenue)), ("avg_inputs".to_string(), sum(|p| p.inputs + p.energy)), ("avg_wages".to_string(), sum(|p| p.wages)), ("avg_tax".to_string(), sum(|p| p.tax + p.audit + p.carbon)), ("avg_interest".to_string(), sum(|p| p.interest)), ("avg_help".to_string(), sum(|p| p.subsidy + p.other)), ("new_loans".to_string(), x.new_loans * g)]).collect());
    Shot { used, all, flow, now, purse }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (start, months): (i32, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), std::env::var("SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7), "en");
    let states: Vec<&String> = a[3..].iter().collect();
    let first: BTreeMap<&String, Shot> = states.iter().map(|k| (*k, shot(&e, k))).collect();
    for k in &states {
        let x = &e.world.country(d.find_country(k).unwrap()).econ.x;
        println!("B {k} trend expected {:.4} growth {:.4} crowd {:.4} {}", x.expected, x.growth_gap, x.crowd, first[*k].now.iter().map(|(n, v)| format!("{n} {v:.4}")).collect::<Vec<_>>().join(" "));
    }
    for month in 1..=months {
        for c in &mut e.world.countries {
            let def = &d.countries[c.id.i()];
            let k = 1.0 + (def.ind("birth_rate") - def.ind("death_rate") + def.ind("net_migration") / def.ind("population").max(1.0)).clamp(-0.01, 0.03) / 12.0;
            for r in &mut c.regions { for v in r.pop.ages.iter_mut().flatten() { *v *= k; } for g in &mut r.groups { g.size *= k; } }
        }
        e.step_month(&[]);
        for k in &states {
            for name in std::env::var("GOODS").unwrap_or_default().split(',').filter(|v| !v.is_empty()) {
                let c = e.world.country(d.find_country(k).unwrap());
                let (x, g, cpi) = (&c.econ.x, d.good(name).i(), c.econ.m.cpi);
                let stock: f64 = c.regions.iter().map(|r| r.econ.stock[g]).sum();
                println!("G {k} {month:>2} {name} home {:.3} abroad {:.3} came {:.3} ordered {:.3} share {:.3}/{:.3} own {:.3} plants {:.3} load {:.2} stock {:.2} fill {:.2} pd {:.3} landed {:.3} price {:.3} lift {:.3} short {:.3} parity {:.3} norm {:.3} cost {:.3} made {:.3} busy {:.3}", x.dem[g] / x.dem0[g].max(1e-12), x.dem_ex[g] / x.dem0[g].max(1e-12), x.import_qty[g] / x.dem0[g].max(1e-12), x.order[g] / x.dem0[g].max(1e-12), x.mu[g], x.mu0[g], x.own.out.get(g).copied().unwrap_or(0.0) / x.dem0[g].max(1e-12), ni_economy::month::capacity(&ni_economy::stat::Stat::new(&d), c)[g] / x.dem0[g].max(1e-12), x.load[g], stock / x.dem0[g].max(1e-12), x.fill[g], x.pd[g] / cpi, x.landed[g] / cpi, c.econ.price[g] / cpi, x.lift.get(g).copied().unwrap_or(0.0), x.short.get(g).copied().unwrap_or(0.0), x.parity.get(g).copied().unwrap_or(-1.0), x.norm[g], x.cost[ni_economy::stat::Stat::new(&d).makers[g][0].0] / cpi, c.econ.supply[g] / x.dem0[g].max(1e-12), x.busy[ni_economy::stat::Stat::new(&d).makers[g][0].0]);
            }
            let (a, b) = (&first[*k], shot(&e, k));
            let (u0, c0, u, c) = (a.used.iter().sum::<f64>(), a.all.iter().sum::<f64>(), b.used.iter().sum::<f64>(), b.all.iter().sum::<f64>());
            let part = |v: &(f64, Vec<(String, f64)>), key: &str| v.1.iter().filter(|i| i.0 == key).map(|i| i.1).sum::<f64>() / v.0 * a.purse.0;
            let keys: std::collections::BTreeSet<&String> = a.purse.1.iter().chain(&b.purse.1).map(|i| &i.0).collect();
            let list: Vec<(String, f64)> = keys.into_iter().map(|q| (q.clone(), 100.0 * (part(&b.purse, q) - part(&a.purse, q)))).filter(|v| v.1.abs() > 0.02).collect();
            println!("P {k} {month:>2} {}", list.iter().map(|(n, v)| format!("{n} {v:+.2}")).collect::<Vec<_>>().join(" "));
            println!("M {k} {month:>2} load {:+.2} {} | {}", 100.0 * (u / c - u0 / c0), b.flow.iter().zip(&a.flow).map(|(v, w)| format!("{} {:+.2}", v.0, 100.0 * (v.1 / w.1).ln())).collect::<Vec<_>>().join(" "), b.now.iter().map(|(n, v)| format!("{n} {:.2}", 100.0 * v)).collect::<Vec<_>>().join(" "));
            if month != months && month % 12 != 0 { continue; }
            let mut v: Vec<(f64, usize)> = (0..a.all.len()).filter(|i| a.all[*i] > 0.0).map(|i| (100.0 * ((b.used[i] - a.used[i] * b.all[i] / a.all[i].max(1e-12)) / c), i)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let tell = |v: &[(f64, usize)]| v.iter().map(|(q, i)| format!("{} {:+.2} ({:.2}>{:.2}, used {:+.0}% capacity {:+.0}%)", d.industries[*i].id, q, a.used[*i] / a.all[*i], b.used[*i] / b.all[*i], 100.0 * (b.used[*i] / a.used[*i].max(1e-12) - 1.0), 100.0 * (b.all[*i] / a.all[*i] - 1.0))).collect::<Vec<_>>().join("; ");
            println!("I {k} {month:>2} {} ... {}", tell(&v[..8.min(v.len())]), tell(&v[v.len().saturating_sub(4)..]));
        }
    }
}
