use ni_core::prelude::*;
use std::sync::Arc;

struct Case { siege: f64, risk: Option<(&'static str, Peril, f64, f64, f64, f64)>, id: &'static str, edges: Vec<(&'static str, &'static str)>, ports: Vec<&'static str>, make: Vec<(&'static str, &'static [&'static str], f64)>, months: usize }

const WORLD: &[&str] = &[];
const GULF: &[&str] = &["SAU", "ARE", "KWT", "IRQ", "QAT", "BHR"];

fn cases() -> Vec<Case> {
    let c = |id, edges, ports, make, months| Case { siege: 0.0, risk: None, id, edges, ports, make, months };
    vec![
        c("hormuz3", vec![("gulf", "arabian")], vec![], vec![], 3),
        c("hormuz12", vec![("gulf", "arabian")], vec![], vec![], 12),
        c("suez", vec![("eastmed", "redsea")], vec![], vec![], 1),
        c("redsea", vec![("redsea", "arabian")], vec![], vec![], 12),
        c("malacca", vec![("malacca", "scs")], vec![], vec![], 6),
        c("taiwan", vec![], vec!["TWN"], vec![], 9),
        c("blacksea", vec![], vec!["UKR"], vec![], 5),
        c("oil73", vec![], vec![], vec![("oil_extraction", WORLD, 0.925)], 6),
        c("oil79", vec![], vec![], vec![("oil_extraction", WORLD, 0.96)], 12),
        c("oil90", vec![], vec![], vec![("oil_extraction", WORLD, 0.912)], 3),
        Case { siege: 1.0, ..c("siege", vec![], vec!["TWN"], vec![], 9) },
        Case { siege: 0.5, ..c("quarantine", vec![], vec!["TWN"], vec![], 9) },
        c("leading60x9", vec![], vec![], vec![("advanced_chip_ind", WORLD, 0.4)], 9),
        c("tools80x18", vec![], vec![], vec![("chip_tools_ind", WORLD, 0.2)], 18),
        c("chips10x6", vec![], vec![], vec![("chip_ind", WORLD, 0.9), ("advanced_chip_ind", WORLD, 0.9)], 6),
        c("chips30x6", vec![], vec![], vec![("chip_ind", WORLD, 0.7), ("advanced_chip_ind", WORLD, 0.7)], 6),
        c("chips60x6", vec![], vec![], vec![("chip_ind", WORLD, 0.4), ("advanced_chip_ind", WORLD, 0.4)], 6),
        c("chips10x18", vec![], vec![], vec![("chip_ind", WORLD, 0.9), ("advanced_chip_ind", WORLD, 0.9)], 18),
        c("chips30x18", vec![], vec![], vec![("chip_ind", WORLD, 0.7), ("advanced_chip_ind", WORLD, 0.7)], 18),
        c("chips60x18", vec![], vec![], vec![("chip_ind", WORLD, 0.4), ("advanced_chip_ind", WORLD, 0.4)], 18),
        Case { risk: Some(("redsea", Peril::Raid, 22.0, 0.05, 0.0, 30.0)), ..c("houthis", vec![], vec![], vec![], 24) },
        Case { risk: Some(("arabian", Peril::Piracy, 2.3, 0.02, 5.0, 150.0)), ..c("somalia", vec![], vec![], vec![], 24) },
        c("gulfoil", vec![], vec![], vec![("oil_extraction", GULF, 0.4)], 6),
    ]
}

const GOODS: [&str; 16] = ["crude_oil", "motor_fuels", "natural_gas", "cereals", "processed_food", "semiconductors", "consumer_electronics", "computers", "cars", "vehicle_parts", "machinery", "medical_equipment", "freight", "steel", "advanced_chips", "chip_equipment"];
const MAKERS: [&str; 10] = ["oil_extraction", "chip_ind", "advanced_chip_ind", "chip_tools_ind", "electronics_ind", "car_ind", "parts_ind", "machinery_ind", "electrical_ind", "arms_ind"];
const SHARES: [&str; 12] = ["chip_ind", "advanced_chip_ind", "chip_tools_ind", "electronics_ind", "car_ind", "machinery_ind", "oil_extraction", "oil_refining", "freight_ind", "passenger_ind", "finance_ind", "software_ind"];
const LANDS: [&str; 10] = ["USA", "DEU", "JPN", "KOR", "CHN", "IND", "TWN", "SAU", "EGY", "POL"];

struct Shot { price: Vec<f64>, home: Vec<Vec<f64>>, cpi: Vec<f64>, gdp: Vec<f64>, out: Vec<f64>, world: f64, inflation: f64, edges: Vec<f64>, stock: Vec<Vec<f64>>, sent: Vec<f64>, floor: Vec<f64>, index: Vec<f64> }

fn shot(e: &Engine, d: &GameData, goods: &[usize], makers: &[usize], lands: &[CountryId], ways: &[usize]) -> Shot {
    let w = &e.world;
    let real = |c: &Country| c.econ.x.gdp_real_months.last().copied().unwrap_or(0.0);
    let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx.max(1e-12);
    let size: f64 = w.countries.iter().map(usd).sum();
    let mean = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) * usd(c)).sum::<f64>() / size;
    let deflated = |c: &Country, g: usize| c.econ.price[g] / c.econ.x.price0[g].max(1e-12) / c.econ.m.cpi;
    let base = |c: &Country| d.countries[c.id.i()].ind("gdp_musd").max(0.0);
    let all: f64 = w.countries.iter().map(base).sum();
    Shot {
        price: goods.iter().map(|g| mean(&|c| deflated(c, *g))).collect(),
        home: lands.iter().map(|c| goods.iter().map(|g| deflated(w.country(*c), *g)).collect()).collect(),
        cpi: lands.iter().map(|c| w.country(*c).econ.m.cpi).collect(),
        gdp: lands.iter().map(|c| real(w.country(*c))).collect(),
        out: makers.iter().map(|i| w.countries.iter().map(|c| c.econ.x.output[*i]).sum()).collect(),
        world: w.countries.iter().map(|c| real(c) / c.econ.x.gdp0.max(1e-9) * base(c)).sum::<f64>() / all,
        inflation: mean(&|c| c.econ.m.cpi.ln()).exp(),
        edges: ways.iter().map(|i| { let x = &w.network.edges[*i]; x.load * x.capacity }).collect(),
        stock: lands.iter().map(|c| { let c = w.country(*c); goods.iter().map(|g| { let x = &c.econ.x; c.regions.iter().map(|r| r.econ.stock[*g]).sum::<f64>() / (x.dem[*g] + x.dem_ex[*g]).max(1e-12) }).collect() }).collect(),
        floor: SHARES.iter().map(|k| w.countries.iter().map(|c| c.market.list.iter().filter(|l| d.industries[c.firms[l.firm as usize].industry.i()].id == *k).map(|l| l.last).sum::<f64>() / c.econ.m.fx.max(1e-12)).sum()).collect(),
        index: lands.iter().map(|c| { let c = w.country(*c); c.market.total / c.econ.m.cpi.max(1e-9) }).collect(),
        sent: goods.iter().map(|g| w.countries.iter().map(|c| c.econ.x.import_qty[*g]).sum()).collect(),
    }
}

fn why(w: &World, d: &GameData) {
    let Ok(list) = std::env::var("NI_WHY") else { return };
    let month = w.date.0 - 24324;
    if month % 3 != 0 { return; }
    let n = w.network.regions as usize;
    let spot = |x: u16| if (x as usize) < n { d.regions[x as usize].id.clone() } else { d.network.basins[x as usize - n].id.clone() };
    let line = |i: usize| { let e = &w.network.edges[i]; format!("{}~{} {:?} load {:.2} cap {:.0} queue {:.0} dmg {:.2}", spot(e.a), spot(e.b), e.mode, e.load, e.capacity, w.lanes.queue.get(i).copied().unwrap_or(0.0), e.damage) };
    let mut full: Vec<usize> = (0..w.network.edges.len()).filter(|i| w.network.edges[*i].load > 1.0 && !w.network.edges[*i].closed).collect();
    full.sort_by(|a, b| { let v = |i: &usize| { let e = &w.network.edges[*i]; e.load * e.capacity }; v(b).total_cmp(&v(a)) });
    let (mut held, mut all) = (0.0, 0.0);
    for r in &w.trade.routes { held += r.value * (1.0 - r.open); all += r.value; }
    println!("Y {month} overfull {} | value on choked routes {:.1}% | {}", full.len(), 100.0 * held / all.max(1e-9), full.iter().take(8).map(|i| line(*i)).collect::<Vec<_>>().join("; "));
    for iso in list.split(',') {
        let Some(c) = d.find_country(iso).map(|c| w.country(c)) else { continue };
        let x = &c.econ.x;
        let mut v: Vec<(f64, usize)> = (0..d.goods.len()).map(|g| ((1.0 - x.fill[g]) * x.dem[g], g)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let real = |g: usize| c.econ.price[g] / x.price0[g].max(1e-9) / c.econ.m.cpi.max(1e-9);
        let mut dear: Vec<usize> = (0..d.goods.len()).filter(|g| x.dem[*g] > 1.0).collect();
        dear.sort_by(|a, b| real(*b).total_cmp(&real(*a)));
        let mut choke: Vec<&Route> = w.trade.routes.iter().filter(|r| r.to == c.id && r.open < 0.95 && r.load > 0.0).collect();
        choke.sort_by(|a, b| (b.value * (1.0 - b.open)).total_cmp(&(a.value * (1.0 - a.open))));
        println!("Y {month} {iso} gdp {:.3} jobless {:.1} cpi {:.2} fx {:.2} rate {:.3} | short {} | dear {} | choked {}", x.gdp_real_months.last().copied().unwrap_or(0.0) * 12.0 / x.gdp0.max(1e-9), c.econ.m.unemployment * 100.0, c.econ.m.cpi, c.econ.m.fx, c.econ.m.policy_rate,
            v.iter().take(6).map(|(_, g)| format!("{} {:.2}", d.goods[*g].id, x.fill[*g])).collect::<Vec<_>>().join(" "),
            dear.iter().take(5).map(|g| format!("{} {:.2} (lift {:.2})", d.goods[*g].id, real(*g), x.lift.get(*g).copied().unwrap_or(0.0))).collect::<Vec<_>>().join(" "),
            choke.iter().take(4).map(|r| { let i = r.edges.iter().max_by(|a, b| w.network.edges[**a as usize].load.total_cmp(&w.network.edges[**b as usize].load)); format!("{} {:?} {:.2} at {}", w.country(r.from).iso3, r.cargo, r.open, i.map_or(String::new(), |i| line(*i as usize))) }).collect::<Vec<_>>().join("; "));
    }
}

fn trail(w: &World, d: &GameData) {
    let Ok(list) = std::env::var("NI_TRACE") else { return };
    let mut it = list.split(':');
    let (Some(who), Some(g)) = (it.next(), it.next().and_then(|g| d.find_good(g))) else { return };
    let g = g.i();
    for iso in who.split(',') {
        let Some(c) = d.find_country(iso).map(|c| w.country(c)) else { continue };
        let x = &c.econ.x;
        let cpi = c.econ.m.cpi.max(1e-9);
        let v = |v: &Vec<f64>| v.get(g).copied().unwrap_or(0.0);
        let stock: f64 = c.regions.iter().map(|r| r.econ.stock[g]).sum();
        let need = (x.dem[g] + x.dem_ex[g]).max(1e-9);
        println!("T {} {iso} real {:.2} home {:.2} landed {:.2} | lift {:.2} rise {:.2} short {:.3} | weeks {:.1} import/need {:.2} order/need {:.2} made/need {:.2} fill {:.2} | fx {:.3} cpi {:.2} | {}", w.date.0 - 24324, c.econ.price[g] / x.price0[g] / cpi, x.pd[g] / x.price0[g] / cpi, x.landed[g] / x.price0[g] / cpi, v(&x.lift), v(&x.rise), v(&x.short), stock / need, x.import_qty[g] / need, x.order[g] / need, d.industries.iter().enumerate().map(|(i, k)| k.outputs.iter().position(|o| o.0.i() == g).map_or(0.0, |q| x.output[i] * x.mix[i][q])).sum::<f64>() / need, x.fill[g], c.econ.m.fx, cpi, w.trade.shares[c.id.i()][g].iter().filter(|s| s.1 > 0.08).map(|s| { let r = w.trade.routes.iter().filter(|r| r.from == s.0 && r.to == c.id && r.cargo == Cargo::Liquid).map(|r| format!("{:.2}/{:.1}", r.open, r.late)).collect::<Vec<_>>().join(";"); format!("{} {:.2} {r}", w.country(s.0).iso3, s.1) }).collect::<Vec<_>>().join(", "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let months: usize = args.get(1).map_or(24, |v| v.parse().expect("months"));
    let pick: Vec<String> = args.get(2).map(|v| v.split(',').map(String::from).collect()).unwrap_or_default();
    let data = Arc::new(GameData::load_start(&GameData::locate(), std::env::var("NI_START").ok().and_then(|v| v.parse().ok()).unwrap_or(2027)).expect("data"));
    let names: Vec<&str> = GOODS.iter().copied().filter(|g| data.find_good(g).is_some()).collect();
    let goods: Vec<usize> = names.iter().map(|g| data.good(g).i()).collect();
    let plants: Vec<&str> = MAKERS.iter().copied().filter(|g| data.find_industry(g).is_some()).collect();
    let makers: Vec<usize> = plants.iter().map(|g| data.industry(g).i()).collect();
    let lands: Vec<CountryId> = LANDS.iter().filter_map(|c| data.find_country(c)).collect();
    let basins: Vec<String> = data.network.basins.iter().map(|b| b.id.clone()).collect();
    let full = std::env::var("NI_FULL").is_ok();
    let build = || Engine::new(data.clone(), if full { ni_server::systems() } else { vec![Box::new(ni_economy::Economy)] }, Box::new(Idle), 7, "pl");
    let first = build();
    let regions = first.world.network.regions as usize;
    let node = |s: &str| basins.iter().position(|b| b == s).map(|k| (k + regions) as u16);
    let edge = |a: &str, b: &str| { let (Some(a), Some(b)) = (node(a), node(b)) else { return None }; first.world.network.edges.iter().position(|e| e.mode == Mode::Sea && ((e.a, e.b) == (a, b) || (e.a, e.b) == (b, a))) };
    let gates = [("eastmed", "redsea"), ("redsea", "arabian"), ("gulf", "arabian"), ("malacca", "scs"), ("scs", "ecs"), ("satl", "swindian"), ("caribbean", "camerica")];
    let ways: Vec<usize> = gates.iter().filter_map(|g| edge(g.0, g.1)).collect();
    println!("gates found: {}", ways.len());
    let look = |e: &Engine| shot(e, &data, &goods, &makers, &lands, &ways);
    let mut calm = build();
    let t = std::time::Instant::now();
    let mut steady: Vec<Vec<f64>> = vec![];
    let mut rates: Vec<[f64; 2]> = vec![];
    let well = data.industry("oil_extraction").i();
    let wells = |w: &World| -> Vec<(f64, f64)> { w.countries.iter().map(|c| (c.econ.x.output.get(well).copied().unwrap_or(0.0), c.econ.plants.iter().filter(|p| p.industry.i() == well).map(|p| p.capacity).sum())).collect() };
    let mut dug: Vec<Vec<(f64, f64)>> = vec![];
    let quiet: Vec<Shot> = (0..months).map(|_| { calm.step_month(&[]); let mut v = vec![0.0; calm.world.network.edges.len()]; for r in &calm.world.trade.routes { for i in &r.edges { v[*i as usize] += r.load * 48.0 / 1000.0; } } steady.push(v); dug.push(wells(&calm.world)); rates.push([calm.world.lanes.fleets[0].rate, calm.world.lanes.fleets[1].rate]); trail(&calm.world, &data); why(&calm.world, &data); look(&calm) }).collect();
    println!("calm run: {:.1} s for {months} months", t.elapsed().as_secs_f64());
    let pace = |f: &dyn Fn(&Shot) -> f64| { let v = quiet.iter().map(f).collect::<Vec<_>>(); (0..months).filter(|m| m % 6 == 5).map(|m| format!("{:.3}", v[m] / v[0])).collect::<Vec<_>>().join(" ") };
    println!("calm world product {} | {}", pace(&|s| s.world), LANDS.iter().enumerate().map(|(i, n)| format!("{n} {}", pace(&|s| s.gdp[i]))).collect::<Vec<_>>().join(" | "));
    println!("calm prices of goods at the end {}", names.iter().enumerate().map(|(i, n)| format!("{n} {:.2}", quiet[months - 1].price[i])).collect::<Vec<_>>().join(" "));
    println!("calm flows Mt/year: {}", gates.iter().zip(&quiet[months.min(3) - 1].edges).map(|(g, v)| format!("{}-{} {v:.0}", g.0, g.1)).collect::<Vec<_>>().join(", "));
    println!("goods: {}", names.join(" "));
    println!("tonnage scale {:.2}", first.world.lanes.scale);
    for (k, class) in [("general", Cargo::General), ("liquid", Cargo::Liquid), ("lng", Cargo::Lng)] {
        let list: Vec<&Route> = calm.world.trade.routes.iter().filter(|r| r.cargo == class && r.edges.iter().any(|e| calm.world.network.edges[*e as usize].mode == Mode::Sea)).collect();
        let sum = |on: &dyn Fn(&Route) -> bool| list.iter().filter(|r| on(r)).map(|r| r.load * 48.0 / 1000.0).sum::<f64>();
        println!("sea {k} {:.0} Mt a year, {}", sum(&|_| true), gates.iter().zip(&ways).map(|(g, i)| format!("{} {:.0}", g.0, sum(&|r| r.edges.contains(&(*i as u32))))).collect::<Vec<_>>().join(" "));
    }
    for g in ["semiconductors", "advanced_chips", "chip_equipment"] {
        let Some(g) = data.find_good(g) else { continue };
        let mut v: Vec<(f64, &str)> = first.world.countries.iter().map(|c| (data.industries.iter().enumerate().map(|(i, x)| x.outputs.iter().position(|o| o.0 == g).map_or(0.0, |k| c.econ.x.output[i] * c.econ.x.mix[i][k])).sum::<f64>(), c.iso3.as_str())).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let all: f64 = v.iter().map(|x| x.0).sum();
        println!("made {}: {:.0} bn a year, {}", data.goods[g.i()].id, all * 48.0 / 1000.0, v.iter().take(8).map(|x| format!("{} {:.1}", x.1, 100.0 * x.0 / all)).collect::<Vec<_>>().join(" "));
    }
    for k in cases() {
        if !pick.is_empty() && !pick.iter().any(|p| p == k.id) { continue; }
        let mut e = build();
        let mut shut: Vec<usize> = k.edges.iter().filter_map(|x| edge(x.0, x.1)).collect();
        for iso in &k.ports { let Some(c) = data.find_country(iso) else { continue }; shut.extend(e.world.network.edges.iter().enumerate().filter(|(_, x)| x.mode == Mode::Sea && [x.a, x.b].iter().any(|v| (*v as usize) < regions && e.world.region_loc[*v as usize].0 == c)).map(|x| x.0)); }
        let list: Vec<(usize, Vec<bool>, f64)> = k.make.iter().filter_map(|(i, who, f)| Some((data.find_industry(i)?.i(), e.world.countries.iter().map(|c| who.is_empty() || who.contains(&c.iso3.as_str())).collect(), *f))).collect();
        let scale = |e: &mut Engine, back: bool| for (i, who, f) in &list { for (c, on) in e.world.countries.iter_mut().zip(who) { if *on { for p in c.econ.plants.iter_mut().filter(|p| p.industry.i() == *i) { p.capacity *= if back { 1.0 / f } else { *f }; } } } };
        println!("== {} ({} months, {} edges)", k.id, k.months, shut.len());
        for m in 0..months {
            if k.siege > 0.0 && m < k.months { let since = e.world.date; for i in &shut { e.world.endanger(Danger { stop: k.siege, days: 10.0, ..Danger::new(LaneSpot::Edge(*i as u32), Peril::Blockade, None, since) }); } }
            if m < k.months && k.siege <= 0.0 { for i in &shut { e.world.network.edges[*i].damage = 0.96; } }
            if m == 0 { scale(&mut e, false); }
            if let Some((sea, kind, hits, loss, ransom, days)) = k.risk && m < k.months { let n = node(sea).expect("sea"); let since = e.world.date; let hits = if k.id == "houthis" && m < 2 { 44.0 } else { hits }; e.world.endanger(Danger { hits, loss, ransom, days, ..Danger::new(LaneSpot::Node(n), kind, None, since) }); }
            if m == k.months { for i in &shut { e.world.network.edges[*i].damage = 0.0; } scale(&mut e, true); }
            e.step_month(&[]);
            why(&e.world, &data); trail(&e.world, &data);
            if !(m < 4 || m % 3 == 2) { continue; }
            let (a, b) = (&quiet[m], look(&e));
            let pct = |x: f64, y: f64| format!("{:+.1}", (y / x.max(1e-12) - 1.0) * 100.0);
            println!(" month {:2} world product {} prices {} | shipped {}", m + 1, pct(a.world, b.world), pct(a.inflation, b.inflation), names.iter().enumerate().filter(|(_, n)| ["crude_oil", "natural_gas", "cereals", "semiconductors", "cars"].contains(n)).map(|(i, n)| format!("{n} {}", pct(a.sent[i], b.sent[i]))).collect::<Vec<_>>().join(" "));
            println!("    price  {}", names.iter().enumerate().map(|(i, n)| format!("{n} {}", pct(a.price[i], b.price[i]))).collect::<Vec<_>>().join(" "));
            println!("    output {}", plants.iter().enumerate().map(|(i, n)| format!("{n} {}", pct(a.out[i], b.out[i]))).collect::<Vec<_>>().join(" "));
            if full {
                println!("    shares {}", SHARES.iter().enumerate().filter(|(i, _)| a.floor[*i] > 0.0).map(|(i, n)| format!("{n} {}", pct(a.floor[i], b.floor[i]))).collect::<Vec<_>>().join(" "));
                println!("    index  {}", LANDS.iter().enumerate().filter(|(i, _)| a.index[*i] > 0.0).map(|(i, n)| format!("{n} {}", pct(a.index[i], b.index[i]))).collect::<Vec<_>>().join(" "));
            }
            println!("    gates  {}", gates.iter().zip(a.edges.iter().zip(&b.edges)).map(|(g, (x, y))| format!("{}-{} {}", g.0, g.1, pct(*x, *y))).collect::<Vec<_>>().join(" "));
            println!("    lanes  rates {} {} | {}", pct(rates[m][0], e.world.lanes.fleets[0].rate), pct(rates[m][1], e.world.lanes.fleets[1].rate), ways.iter().zip(gates.iter()).map(|(i, g)| { let t = e.world.traffic(*i as u32); format!("{} ships {:.0} of {:.0} premium {:.2}% queue {:.0}", g.0, t.ships, t.usual, t.premium * 100.0, e.world.lanes.queue.get(*i).copied().unwrap_or(0.0)) }).collect::<Vec<_>>().join(", "));
            if m % 6 == 2 {
                let (x, y) = (&dug[m], wells(&e.world));
                let all: f64 = x.iter().map(|v| v.0).sum();
                let mut list: Vec<usize> = (0..x.len()).collect();
                list.sort_by(|a, b| (y[*b].0 - x[*b].0).abs().total_cmp(&(y[*a].0 - x[*a].0).abs()));
                println!("    wells  {}", list.iter().take(14).map(|i| format!("{} {:.1}{:+.1} cap{:+.0}", data.countries[*i].iso3, 100.0 * x[*i].0 / all, 100.0 * (y[*i].0 - x[*i].0) / all, 100.0 * (y[*i].1 / x[*i].1.max(1e-9) - 1.0))).collect::<Vec<_>>().join(", "));
            }
            if m == 2 || m == 5 {
                let flow = |e: &Engine| { let mut v = vec![0.0; e.world.network.edges.len()]; for r in &e.world.trade.routes { for i in &r.edges { v[*i as usize] += r.load * 48.0 / 1000.0; } } v };
                let (x, y) = (&steady[m], flow(&e));
                let spot = |n: u16| if (n as usize) < regions { data.regions[n as usize].id.clone() } else { basins[n as usize - regions].clone() };
                let mut list: Vec<usize> = (0..y.len().min(x.len())).collect();
                list.sort_by(|a, b| (y[*b] - x[*b]).abs().total_cmp(&(y[*a] - x[*a]).abs()));
                println!("    moved  {}", list.iter().take(16).map(|i| { let q = &e.world.network.edges[*i]; format!("{}~{} {:?} {:.0}>{:.0}", spot(q.a), spot(q.b), q.mode, x[*i], y[*i]) }).collect::<Vec<_>>().join(", "));
                let sum = |v: &[f64], mode: Mode, far: bool| e.world.network.edges.iter().zip(v).filter(|(q, _)| q.mode == mode).map(|(q, f)| if far { f * q.km / 1000.0 } else { *f }).sum::<f64>();
                println!("    modes  {}", [Mode::Sea, Mode::Rail, Mode::Road, Mode::PipelineOil].iter().map(|k| format!("{k:?} Gt km {:.0}>{:.0}", sum(x, *k, true), sum(&y, *k, true))).collect::<Vec<_>>().join(", "));
            }
            println!("    lands  {}", lands.iter().enumerate().map(|(i, c)| format!("{} gdp {} cpi {} oil {} chips {} (weeks oil {:.1} chips {:.1})", data.countries[c.i()].iso3, pct(a.gdp[i], b.gdp[i]), pct(a.cpi[i], b.cpi[i]), pct(a.home[i][0], b.home[i][0]), names.iter().position(|n| *n == "semiconductors").map_or(String::new(), |g| pct(a.home[i][g], b.home[i][g])), b.stock[i][0], names.iter().position(|n| *n == "semiconductors").map_or(0.0, |g| b.stock[i][g]))).collect::<Vec<_>>().join("; "));
        }
    }
}
