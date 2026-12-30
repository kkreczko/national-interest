use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    unsafe { std::env::set_var("NI_SOUND", "1") };
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    if std::env::var("NI_HEALTHY").is_ok() { e.world.plagues.ready = false; }
    let from = std::env::var("NI_LOAD").ok().map_or(0, |path| { e = Engine::load(data.clone(), ni_server::systems(), ni_server::brain(), &std::fs::read(path).expect("save")).expect("load"); (e.world.date.0 - data.start * 12).max(0) });
    e.paranoid = true;
    let t = std::time::Instant::now();
    let mut real0: Vec<f64> = vec![];
    let mut peak = BTreeMap::<usize, f64>::new();
    let start: Vec<(f64, f64)> = e.world.countries.iter().map(|c| (c.econ.m.gdp_real, c.econ.m.debt / c.econ.m.gdp)).collect();
    let watch: Vec<CountryId> = args.get(3).map(|v| v.split(',').filter_map(|k| data.find_country(k)).collect()).unwrap_or_default();
    let price0 = e.world.trade.world_price.clone();
    let mut lap = std::time::Instant::now();
    let mut seen = BTreeMap::<String, f64>::new();
    for month in from..years * 12 {
        if month % 60 == 0 && let Ok(dir) = std::env::var("NI_SAVE") { std::fs::write(format!("{dir}/s{seed}_{:02}.sav", month / 12), e.save().expect("save")).expect("file"); }
        if month % 6 == 0 {
            for id in &watch {
                let c = e.world.country(*id);
                let p = &c.politics;
                let n = c.population().max(1e-9);
                let mean = |f: &dyn Fn(&Region, &Group) -> f64| c.regions.iter().flat_map(|r| r.groups.iter().map(move |g| f(r, g) * g.size)).sum::<f64>() / c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| g.size).sum::<f64>().max(1e-9);
                let unrest = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / n;
                let why = |k: &str| { let mut v: Vec<(String, f64)> = p.anchors.iter().filter(|(a, _)| a.starts_with(k) && !a.ends_with("/base") && !a.ends_with("/last")).map(|(a, b)| (a.trim_start_matches(k).trim_start_matches("why.").to_string(), *b)).collect(); v.sort_by(|a, b| a.0.cmp(&b.0)); v.iter().map(|(a, b)| format!("{a} {b:+.3}")).collect::<Vec<_>>().join(" ") };
                println!("{} month {:3} stab {:.2} legit {:.2} approval {:.2} trust {:.2} revolt {:.3} radicalism {:.3} mood {:+.3} strikes {:.2} | unempl {:.1} infl {:.1} growth {:.1}", c.iso3, month, p.stability, p.legitimacy, p.approval, c.society.trust, unrest, mean(&|_, g| g.radicalism), mean(&|_, g| g.mood), c.society.strikes, c.econ.m.unemployment * 100.0, c.econ.m.inflation * 100.0, c.econ.m.growth * 100.0);
                println!("    stab: {}", why("stability/"));
                println!("    legit: {}", why("legitimacy/"));
                println!("    pillars: {}", p.pillars.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "));
                for k in ["pillar.army/", "pillar.services/", "pillar.elites/", "pillar.fourth/"] { let t = why(k); if !t.is_empty() { println!("      {k} {t}"); } }
            }
        }
        e.step_month(&[]);
        if std::env::var("NI_HAUL").is_ok() {
            let w = &e.world;
            let h = data.good("freight").i();
            let (mut goods, mut lands, mut all) = (vec![0.0; data.goods.len()], vec![], 0.0);
            for c in &w.countries {
                let (x, usd) = (&c.econ.x, 1.0 / c.econ.m.fx.max(1e-12));
                let mut own = 0.0;
                for g in 0..data.goods.len() { let q = x.import_qty[g]; own += q; goods[g] += q; }
                let y = c.econ.m.gdp * usd;
                all += y;
                lands.push((x.freight_abroad * 48.0 / x.dem0[h].max(1e-9), x.dem[h] * 48.0 / x.dem0[h].max(1e-9), x.fill[h], c.econ.price[h] / x.price0[h] / c.econ.m.cpi, y, c.iso3.as_str(), own));
            }
            lands.sort_by(|a, b| b.4.total_cmp(&a.4));
            println!("haul month {month}: {}", lands.iter().take(9).map(|v| format!("{} abroad {:.2} dem {:.2} fill {:.2} price {:.2}", v.5, v.0, v.1, v.2, v.3)).collect::<Vec<_>>().join("; "));
            let mut buyers: Vec<(f64, &Country)> = w.countries.iter().map(|c| ((c.econ.x.order[h] + c.econ.x.dem[h]) * c.econ.x.price0[h] / c.econ.x.ext_value.max(1e-12), c)).collect();
            buyers.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (v, c) in buyers.iter().take(2) {
                let x = &c.econ.x;
                let mut why: Vec<(f64, String)> = data.goods.iter().enumerate().map(|(g, d)| (x.import_qty[g] * d.tonnes, format!("{} {:.1}", d.id, x.import_qty[g] * 48.0 / x.dem0[g].max(1e-9)))).collect();
                why.sort_by(|a, b| b.0.total_cmp(&a.0));
                println!("    buyer {} {v:.1} abroad {:.1} dem {:.1} dem0 {:.1} order {:.1} fx {:.5} ext {:.5} cpi {:.5} price {:.4}/{:.4} gdp {:.1} real {:.1} haul {:.2} imports {}", c.iso3, x.freight_abroad, x.dem[h], x.dem0[h], x.order[h], c.econ.m.fx, x.ext_value, c.econ.m.cpi, c.econ.price[h], x.price0[h], c.econ.m.gdp, c.econ.m.gdp_real, x.haul, why.iter().take(5).map(|v| v.1.clone()).collect::<Vec<_>>().join(", "));
            }
            let mut ways: Vec<(f64, String)> = w.trade.routes.iter().filter(|r| r.cost0 > 0.0 && r.cost < 1e9).map(|r| (r.load * r.cost, format!("{}-{} {:?} load {:.1} cost {:.0}/{:.0} open {:.2}", w.country(r.from).iso3, w.country(r.to).iso3, r.cargo, r.load, r.cost, r.cost0, r.open))).collect();
            let sum: f64 = ways.iter().map(|v| v.0).sum();
            ways.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("    sum {sum:.0} world gdp {all:.0} top {}", ways.iter().take(6).map(|v| format!("{} ({:.1}%)", v.1, v.0 / sum * 100.0)).collect::<Vec<_>>().join("; "));
            let mut lines: Vec<(f64, String)> = w.network.edges.iter().map(|x| (x.load, format!("{:?} {}-{} load {:.2} damage {:.2}", x.mode, x.a, x.b, x.load, x.damage))).collect();
            lines.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("    edges {}", lines.iter().take(4).map(|v| v.1.clone()).collect::<Vec<_>>().join("; "));
        }
        if let Err(v) = ni_economy::sound(&e.world) { panic!("month {month}: {v}"); }
        if month % 12 == 11 {
            for id in &watch {
                let c = e.world.country(*id);
                let (m, x) = (&c.econ.m, &c.econ.x);
                let workers: f64 = c.econ.plants.iter().map(|p| p.workers).sum();
                let y = m.gdp.max(1e-9);
                let inv = x.final_year.iter().map(|v| v[2]).sum::<f64>() / y * 100.0;
                println!("G {} year {:2} growth {:5.1} infl {:5.1} unempl {:5.1} (nat {:4.1}) debt {:5.0} balance {:5.1} rate {:5.1} trend {:4.1} wage share {:4.1} wage/prod {:.3} investment {:4.1} slack {:+.3} cuts {:+.3} relief {:+.3} credit {:.2} lockdown {:.2}", c.iso3, month / 12 + 1, m.growth * 100.0, m.inflation * 100.0, m.unemployment * 100.0, x.u_natural * 100.0, m.debt / y * 100.0, (m.revenue - m.spending) / y * 100.0, m.policy_rate * 100.0, x.tfp_trend * 100.0, workers * x.month_wages * 12.0 / y * 100.0, x.part_wage, inv, x.idle, x.fiscal.held, x.fiscal.relief, x.credit, x.curb.contact);
                let mut short: Vec<(f64, String)> = data.goods.iter().enumerate().filter(|(g, _)| x.fill[*g] < 0.96 && x.dem[*g] > 0.0).map(|(g, v)| (x.fill[g], format!("{} {:.2}", v.id, x.fill[g]))).collect();
                short.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut dear: Vec<(f64, String)> = data.goods.iter().enumerate().filter(|(g, _)| x.dem[*g] * x.price0[*g] > 1e-5 * y).map(|(g, v)| { let k = c.econ.price[g] / x.price0[g].max(1e-9) / m.cpi; (k, format!("{} {:.2}", v.id, k)) }).collect();
                dear.sort_by(|a, b| b.0.total_cmp(&a.0));
                let word = |v: &[(f64, String)]| v.iter().take(5).map(|v| v.1.clone()).collect::<Vec<_>>().join(", ");
                let use_: [f64; 5] = x.final_year.iter().fold([0.0; 5], |mut a, v| { for k in 0..5 { a[k] += v[k]; } a });
                let mean = |f: &dyn Fn(&ni_core::model::Region) -> f64| c.regions.iter().map(|r| f(r) * r.pop.total()).sum::<f64>() / c.population().max(1e-9);
                let value: Vec<f64> = (0..data.goods.len()).map(|g| x.dem[g] * c.econ.price[g]).collect();
                let all = value.iter().sum::<f64>().max(1e-9);
                let busy = |top: f64| value.iter().zip(&x.load).map(|(v, l)| v * l.min(top)).sum::<f64>() / all;
                let tight = value.iter().zip(&x.load).filter(|v| *v.1 > 0.97).map(|v| v.0).sum::<f64>() / all;
                if x.fill[data.good("electricity").i()] < 0.9 {
                    for kind in ["power_coal", "power_gas", "power_nuclear", "power_renewable"] {
                        let Some(i) = data.industries.iter().position(|v| v.id == kind) else { println!("   no industry {kind}"); continue };
                        let own: Vec<_> = c.econ.plants.iter().filter(|p| p.industry.i() == i).collect();
                        let cap: f64 = own.iter().map(|p| p.capacity).sum();
                        let cash: f64 = own.iter().map(|p| p.owner.map_or(1.0, |f| { let f = &c.firms[f.idx()]; if f.bankrupt { -1.0 } else { c.econ.ledger.balance(f.acc) / (f.pnl_avg.revenue / 4.0).max(1e-9) } }) * p.capacity).sum::<f64>() / cap.max(1e-12);
                        println!("   {kind}: capacity {:.2} of demand, running {:.2}, staff {:.2}, inputs {:.2}, weeks of cash {:.2}, state owned {:.2}, cost {:.2} price {:.2}", cap / x.dem[data.good("electricity").i()].max(1e-12), own.iter().map(|p| p.capacity * p.utilization).sum::<f64>() / cap.max(1e-12),
                            own.iter().map(|p| p.workers * p.tfp).sum::<f64>() / (cap * x.crew[i]).max(1e-12), x.infeed[i], cash, own.iter().filter(|p| p.owner.is_some_and(|f| c.firms[f.idx()].ownership == ni_core::model::Ownership::State)).map(|p| p.capacity).sum::<f64>() / cap.max(1e-12), x.cost[i] / m.cpi, x.pd[data.good("electricity").i()] / x.price0[data.good("electricity").i()] / m.cpi);
                    }
                }
                println!("   short {} | dear {} | cheap {} | C {:.0} G {:.0} I {:.0} X {:.0} M {:.0} | electricity load {:.2} | fx real {:.2} | mood {:.2} | grid {:.2} roads {:.2} damage {:.2} | infrastructure spending {:.2} of start | average load {:.3}, tight goods {:.2}, profit margin {:.3}", word(&short), word(&dear), dear.iter().rev().take(4).map(|v| v.1.clone()).collect::<Vec<_>>().join(", "), use_[0] / y * 100.0, use_[1] / y * 100.0, use_[2] / y * 100.0, m.exports / m.gdp * 100.0, m.imports / m.gdp * 100.0, x.load.get(data.good("electricity").i()).copied().unwrap_or(0.0), m.fx / m.cpi, m.consumer_confidence,
                    mean(&|r| r.econ.power), mean(&|r| r.econ.transport), mean(&|r| r.damage), c.policies[data.policy("spend_infrastructure").i()] / x.infra0[0].max(1e-6),
                    busy(1.0), tight, x.ind_avg.iter().map(|p| p.profit()).sum::<f64>() / x.ind_avg.iter().map(|p| p.revenue).sum::<f64>().max(1e-9));
            }
        }
        if month % 12 == 11 {
            let mut moved: Vec<(f64, &str)> = e.world.trade.world_price.iter().zip(&price0).zip(&data.goods).map(|((p, q), g)| (p / q.max(1e-9), g.id.as_str())).collect();
            moved.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("world prices year {:2}: {} ... {}", month / 12 + 1, moved.iter().take(7).map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>().join(", "), moved.iter().rev().take(3).map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>().join(", "));
            let head = |c: &Country| c.econ.m.gdp_real / c.population().max(1e-9);
            if real0.is_empty() { real0 = e.world.countries.iter().map(head).collect(); }
            let mut idle: Vec<(f64, &str)> = e.world.countries.iter().filter(|c| c.alive() && c.full()).map(|c| (c.econ.m.unemployment * 100.0, c.iso3.as_str())).collect();
            idle.sort_by(|a, b| b.0.total_cmp(&a.0));
            let fallen: Vec<String> = e.world.countries.iter().zip(&real0).filter(|(c, r)| head(c) < 0.6 * **r).map(|(c, r)| format!("{} {:.2}/{:.0}/{:.0}/{:.2}", c.iso3, head(c) / r, c.econ.m.unemployment * 100.0, c.econ.m.inflation * 100.0, c.econ.x.funding)).collect();
            let count = |k: &str| e.world.events.iter().filter(|x| x.key == k).count();
            let new = |k: &str| e.world.events.iter().filter(|x| x.key == k && e.world.date.months_since(x.date) <= 12).filter_map(|x| x.countries.first()).map(|c| e.world.country(*c).iso3.as_str()).collect::<Vec<_>>().join(" ");
            let haul = data.good("freight").i();
            let (mut need, mut got, mut base) = (0.0, 0.0, 0.0);
            for c in &e.world.countries { let k = c.econ.price[haul] / c.econ.x.price0[haul].max(1e-9) / c.econ.m.cpi; let v = c.econ.m.gdp / c.econ.m.fx.max(1e-9) * if c.econ.m.fx > 0.0 { 1.0 } else { 0.0 }; need += v; got += v * c.econ.x.fill[haul]; base += v * k; }
            println!("transport year {:2}: freight filled {:.2}, real price {:.2}, closed links {} of {}, wars {}", month / 12 + 1, got / need.max(1e-9), base / need.max(1e-9), e.world.network.edges.iter().filter(|x| x.closed || x.damage > 0.5).count(), e.world.network.edges.len(), e.world.wars.iter().filter(|x| x.until.is_none()).count());
            for x in e.world.events.iter().filter(|x| x.key == "default" && e.world.date.months_since(x.date) < 12) { let n = |k: &str| x.args.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0); println!("default {} {}: debt {:.0}% of GDP, foreign currency {:.0}%, real interest {:.0}% of revenue, inflation {:.0}%, cut {:.0}%", x.date.year(), x.countries.iter().map(|c| e.world.country(*c).iso3.as_str()).collect::<Vec<_>>().join(" "), n("debt"), n("foreign"), n("burden"), n("inflation"), n("cut")); }
            for x in e.world.events.iter().filter(|x| ["hyperinflation", "inflation_crisis"].contains(&x.key.as_str()) && e.world.date.months_since(x.date) < 12) { for c in &x.countries { let c = e.world.country(*c); println!("prices {} {}: {:?} {}, inflation now {:.0}%", x.date.year(), c.iso3, c.econ.x.cur.regime, c.econ.x.cur.anchor, c.econ.m.inflation * 100.0); } }
            println!("state year {:2}: median unemployment {:.1}, above 15%: {} [{}] | defaults {} [{}] hyperinflations {} [{}] | fallen (GDP per head/unempl/infl/funding): {}", month / 12 + 1, idle[idle.len() / 2].0, idle.iter().filter(|x| x.0 > 15.0).count(), idle.iter().take_while(|x| x.0 > 15.0).map(|x| format!("{} {:.0}", x.1, x.0)).collect::<Vec<_>>().join(" "), count("default"), new("default"), (count("hyperinflation") + count("inflation_crisis")), new("hyperinflation"), fallen.join(", "));
            let now = e.spent().clone();
            let w = &e.world;
            let mem: usize = w.people.iter().map(|p| p.memories.len()).sum();
            println!("year {:2}: {:5.1} s | {} | events {} causes {} operations {} people {} memories {} ties {}", month / 12 + 1, lap.elapsed().as_secs_f64(), now.iter().map(|(k, v)| format!("{k} {:.1}", (v - seen.get(k).copied().unwrap_or(0.0)) / 1000.0)).collect::<Vec<_>>().join(" "), w.events.len(), w.causes.len(), w.ops.len(), w.people.len(), mem, w.ties.list.len());
            seen = now;
            lap = std::time::Instant::now();
        }
        for c in e.world.countries.iter().filter(|c| c.full()) { let u = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / c.population().max(1e-9); let p = peak.entry(c.id.i()).or_default(); *p = p.max(u); }
    }
    let mut routes: BTreeMap<String, usize> = BTreeMap::new();
    for x in e.world.events.iter().filter(|x| x.key == "people.op_exposed") { *routes.entry(format!("{} {}", x.args.get("kind").and_then(|v| v.as_str()).unwrap_or("?").trim_start_matches("#op."), x.args.get("route").and_then(|v| v.as_str()).unwrap_or("?").trim_start_matches("#route."))).or_default() += 1; }
    let mut kinds: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for o in &e.world.ops { let k = kinds.entry(o.kind.clone()).or_default(); k[0] += 1; if o.published.is_some() { k[1] += 1; } }
    println!("operations in the world (all/exposed): {}", kinds.iter().map(|(k, v)| format!("{k} {}/{}", v[0], v[1])).collect::<Vec<_>>().join(", "));
    println!("ways of exposure: {}", routes.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "));
    println!("seed {seed}, {years} years, {:.1} s", t.elapsed().as_secs_f64());
    let mut keys = BTreeMap::<String, usize>::new();
    for x in &e.world.events { *keys.entry(x.key.clone()).or_default() += 1; }
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{}", keys.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    for x in e.world.events.iter().filter(|x| ["politics.revolution", "politics.coup", "uprising", "uprising_wave", "politics.regime_change", "default", "inflation_crisis", "hyperinflation"].contains(&x.key.as_str())) { println!("{:?} {} {}", x.date, x.key, x.countries.iter().map(|c| e.world.country(*c).iso3.as_str()).collect::<Vec<_>>().join("+")); }
    for id in &watch {
        let c = e.world.country(*id);
        let (mut office, mut camp, mut other, mut weight) = (0, 0, 0, 0.0);
        for x in e.world.events.iter().filter(|x| x.key == "people.scandal" && x.countries.contains(id)) {
            let Some(EntityRef::Person(p)) = x.entities.first() else { continue };
            let p = e.world.person(*p);
            if p.office.is_some_and(|o| o != Office::OppositionLeader) { office += 1; weight += p.influence; } else if p.party.is_some_and(|i| c.politics.governing(i)) { camp += 1; weight += p.influence; } else { other += 1; }
        }
        let mut own = BTreeMap::<String, usize>::new();
        for x in e.world.events.iter().filter(|x| x.countries.first() == Some(id) && (x.key.starts_with("people.") || x.key.starts_with("politics."))) { *own.entry(x.key.clone()).or_default() += 1; }
        let mut own: Vec<_> = own.into_iter().collect();
        own.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("{} events: {}", c.iso3, own.iter().take(22).map(|(k, n)| format!("{} {n}", k.trim_start_matches("people.").trim_start_matches("politics."))).collect::<Vec<_>>().join(", "));
        let mut ops = BTreeMap::<String, [usize; 2]>::new();
        for o in e.world.ops.iter().filter(|o| o.actor == *id) { let x = ops.entry(o.kind.clone()).or_default(); x[0] += 1; if o.published.is_some() { x[1] += 1; } }
        println!("{} operations (all/exposed): {}", c.iso3, ops.iter().map(|(k, n)| format!("{k} {}/{}", n[0], n[1])).collect::<Vec<_>>().join(", "));
        let people = e.world.people.iter().filter(|p| p.country == *id && p.active()).count();
        let ruling = e.world.people.iter().filter(|p| p.country == *id && p.active() && p.party.is_some_and(|i| c.politics.governing(i))).count();
        let own = EntityRef::Country(c.id);
        let mut mem: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        let mut folk = 0usize;
        for q in e.world.people.iter().filter(|q| q.country == c.id && q.active()) { folk += 1; for m in q.memories.iter().filter(|m| m.about == own) { let a = m.weight.abs(); let v = if a >= 0.6 { m.weight } else { m.weight * 0.5f64.powf(e.world.date.months_since(m.date).max(0) as f64 / (14.0 + 90.0 * a)) }; let x = mem.entry(m.key.clone()).or_default(); x.0 += v; x.1 += 1; } }
        let mut mem: Vec<_> = mem.into_iter().collect();
        mem.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
        println!("{} memory of their own country ({folk} people, sum per person {:+.3}): {}", c.iso3, mem.iter().map(|x| x.1.0).sum::<f64>() / folk.max(1) as f64, mem.iter().take(9).chain(mem.iter().rev().take(5)).map(|(k, (v, n))| format!("{k} {:+.3}/{n}", v / folk.max(1) as f64)).collect::<Vec<_>>().join(", "));
        println!("{} scandals: officials {office}, governing camp {camp}, others {other}, sum of influence {weight:.2}; people {people}, in the governing camp {ruling}, pressure {:.2}", c.iso3, c.services.pressure.scandal);
    }
    println!("country  growth% infl% unempl% debt0 debt balance% approval stab revolt(peak)");
    for c in e.world.countries.iter().filter(|c| c.full()) {
        let m = &c.econ.m;
        let s = start[c.id.i()];
        println!("{} {:6.1} {:6.1} {:5.1} {:5.0} {:5.0} {:6.1} {:5.0} {:4.0} {:4.0}", c.iso3, ((m.gdp_real / s.0).powf(1.0 / years as f64) - 1.0) * 100.0, m.inflation * 100.0, m.unemployment * 100.0, s.1 * 100.0, m.debt / m.gdp * 100.0, (m.revenue - m.spending) / m.gdp * 100.0, c.politics.approval * 100.0, c.politics.stability * 100.0, peak[&c.id.i()] * 100.0);
    }
}
