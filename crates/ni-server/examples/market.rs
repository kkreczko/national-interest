use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

fn mean(x: &[f64]) -> f64 { x.iter().sum::<f64>() / x.len().max(1) as f64 }
fn sd(x: &[f64]) -> f64 { let m = mean(x); (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt() }
fn kurt(x: &[f64]) -> f64 { let (m, s) = (mean(x), sd(x)); x.iter().map(|v| (v - m).powi(4)).sum::<f64>() / x.len().max(1) as f64 / s.powi(4).max(1e-300) }
fn lag(x: &[f64], k: usize) -> f64 { let m = mean(x); (k..x.len()).map(|i| (x[i] - m) * (x[i - k] - m)).sum::<f64>() / x.iter().map(|v| (v - m).powi(2)).sum::<f64>().max(1e-300) }
fn corr(a: &[f64], b: &[f64]) -> f64 { let (m, n) = (mean(a), mean(b)); a.iter().zip(b).map(|(x, y)| (x - m) * (y - n)).sum::<f64>() / (a.len().max(1) as f64 * sd(a) * sd(b)).max(1e-300) }
fn mid(v: &[f64], q: f64) -> f64 { let mut v: Vec<f64> = v.to_vec(); v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * q).round() as usize] } }

struct Track { price: Vec<f64>, real: Vec<f64>, bond: Vec<f64>, bill: Vec<f64>, cap: Vec<f64>, pe: Vec<f64>, dy: Vec<f64>, lent: Vec<f64>, away: Vec<f64>, turn: Vec<f64> }

fn track(c: &Country) -> Option<Track> {
    let t = &c.market.trace;
    let n = t.len();
    if n < 13 { return None; }
    let tail = |k: &str| -> Vec<f64> { let v = &c.history[k]; v[v.len().saturating_sub(n)..].iter().map(|x| *x as f64).collect() };
    let (cpi, yields, rate) = (tail("cpi"), tail("bond_yield"), tail("policy_rate"));
    let col = |k: usize| -> Vec<f64> { t.iter().map(|x| x[k] as f64).collect() };
    let (index, total) = (col(0), col(1));
    let step = |v: &[f64]| -> Vec<f64> { (1..n).map(|i| (v[i] / v[i - 1]).max(1e-9).ln()).collect() };
    let infl = step(&cpi);
    let price = step(&index);
    let all = step(&total);
    let real = all.iter().zip(&infl).map(|(a, b)| a - b).collect();
    let bond = (1..n).map(|i| { let (a, b) = (yields[i - 1], yields[i]); ((1..=10).map(|k| a / (1.0 + b).powf(k as f64 - 1.0 / 12.0)).sum::<f64>() + (1.0 + b).powf(-(10.0 - 1.0 / 12.0))).ln() - infl[i - 1] }).collect();
    let bill = (1..n).map(|i| (1.0 + rate[i - 1]).ln() / 12.0 - infl[i - 1]).collect();
    Some(Track { price, real, bond, bill, cap: col(2), pe: col(3), dy: col(4), lent: col(5), away: col(6), turn: col(7) })
}

fn falls(real: &[f64], start: Date) -> Vec<(Date, Date, f64)> {
    let (mut sum, mut top, mut at, mut low, mut when, mut out) = (0.0, 0.0, 0usize, 0.0, 0usize, vec![]);
    for (i, r) in real.iter().enumerate() {
        sum += r;
        if sum > top { if low < (2.0f64 / 3.0).ln() { out.push((start.plus(at as i32), start.plus(when as i32), f64::exp(low) - 1.0)); } top = sum; at = i + 1; low = 0.0; }
        if sum - top < low { low = sum - top; when = i + 1; }
    }
    if low < (2.0f64 / 3.0).ln() { out.push((start.plus(at as i32), start.plus(when as i32), f64::exp(low) - 1.0)); }
    out
}

fn first(e: &Engine, data: &GameData) {
    println!("country target | all firms: capital, profit | listed: n, capital, value, flow, earnings, debt (% of GDP) | fair/capital, yield, usual real, premium, growth");
    for c in e.world.countries.iter().filter(|c| c.alive() && !c.market.list.is_empty()) {
        let y = c.econ.m.gdp / 100.0;
        let m = &c.market;
        let sum = |f: &dyn Fn(&ni_core::model::market::Listing) -> f64| m.list.iter().map(f).sum::<f64>() / y;
        println!("{} {:5.0} | {:3} {:5.1} | {:3} {:5.0} {:5.0} {:5.1} {:5.1} {:5.1} | {:4.2} {:4.3} {:6.3} {:5.3} {:5.3}", c.iso3, data.countries[c.id.i()].ind("mktcap_gdp") * 100.0, c.firms.iter().filter(|f| !f.bankrupt).count(), c.firms.iter().map(|f| f.profit_y).sum::<f64>() / y, m.list.len(), sum(&|l| l.capital), sum(&|l| l.last), sum(&|l| l.flow), sum(&|l| l.earn), m.list.iter().map(|l| c.firms[l.firm as usize].debt).sum::<f64>() / y,
            m.cap / m.list.iter().map(|l| l.capital).sum::<f64>().max(1e-9), ni_market::belief::normal_yield(ni_market::rules::rules(data), c), m.mind.usual, m.mind.normal, ni_market::belief::growth(ni_market::rules::rules(data), c));
    }
}

fn groups(e: &Engine, data: &GameData, start: i32) {
    let table = data.extra("economy/exchanges.json").unwrap_or_default();
    for traded in [true, false] {
        let list: Vec<&Country> = e.world.countries.iter().filter(|c| c.alive() && table.get(start.to_string()).is_some_and(|t| t.get(&c.iso3).is_some()) == traded).collect();
        let mid = |f: &dyn Fn(&Country) -> f64| { let mut v: Vec<f64> = list.iter().map(|c| f(c)).collect(); v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied().unwrap_or(0.0) * 100.0 };
        println!("G {} {} {:3} states: debt/gdp {:5.1} bond yield {:5.2} spread {:5.2} funding {:5.1} growth {:5.2} unemployment {:5.2} inflation {:5.2} exports/gdp {:5.1} imports/gdp {:5.1} reserves/gdp {:5.1} revenue/gdp {:5.1} spending/gdp {:5.1} gdp per head real {:8.1}", e.world.date.year(), if traded { "with   " } else { "without" }, list.len(),
            mid(&|c| c.econ.m.debt / c.econ.m.gdp), mid(&|c| c.econ.m.bond_yield), mid(&|c| c.econ.x.spread), mid(&|c| c.econ.x.funding), mid(&|c| c.econ.m.growth), mid(&|c| c.econ.m.unemployment), mid(&|c| c.econ.m.inflation), mid(&|c| c.econ.m.exports / c.econ.m.gdp), mid(&|c| c.econ.m.imports / c.econ.m.gdp), mid(&|c| c.econ.m.reserves / c.econ.m.gdp), mid(&|c| c.econ.m.revenue / c.econ.m.gdp), mid(&|c| c.econ.m.spending / c.econ.m.gdp), mid(&|c| c.econ.m.gdp_real / c.population().max(1e-9)));
    }
}

fn probe(e: &Engine, ids: &[CountryId]) {
    for id in ids {
        let c = e.world.country(*id);
        let (m, y) = (&c.market, c.econ.m.gdp / 100.0);
        let sum = |f: &dyn Fn(&ni_core::model::market::Listing) -> f64| m.list.iter().map(f).sum::<f64>() / y;
        let t = |b: &ni_core::model::market::Book| b.tilt;
        println!("P {} {}-{:02} fx {:.4} dealer {:+.1} bought {:.1} takeovers {:.0} out {:.1} {:.1} {:.1} money {:.1} stake {:+.2} gap {:+.3} cheap {:+.2} index {:8.1} cap {:5.1} | fair {:5.1} flow {:5.2} earn {:5.2} div {:5.2} pot {:5.2} capital {:5.1} | parts {} | tilt {:+.2} {:+.2} away {:+.2} pull {:+.2} trend {:+.2} chart {:.2} vol {:.2}/{:.2} | cash {} | n {} growth {:4.1} infl {:4.1} rate {:4.1} bond {:4.1}", c.iso3, e.world.date.year(), e.world.date.month(), c.econ.m.fx, c.econ.ledger.balance(c.econ.fx_dealer) / y, m.ever.foreign / y, m.ever.takeovers, m.abroad[0] / y, m.abroad[1] / y, m.abroad[2] / y, c.econ.x.printed / y, c.econ.x.stake * 12.0 / y, c.econ.x.cur.gap, m.mind.cheap, m.index, m.cap / y, sum(&|l| l.fair), sum(&|l| l.flow), sum(&|l| l.earn), sum(&|l| l.dividend), sum(&|l| l.pot), sum(&|l| l.capital),
            m.parts.iter().map(|v| format!("{:+.3}", v)).collect::<Vec<_>>().join(" "), t(&m.books[0]), t(&m.books[1]), t(&m.world), m.mind.pull, m.mind.trend, m.mind.chart, (m.mind.quick * 48.0).sqrt(), (m.mind.long * 48.0).sqrt(), m.books.iter().chain([&m.world]).map(|b| format!("{:.2}", b.acc.map_or(0.0, |a| c.econ.ledger.balance(a)) / y)).collect::<Vec<_>>().join(" "), m.list.len(), c.econ.m.growth * 100.0, c.econ.m.inflation * 100.0, c.econ.m.policy_rate * 100.0, c.econ.m.bond_yield * 100.0);
    }
    let mut odd: Vec<(f64, String)> = e.world.countries.iter().flat_map(|c| c.market.list.iter().map(move |l| { let v = (l.last / l.fair.max(1e-9)).ln(); (v, format!("X {} {}-{:02} {} log price/fair {:+.2} belief {:+.2} trend {:+.2} float {:.3} base {:.3} of {:.3} away {:.3} value/gdp {:.4} flow {:.5} capital {:.4} debt {:.4}", c.iso3, e.world.date.year(), e.world.date.month(), l.firm, v, l.belief, l.trend, l.lines(), l.base.iter().sum::<f64>(), l.own.iter().sum::<f64>(), l.foreign(), l.last / c.econ.m.gdp, l.flow / c.econ.m.gdp, l.capital / c.econ.m.gdp, c.firms[l.firm as usize].debt / c.econ.m.gdp)) })).collect();
    odd.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    for x in odd.iter().take(3) { println!("{}", x.1); }
}

struct Look { cpi: f64, fx: f64, short: f64, lift: f64, real: f64, war: bool, printed: bool, worst: String }
fn look(d: &GameData, w: &World, c: &Country) -> Look {
    let x = &c.econ.x;
    let mut v: Vec<(f64, f64, usize)> = (0..d.goods.len()).map(|g| { let k = x.dem[g] * c.econ.price[g]; (k, k * (1.0 - x.fill[g]).max(0.0), g) }).collect();
    let all = v.iter().map(|a| a.0).sum::<f64>().max(1e-12);
    let short = v.iter().map(|a| a.1).sum::<f64>() / all;
    let lift = v.iter().map(|a| a.0 * x.lift.get(a.2).copied().unwrap_or(0.0)).sum::<f64>() / all;
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let worst = v.iter().take(3).map(|a| format!("{} {:.0}%", d.goods[a.2].id, 100.0 * x.fill[a.2])).collect::<Vec<_>>().join(" ");
    let war = w.wars.iter().any(|k| k.until.is_none() && (k.attackers.contains(&c.id) || k.defenders.contains(&c.id)));
    Look { cpi: c.econ.m.cpi, fx: c.econ.m.fx, short, lift, real: c.econ.m.gdp_real, war, printed: x.printed > 0.0, worst }
}
fn blame(v: &[Look]) -> String {
    let n = v.len() - 1;
    let from = n.saturating_sub(24);
    let falls = |k: usize| (v[k].fx / v[k.saturating_sub(3)].fx).ln() > 0.1;
    let empty = |k: usize| v[k].short > v[from].short + 0.03;
    let slump = |k: usize| v[k].real < 0.95 * v[from].real;
    let signs: [(&str, Box<dyn Fn(usize) -> bool + '_>); 5] = [("war", Box::new(|k| v[k].war)), ("printing", Box::new(|k| v[k].printed)), ("currency", Box::new(falls)), ("shortage", Box::new(empty)), ("slump", Box::new(slump))];
    let mut found: Vec<(usize, &str)> = signs.iter().filter_map(|(k, f)| (from..=n).find(|i| f(*i)).map(|i| (n - i, *k))).collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    let year = n.saturating_sub(12);
    format!("prices {:+.0}% currency {:+.0}% output {:+.0}% short {:.0}% before {:.0}% premium {:.2} before {:.2} | {} | {}", 100.0 * (v[n].cpi / v[year].cpi - 1.0), 100.0 * (v[n].fx / v[year].fx - 1.0), 100.0 * (v[n].real / v[year].real - 1.0), 100.0 * v[n].short, 100.0 * v[from].short, v[n].lift, v[from].lift, found.iter().map(|(m, k)| format!("{k} -{m}")).collect::<Vec<_>>().join(", "), v[n].worst)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let start = std::env::var("NI_START").ok().and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = match std::env::var("NI_LOAD") { Ok(p) => Engine::load(data.clone(), ni_server::systems(), ni_server::brain(), &std::fs::read(p).expect("save")).expect("load"), Err(_) => ni_server::new_engine(data.clone(), seed, "en") };
    if std::env::var("NI_HEALTHY").is_ok() { e.world.plagues.ready = false; }
    let watch: Vec<CountryId> = args.get(3).map(|v| v.split(',').filter_map(|k| data.find_country(k)).collect()).unwrap_or_else(|| ["USA", "CHN", "JPN", "DEU", "GBR", "IND", "POL", "BRA"].iter().filter_map(|k| data.find_country(k)).collect());
    first(&e, &data);
    groups(&e, &data, start);
    let from = (e.world.date.0 - start * 12).max(0);
    let mut lap = Instant::now();
    let mut seen = BTreeMap::<String, f64>::new();
    let origin = e.world.date.plus(-(e.world.market.trace.len() as i32));
    let mut past: BTreeMap<CountryId, Vec<Look>> = BTreeMap::new();
    let mut moves: BTreeMap<CountryId, Vec<(Date, [f64; 6])>> = BTreeMap::new();
    for month in from..years * 12 {
        if month % 60 == 0 && let Ok(dir) = std::env::var("NI_SAVE") { std::fs::write(format!("{dir}/m{seed}_{:03}.sav", month / 12), e.save().expect("save")).expect("file"); }
        if month % 12 == 0 { for c in &mut e.world.countries { c.market.year = Default::default(); } }
        let before = e.world.date;
        e.step_month(&[]);
        e.check().expect("money");
        let now = e.world.date;
        for c in e.world.countries.iter().filter(|c| c.alive()) { past.entry(c.id).or_default().push(look(&data, &e.world, c)); }
        for x in e.world.events.iter().filter(|x| ["hyperinflation", "inflation_crisis"].contains(&x.key.as_str()) && x.date >= before) { for c in &x.countries { if let Some(v) = past.get(c) { println!("H {}-{:02} {} {}", x.date.year(), x.date.month(), e.world.country(*c).iso3, blame(v)); } } }
        for c in e.world.countries.iter().filter(|c| c.alive() && !c.market.list.is_empty()) { moves.entry(c.id).or_default().push((now, c.market.parts)); }
        if let Ok(k) = std::env::var("NI_PROBE") && month < k.parse::<i32>().unwrap_or(60) { probe(&e, &watch); }
        if month % 12 == 11 {
            for id in &watch {
                let c = e.world.country(*id);
                let Some(t) = track(c) else { continue };
                let n = t.real.len();
                let last = |v: &[f64]| v[n.saturating_sub(12)..].iter().sum::<f64>() * 100.0;
                let (m, x) = (&c.market, &c.market.mind);
                println!("M {} {:3} index {:9.1} | real return {:6.1} bond {:5.1} bill {:5.1} | cap/gdp {:4.0} pe {:5.1} dy {:4.1} vol {:4.1} turn {:4.2} | listed {:3} of {:3} ipo {:.0} out {:.0} buy {:.0} | margin {:4.2} foreign {:4.1} | news {:+.2} chart {:.2} real {:5.3}/{:5.3} premium {:5.3}/{:5.3} hedge {:4.3} lean {:+.2} calls {:.0} | growth {:4.1} infl {:4.1} unempl {:4.1} stake {:+.2}", c.iso3, month / 12 + 1, m.index, last(&t.real), last(&t.bond), last(&t.bill), t.cap[n] * 100.0, t.pe[n], t.dy[n] * 100.0, sd(&t.price[n.saturating_sub(12)..]) * 12f64.sqrt() * 100.0, t.turn[n.saturating_sub(11)..].iter().sum::<f64>(),
                    m.list.len(), c.firms.iter().filter(|f| !f.bankrupt).count(), m.ever.ipos, m.ever.delisted, m.ever.takeovers, t.lent[n] * 100.0, t.away[n] * 100.0, x.news, x.chart, x.real, x.usual, x.premium, x.normal, m.books[5].wealth / m.cap.max(1e-9), x.lean, m.ever.calls, c.econ.m.growth * 100.0, c.econ.m.inflation * 100.0, c.econ.m.unemployment * 100.0, c.econ.x.stake * 1200.0 / c.econ.m.gdp);
            }
            let w = &e.world;
            let mut idle: Vec<f64> = w.countries.iter().filter(|c| c.alive() && c.full()).map(|c| c.econ.m.unemployment * 100.0).collect();
            idle.sort_by(f64::total_cmp);
            let usd = |c: &Country, v: f64| v / c.econ.m.fx.max(1e-12);
            let cap: f64 = w.countries.iter().map(|c| usd(c, c.market.cap)).sum();
            let gdp: f64 = w.countries.iter().filter(|c| c.alive()).map(|c| usd(c, c.econ.m.gdp)).sum();
            let count = |k: &str| w.events.iter().filter(|x| x.key == k).count();
            let now = e.spent().clone();
            println!("W {:3} index {:8.1} cap/gdp {:4.0} fear {:.2} | median unemployment {:.1} defaults {} hyperinflations {} bankruptcies {} | {:.1} s: {}", month / 12 + 1, w.market.index, cap / gdp * 100.0, (w.market.fear * 48.0).sqrt(), idle[idle.len() / 2], count("default"), (count("hyperinflation") + count("inflation_crisis")), count("bankruptcy"), lap.elapsed().as_secs_f64(), now.iter().filter(|(k, _)| k.starts_with("market") || k.starts_with("economy")).map(|(k, v)| format!("{k} {:.2}", (v - seen.get(k).copied().unwrap_or(0.0)) / 1000.0)).collect::<Vec<_>>().join(" "));
            let wear = |mode: Mode| { let v = w.network.edges.iter().filter(|x| x.mode == mode && !x.closed).fold((0.0, 0.0), |a, x| (a.0 + x.damage * x.capacity, a.1 + x.capacity)); 100.0 * v.0 / v.1.max(1e-9) };
            println!("N {:3} damaged capacity %: road {:.2} rail {:.2} sea {:.2} oil {:.2} gas {:.2} power {:.2}, edges over a tenth {}", month / 12 + 1, wear(Mode::Road), wear(Mode::Rail), wear(Mode::Sea), wear(Mode::PipelineOil), wear(Mode::PipelineGas), wear(Mode::Power), w.network.edges.iter().filter(|x| x.damage > 0.1 && !x.closed).count());
            seen = now;
            lap = Instant::now();
        }
    }
    let w = &e.world;
    println!("\nsummary: seed {seed}, {} years from {start}", years);
    println!("real log return per year of shares, bonds, bills; volatility; autocorrelation of returns at 1 month and of absolute returns at 1, 6, 12 months; kurtosis; price to earnings and dividend yield at 5/50/95%; size against GDP at 5/50/95%");
    let mut rows: Vec<(f64, CountryId, Track)> = w.countries.iter().filter(|c| c.alive()).filter_map(|c| Some((c.market.cap / c.econ.m.fx.max(1e-12), c.id, track(c)?))).filter(|x| x.0 > 0.0).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let abs = |v: &[f64]| v.iter().map(|x| x.abs()).collect::<Vec<f64>>();
    for (_, id, t) in rows.iter().take(40) {
        let c = w.country(*id);
        let a = abs(&t.price);
        let q = |v: &[f64], k: f64| [0.05, 0.5, 0.95].map(|p| format!("{:.1}", mid(v, p) * k)).join("/");
        let decades: Vec<String> = t.real.chunks(120).filter(|c| c.len() == 120).zip(t.bond.chunks(120)).map(|(a, b)| format!("{:+.0}", (mean(a) - mean(b)) * 1200.0)).collect();
        println!("S {} shares {:5.1} bonds {:5.1} bills {:5.1} | vol {:4.1} ac1 {:+.2} abs {:+.2} {:+.2} {:+.2} kurt {:4.1} | pe {} dy {} cap {} | turnover {:.2} foreign {:.0} margin {:.2} | ipo {:.0} delisted {:.0} takeovers {:.0} (hostile {:.0}) issues {:.0} calls {:.0} | premium by decade {}", c.iso3, mean(&t.real) * 1200.0, mean(&t.bond) * 1200.0, mean(&t.bill) * 1200.0, sd(&t.price) * 12f64.sqrt() * 100.0,
            lag(&t.price, 1), lag(&a, 1), lag(&a, 6), lag(&a, 12), kurt(&t.price), q(&t.pe, 1.0), q(&t.dy, 100.0), q(&t.cap, 100.0), mean(&t.turn) * 12.0, mean(&t.away) * 100.0, mean(&t.lent) * 100.0, c.market.ever.ipos, c.market.ever.delisted, c.market.ever.takeovers, c.market.ever.hostile, c.market.ever.issues, c.market.ever.calls, decades.join(" "));
    }
    let pool = |name: &str, list: &[&(f64, CountryId, Track)]| {
        if list.is_empty() { return; }
        let m = |f: &dyn Fn(&Track) -> f64| mean(&list.iter().map(|x| f(&x.2)).collect::<Vec<_>>());
        let long = list.iter().map(|x| x.2.price.len() as f64 / 1200.0).sum::<f64>();
        let deep = list.iter().map(|x| falls(&x.2.real, origin).len()).sum::<usize>() as f64;
        let sum = |f: &dyn Fn(&ni_core::model::market::Counts) -> f64| list.iter().map(|x| f(&w.country(x.1).market.ever)).sum::<f64>() / (long * 100.0);
        println!("POOL {name} ({} markets, {:.0} market years): shares {:.1} bonds {:.1} bills {:.1} | vol {:.1} ac1 {:+.2} abs {:+.2} {:+.2} {:+.2} kurt {:.1} | pe {:.1}/{:.1}/{:.1} dy {:.1}/{:.1}/{:.1} | falls of a third per century {:.1} | turnover {:.2} foreign {:.0} margin {:.2} | per market and year: ipo {:.2} delisted {:.2} takeovers {:.2} issues {:.2} calls {:.2}", list.len(), long * 100.0, m(&|t| mean(&t.real) * 1200.0), m(&|t| mean(&t.bond) * 1200.0), m(&|t| mean(&t.bill) * 1200.0), m(&|t| sd(&t.price) * 12f64.sqrt() * 100.0), m(&|t| lag(&t.price, 1)), m(&|t| lag(&abs(&t.price), 1)), m(&|t| lag(&abs(&t.price), 6)), m(&|t| lag(&abs(&t.price), 12)), m(&|t| kurt(&t.price)),
            m(&|t| mid(&t.pe, 0.05)), m(&|t| mid(&t.pe, 0.5)), m(&|t| mid(&t.pe, 0.95)), m(&|t| mid(&t.dy, 0.05) * 100.0), m(&|t| mid(&t.dy, 0.5) * 100.0), m(&|t| mid(&t.dy, 0.95) * 100.0), deep / long, m(&|t| mean(&t.turn) * 12.0), m(&|t| mean(&t.away) * 100.0), m(&|t| mean(&t.lent) * 100.0), sum(&|c| c.ipos), sum(&|c| c.delisted), sum(&|c| c.takeovers), sum(&|c| c.issues), sum(&|c| c.calls));
    };
    println!();
    let rich = |id: &CountryId| { let c = w.country(*id); c.econ.m.gdp / c.econ.m.fx.max(1e-12) / c.population().max(1e-9) > 25.0 };
    let (a, b): (Vec<_>, Vec<_>) = rows.iter().take(40).partition(|x| rich(&x.1));
    pool("large rich", &a.iter().take(12).copied().collect::<Vec<_>>());
    pool("other rich", &a.iter().skip(12).copied().collect::<Vec<_>>());
    pool("poorer", &b);
    println!("\nfalls of a third or more from a real peak (peak, trough, depth)");
    for (_, id, t) in rows.iter().take(16) { println!("F {}: {}", w.country(*id).iso3, falls(&t.real, origin).iter().map(|(a, b, d)| {
        let mut why = [0.0; 6];
        for (at, p) in moves.get(id).into_iter().flatten().filter(|x| x.0 > *a && x.0 <= *b) { let _ = at; for (s, v) in why.iter_mut().zip(p) { *s += v; } }
        let mut list: Vec<(&str, f64)> = ni_market::belief::PART.iter().copied().zip(why).collect();
        list.sort_by(|x, y| x.1.total_cmp(&y.1));
        format!("{}-{:02} to {}-{:02} {:.0}% ({} {:+.2}, {} {:+.2})", a.year(), a.month(), b.year(), b.month(), d * 100.0, list[0].0, list[0].1, list[1].0, list[1].1)
    }).collect::<Vec<_>>().join(", ")); }
    let main: Vec<&Track> = rows.iter().take(12).map(|x| &x.2).collect();
    if main.len() > 2 {
        let n = main.iter().map(|t| t.price.len()).min().unwrap_or(0);
        let world: Vec<f64> = (0..n).map(|i| mean(&main.iter().map(|t| t.price[t.price.len() - n + i]).collect::<Vec<_>>())).collect();
        let edge = mid(&world, 0.1);
        let pick = |t: &Track, bad: Option<bool>| -> Vec<f64> { (0..n).filter(|i| bad.is_none_or(|b| (world[*i] <= edge) == b)).map(|i| t.price[t.price.len() - n + i]).collect() };
        let pair = |bad: Option<bool>| { let mut v = vec![]; for a in 0..main.len() { for b in 0..a { v.push(corr(&pick(main[a], bad), &pick(main[b], bad))); } } mean(&v) };
        let stir: Vec<f64> = (0..n).map(|i| { let v = &world[i.saturating_sub(5)..(i + 6).min(n)]; mean(&v.iter().map(|x| x * x).collect::<Vec<_>>()) }).collect();
        let wild = mid(&stir, 0.8);
        let part = |t: &Track, on: bool| -> Vec<f64> { (0..n).filter(|i| (stir[*i] >= wild) == on).map(|i| t.price[t.price.len() - n + i]).collect() };
        let stretch = |on: bool| { let mut v = vec![]; for a in 0..main.len() { for b in 0..a { v.push(corr(&part(main[a], on), &part(main[b], on))); } } mean(&v) };
        let same = mean(&(0..n).filter(|i| world[*i] <= edge).map(|i| main.iter().filter(|t| t.price[t.price.len() - n + i] < 0.0).count() as f64 / main.len() as f64).collect::<Vec<_>>());
        let lead: Vec<f64> = (0..main.len()).flat_map(|a| (0..a).map(move |b| (a, b))).map(|(a, b)| { let year = |t: &Track| t.price.chunks(12).map(|c| c.iter().sum::<f64>()).collect::<Vec<f64>>(); corr(&year(main[a]), &year(main[b])) }).collect();
        println!("\ncorrelation of 12 main markets: all months {:.2}, calm {:.2}, the worst tenth {:.2}, markets falling together then {:.2}, yearly {:.2}; quiet stretches {:.2}, the wildest fifth {:.2}", pair(None), pair(Some(false)), pair(Some(true)), same, mean(&lead), stretch(false), stretch(true));
    }
    let mut dear: BTreeMap<CountryId, Vec<i32>> = BTreeMap::new();
    for x in w.events.iter().filter(|x| ["hyperinflation", "inflation_crisis"].contains(&x.key.as_str())) { for c in &x.countries { dear.entry(*c).or_default().push(x.date.year()); } }
    println!("hyperinflations: {}", dear.iter().map(|(c, v)| { let c = w.country(*c); format!("{} {:?} ({} listed, cap/gdp {:.0}, foreign {:.0}%)", c.iso3, v, c.market.list.len(), c.market.cap / c.econ.m.gdp.max(1e-9) * 100.0, c.market.trace.last().map_or(0.0, |t| t[6] * 100.0)) }).collect::<Vec<_>>().join(", "));
    let mut marks: Vec<f64> = w.countries.iter().flat_map(|c| c.market.list.iter().map(|l| l.rating)).collect();
    marks.sort_by(f64::total_cmp);
    if !marks.is_empty() { println!("rating scores, every tenth: {}", (0..=10).map(|k| format!("{:.2}", marks[(marks.len() - 1) * k / 10])).collect::<Vec<_>>().join(" ")); }
    let mut grades: BTreeMap<&str, usize> = BTreeMap::new();
    for v in &marks { *grades.entry(ni_market::view::grade(ni_market::rules::rules(&e.data), *v)).or_default() += 1; }
    println!("ratings: {}", ["AAA", "AA", "A", "BBB", "BB", "B", "CCC", "D"].iter().map(|g| format!("{g} {:.0}%", grades.get(g).copied().unwrap_or(0) as f64 * 100.0 / marks.len().max(1) as f64)).collect::<Vec<_>>().join(", "));
    let mut broke: BTreeMap<CountryId, Vec<i32>> = BTreeMap::new();
    for x in w.events.iter().filter(|x| x.key == "default") { for c in x.countries.first() { broke.entry(*c).or_default().push(x.date.year()); } }
    let table = data.extra("economy/exchanges.json").unwrap_or_default();
    for traded in [true, false] {
        let list: Vec<_> = broke.iter().filter(|(c, _)| table.get(start.to_string()).is_some_and(|t| t.get(&w.country(**c).iso3).is_some()) == traded).collect();
        println!("defaults of states {} an exchange: {} in {} states: {}", if traded { "with" } else { "without" }, list.iter().map(|x| x.1.len()).sum::<usize>(), list.len(), list.iter().map(|(c, v)| format!("{} {:?}", w.country(**c).iso3, v)).collect::<Vec<_>>().join(", "));
    }
    let spent = e.spent();
    println!("market time per year {:.2} s", spent.iter().filter(|(k, _)| k.starts_with("market")).map(|x| x.1).sum::<f64>() / 1000.0 / ((years * 12 - from) as f64 / 12.0).max(1e-9));
}
