use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lane { People, Goods, Transit, Pipes, Ports, Air }
impl Lane {
    pub const ALL: [Lane; 6] = [Lane::People, Lane::Goods, Lane::Transit, Lane::Pipes, Lane::Ports, Lane::Air];
    pub fn id(self) -> &'static str { match self { Lane::People => "people", Lane::Goods => "goods", Lane::Transit => "transit", Lane::Pipes => "pipes", Lane::Ports => "ports", Lane::Air => "air" } }
    pub fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|m| m.id() == s) }
    pub fn levels(self) -> &'static [Bar] {
        match self {
            Lane::People | Lane::Goods => &[Bar::Open, Bar::Checks, Bar::Closed],
            Lane::Transit => &[Bar::Open, Bar::Fee, Bar::Quota, Bar::Closed],
            Lane::Pipes => &[Bar::Open, Bar::Reduced, Bar::Closed],
            Lane::Ports | Lane::Air => &[Bar::Open, Bar::Closed],
        }
    }
    pub fn local(self) -> bool { matches!(self, Lane::People | Lane::Goods | Lane::Pipes) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bar { #[default] Open, Checks, Fee, Quota, Reduced, Closed }
impl Bar {
    pub const ALL: [Bar; 6] = [Bar::Open, Bar::Checks, Bar::Fee, Bar::Quota, Bar::Reduced, Bar::Closed];
    pub fn id(self) -> &'static str { match self { Bar::Open => "open", Bar::Checks => "checks", Bar::Fee => "fee", Bar::Quota => "quota", Bar::Reduced => "reduced", Bar::Closed => "closed" } }
    pub fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|m| m.id() == s) }
    pub fn weight(self) -> f64 { match self { Bar::Open => 0.0, Bar::Checks => 0.3, Bar::Fee => 0.25, Bar::Quota => 0.45, Bar::Reduced => 0.55, Bar::Closed => 1.0 } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BorderOrder {
    pub by: CountryId,
    pub on: Option<CountryId>,
    pub matter: Lane,
    pub level: Bar,
    #[serde(default)]
    pub rate: f64,
    #[serde(default)]
    pub quota: f64,
    #[serde(default)]
    pub region: Option<RegionId>,
    pub since: Date,
    #[serde(default)]
    pub until: Option<Date>,
    pub cause: Option<CauseId>,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub warned: Option<Date>,
    #[serde(default)]
    pub inherited: bool,
    #[serde(default)]
    pub root: Option<Bar>,
}
impl BorderOrder {
    pub fn new(by: CountryId, on: Option<CountryId>, matter: Lane, level: Bar, since: Date, why: &str) -> Self { BorderOrder { by, on, matter, level, rate: 0.0, quota: 0.0, region: None, since, until: None, cause: None, why: why.into(), warned: None, inherited: false, root: None } }
    pub fn what(&self) -> String { format!("#border.{}.{}", self.matter.id(), self.level.id()) }
    pub fn weight(&self) -> f64 { let k = self.level.weight(); if self.level == Bar::Fee { k * (self.rate / 0.05).clamp(0.1, 3.0) } else if self.region.is_some() { k * 0.6 } else { k } }
    pub fn slot(&self) -> (CountryId, Option<CountryId>, Lane) { (self.by, self.on, self.matter) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShutKind { Crossing, Goods, Pipes, Protest, Derelict, Other }
impl ShutKind { pub fn id(self) -> &'static str { match self { ShutKind::Crossing => "crossing", ShutKind::Goods => "goods", ShutKind::Pipes => "pipes", ShutKind::Protest => "protest", ShutKind::Derelict => "derelict", ShutKind::Other => "other" } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shut { pub who: Option<CountryId>, pub since: Date, pub cause: Option<CauseId>, pub kind: ShutKind }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Blockade {
    pub id: u32,
    pub country: CountryId,
    pub on: CountryId,
    pub group: u8,
    pub edges: Vec<u32>,
    pub grievance: String,
    pub weight: f64,
    pub since: Date,
    pub stamina: f64,
    pub cause: CauseId,
    #[serde(default)]
    pub ended: Option<(Date, String)>,
    #[serde(default)]
    pub promise: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Haul { pub kt: f64, pub value: f64, pub norm: f64, pub fees: f64, pub fees_y: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lifted { pub order: BorderOrder, pub ended: Date, pub how: String }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Borders {
    #[serde(default)]
    pub orders: Vec<BorderOrder>,
    #[serde(default)]
    pub shut: BTreeMap<u32, Vec<Shut>>,
    #[serde(default)]
    pub blockades: Vec<Blockade>,
    #[serde(default)]
    pub anger: Vec<(CountryId, CountryId, u8, f64)>,
    #[serde(default)]
    pub haul: Vec<Haul>,
    #[serde(default)]
    pub smuggling: BTreeMap<CountryId, f64>,
    #[serde(default)]
    pub past: Vec<Lifted>,
    #[serde(default)]
    pub meals: BTreeMap<CountryId, Vec<(CountryId, f64)>>,
    #[serde(default)]
    pub quiet: bool,
    #[serde(default)]
    pub next: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules { pub barred: Vec<CountryId>, pub docks: Vec<CountryId>, pub fees: Vec<(CountryId, f64)>, pub permits: Vec<(CountryId, f64)> }
impl Rules { pub fn free(&self) -> bool { self.barred.is_empty() && self.docks.is_empty() && self.fees.is_empty() && self.permits.is_empty() } }

pub const HOLD_CHECKS: f64 = 0.35;
pub const HOLD_PIPES: f64 = 0.6;

impl Borders {
    pub fn live(&self) -> impl Iterator<Item = &BorderOrder> { self.orders.iter().filter(|o| !o.inherited) }
    pub fn active(&self) -> bool { self.live().next().is_some() || self.blockades.iter().any(|b| b.ended.is_none()) || self.shut.values().flatten().any(|s| s.kind == ShutKind::Crossing) }
    pub fn get(&self, by: CountryId, on: Option<CountryId>, m: Lane) -> Option<&BorderOrder> { self.orders.iter().find(|o| o.by == by && o.on == on && o.matter == m) }
    pub fn level(&self, by: CountryId, on: CountryId, m: Lane) -> Bar {
        self.live().filter(|o| o.by == by && o.matter == m && o.on.is_none_or(|x| x == on) && o.region.is_none()).map(|o| o.level).max().unwrap_or_default()
    }
    pub fn touches(&self, c: CountryId) -> bool { self.live().any(|o| (o.by == c || o.on.is_none_or(|x| x == c)) && matches!(o.matter, Lane::Goods | Lane::Transit | Lane::Ports)) }
    pub fn contact(&self, a: CountryId, b: CountryId) -> f64 {
        let one = |x, y| match self.level(x, y, Lane::People) { Bar::Closed => 0.18, Bar::Checks => 0.75, _ => 1.0 };
        let goods = |x, y| if self.level(x, y, Lane::Goods) == Bar::Closed { 0.85 } else { 1.0 };
        let sky = |x, y| if self.level(x, y, Lane::Air) == Bar::Closed { 0.8 } else { 1.0 };
        let (x, y): (f64, f64) = (one(a, b), one(b, a));
        x.min(y) * x.max(y).sqrt() * goods(a, b) * goods(b, a) * sky(a, b) * sky(b, a)
    }
    pub fn pairs(&self) -> Vec<(CountryId, CountryId)> {
        let mut v: Vec<(CountryId, CountryId)> = self.live().filter(|o| matches!(o.matter, Lane::People | Lane::Goods | Lane::Air)).filter_map(|o| o.on.map(|t| (o.by.min(t), o.by.max(t)))).collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn welcome(&self, c: CountryId) -> f64 { 1.0 - (0.12 * self.live().filter(|o| o.by == c && o.matter == Lane::People).map(BorderOrder::weight).sum::<f64>()).min(0.4) }
    pub fn entry(&self, into: CountryId, from: CountryId) -> f64 {
        let k = match self.level(into, from, Lane::People) { Bar::Closed => 0.15, Bar::Checks => 0.7, _ => 1.0 };
        k * match self.level(from, into, Lane::People) { Bar::Closed => 0.5, _ => 1.0 }
    }
    pub fn passage(&self, from: CountryId, to: CountryId) -> Rules {
        let mut p = Rules::default();
        for o in self.live().filter(|o| o.region.is_none() && o.on.is_none_or(|x| x == from || x == to)) {
            match (o.matter, o.level) {
                (Lane::Ports, Bar::Closed) if o.on.is_some() => p.docks.push(o.by),
                _ if o.by == from || o.by == to => {}
                (Lane::Transit, Bar::Closed) => p.barred.push(o.by),
                (Lane::Transit, Bar::Fee) => match p.fees.iter_mut().find(|f| f.0 == o.by) { Some(f) => f.1 = f.1.max(o.rate), None => p.fees.push((o.by, o.rate)) },
                (Lane::Transit, Bar::Quota) => p.permits.push((o.by, o.quota)),
                _ => {}
            }
        }
        p
    }
    pub fn stamp(&self) -> u64 {
        self.live().filter(|o| matches!(o.matter, Lane::Transit | Lane::Ports)).fold(0, |h, o| {
            let k = (o.by.0 as u64) << 40 | (o.on.map_or(0xffff, |x| x.0) as u64) << 16 | (o.matter as u64) << 8 | o.level as u64;
            crate::rng::mix(h ^ k ^ (o.rate * 1e4) as u64 ^ ((o.quota * 1e2) as u64) << 24)
        })
    }
    pub fn put(&mut self, o: BorderOrder) -> Option<BorderOrder> {
        let i = self.orders.iter().position(|x| x.slot() == o.slot());
        let old = i.map(|i| self.orders.remove(i));
        if o.level != Bar::Open {
            let since = old.as_ref().filter(|x| x.level == o.level && !x.inherited).map_or(o.since, |x| x.since);
            let root = if o.inherited { None } else { o.root.or(old.as_ref().and_then(|x| if x.inherited { Some(x.level) } else { x.root })) };
            let at = self.orders.partition_point(|x| x.slot() < o.slot());
            self.orders.insert(at, BorderOrder { since, root, ..o });
        }
        old
    }
    pub fn file(&mut self, order: BorderOrder, ended: Date, how: &str) {
        self.past.push(Lifted { order, ended, how: how.into() });
        if self.past.len() > 400 { let n = self.past.len() - 400; self.past.drain(..n); }
    }
    pub fn blocked(&self, id: u32) -> Option<&Blockade> { self.blockades.iter().find(|b| b.id == id && b.ended.is_none()) }
}

impl World {
    pub fn crossing(&self, e: &Edge) -> Option<(CountryId, CountryId)> {
        let n = self.network.regions;
        if e.a >= n || e.b >= n { return None; }
        let (a, b) = (self.region_loc[e.a as usize].0, self.region_loc[e.b as usize].0);
        (a != b).then_some((a, b))
    }
    pub fn crossings(&self, a: CountryId, b: CountryId) -> impl Iterator<Item = (u32, &Edge)> {
        self.network.edges.iter().enumerate().filter(move |(_, e)| self.crossing(e).is_some_and(|p| p == (a, b) || p == (b, a))).map(|(i, e)| (i as u32, e))
    }
    pub fn neighbours(&self, c: CountryId) -> Vec<CountryId> {
        let mut out: Vec<CountryId> = self.network.edges.iter().filter(|e| matches!(e.mode, Mode::Road | Mode::Rail)).filter_map(|e| self.crossing(e)).filter_map(|(a, b)| if a == c { Some(b) } else if b == c { Some(a) } else { None }).collect();
        out.sort();
        out.dedup();
        out
    }
    #[allow(clippy::too_many_arguments)]
    pub fn border_law(&self, data: &GameData, by: CountryId, country: Option<&str>, matter: &str, level: &str, rate: f64, quota: f64) -> Result<BorderOrder, String> {
        let on = country.map(|k| data.find_country(k).ok_or(format!("unknown country {k}"))).transpose()?;
        let (lane, bar) = (Lane::parse(matter).ok_or("unknown matter")?, Bar::parse(level).ok_or("unknown state")?);
        if !lane.levels().contains(&bar) { return Err("this level does not fit this matter".into()); }
        if on.is_none() && lane != Lane::Transit { return Err("name the neighbour".into()); }
        if let Some(t) = on.filter(|_| lane.local()) {
            let fits = |m: Mode| if lane == Lane::Pipes { matches!(m, Mode::PipelineOil | Mode::PipelineGas | Mode::Power) } else { matches!(m, Mode::Road | Mode::Rail) };
            if !self.crossings(by, t).any(|(_, e)| fits(e.mode)) { return Err("we share no land border with this country".into()); }
        }
        if lane == Lane::Ports && !self.country(by).regions.iter().any(|r| r.coastal) { return Err("we have no seaports".into()); }
        let mut o = BorderOrder::new(by, on, lane, bar, self.date, "law");
        if bar == Bar::Fee { o.rate = if rate > 0.0 { rate.clamp(0.002, 0.3) } else { 0.02 }; }
        if bar == Bar::Quota { o.quota = if quota > 0.0 { quota } else { 0.5 * self.trade.routes.iter().filter(|r| r.load > 0.0 && on.is_none_or(|t| r.from == t || r.to == t) && matches!(r.cargo, Cargo::General | Cargo::Liquid) && self.hosts(r).contains(&by)).map(|r| r.load).sum::<f64>() }; }
        Ok(o)
    }
    pub fn frontiers(&self, r: &Route) -> Vec<(u32, CountryId, CountryId)> {
        self.trail(r.from, &r.edges).into_iter().zip(&r.edges).filter(|((u, v), _)| *u < self.network.regions && *v < self.network.regions).map(|((u, v), e)| (*e, self.region_loc[u as usize].0, self.region_loc[v as usize].0)).filter(|x| x.1 != x.2).collect()
    }
    pub fn order_border(&mut self, new: BorderOrder, how: &str) -> Option<BorderOrder> {
        let (by, on, matter) = new.slot();
        let old = self.borders.put(new.clone());
        if how != "law" {
            let named = on.map(|t| self.country(t).iso3.clone());
            self.country_mut(by).measures.retain(|m| !matches!(&m.op, crate::laws::LawOp::Border { country, matter: k, .. } if *country == named && k == matter.id()));
        }
        let before = old.as_ref().map_or(0.0, BorderOrder::weight);
        let delta = new.weight() - before;
        if new.level == Bar::Open || delta < 0.0 { if let Some(o) = &old { let now = self.date; self.borders.file(o.clone(), now, how); } }
        self.derive_borders();
        if old.is_none() && new.level == Bar::Open { return None; }
        let bite = match matter { Lane::People => 9.0, Lane::Goods => 13.0, Lane::Transit => 11.0, Lane::Pipes => 18.0, Lane::Ports => 10.0, Lane::Air => 8.0 };
        if let Some(t) = on {
            let d = if delta >= 0.0 { -bite * delta } else { -0.55 * bite * delta };
            let r = self.diplomacy.rel_mut(by, t);
            r.score = (r.score + d).clamp(-100.0, 100.0);
            r.base = (r.base + 0.45 * d).clamp(-100.0, 100.0);
        }
        let target = on.map_or(serde_json::json!("#border.everyone"), |t| serde_json::json!(EntityRef::Country(t)));
        let shown = if new.level == Bar::Open { old.as_ref().unwrap_or(&new) } else { &new };
        let mut e = Event::new(if new.level == Bar::Open { "border_lifted" } else { "border_order" }, 34.0 + 16.0 * shown.weight().min(1.4) + if matter == Lane::Pipes { 6.0 } else { 0.0 }).country(by);
        if let Some(t) = on { e = e.country(t); }
        if let Some(c) = new.cause { e = e.cause(c); }
        let mut args = Args::new();
        args.insert("by".into(), serde_json::json!(EntityRef::Country(by)));
        args.insert("on".into(), target);
        args.insert("what".into(), serde_json::json!(shown.what()));
        args.insert("why".into(), serde_json::json!(format!("#border.why.{}", if new.why.is_empty() { "decision" } else { &new.why })));
        self.emit(e.args(args));
        old
    }
    pub fn trail(&self, from: CountryId, edges: &[u32]) -> Vec<(u16, u16)> {
        let at = |i: usize| edges.get(i).and_then(|e| self.network.edges.get(*e as usize)).map(|e| (e.a, e.b));
        let Some((a, b)) = at(0) else { return vec![] };
        let start = match at(1) {
            Some((c, d)) if a == c || a == d => b,
            Some(_) => a,
            None => if a < self.network.regions && self.region_loc[a as usize].0 == from { a } else { b },
        };
        let mut here = start;
        (0..edges.len()).filter_map(at).map(|(a, b)| { let next = if a == here { b } else { a }; let step = (here, next); here = next; step }).collect()
    }
    pub fn hosts(&self, r: &Route) -> Vec<CountryId> {
        let mut out: Vec<CountryId> = vec![];
        for (_, v) in self.trail(r.from, &r.edges) {
            if v >= self.network.regions { continue; }
            let c = self.region_loc[v as usize].0;
            if c != r.from && c != r.to && !out.contains(&c) { out.push(c); }
        }
        out
    }
    pub fn derive_borders(&mut self) {
        let today = self.date;
        let mut shut = std::mem::take(&mut self.borders.shut);
        for (i, e) in self.network.edges.iter().enumerate() {
            let i = i as u32;
            if e.closed && !shut.contains_key(&i) { shut.insert(i, vec![Shut { who: None, since: today, cause: None, kind: if e.capacity <= 0.0 { ShutKind::Derelict } else { ShutKind::Other } }]); }
        }
        let regime = |o: &BorderOrder| match (o.matter, o.level) { (Lane::Goods, Bar::Closed) => Some(ShutKind::Goods), (Lane::Pipes, Bar::Closed) => Some(ShutKind::Pipes), _ => None };
        let wanted: Vec<(CountryId, CountryId, ShutKind, Date, Option<CauseId>)> = self.borders.live().filter_map(|o| Some((o.by, o.on?, regime(o)?, o.since, o.cause))).collect();
        let held: Vec<(CountryId, CountryId, bool)> = self.borders.live().filter_map(|o| match (o.matter, o.level) { (Lane::Goods, Bar::Checks) => Some((o.by, o.on?, true)), (Lane::Pipes, Bar::Reduced) => Some((o.by, o.on?, false)), _ => None }).collect();
        let blocked: Vec<(CountryId, u32)> = self.borders.blockades.iter().filter(|b| b.ended.is_none()).flat_map(|b| b.edges.iter().map(|e| (b.country, *e))).collect();
        let land = |m: Mode| matches!(m, Mode::Road | Mode::Rail);
        let n = self.network.edges.len() as u32;
        shut.retain(|i, _| *i < n);
        for i in 0..n {
            let e = &self.network.edges[i as usize];
            let ends = self.crossing(e);
            let pair = |a: CountryId, b: CountryId| ends.is_some_and(|p| p == (a, b) || p == (b, a));
            let hold = if held.is_empty() || ends.is_none() { 0.0 } else { held.iter().filter(|(a, b, l)| *l == land(e.mode) && e.mode != Mode::Sea && pair(*a, *b)).map(|h| if h.2 { HOLD_CHECKS } else { HOLD_PIPES }).fold(0.0, f64::max) };
            let (mode, capacity) = (e.mode, e.capacity);
            if let Some(v) = shut.get_mut(&i) {
                v.retain(|s| match s.kind {
                    ShutKind::Derelict => capacity <= 0.0,
                    ShutKind::Other => true,
                    ShutKind::Crossing => ends.is_some_and(|(a, b)| s.who == Some(a) || s.who == Some(b)),
                    ShutKind::Protest => s.who.is_some_and(|w| blocked.contains(&(w, i))),
                    ShutKind::Goods | ShutKind::Pipes => wanted.iter().any(|(a, b, k, ..)| s.who == Some(*a) && *k == s.kind && pair(*a, *b)),
                });
            }
            for (a, b, k, since, cause) in &wanted {
                let fits = if *k == ShutKind::Goods { land(mode) } else { !land(mode) && mode != Mode::Sea };
                if !fits || !pair(*a, *b) { continue; }
                let v = shut.entry(i).or_default();
                if !v.iter().any(|s| s.who == Some(*a) && s.kind == *k) { v.push(Shut { who: Some(*a), since: *since, cause: *cause, kind: *k }); }
            }
            let e = &mut self.network.edges[i as usize];
            e.closed = shut.get(&i).is_some_and(|v| !v.is_empty());
            e.hold = hold;
        }
        shut.retain(|_, v| !v.is_empty());
        self.borders.shut = shut;
    }
}
