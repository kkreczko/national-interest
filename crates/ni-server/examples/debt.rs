use ni_core::prelude::*;
use std::sync::Arc;

struct Month { debt: f64, cash: f64, gdp: f64, fx: f64 }

fn used(d: &GameData, c: &Country) -> f64 { let (a, b) = c.econ.plants.iter().fold((0.0, 0.0), |s, p| { let v = p.capacity * d.industries[p.industry.i()].labor; (s.0 + v * p.utilization, s.1 + v) }); a / b.max(1e-12) }
fn m_debt(c: &Country) -> f64 { c.econ.m.debt }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start = std::env::var("NI_START").ok().and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let watch: Vec<CountryId> = args[3].split(',').filter_map(|k| data.find_country(k)).collect();
    let see = |e: &Engine| -> Vec<Month> { e.world.countries.iter().map(|c| { let x = &c.econ; Month { debt: x.m.debt, cash: x.ledger.balance(x.gov), gdp: x.m.gdp, fx: x.m.fx } }).collect() };
    let mut last = see(&e);
    let mut sums = vec![[0.0f64; 4]; last.len()];
    let mut named = vec![[0.0f64; 5]; last.len()];
    for c in e.world.countries.iter().filter(|c| watch.contains(&c.id)) { println!("U {} use of capacity at the start {:.2}", c.iso3, 100.0 * used(&data, c)); }
    for month in 1..=years * 12 {
        e.step_month(&[]);
        let now = see(&e);
        for (i, c) in e.world.countries.iter().enumerate() {
            let (x, y, b) = (&c.econ.x, now[i].gdp.max(1e-9), &c.econ.x.budget);
            let flow = |v: &[BudgetItem]| v.iter().map(|k| k.month).sum::<f64>();
            let gap = flow(&b.spending) - flow(&b.revenue);
            let hard = x.bonds.foreign * x.cur.fx_debt + x.owed_abroad() * now[i].fx;
            let turned = hard * (1.0 - last[i].fx / now[i].fx.max(1e-12));
            for (s, v) in sums[i].iter_mut().zip([now[i].debt - last[i].debt, gap, now[i].cash - last[i].cash, turned]) { *s += v / y; }
            let o = &x.owing.month;
            for (s, v) in named[i].iter_mut().zip([o.rest, o.rest.abs(), o.assets, o.assumed, o.relief]) { *s += v / y; }
            if watch.contains(&c.id) && (month == 1 || month % 12 == 0) && std::env::var("NI_ITEMS").is_ok() {
                let list = |v: &[BudgetItem]| v.iter().map(|k| format!("{}={:.2}", k.key, 100.0 * k.year / y)).collect::<Vec<_>>().join(" ");
                println!("I {} {:>3} + {} | - {}", c.iso3, month, list(&b.revenue), list(&b.spending));
                for v in &c.tech.ventures { println!("V {} {:>3} {} mega {} yearly {:.3} budget {:.3}", c.iso3, month, v.what, v.mega, 1200.0 * v.monthly / y, 100.0 * v.budget); }
                for j in e.world.network.projects.iter().filter(|j| j.owner == c.id && !j.done && !j.cancelled) { println!("J {} {:>3} {:?} yearly {:.3} by {}", c.iso3, month, j.kind, 1200.0 * j.cost / j.months as f64 / y, e.world.causes[j.cause.0 as usize].key); }
                let arms: f64 = x.arms.orders.iter().filter(|o| o.state == OrderState::Open).map(|o| o.rate * o.unit * c.econ.price[o.good.i()]).sum();
                println!("A {} {:>3} arms ordered by name yearly {:.3}", c.iso3, month, 1200.0 * arms / y);
                println!("K {} {:>3} debt {:.2} bank {:.2} abroad {:.2} home {:.2} central {:.2} average {:.3} market {:.3} rate paid {:.3}", c.iso3, month, 100.0 * m_debt(c) / y, 100.0 * x.bonds.bank / y, 100.0 * x.bonds.foreign / y, 100.0 * x.bonds.domestic / y, 100.0 * x.bonds.central / y, 100.0 * x.avg_yield, 100.0 * c.econ.m.bond_yield, 100.0 * b.spending.iter().filter(|k| k.key.starts_with("bond_") || k.key == "official_interest").map(|k| k.year).sum::<f64>() / m_debt(c).max(1e-9));
            }
            if watch.contains(&c.id) && month % 6 == 1 {
                let f = &x.fiscal;
                let p = f.procedure.clone().unwrap_or_default();
                println!("F {} {:>3} {} returns to balance {:5.2} allowed {:5.2} now {:5.2} cut {:5.2} held {:5.2} | path gap {:5.2} pace {:4.2} net spending {:5.2} stake {:4.2} paid {:4.2} | lent {:?}", c.iso3, month, f.group, 100.0 * { let r = ni_economy::fiscal::steering(&data); r.rest(r.slopes(&c.iso3, &f.group), f.level, c.econ.m.debt / y, c.econ.m.unemployment - x.u_natural) }, 100.0 * f.limit, 100.0 * f.now, 100.0 * f.cut, 100.0 * f.held, 100.0 * p.gap, 100.0 * p.pace, 100.0 * ni_economy::procedure::net(ni_economy::procedure::rules(&data), c), 100.0 * p.stake, 100.0 * p.paid / y, x.lent.unwrap_or_default().since.map(|v| (1e4 * v).round() / 100.0));
            }
            if watch.contains(&c.id) && month % 12 == 0 {
                let s = &sums[i];
                let m = &c.econ.m;
                println!("D {} {:>3} debt {:6.1} grew {:6.2} deficit {:6.2} cash {:6.2} currency {:6.2} rest {:6.2} | interest {:5.2} average {:5.2} market {:5.2} spread {:5.2} policy {:5.2} inflation {:5.1} expected {:5.1} growth {:5.1} | hard {:5.1} bank {:5.1} central {:5.1} abroad {:5.1} home {:5.1} fx {:8.3} | capital {:.2} unemployment {:.1} | use of capacity {:.2}",
                    c.iso3, month / 12, 100.0 * m.debt / y, 100.0 * s[0], 100.0 * s[1], 100.0 * s[2], 100.0 * s[3], 100.0 * (s[0] - s[1] - s[2] - s[3]),
                    100.0 * b.spending.iter().filter(|k| k.key.starts_with("bond_") || k.key == "official_interest").map(|k| k.year).sum::<f64>() / y, 100.0 * x.avg_yield, 100.0 * m.bond_yield, 100.0 * x.spread, 100.0 * m.policy_rate, 100.0 * m.inflation, 100.0 * x.expected, 100.0 * m.growth,
                    100.0 * hard / y, 100.0 * x.bonds.bank / y, 100.0 * x.bonds.central / y, 100.0 * x.bonds.foreign / y, 100.0 * x.bonds.domestic / y, m.fx, c.econ.ledger.balance(c.econ.bank) / (0.105 * (c.econ.loans + 0.15 * x.bonds.bank)).max(1e-9), 100.0 * m.unemployment, 100.0 * used(&data, c));
            }
        }
        if month % 12 == 0 {
            let mut v: Vec<(f64, &str)> = e.world.countries.iter().zip(&sums).filter(|(c, _)| c.alive()).map(|(c, s)| (100.0 * (s[0] - s[1] - s[2] - s[3]), c.iso3.as_str())).collect();
            v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
            let n = v.len();
            println!("R {:>3} rest of the growth of debt, points of output: median {:.2} worst tenth {:.2} | {}", month / 12, v[n / 2].0.abs(), v[n / 10].0.abs(), v.iter().take(14).map(|(x, k)| format!("{k} {x:+.1}")).collect::<Vec<_>>().join(" "));
            let mut v: Vec<(f64, &str)> = e.world.countries.iter().zip(&named).filter(|(c, _)| c.alive()).map(|(c, s)| (100.0 * s[1], c.iso3.as_str())).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("N {:>3} unexplained by the books, sum of monthly gaps, points of output: median {:.4} worst tenth {:.3} | {}", month / 12, v[n / 2].0, v[n / 10].0, v.iter().take(12).map(|(x, k)| format!("{k} {x:.2}")).collect::<Vec<_>>().join(" "));
            for (i, c) in e.world.countries.iter().enumerate().filter(|(_, c)| watch.contains(&c.id)) { let s = &named[i]; println!("B {} {:>3} rest {:.3} assets {:.2} assumed {:.2} relief {:.2}", c.iso3, month / 12, 100.0 * s[0], 100.0 * s[2], 100.0 * s[3], 100.0 * s[4]); }
            named.iter_mut().for_each(|s| *s = [0.0; 5]);
            sums.iter_mut().for_each(|s| *s = [0.0; 4]);
        }
        last = now;
    }
    for x in e.world.events.iter().filter(|x| x.key.starts_with("procedure_")) { println!("E {} {:02} {} {}", x.date.year(), x.date.month(), x.countries.iter().map(|c| e.world.country(*c).iso3.as_str()).collect::<Vec<_>>().join(","), x.key); }
}
