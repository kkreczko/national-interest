use crate::{net, stat::*, trade, view::Q, why::{SHELVES, shelf}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

const YEAR: usize = 12;
const WIDE: usize = 6;
const DEEP: u64 = 4;
const NAMED: usize = 4;
const KEEN: usize = 2;
const LEAST: f64 = 0.002;
const SHOWN: f64 = 0.01;
const NEXT: usize = 3;

fn ratio(a: f64, b: f64) -> f64 { if b.abs() > 1e-9 { a / b } else { 0.0 } }

pub struct Web { pub into: Vec<Vec<(usize, f64)>>, pub from: Vec<Vec<(usize, f64)>>, pub made: Vec<f64>, pub used: Vec<f64>, pub homes: Vec<f64> }
impl Web {
    pub fn new(st: &Stat, d: &GameData, c: &Country) -> Self {
        let (e, x) = (&c.econ, &c.econ.x);
        let worth = |g: usize, q: f64| q * WEEKS_PER_YEAR * e.price[g];
        let mut flow: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut made = vec![0.0; st.ng];
        let mut plants = vec![0.0; st.ng];
        for i in (0..st.ni).filter(|i| x.output[*i] > 0.0) {
            let recipe = st.recipe(d, i, &x.intensity, x.gasless);
            for (g, a) in &recipe { plants[*g] += worth(*g, a * x.output[i]); }
            for (o, (h, _)) in d.industries[i].outputs.iter().enumerate() {
                made[h.i()] += worth(h.i(), x.output[i] * x.mix[i][o]);
                for (g, a) in recipe.iter().filter(|r| r.0 != h.i()) { *flow.entry((*g, h.i())).or_default() += worth(*g, a * x.output[i] * x.mix[i][o]); }
            }
        }
        let used: Vec<f64> = (0..st.ng).map(|g| worth(g, x.dem[g])).collect();
        let homes = (0..st.ng).map(|g| (used[g] - plants[g] - (x.gov_plan[g] + x.capex_plan[g]) * WEEKS_PER_YEAR).max(0.0)).collect();
        let (mut into, mut from) = (vec![vec![]; st.ng], vec![vec![]; st.ng]);
        for ((g, h), v) in flow { if v > 0.0 { into[g].push((h, v)); from[h].push((g, v)); } }
        Web { into, from, made, used, homes }
    }
    pub fn next(&self, st: &Stat, g: usize, rise: f64) -> Vec<Touch> {
        let mut out: Vec<Touch> = self.into[g].iter().filter(|(h, _)| !st.illegal[*h]).map(|(h, v)| { let share = ratio(*v, self.made[*h]); Touch { good: *h, share, push: lift(share, rise) } }).collect();
        out.sort_by(|a, b| (b.share * self.made[b.good].sqrt()).total_cmp(&(a.share * self.made[a.good].sqrt())));
        out
    }
}

pub fn moved(c: &Country, id: &str, months: usize) -> Option<(f64, usize)> { c.why.change(&format!("good.{id}"), months).filter(|x| x.from > 0.0).map(|x| (x.to / x.from - 1.0, x.months)) }

pub fn lift(share: f64, rise: f64) -> f64 { share * rise / (1.0 + rise).max(1e-9) }

#[derive(Clone)]
struct Node { key: String, col: i32, value: f64, owes: f64, body: Value }
#[derive(Clone)]
struct Link { from: String, to: String, value: f64, cost: f64, used: f64, push: f64 }

enum Heart { Good(usize), Trade(usize, f64) }

impl Q<'_> {
    fn hidden(&self, g: usize) -> bool { self.st.illegal[g] && !self.all }
    pub(crate) fn rise(&self, g: usize) -> (f64, Option<usize>) {
        let c = self.c();
        match moved(c, &self.d.goods[g].id, YEAR) { Some((v, n)) => (v, Some(n)), None => (c.econ.price[g] / c.econ.x.price0[g].max(1e-9) - 1.0, None) }
    }
    fn usual(&self) -> f64 {
        let m = &self.c().econ.m;
        match self.rise(0).1 { Some(n) => (1.0 + m.inflation).powf(n as f64 / YEAR as f64) - 1.0, None => m.cpi - 1.0 }
    }
    fn course(&self, g: usize) -> Value { self.c().why.trails.get(&format!("good.{}", self.d.goods[g].id)).filter(|t| t.months.len() > 1).map_or(Value::Null, |t| json!(t.months.iter().map(|m| m.value).collect::<Vec<_>>())) }

    pub(crate) fn goods(&self) -> Value {
        let c = self.c();
        let web = Web::new(self.st, self.d, c);
        let list: Vec<usize> = (0..self.st.ng).filter(|g| !self.hidden(*g) && c.econ.x.dem[*g] + c.econ.supply[*g] > 1e-9).collect();
        let rows: Vec<Value> = list.iter().map(|g| {
            let mut v = self.good_row(*g);
            v["course"] = self.course(*g);
            v["next"] = json!(web.next(self.st, *g, self.rise(*g).0).into_iter().filter(|t| t.share >= SHOWN).take(NEXT).map(|t| json!({"id": self.d.goods[t.good].id, "name": self.good_name(t.good), "share": t.share, "push": t.push})).collect::<Vec<_>>());
            v
        }).collect();
        let mut groups: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
        for (g, v) in list.iter().zip(&rows) { groups.entry(self.d.goods[*g].category.as_str()).or_default().push(v); }
        let sum = |v: &[&Value], k: &str| v.iter().filter_map(|x| x[k].as_f64()).sum::<f64>();
        let mut groups: Vec<Value> = groups.into_iter().map(|(k, v)| json!({"id": k, "name": self.t(&format!("category.{k}")), "output": sum(&v, "output"), "demand": sum(&v, "demand"), "imports": sum(&v, "imports"), "exports": sum(&v, "exports"), "count": v.len()})).collect();
        groups.sort_by(|a, b| b["demand"].as_f64().unwrap_or(0.0).total_cmp(&a["demand"].as_f64().unwrap_or(0.0)));
        json!({"money": self.money(), "usual": self.usual(), "groups": groups, "goods": rows})
    }

    fn end(&self, x: u16) -> Value {
        if x < self.w.network.regions { let o = self.w.region_loc[x as usize].0; let mut v = self.place(x); v["country"] = json!(EntityRef::Country(o)); v } else { self.place(x) }
    }
    pub(crate) fn carried(&self, from: CountryId, to: CountryId, g: usize) -> Value {
        if self.st.cargo(g).is_none() { return json!({"kind": "none"}); }
        let way = trade::way(self.st, self.w, from, to, g);
        if way.air > 0.5 { return json!({"kind": "air", "open": way.open}); }
        let Some(r) = (if way.lng > 0.5 { way.alt } else { way.main }).map(|i| &self.w.trade.routes[i]) else { return json!({"kind": "unknown"}) };
        let n = &self.w.network;
        let mine = |x: u16| x < n.regions && self.w.region_loc[x as usize].0 == self.id;
        let gates = || r.edges.iter().map(|i| (*i, &n.edges[*i as usize])).filter(|(_, e)| mine(e.a) != mine(e.b));
        let Some((i, e)) = (if to == self.id { gates().last() } else { gates().next() }) else { return json!({"kind": "unknown"}) };
        let (at, over) = if mine(e.a) { (e.a, e.b) } else { (e.b, e.a) };
        let kind = match e.mode { Mode::Sea => if r.cargo == Cargo::Lng { "lng" } else { "port" }, m => crate::view::mode_id(m) };
        let mut by: Vec<Value> = vec![];
        for i in &r.edges { let m = json!(crate::view::mode_id(n.edges[*i as usize].mode)); if by.last() != Some(&m) { by.push(m); } }
        json!({"kind": kind, "edge": i, "at": self.end(at), "over": self.end(over), "modes": by, "km": r.edges.iter().map(|i| n.edges[*i as usize].km).sum::<f64>(), "open": way.open, "load": e.load, "closed": e.closed || net::usable(e) < 0.05})
    }

    pub(crate) fn good_flow(&self) -> Result<Value, String> {
        let mut v = self.good()?;
        let g = self.find_good()?;
        let (c, x) = (self.c(), &self.c().econ.x);
        v["course"] = self.course(g);
        v["usual"] = json!(self.usual());
        let worth = |k: usize, q: f64| q * WEEKS_PER_YEAR * c.econ.price[k];
        let mut inputs: BTreeMap<usize, (f64, Vec<Value>)> = BTreeMap::new();
        for (i, o) in self.st.makers[g].iter().filter(|m| x.output[m.0] > 0.0) {
            for (k, a) in self.st.recipe(self.d, *i, &x.intensity, x.gasless) {
                let value = worth(k, a * x.output[*i] * x.mix[*i][*o]);
                if value <= 0.0 || self.hidden(k) { continue; }
                let row = inputs.entry(k).or_default();
                row.0 += value;
                row.1.push(json!({"id": self.d.industries[*i].id, "value": value}));
            }
        }
        let mut inputs: Vec<(usize, (f64, Vec<Value>))> = inputs.into_iter().collect();
        inputs.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        v["inputs"] = json!(inputs.into_iter().map(|(k, (value, into))| json!({"id": self.d.goods[k].id, "name": self.good_name(k), "value": value, "price_change": self.rise(k).0, "shortage": 1.0 - x.fill[k], "into": into})).collect::<Vec<_>>());
        for m in v["makers"].as_array_mut().into_iter().flatten() {
            let Some(i) = m["id"].as_str().and_then(|k| self.d.find_industry(k)) else { continue };
            let mut list: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt && f.industry == i).collect();
            list.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y));
            m["firms"] = json!(list.iter().take(NAMED).map(|f| json!({"id": EntityRef::Firm(f.id), "name": f.name, "share": ratio(f.revenue_y, x.ind_avg[i.i()].revenue * 12.0).min(1.0)})).collect::<Vec<_>>());
            m["count"] = json!(list.len());
        }
        for u in v["users"].as_array_mut().into_iter().flatten() {
            let Some(i) = u["id"].as_str().and_then(|k| self.d.find_industry(k)) else { continue };
            u["goods"] = json!(self.d.industries[i.i()].outputs.iter().enumerate().filter(|(_, o)| !self.hidden(o.0.i())).map(|(k, o)| json!({"id": self.d.goods[o.0.i()].id, "name": self.good_name(o.0.i()), "share": x.mix[i.i()][k], "price_change": self.rise(o.0.i()).0, "shortage": 1.0 - x.fill[o.0.i()]})).collect::<Vec<_>>());
        }
        for (side, inward) in [("suppliers", true), ("buyers", false)] {
            for s in v[side].as_array_mut().into_iter().flatten() {
                let Some(EntityRef::Country(o)) = s["id"].as_str().and_then(|e| e.parse().ok()) else { continue };
                s["way"] = if inward { self.carried(o, self.id, g) } else { self.carried(self.id, o, g) };
            }
        }
        Ok(v)
    }

    fn told(&self, web: &Web, g: usize, col: i32, value: f64, owes: f64) -> Node {
        let (c, x) = (self.c(), &self.c().econ.x);
        let (rise, _) = self.rise(g);
        let top = self.suppliers(g, 1).into_iter().next();
        Node { key: format!("good:{}", self.d.goods[g].id), col, value, owes, body: json!({
            "kind": "good", "id": self.d.goods[g].id, "name": self.good_name(g), "price": c.econ.price[g], "price_change": rise, "shortage": 1.0 - x.fill[g], "made": web.made[g], "used": web.used[g],
            "import_share": ratio(c.econ.imports[g], c.econ.supply[g]).min(1.0), "supplier": top,
        }) }
    }
    fn heart(&self, web: &Web) -> Result<(Heart, Node), String> {
        let c = self.c();
        let trade = |i: usize, scale: f64, key: String, body: Value| (Heart::Trade(i, scale), Node { key, col: 0, value: c.econ.x.ind_avg[i].revenue * 12.0 * scale, owes: 1.0, body });
        if self.p["firm"].is_string() {
            let Ok(EntityRef::Firm(id)) = self.p["firm"].as_str().unwrap_or_default().parse::<EntityRef>() else { return Err("this is not a company".into()) };
            let f = c.firms.get(id.idx()).filter(|_| id.country() == c.id).ok_or("unknown company")?;
            let i = f.industry.i();
            if self.st.sec[i] == Sec::Illegal && !self.all { return Err("there is no official data on this industry".into()); }
            let own: f64 = c.econ.plants.iter().filter(|p| p.owner == Some(id)).map(|p| p.capacity * p.utilization).sum();
            let all: f64 = c.econ.plants.iter().filter(|p| p.industry.i() == i).map(|p| p.capacity * p.utilization).sum();
            let (h, mut n) = trade(i, ratio(own, all), EntityRef::Firm(id).to_string(), json!({"kind": "firm", "id": EntityRef::Firm(id), "name": f.name, "industry": self.d.industries[i].id, "industry_name": self.ind_name(i), "supplied": c.econ.x.infeed[i]}));
            n.value = f.revenue_y;
            return Ok((h, n));
        }
        if self.p["industry"].is_string() {
            let i = self.find_industry(&self.p["industry"])?;
            if self.st.sec[i] == Sec::Illegal && !self.all { return Err("there is no official data on this industry".into()); }
            return Ok(trade(i, 1.0, format!("industry:{}", self.d.industries[i].id), json!({"kind": "industry", "id": self.d.industries[i].id, "name": self.ind_name(i), "supplied": c.econ.x.infeed[i], "cost_change": c.econ.x.cost[i] - 1.0})));
        }
        let g = self.find_good()?;
        if self.hidden(g) { return Err("there is no official data on this market".into()); }
        Ok((Heart::Good(g), self.told(web, g, 0, web.used[g].max(web.made[g]), 1.0)))
    }

    pub(crate) fn chain(&self) -> Result<Value, String> {
        let (c, x) = (self.c(), &self.c().econ.x);
        let (up, down) = (self.p["up"].as_u64().unwrap_or(2).min(DEEP), self.p["down"].as_u64().unwrap_or(3).min(DEEP));
        let wide = self.p["wide"].as_u64().map_or(WIDE, |n| (n as usize).clamp(2, 12));
        let web = Web::new(self.st, self.d, c);
        let (heart, first) = self.heart(&web)?;
        let rises: Vec<f64> = (0..self.st.ng).map(|g| self.rise(g).0).collect();
        let worth = |g: usize, q: f64| q * WEEKS_PER_YEAR * c.econ.price[g];
        let mut links: Vec<Link> = vec![];
        let mut nodes: Vec<Node> = vec![];
        let mut col: BTreeMap<usize, i32> = BTreeMap::new();
        let mut owes: BTreeMap<usize, f64> = BTreeMap::new();
        let (mut before, mut after): (Vec<(usize, f64)>, Vec<(usize, f64)>) = (vec![], vec![]);
        match heart {
            Heart::Good(g) => {
                col.insert(g, 0);
                owes.insert(g, 1.0);
            }
            Heart::Trade(i, scale) => {
                let out = x.output[i] * scale;
                let sold: f64 = self.d.industries[i].outputs.iter().enumerate().map(|(o, h)| worth(h.0.i(), out * x.mix[i][o])).sum();
                for (g, a) in self.st.recipe(self.d, i, &x.intensity, x.gasless) { let v = worth(g, a * out); if v > 0.0 && !self.hidden(g) { before.push((g, v)); } }
                before.sort_by(|a, b| b.1.total_cmp(&a.1));
                before.truncate(wide);
                for (g, v) in &before { let cost = ratio(*v, sold); links.push(Link { from: format!("good:{}", self.d.goods[*g].id), to: first.key.clone(), value: *v, cost, used: ratio(*v, web.used[*g]), push: lift(cost, rises[*g]) }); }
                for (o, h) in self.d.industries[i].outputs.iter().enumerate() {
                    let (h, v) = (h.0.i(), worth(h.0.i(), out * x.mix[i][o]));
                    if v <= 0.0 || before.iter().any(|b| b.0 == h) || self.hidden(h) { continue; }
                    links.push(Link { from: first.key.clone(), to: format!("good:{}", self.d.goods[h].id), value: v, cost: ratio(v, web.made[h]), used: ratio(v, sold), push: 0.0 });
                    after.push((h, v));
                }
            }
        }
        nodes.push(first);
        let trade = matches!(heart, Heart::Trade(..));
        for (side, steps, start) in [(1i32, down, &after), (-1i32, up, &before)] {
            let mut now: Vec<usize> = if trade { start.iter().map(|v| v.0).collect() } else { col.iter().filter(|v| *v.1 == 0).map(|v| *v.0).collect() };
            if trade {
                if steps == 0 { links.retain(|l| if side > 0 { l.from != nodes[0].key } else { l.to != nodes[0].key }); continue; }
                for (g, v) in start {
                    col.insert(*g, side);
                    let share = if side > 0 { ratio(*v, web.made[*g]) } else { links.iter().find(|l| l.to == nodes[0].key && l.from == format!("good:{}", self.d.goods[*g].id)).map_or(0.0, |l| l.cost) };
                    owes.insert(*g, share);
                    nodes.push(self.told(&web, *g, side, *v, share));
                }
            }
            for step in (1 + i32::from(trade))..=steps as i32 {
                let mut reach: BTreeMap<usize, f64> = BTreeMap::new();
                let mut best: Vec<usize> = vec![];
                let size = |h: usize| if side > 0 { web.made[h] } else { 1.0 };
                for g in &now {
                    let list = if side > 0 { &web.into[*g] } else { &web.from[*g] };
                    let fresh: Vec<(usize, f64)> = list.iter().filter(|(h, _)| !col.contains_key(h) && !self.hidden(*h)).map(|(h, v)| (*h, owes[g] * if side > 0 { ratio(*v, web.made[*h]) } else { ratio(*v, web.made[*g]) })).collect();
                    for (h, k) in &fresh { *reach.entry(*h).or_default() += k; }
                    if let Some(top) = fresh.iter().max_by(|a, b| (a.1 * size(a.0)).total_cmp(&(b.1 * size(b.0)))) { best.push(top.0); }
                }
                reach.retain(|_, k| *k >= LEAST);
                best.retain(|h| reach.contains_key(h));
                best.sort_by(|a, b| (reach[b] * size(*b)).total_cmp(&(reach[a] * size(*a))).then(a.cmp(b)));
                best.dedup();
                let by = |f: &dyn Fn(usize) -> f64| { let mut v: Vec<usize> = reach.keys().copied().collect(); v.sort_by(|a, b| f(*b).total_cmp(&f(*a)).then(a.cmp(b))); v };
                let (large, keen) = (by(&|h| reach[&h] * size(h)), by(&|h| reach[&h]));
                let mut next: Vec<usize> = vec![];
                for h in keen.into_iter().take(KEEN).chain(best).chain(large) { if next.len() < wide && !next.contains(&h) { next.push(h); } }
                if next.is_empty() { break; }
                for h in &next { col.insert(*h, side * step); owes.insert(*h, reach[h]); }
                for h in &next {
                    let value = if side > 0 { web.made[*h] } else { now.iter().flat_map(|g| web.from[*g].iter().filter(|v| v.0 == *h)).map(|v| v.1).sum() };
                    nodes.push(self.told(&web, *h, side * step, value, reach[h]));
                }
                now = next;
            }
        }
        if let Heart::Good(g) = heart {
            for s in self.suppliers(g, if up > 0 { NAMED } else { 0 }) {
                let Some(EntityRef::Country(o)) = s["id"].as_str().and_then(|e| e.parse().ok()) else { continue };
                let share = s["share"].as_f64().unwrap_or(0.0) * ratio(c.econ.imports[g], c.econ.supply[g]).min(1.0);
                if share < LEAST { continue; }
                let value = share * worth(g, c.econ.supply[g]);
                let key = EntityRef::Country(o).to_string();
                links.push(Link { from: key.clone(), to: nodes[0].key.clone(), value, cost: share, used: 0.0, push: 0.0 });
                nodes.push(Node { key, col: -1, value, owes: share, body: json!({"kind": "nation", "id": s["id"], "name": s["name"], "relation": s["relation"], "way": self.carried(o, self.id, g)}) });
            }
        }
        for (g, at) in &col { for (h, v) in web.into[*g].iter().filter(|v| col.get(&v.0).is_some_and(|k| k == &(at + 1))) { let cost = ratio(*v, web.made[*h]); links.push(Link { from: format!("good:{}", self.d.goods[*g].id), to: format!("good:{}", self.d.goods[*h].id), value: *v, cost, used: ratio(*v, web.used[*g]), push: lift(cost, rises[*g]) }); } }
        let last = nodes.iter().map(|n| n.col).max().unwrap_or(0) + 1;
        let homes: f64 = web.homes.iter().sum();
        let mut shelves: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        let mut shelved = vec![0.0f64; SHELVES.len()];
        for g in 0..self.st.ng { shelved[shelf(self.st, self.d, g)] += web.homes[g]; }
        for (g, _) in col.iter().filter(|v| *v.1 >= 0) {
            let v = web.homes[*g];
            if v < 1e-3 * homes { continue; }
            let k = shelf(self.st, self.d, *g);
            let s = shelves.entry(k).or_default();
            s.0 += v;
            s.1 += owes[g] * v;
            let id = SHELVES[k].trim_start_matches("why.shelf.");
            let added = c.why.change(&format!("inflation.{id}"), YEAR).map(|t| t.steps.iter().filter(|s| s.key == format!("good.{}", self.d.goods[*g].id)).map(|s| s.value).sum::<f64>());
            links.push(Link { from: format!("good:{}", self.d.goods[*g].id), to: format!("shelf:{id}"), value: v, cost: ratio(v, shelved[k]), used: ratio(v, web.used[*g]), push: added.unwrap_or(0.0) });
        }
        for (k, (v, owed)) in &shelves {
            let id = SHELVES[*k].trim_start_matches("why.shelf.");
            let trail = format!("inflation.{id}");
            let all = shelved[*k];
            let rise = c.why.trails.get(&trail).and_then(|t| t.value);
            nodes.push(Node { key: format!("shelf:{id}"), col: last, value: *v, owes: ratio(*owed, all), body: json!({"kind": "shelf", "id": id, "name": self.t(SHELVES[*k]), "basket": ratio(all, homes), "inflation": rise, "trail": rise.map(|_| trail)}) });
        }
        Ok(json!({
            "money": self.money(), "usual": self.usual(), "rise_months": c.why.trails.iter().find(|t| t.0.starts_with("good.")).map(|t| t.1.months.len().min(YEAR)),
            "nodes": nodes.into_iter().map(|n| { let mut v = n.body; v["key"] = json!(n.key); v["col"] = json!(n.col); v["value"] = json!(n.value); v["owes"] = json!(n.owes); v }).collect::<Vec<_>>(),
            "links": links.into_iter().map(|l| json!({"from": l.from, "to": l.to, "value": l.value, "cost": l.cost, "used": l.used, "push": l.push})).collect::<Vec<_>>(),
        }))
    }

    pub(crate) fn good_map(&self) -> Result<Value, String> {
        let g = if self.p["good"].is_null() { None } else { Some(self.find_good()?) };
        if g.is_some_and(|g| self.hidden(g)) { return Err("there is no official data on this market".into()); }
        let (w, st) = (self.w, self.st);
        let mut made = vec![0.0f64; w.region_loc.len()];
        for c in &w.countries {
            for p in &c.econ.plants {
                let i = p.industry.i();
                let mix = &c.econ.x.mix[i];
                let each: f64 = self.d.industries[i].outputs.iter().enumerate().filter(|(_, o)| g.map_or(st.storable[o.0.i()] && !self.hidden(o.0.i()), |g| o.0.i() == g)).map(|(o, h)| mix[o] * c.econ.price[h.0.i()]).sum();
                if each > 0.0 { made[c.regions[p.region as usize].id.i()] += p.capacity * p.utilization * each * WEEKS_PER_YEAR / c.econ.m.fx.max(1e-9); }
            }
        }
        let owner: Vec<u16> = { let mut v = vec![0; w.region_loc.len()]; for c in &w.countries { for r in &c.regions { v[r.id.i()] = r.occupied_by.unwrap_or(c.id).0; } } v };
        let mut out = json!({"country": self.id, "kind": "good", "unit": "usd", "values": made, "owner": owner});
        let Some(g) = g else { return Ok(out) };
        let me = self.id.i();
        let mut edges: BTreeMap<u32, [f64; 3]> = BTreeMap::new();
        let mut pairs: Vec<(usize, usize, f64)> = vec![];
        for to in w.countries.iter().filter(|c| c.alive()) { for s in &w.trade.shares[to.id.i()][g] { let v = self.deal(to.id.i(), s.0.i(), g); if v > 0.0 { pairs.push((s.0.i(), to.id.i(), v)); } } }
        for (a, b, v) in &pairs {
            let (from, to) = (CountryId(*a as u16), CountryId(*b as u16));
            if st.cargo(g).is_none() { continue; }
            let way = trade::way(st, w, from, to, g);
            let side = if *b == me { 1 } else if *a == me { 2 } else { 0 };
            for (r, part) in [(way.main, (1.0 - way.lng) * (1.0 - way.air)), (way.alt, way.lng)] { let Some(r) = r.filter(|_| part > 0.0) else { continue }; for e in &w.trade.routes[r].edges { edges.entry(*e).or_default()[side] += v * part; } }
        }
        let n = w.countries.len();
        let (mut into, mut away) = (vec![(0.0, 0usize, 0.0); n], vec![(0.0, 0usize, 0.0); n]);
        for (a, b, v) in &pairs { for (side, at, o) in [(&mut into, *b, *a), (&mut away, *a, *b)] { let s = &mut side[at]; s.2 += v; if *v > s.0 { s.0 = *v; s.1 = o; } } }
        let who: Vec<Value> = w.countries.iter().filter(|c| c.alive()).filter_map(|c| {
            let k = c.id.i();
            let used = c.econ.x.dem[g] * c.econ.price[g] * WEEKS_PER_YEAR / c.econ.m.fx.max(1e-9);
            if into[k].2 + away[k].2 + used <= 0.0 { return None; }
            let share = ratio(c.econ.imports[g], c.econ.supply[g]).min(1.0);
            let of = |s: &(f64, usize, f64)| if s.2 > 0.0 { json!({"country": s.1, "share": s.0 / s.2}) } else { Value::Null };
            Some(json!({"country": c.id, "used": used, "made": ((c.econ.supply[g] - c.econ.imports[g]).max(0.0)) * c.econ.price[g] * WEEKS_PER_YEAR / c.econ.m.fx.max(1e-9), "abroad": share, "in": into[k].2, "out": away[k].2, "supplier": of(&into[k]), "buyer": of(&away[k])}))
        }).collect();
        let mut list: BTreeMap<usize, [f64; 2]> = BTreeMap::new();
        for (a, b, v) in &pairs { if *a == me { list.entry(*b).or_default()[0] += v; } if *b == me { list.entry(*a).or_default()[1] += v; } }
        let mut list: Vec<(usize, [f64; 2])> = list.into_iter().collect();
        list.sort_by(|a, b| (b.1[0] + b.1[1]).total_cmp(&(a.1[0] + a.1[1])));
        out["good"] = json!({"id": self.d.goods[g].id, "name": self.good_name(g)});
        out["out"] = json!(away[me].2);
        out["in"] = json!(into[me].2);
        out["list"] = json!(list.iter().map(|(c, v)| json!({"country": c, "out": v[0], "in": v[1]})).collect::<Vec<_>>());
        out["who"] = json!(who);
        out["edges"] = json!(edges.iter().map(|(i, v)| { let e = &w.network.edges[*i as usize]; json!([i, v[0].round(), v[1].round(), v[2].round(), e.a, e.b]) }).collect::<Vec<_>>());
        Ok(out)
    }
}

pub struct Touch { pub good: usize, pub share: f64, pub push: f64 }
pub fn touches(st: &Stat, d: &GameData, c: &Country, g: usize, months: usize) -> Vec<Touch> { Web::new(st, d, c).next(st, g, moved(c, &d.goods[g].id, months).map_or(0.0, |v| v.0)) }
