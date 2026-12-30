use super::*;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

pub type Run = (CountryId, CountryId, f64, f64, Vec<CountryId>);

pub fn through(w: &World, edges: &[u32]) -> Vec<Run> {
    w.trade.routes.par_iter().filter(|r| r.load > 0.0 && r.edges.iter().any(|e| edges.contains(e))).map(|r| (r.from, r.to, r.value * WEEKS_PER_YEAR, r.load, w.hosts(r))).collect()
}
pub fn hosted(w: &World, host: CountryId, on: Option<CountryId>) -> Vec<Run> {
    w.trade.routes.par_iter().filter(|r| r.load > 0.0 && r.from != host && r.to != host && on.is_none_or(|t| r.from == t || r.to == t)).filter_map(|r| { let h = w.hosts(r); h.contains(&host).then(|| (r.from, r.to, r.value * WEEKS_PER_YEAR, r.load, h)) }).collect()
}
pub fn carried(w: &World, host: CountryId, on: Option<CountryId>) -> (f64, f64) { hosted(w, host, on).iter().fold((0.0, 0.0), |a, x| (a.0 + x.2, a.1 + x.3)) }

pub fn permitted(w: &World, host: CountryId, on: Option<CountryId>) -> f64 { w.trade.routes.par_iter().filter(|r| r.load > 0.0 && r.from != host && r.to != host && matches!(r.cargo, Cargo::General | Cargo::Liquid) && on.is_none_or(|t| r.from == t || r.to == t) && w.hosts(r).contains(&host)).map(|r| r.load).collect::<Vec<f64>>().iter().sum() }

fn year_usd(w: &World, c: CountryId) -> f64 { usd(w.country(c), w.country(c).econ.m.gdp).max(1.0) }

pub fn tally(w: &mut World) {
    let wr = &*w;
    let n = wr.countries.len();
    let list: Vec<(Vec<CountryId>, Vec<(CountryId, f64)>)> = wr.trade.routes.par_iter().map(|r| if r.load > 0.0 && !r.edges.is_empty() { (wr.hosts(r), if r.toll > 0.0 { wr.borders.passage(r.from, r.to).fees } else { vec![] }) } else { (vec![], vec![]) }).collect();
    let mut all = vec![(0.0, 0.0, 0.0); n];
    for ((hosts, fees), r) in list.into_iter().zip(&wr.trade.routes) {
        for h in hosts { let x = &mut all[h.i()]; x.0 += r.load; x.1 += r.value; if let Some(f) = fees.iter().find(|f| f.0 == h) { x.2 += f.1 * r.value; } }
    }
    let calm = !w.borders.active();
    for (h, (kt, value, fees)) in w.borders.haul.iter_mut().zip(all) {
        h.kt = kt;
        h.value = value;
        h.fees = fees * WEEKS_PER_MONTH as f64;
        h.norm = if calm || h.norm <= 0.0 { value } else { h.norm + (value - h.norm) / 36.0 };
        h.fees_y += (h.fees * 12.0 - h.fees_y) / 12.0;
    }
}

pub fn month(w: &mut World) {
    let fees: Vec<(usize, f64)> = w.borders.haul.iter().enumerate().filter(|x| x.1.fees > 1e-9).map(|(i, h)| (i, h.fees)).collect();
    for (i, usd) in fees {
        let c = &mut w.countries[i];
        let (gov, dealer, fx) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx);
        let got = c.econ.ledger.pay(dealer, gov, usd * fx, Flow::Fee);
        c.econ.x.enter("transit_fees", got, Flow::Fee);
        c.econ.x.month_exports += got;
    }
    smuggle(w);
    cuts(w);
}

fn smuggle(w: &mut World) {
    if !w.borders.active() && w.borders.smuggling.is_empty() { return; }
    let mut want: BTreeMap<CountryId, f64> = BTreeMap::new();
    for o in w.borders.live() {
        let k = match (o.matter, o.level) { (Lane::Goods, Bar::Closed) => 0.05, (Lane::Goods, Bar::Checks) => 0.012, (Lane::People, Bar::Closed) => 0.025, (Lane::Transit, Bar::Closed) if o.region.is_none() => 0.03, (Lane::Transit, Bar::Fee) => 0.1 * o.rate, _ => 0.0 };
        if k <= 0.0 { continue; }
        *want.entry(o.by).or_default() += k;
        if let Some(t) = o.on { *want.entry(t).or_default() += k; }
    }
    let had = std::mem::take(&mut w.borders.smuggling);
    let ids: BTreeSet<CountryId> = want.keys().chain(had.keys()).copied().collect();
    let mut kept = BTreeMap::new();
    for c in ids {
        let old = had.get(&c).copied().unwrap_or(0.0);
        let goal = want.get(&c).copied().unwrap_or(0.0).min(0.2);
        let new = old + (goal - old) * 0.34;
        let x = &mut w.country_mut(c).econ.x.shadow.transit;
        *x = (*x + new - old).clamp(0.0, 1.0);
        if new > 1e-4 || goal > 0.0 { kept.insert(c, new); }
    }
    w.borders.smuggling = kept;
}

fn land(m: Mode) -> bool { matches!(m, Mode::Road | Mode::Rail) }

pub fn exclaves(w: &World, c: CountryId) -> Vec<Vec<RegionId>> {
    let co = w.country(c);
    if co.regions.len() < 2 { return vec![]; }
    let n = w.network.regions;
    let mut near: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    let mut outward: BTreeSet<u16> = BTreeSet::new();
    for e in w.network.edges.iter().filter(|e| land(e.mode) && e.a < n && e.b < n) {
        let (a, b) = (w.region_loc[e.a as usize].0 == c, w.region_loc[e.b as usize].0 == c);
        if a && b { near.entry(e.a).or_default().push(e.b); near.entry(e.b).or_default().push(e.a); }
        if a != b { outward.insert(if a { e.a } else { e.b }); }
    }
    let spread = |from: u16| { let mut seen = BTreeSet::from([from]); let mut todo = vec![from]; while let Some(x) = todo.pop() { for y in near.get(&x).into_iter().flatten() { if seen.insert(*y) { todo.push(*y); } } } seen };
    let main = spread(co.capital.0);
    let mut left: Vec<u16> = co.regions.iter().map(|r| r.id.0).filter(|r| !main.contains(r)).collect();
    let mut out = vec![];
    while let Some(x) = left.first().copied() {
        let part = spread(x);
        left.retain(|r| !part.contains(r));
        if part.iter().any(|r| outward.contains(r)) { out.push(part.into_iter().map(RegionId).collect()); }
    }
    out
}

fn overland(w: &World, from: &[RegionId], home: CountryId, ruled: bool) -> Option<f64> {
    let n = w.network.regions as usize;
    let barred: Vec<CountryId> = if ruled { w.borders.live().filter(|o| o.matter == Lane::Transit && o.level == Bar::Closed && o.on.is_none_or(|t| t == home) && o.region.is_none_or(|r| from.contains(&r))).map(|o| o.by).collect() } else { vec![] };
    let mut adj: Vec<Vec<(usize, f64)>> = vec![vec![]; n];
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| land(e.mode) && (e.a as usize) < n && (e.b as usize) < n && e.capacity > 0.0) {
        if ruled && w.borders.shut.contains_key(&(i as u32)) { continue; }
        let k = e.km.max(1.0) * if ruled { 1.0 + e.hold } else { 1.0 };
        adj[e.a as usize].push((e.b as usize, k));
        adj[e.b as usize].push((e.a as usize, k));
    }
    let mut dist = vec![f64::INFINITY; n];
    let mut heap = std::collections::BinaryHeap::new();
    for r in from { dist[r.i()] = 0.0; heap.push((std::cmp::Reverse(0u64), r.i())); }
    let goal = w.country(home).capital.i();
    while let Some((std::cmp::Reverse(k), u)) = heap.pop() {
        if u == goal { return Some(dist[u]); }
        if k > (dist[u] * 100.0) as u64 { continue; }
        for (v, x) in &adj[u] {
            let host = w.region_loc[*v].0;
            if host != home && barred.contains(&host) { continue; }
            let d = dist[u] + x;
            if d + 1e-9 < dist[*v] { dist[*v] = d; heap.push((std::cmp::Reverse((d * 100.0) as u64), *v)); }
        }
    }
    None
}

fn severed(w: &World, part: &[RegionId], home: CountryId) -> f64 {
    let Some(usual) = overland(w, part, home, false) else { return 0.0 };
    let coast = part.iter().any(|r| w.region(*r).coastal);
    match overland(w, part, home, true) { None => if coast { 0.16 } else { 0.5 }, Some(now) => 0.12 * (1.0 - usual / now.max(1.0)).clamp(0.0, 1.0) }
}

fn cuts(w: &mut World) {
    if !w.borders.active() { for c in &mut w.countries { for r in &mut c.regions { r.econ.cut = 0.0; } } return; }
    let n = w.network.regions as usize;
    let mut links = vec![[0.0f64; 3]; n];
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| land(e.mode) && e.capacity > 0.0) {
        let Some((a, b)) = w.crossing(e) else { continue };
        let k = e.capacity.sqrt();
        let shut = w.borders.shut.get(&(i as u32)).is_some_and(|v| v.iter().any(|s| s.kind != ShutKind::Derelict));
        let folk = [(a, b), (b, a)].iter().map(|(x, y)| match w.borders.level(*x, *y, Lane::People) { Bar::Closed => 1.0, Bar::Checks => 0.3, _ => 0.0 }).fold(0.0, f64::max);
        for x in [e.a as usize, e.b as usize] { links[x][0] += k; links[x][1] += k * if shut { 1.0 } else { 0.4 * e.hold }; links[x][2] += k * folk; }
    }
    let mut cut: Vec<f64> = links.iter().map(|l| if l[0] > 0.0 { 0.045 * l[1] / l[0] + 0.025 * l[2] / l[0] } else { 0.0 }).collect();
    let ids: Vec<CountryId> = w.country_ids().collect();
    let touched: BTreeSet<CountryId> = w.borders.live().filter_map(|o| if matches!(o.matter, Lane::Transit | Lane::Goods) { o.on } else { None }).collect();
    let open_to_all = w.borders.live().any(|o| o.on.is_none());
    for c in ids.into_iter().filter(|c| open_to_all || touched.contains(c)) { for part in exclaves(w, c) { let k = severed(w, &part, c); for r in part { cut[r.i()] = (cut[r.i()] + k).min(0.6); } } }
    for c in &mut w.countries { for r in &mut c.regions { let goal = cut.get(r.id.i()).copied().unwrap_or(0.0); r.econ.cut += (goal - r.econ.cut) * 0.5; if r.econ.cut < 1e-5 { r.econ.cut = 0.0; } } }
}

fn bought(w: &World, me: CountryId, from: CountryId, g: usize) -> f64 {
    let (Some(s), Some(p)) = (w.trade.shares.get(me.i()).and_then(|x| x.get(g)), w.trade.plan.get(me.i()).and_then(|x| x.get(g))) else { return 0.0 };
    let seller = &w.country(from).econ;
    s.iter().zip(p).find(|x| x.0.0 == from).map_or(0.0, |x| *x.1 as f64 * WEEKS_PER_YEAR * seller.x.pd.get(g).copied().unwrap_or(0.0) / seller.m.fx.max(1e-9))
}
pub const FOOD: [&str; 8] = ["cereals", "rice", "fruit_veg", "fish", "livestock", "processed_food", "meat_dairy", "sugar_crops"];
pub fn food(w: &World, d: &GameData, me: CountryId, from: CountryId) -> f64 { FOOD.iter().filter_map(|g| d.find_good(g)).map(|g| bought(w, me, from, g.i())).sum() }
pub fn farm_income(w: &World, d: &GameData, me: CountryId) -> f64 {
    let c = w.country(me);
    let x = &c.econ.x;
    ["grain_farming", "rice_farming", "horticulture", "cash_crops", "livestock_farming"].iter().filter_map(|i| d.find_industry(i)).map(|i| x.ind_avg.get(i.i()).map_or(0.0, |a| a.revenue)).sum::<f64>() * 12.0 / c.econ.m.fx.max(1e-9)
}
pub fn gas_dependence(w: &World, d: &GameData, buyer: CountryId, seller: CountryId) -> f64 { piped(w, d, buyer, seller, |_| true) }
pub fn lever(w: &World, d: &GameData, buyer: CountryId, seller: CountryId) -> f64 {
    let iso = &w.country(seller).iso3;
    let banned = |g: &str| w.country(buyer).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, good, on: true } if country == iso && good.as_deref().is_none_or(|x| x == g)));
    piped(w, d, buyer, seller, |g| !banned(g))
}
fn piped(w: &World, d: &GameData, buyer: CountryId, seller: CountryId, counts: impl Fn(&str) -> bool) -> f64 {
    let c = &w.country(buyer).econ.x;
    ["natural_gas", "crude_oil", "electricity"].iter().zip([1.0, 0.6, 0.7]).filter(|(g, _)| counts(g)).filter_map(|(g, k)| {
        let g = d.find_good(g)?.i();
        let share = w.trade.shares.get(buyer.i())?.get(g)?.iter().find(|s| s.0 == seller).map_or(0.0, |s| s.1 as f64);
        let cargo = if k == 1.0 { Cargo::PipeGas } else if k == 0.6 { Cargo::Liquid } else { Cargo::Power };
        let need = k * share * c.mu.get(g).copied().unwrap_or(0.0);
        if need < 0.01 { return None; }
        let piped = w.trade.routes.iter().any(|r| r.from == seller && r.to == buyer && r.cargo == cargo && !r.edges.is_empty() && r.edges.iter().all(|e| !matches!(w.network.edges[*e as usize].mode, Mode::Sea | Mode::Road | Mode::Rail)));
        piped.then_some(need)
    }).fold(0.0, f64::max)
}

pub fn forecast(w: &World, o: &BorderOrder) -> Vec<(&'static str, f64)> {
    let mut out = vec![];
    match o.matter {
        Lane::Transit => {
            let (value, kt) = carried(w, o.by, o.on);
            out.push(("transit_value", value));
            out.push(("transit_kt", kt));
            if o.level == Bar::Fee { out.push(("fee_revenue", o.rate * value * (1.0 - 0.2 * (1.0 - (-o.rate / 0.005).exp()) - 0.9 * o.rate))); }
            if o.level == Bar::Quota { let kt = permitted(w, o.by, o.on); out.push(("transit_kept", if kt > 0.0 { (o.quota / kt).min(1.0) } else { 1.0 })); }
        }
        Lane::Goods | Lane::Pipes => if let Some(t) = o.on {
            let ids: Vec<u32> = w.crossings(o.by, t).filter(|(_, e)| if o.matter == Lane::Goods { land(e.mode) } else { !land(e.mode) }).map(|x| x.0).collect();
            let run = through(w, &ids);
            let pair = |x: &Run| x.0 == o.by && x.1 == t || x.0 == t && x.1 == o.by;
            out.push(("trade_with_them", run.iter().filter(|x| pair(x)).map(|x| x.2).sum()));
            out.push(("trade_of_others", run.iter().filter(|x| !pair(x)).map(|x| x.2).sum()));
        },
        Lane::Ports => if let Some(t) = o.on { out.push(("trade_with_them", w.trade.routes.iter().filter(|r| (r.from == t && r.to == o.by || r.from == o.by && r.to == t) && r.edges.iter().any(|e| w.network.edges[*e as usize].mode == Mode::Sea)).map(|r| r.value * WEEKS_PER_YEAR).sum())); },
        Lane::People => if let Some(t) = o.on { let c = w.country(o.by); out.push(("guests_from_them", c.society.refuge.hosted.iter().find(|x| x.0 == t).map_or(0.0, |x| x.1))); },
        Lane::Air => {}
    }
    out
}

pub fn bystanders(w: &World, o: &BorderOrder) -> Vec<(CountryId, f64)> {
    let was = w.borders.orders.iter().find(|x| x.slot() == o.slot()).map_or(0.0, BorderOrder::weight);
    let k = o.weight() - was;
    if k <= 0.05 { return vec![]; }
    let run = match o.matter {
        Lane::Goods | Lane::Pipes => { let Some(t) = o.on else { return vec![] }; let ids: Vec<u32> = w.crossings(o.by, t).filter(|(_, e)| if o.matter == Lane::Goods { land(e.mode) } else { !land(e.mode) }).map(|x| x.0).collect(); through(w, &ids) }
        Lane::Transit if o.region.is_none() => hosted(w, o.by, o.on),
        _ => return vec![],
    };
    let mut hurt: BTreeMap<CountryId, f64> = BTreeMap::new();
    for (a, b, v, ..) in run { for c in [a, b] { if c != o.by && Some(c) != o.on { *hurt.entry(c).or_default() += v; } } }
    let mut out: Vec<(CountryId, f64)> = hurt.into_iter().map(|(c, v)| (c, k * v / year_usd(w, c) * 8.0)).filter(|x| x.1 > 0.01).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.truncate(8);
    out
}

pub fn exposure(w: &World, ctx: &Ctx, o: &BorderOrder) -> Vec<Exposure> {
    let d = ctx.data;
    let old = w.borders.orders.iter().find(|x| x.slot() == o.slot());
    let k = o.weight() - old.map_or(0.0, BorderOrder::weight);
    if k.abs() < 1e-6 { return vec![]; }
    let me = o.by;
    let c = w.country(me);
    let fx = c.econ.m.fx.max(1e-9);
    let gdp = year_usd(w, me);
    let mut out: Vec<Exposure> = vec![];
    let mut push = |t: EntityRef, m: f64, money: f64, key: &str| {
        let m = (m * k).clamp(-1.0, 1.0);
        if m.abs() < 0.006 { return; }
        let key = if k < 0.0 { "why.border.relief" } else { key };
        match out.iter_mut().find(|x| x.target == t && x.key == key) { Some(x) => { x.magnitude = (x.magnitude + m).clamp(-1.0, 1.0); x.money += money * k; } None => out.push(Exposure { target: t, magnitude: m, money: money * k, key: key.into() }) }
    };
    let group = |g: GroupKind| EntityRef::Group(me, g.i() as u8);
    let industry = |k: &str| d.find_industry(k).map(|i| EntityRef::Industry(me, i));
    let edge_regions = |t: CountryId, f: &dyn Fn(Mode) -> bool| -> Vec<(RegionId, f64)> {
        let mut v: BTreeMap<RegionId, f64> = BTreeMap::new();
        for (_, e) in w.crossings(me, t).filter(|(_, e)| f(e.mode) && e.capacity > 0.0) { for x in [e.a, e.b] { *v.entry(RegionId(x)).or_default() += e.capacity.sqrt(); } }
        let mut v: Vec<_> = v.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(5);
        v
    };
    match o.matter {
        Lane::Goods => if let Some(t) = o.on {
            let ids: Vec<u32> = w.crossings(me, t).filter(|(_, e)| land(e.mode)).map(|x| x.0).collect();
            let run = through(w, &ids);
            let (mut sold, mut bought, mut passing) = (0.0, 0.0, 0.0);
            for (a, b, v, ..) in &run { if *a == me && *b == t { sold += v; } else if *a == t && *b == me { bought += v; } else { passing += v; } }
            push(cref(t), -10.0 * (sold + bought) / year_usd(w, t), -(sold + bought) * fx, "why.border.trade");
            push(group(GroupKind::Entrepreneurs), -7.0 * (sold + 0.5 * bought + 0.1 * passing) / gdp, -0.1 * (sold + bought) * fx, "why.border.trade");
            push(group(GroupKind::Workers), -4.0 * sold / gdp, -0.05 * sold * fx, "why.border.trade");
            if let Some(f) = industry("freight_ind") { push(f, -12.0 * (sold + bought + passing) / gdp - 0.04, -0.04 * (sold + bought + passing) * fx, "why.border.haulage"); }
            let food = food(w, d, me, t);
            push(group(GroupKind::Farmers), (1.2 * food / farm_income(w, d, me).max(1e-6)).min(0.6), 0.3 * food * fx, "why.border.less_competition");
            push(group(GroupKind::Retirees), -8.0 * food / gdp, -0.2 * food * fx, "why.border.dearer_food");
            for (r, _) in edge_regions(t, &land) { push(EntityRef::Region(r), -0.16, 0.0, "why.border.region"); }
        },
        Lane::People => if let Some(t) = o.on {
            let guests = c.society.refuge.hosted.iter().find(|x| x.0 == t).map_or(0.0, |x| x.1) / c.population().max(1e-9);
            push(cref(t), -0.18, 0.0, "why.border.people");
            push(group(GroupKind::Students), -0.12, 0.0, "why.border.families");
            push(group(GroupKind::ServiceWorkers), -0.08, 0.0, "why.border.guests");
            if let Some(f) = industry("hospitality_ind") { push(f, -0.1, 0.0, "why.border.guests"); }
            let fear = (6.0 * guests).min(0.3) + 0.25 * w.diplomacy.threat(me, t);
            push(group(GroupKind::Retirees), 0.05 + fear, 0.0, "why.border.safer");
            push(group(GroupKind::Workers), 0.6 * fear, 0.0, "why.border.safer");
            for (r, _) in edge_regions(t, &land) { push(EntityRef::Region(r), -0.12, 0.0, "why.border.region"); }
        },
        Lane::Transit => {
            let run = hosted(w, me, o.on);
            let total: f64 = run.iter().map(|x| x.2).sum();
            if let Some(f) = industry("freight_ind") { push(f, -10.0 * total / gdp - 0.03, -0.03 * total * fx, "why.border.haulage"); }
            let mut hurt: BTreeMap<CountryId, f64> = BTreeMap::new();
            for (a, b, v, ..) in &run { *hurt.entry(*a).or_default() += v; *hurt.entry(*b).or_default() += v; }
            let mut hurt: Vec<_> = hurt.into_iter().map(|(c, v)| (c, v / year_usd(w, c), v)).collect();
            hurt.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for (c, s, v) in hurt.into_iter().take(6) { push(cref(c), -5.0 * s, -v * fx, "why.border.transit"); }
            if o.level == Bar::Fee { push(cref(me), 12.0 * o.rate * total / gdp, o.rate * total * fx, "why.border.fees"); }
            if let Some(r) = o.region { push(EntityRef::Region(r), -0.5, 0.0, "why.border.exclave"); if let Some(t) = o.on { push(cref(t), -0.3, 0.0, "why.border.exclave"); } }
        }
        Lane::Pipes => if let Some(t) = o.on {
            let (they, we) = (gas_dependence(w, d, t, me), gas_dependence(w, d, me, t));
            push(cref(t), -0.08 - 0.9 * they, 0.0, "why.border.energy");
            if they > 0.0 { for i in ["gas_extraction", "oil_extraction"] { if let Some(f) = industry(i) { push(f, -0.35 * they.min(1.0) - 0.05, 0.0, "why.border.trade"); } } }
            for (g, x) in [(GroupKind::Retirees, 0.6), (GroupKind::Workers, 0.5), (GroupKind::Jobless, 0.6)] { push(group(g), -x * we, 0.0, "why.border.energy"); }
            push(group(GroupKind::Entrepreneurs), -0.6 * we, 0.0, "why.border.energy");
        },
        Lane::Ports => if let Some(t) = o.on {
            let v: f64 = forecast(w, o).iter().map(|x| x.1).sum();
            push(cref(t), -0.05 - 8.0 * v / year_usd(w, t), -v * fx, "why.border.trade");
            push(group(GroupKind::Entrepreneurs), -6.0 * v / gdp, -0.08 * v * fx, "why.border.trade");
            if let Some(f) = industry("freight_ind") { push(f, -8.0 * v / gdp - 0.02, -0.03 * v * fx, "why.border.haulage"); }
        },
        Lane::Air => if let Some(t) = o.on {
            push(cref(t), -0.14, 0.0, "why.border.sky");
            if let Some(f) = industry("passenger_ind") { push(f, -0.1, 0.0, "why.border.sky"); }
            push(group(GroupKind::MiddleClass), -0.04, 0.0, "why.border.sky");
        },
    }
    out.sort_by(|a, b| b.magnitude.abs().total_cmp(&a.magnitude.abs()).then(a.target.to_string().cmp(&b.target.to_string())));
    out
}
