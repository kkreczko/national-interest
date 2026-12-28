#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (year, seed, months, whole): (i32, u64, i32, bool) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap(), a[4] == "whole");
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).expect("data"));
    let mut e = if whole { ni_server::new_engine(d.clone(), seed, "en") } else { Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), seed, "en") };
    let st = ni_economy::stat::Stat::new(&d);
    let ids: Vec<CountryId> = a[5].split(',').filter_map(|k| d.find_country(k)).collect();
    const N: [&str; 22] = ["real", "C", "G", "I", "X", "M", "hired", "farm", "trade", "labor", "plan", "income", "wage", "agr", "mining", "manuf", "util", "constr", "service", "cash", "food", "price_f"];
    let mut real0: Vec<f64> = vec![];
    let mut base: Vec<[f64; 22]> = vec![];
    println!("month {} u infl rate", N.join(" "));
    for m in 0..=months {
        if m > 0 { e.step_month(&[]); }
        let mut rows = vec![];
        let mut rest = vec![];
        for id in &ids {
            let c = e.world.country(*id);
            let (x, q) = (&c.econ.x, &c.econ.m);
            let pop = c.population().max(1e-9);
            let f = x.final_year.last().copied().unwrap_or([0.0; 5]).map(|v| v / q.cpi / pop);
            let hired: f64 = c.econ.plants.iter().map(|p| p.workers).sum::<f64>() / pop;
            let own = c.regions.iter().fold([0.0; 2], |s, r| [s[0] + r.econ.own.people[0], s[1] + r.econ.own.people[1]]);
            let plan: f64 = c.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() / q.cpi / pop;
            let inc: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| g.income * g.size).sum::<f64>() / pop;
            let mut sec = [0.0; 6];
            for p in &c.econ.plants { let k = (st.sec[p.industry.i()] as usize).min(5); sec[k] += p.capacity * p.utilization; }
            let cash: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum::<f64>() / q.cpi / pop;
            let fed: f64 = c.regions.iter().map(|r| r.econ.fed.iter().sum::<f64>()).sum::<f64>();
            rows.push([x.gdp_real_months.last().copied().unwrap_or(1.0) / pop, f[0], f[1], f[2], f[3], f[4], hired, own[0] / pop, own[1] / pop, x.labor_force / pop, plan, inc, x.month_wages / q.cpi, sec[0] / pop, sec[1] / pop, sec[2] / pop, sec[3] / pop, sec[4] / pop, sec[5] / pop, cash, fed, c.econ.x.tfp_index]);
            let mut share = [0.0; 8];
            for i in 0..x.output.len() { share[(st.sec[i] as usize).min(6)] += x.output[i] * x.va_base[i] * 4.35; }
            let real = x.gdp_real_months.last().copied().unwrap_or(1.0) / x.value.max(1e-9);
            share[7] = real - share[..6].iter().sum::<f64>();
            let mut sky = [0.0; 6];
            for r in &c.regions { let v = e.world.climate.effect(r.id); let n = c.regions.len() as f64; for (k, z) in [v.crops, v.pasture, v.river, v.infra, v.hydro].into_iter().enumerate() { sky[k] += z as f64 / n; } sky[5] += r.damage / n; }
            let t = c.population();
            if ids.len() == 1 {
                let el = d.good("electricity").i();
                let (mut wi, mut so, mut ef) = (0.0, 0.0, 0.0);
                for r in &c.regions { let v = e.world.climate.effect(r.id); let n = c.regions.len() as f64; wi += v.wind as f64 / n; so += v.solar as f64 / n; ef += r.econ.eff / n; }
                let mut low: Vec<(f64, String)> = (0..x.load.len()).filter(|g| x.dem[*g] > 0.0).map(|g| (-(x.load[g] - 1.0) * x.dem[g] * x.price0[g], format!("{}:{:.2}", d.goods[g].id, x.load[g]))).collect();
                low.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut fed: Vec<(f64, String)> = (0..x.infeed.len()).map(|i| ((1.0 - x.infeed[i]) * x.output[i] * x.va_base[i], format!("{}:{:.2}", d.industries[i].id, x.infeed[i]))).collect();
                fed.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut thin: Vec<(f64, String)> = (0..x.fill.len()).filter(|g| x.dem[*g] > 0.0 && x.fill[*g] < 0.98).map(|g| (x.fill[g] * st.crit[g].max(0.01), format!("{}:{:.2}(c{:.2} mu{:.2} load{:.2} imp{:.2} exp{:.2} store{})", d.goods[g].id, x.fill[g], st.crit[g], x.mu[g], x.load[g], c.econ.imports[g] / x.dem[g].max(1e-12), c.econ.exports[g] / x.dem[g].max(1e-12), st.storable[g] as u8))).collect();
                thin.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut rows = vec![];
                for p in &c.econ.plants { let id = &d.industries[p.industry.i()].id; if id.starts_with("power_") { let e = &c.regions[p.region as usize].econ; let crew = x.crew[p.industry.i()] * x.supply.staff.get(p.industry.i()).copied().unwrap_or(1.0); let can = p.workers * p.tfp / crew.max(1e-12); rows.push((id[6..].to_string(), p.region, p.capacity * e.eff, p.utilization, can / (p.capacity * e.eff).max(1e-12), x.infeed[p.industry.i()], x.cost[p.industry.i()] / c.econ.price[el])); } }
                let b = &c.society.ills.body;
                let kinds: Vec<String> = (0..10).map(|k| { let (mut n, mut f, mut z, mut inc) = (0.0, 0.0, 0.0, 0.0); for r in &c.regions { let g = &r.groups[k]; n += g.size; f += g.size * r.econ.fed[k]; z += g.size * r.econ.fed0[k]; inc += g.size * g.income; } format!("{}:{:.0}/{:.2}/{:.2}", k, n, f / z.max(1e-12), inc / n.max(1e-9) / c.econ.m.cpi) }).collect();
                let food: Vec<String> = ["cereals", "rice", "fruit_veg", "processed_food", "meat_dairy"].iter().map(|k| { let g = d.good(k).i(); format!("{k}:{:.2}/{:.2}/{:.2}", c.econ.price[g] / x.price0[g] / c.econ.m.cpi, x.fill[g], x.output.first().map_or(0.0, |_| c.econ.imports[g] / x.dem[g].max(1e-12))) }).collect();
                println!("  ~{m} lack {:.3}/{:.3} eaten {:.0}/{:.0} starved {:.1} own.fed {:.2} floor {:.2?} groups {} | {}", b.lacking, b.lacking0, b.eaten, b.fact("kcal"), b.starved, c.regions.iter().map(|r| r.econ.own.fed / r.econ.fed0[0].max(1e-12)).sum::<f64>() / c.regions.len() as f64, b.floor, kinds.join(" "), food.join(" "));
                let grid: Vec<String> = c.regions.iter().map(|r| format!("{:.2}/{:.2}", r.econ.power, r.damage)).collect();
                println!("  %{m} dem {:.4} made {:.4} exp {:.4} imp {:.4} grid {} plants {}", x.dem[el], ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| x.output[d.industries.iter().position(|i| i.id == *k).unwrap()]).sum::<f64>(), c.econ.exports[el], c.econ.imports[el], grid.join(","), rows.iter().map(|r| format!("{}@{} cap{:.4} util{:.2} staff{:.2} feed{:.2} cost{:.2}", r.0, r.1, r.2, r.3, r.4, r.5, r.6)).collect::<Vec<_>>().join(" "));
                println!("  @{m} fill {}", thin.iter().take(12).map(|v| v.1.clone()).collect::<Vec<_>>().join(" "));
                println!("  #{m} sick {:.3} hosp {:.3} offline {:.3} strikes {:.3} eff {ef:.3} wind {wi:.2} solar {so:.2} power load {:.2} grip {:.2?} dispatch {:.2?} short {} | infeed {}", x.sick, c.society.hospitals.idle, x.offline, c.society.strikes, x.load[el], x.grip, x.dispatch, low.iter().take(6).map(|v| v.1.clone()).collect::<Vec<_>>().join(" "), fed.iter().take(6).map(|v| v.1.clone()).collect::<Vec<_>>().join(" "));
            }
            rest.push([q.unemployment * 100.0, q.inflation * 100.0, q.policy_rate * 100.0, 100.0 * sky[0], 100.0 * sky[1], 100.0 * sky[2], 100.0 * sky[3], 100.0 * sky[4], 100.0 * sky[5], 100.0 * (q.exports - q.imports) / q.gdp, real / t, share[0] / t, share[1] / t, share[2] / t, share[3] / t, share[4] / t, share[5] / t, share[7] / t]);
            if m == 1 { real0.push(real / t); }
            let k = rest.len() - 1; for z in 10..18 { rest[k][z] *= 100.0 / real0.get(k).copied().unwrap_or(1.0); }
        }
        if m == 1 { base = rows.clone(); }
        if m == 0 { continue; }
        let med = |mut v: Vec<f64>| { v.retain(|x| x.is_finite()); v.sort_by(|a, b| a.total_cmp(b)); v.get(v.len() / 2).copied().unwrap_or(0.0) };
        if m % 2 == 1 { println!("{m:2} {} | u infl rate crops pasture river infra hydro damage trade | real agr mining manuf util constr service own | {}", (0..22).map(|k| format!("{} {:.3}", N[k], med(rows.iter().zip(&base).map(|(a, b)| a[k] / b[k]).collect()))).collect::<Vec<_>>().join(" "), (0..18).map(|k| format!("{:.1}", med(rest.iter().map(|r| r[k]).collect()))).collect::<Vec<_>>().join(" ")); }
    }
}
