use crate::{data::*, ids::*, model::*};
use std::{collections::BTreeMap, sync::Arc};

const EXTENSIVE: [&str; 9] = ["gdp", "gdp_real", "exports", "imports", "revenue", "spending", "debt", "reserves", "population"];
const BY_PEOPLE: [&str; 4] = ["labor_force", "net_migration", "mil_personnel", "patents"];

fn weight(r: &Region) -> f64 { if r.econ.gdp_y > 0.0 { r.econ.gdp_y } else { r.pop.total() * 1e-6 } }

pub fn code(data: &GameData, name: &str) -> String {
    let l: Vec<char> = name.chars().filter_map(|c| { let c = c.to_ascii_uppercase(); c.is_ascii_uppercase().then_some(c) }).collect();
    let free = |s: &String| data.find_country(s).is_none() && data.dormant(s).is_none();
    for a in 1..l.len().max(1) { for b in a + 1..l.len() { let s: String = [l[0], l[a], l[b]].iter().collect(); if free(&s) { return s; } } }
    (0..1000).map(|i| format!("Q{i:02}")).find(free).unwrap_or_else(|| "QQQ".into())
}
fn tint(n: usize) -> String {
    let h = (n as f64 * 0.618_034).fract() * 6.0;
    let (lo, hi) = (96.0, 196.0);
    let x = lo + (hi - lo) * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 { 0 => (hi, x, lo), 1 => (x, hi, lo), 2 => (lo, hi, x), 3 => (lo, x, hi), 4 => (x, lo, hi), _ => (hi, lo, x) };
    format!("#{:02x}{:02x}{:02x}", r as u8, g as u8, b as u8)
}
fn part(map: &BTreeMap<String, f64>, regions: &[&RegionDef], all: &[&RegionDef], of: impl Fn(&RegionDef, &str) -> f64) -> BTreeMap<String, f64> {
    map.iter().map(|(k, v)| { let s: f64 = all.iter().map(|r| of(r, k)).sum(); (k.clone(), if s > 0.0 { v * regions.iter().map(|r| of(r, k)).sum::<f64>() / s } else { 0.0 }) }).filter(|x| x.1 > 0.0).collect()
}

pub fn define(w: &World, data: &GameData, h: &Handover) -> CountryDef {
    let parent = w.country(h.from);
    let mut def = data.countries[h.from.i()].clone();
    let known = h.state.as_deref().and_then(|k| data.dormant(k));
    let here: Vec<&Region> = parent.regions.iter().filter(|r| h.regions.contains(&r.id)).collect();
    let main = here.iter().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total()).then(b.id.cmp(&a.id))).expect("a state with regions");
    let place = &data.regions[main.id.i()];
    let all: Vec<&RegionDef> = parent.regions.iter().map(|r| &data.regions[r.id.i()]).collect();
    let mine: Vec<&RegionDef> = here.iter().map(|r| &data.regions[r.id.i()]).collect();
    let people = here.iter().map(|r| r.pop.total()).sum::<f64>() / parent.population().max(1e-9);
    let output = here.iter().map(|r| weight(r)).sum::<f64>() / parent.regions.iter().map(weight).sum::<f64>().max(1e-12);
    let named = h.state.as_deref().and_then(|k| k.split_once('|'));
    let (pl, en) = match (known, named) { (Some(k), _) => (k.name_pl.clone(), k.name_en.clone()), (_, Some((a, b))) => (a.trim().into(), b.trim().into()), _ => (place.name_pl.clone(), place.name_en.clone()) };
    def.iso3 = known.map_or_else(|| code(data, &en), |k| k.iso3.clone());
    def.iso2 = known.map_or(String::new(), |k| k.iso2.clone());
    (def.name_pl, def.name_en) = (pl, en);
    def.color = known.map(|k| k.color.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| tint(data.countries.len()));
    if let Some(k) = known.filter(|k| !k.continent.is_empty()) { def.continent = k.continent.clone(); }
    def.capital_region = known.and_then(|k| data.find_region(&k.capital)).filter(|r| h.regions.contains(r)).map_or_else(|| place.id.clone(), |r| data.regions[r.i()].id.clone());
    def.blocs.clear();
    def.kin = def.kin.or_else(|| Some(parent.iso3.clone()));
    def.nuclear = false;
    let total = here.iter().map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    for (k, v) in &mut def.ind {
        *v *= match k.as_str() { "gdp_musd" | "reserves_musd" => output, "gdp_pc_ppp" => output / people.max(1e-9), k if BY_PEOPLE.contains(&k) => people, _ => 1.0 };
    }
    def.ind.insert("population".into(), total * 1000.0);
    def.ind.insert("pop_0_14".into(), here.iter().map(|r| r.pop.aged(0, 15)).sum::<f64>() / total);
    def.ind.insert("pop_65p".into(), here.iter().map(|r| r.pop.aged(65, 85)).sum::<f64>() / total);
    let p = &mut def.production;
    for v in [&mut p.crude_oil_twh, &mut p.natural_gas_twh, &mut p.coal_twh, &mut p.electricity_twh] { *v *= output; }
    let mines = part(&def.minerals, &mine, &all, |r, k| r.minerals.get(k).copied().unwrap_or(0.0));
    let fields = part(&def.crops, &mine, &all, |r, _| r.arable * r.area_km2);
    (def.minerals, def.crops) = (mines, fields);
    for r in &mine { for (k, v) in &r.specialties { let e = def.specialties.entry(k.clone()).or_insert(*v); *e = e.max(*v); } }
    def
}

fn join(w: &mut World, parent: CountryId) {
    let n = w.countries.len() - 1;
    let id = CountryId(n as u16);
    let d = &mut w.diplomacy;
    d.n = n + 1;
    for lo in 0..=n {
        let score = if lo == n || lo == parent.i() { 0.0 } else { 0.4 * d.score(parent, CountryId(lo as u16)) };
        d.rel.push(Relation { score, base: score, trust: [0.5; 2], threat: [0.0; 2] });
    }
    d.resolve.push(0.5);
    for c in &mut w.countries { if c.id != id && c.services.intel.len() == n { let v = c.services.intel[parent.i()]; c.services.intel.push(if c.id == parent { v.max(0.6) } else { v * 0.6 }); } }
    let o = &mut w.orgs;
    for b in o.bodies.values_mut() { b.standing.push(orgs::Standing::Out); }
    macro_rules! grow { ($($f:ident),*) => { $( if o.$f.len() == n { o.$f.push(Default::default()); } )* } }
    grow!(quota, safeguards, isolation, vetoes, arrears, withheld, closed_polls);
    if w.climate.care.len() == n { let c = w.climate.care[parent.i()]; w.climate.care.push(c); }
}

fn blank(w: &World, id: CountryId, parent: CountryId, def: &CountryDef, capital: RegionId, coin: Coin) -> Country {
    let p = w.country(parent);
    let keep = |o: &crate::laws::LawOp| !matches!(o, crate::laws::LawOp::Embargo { .. } | crate::laws::LawOp::Border { .. } | crate::laws::LawOp::Tariff { country: Some(_), .. } | crate::laws::LawOp::Nationalize { .. } | crate::laws::LawOp::Privatize { .. } | crate::laws::LawOp::BanParty { .. });
    let mut services = p.services.clone();
    services.intel.resize(w.countries.len(), 0.0);
    if let Some(v) = services.intel.get_mut(parent.i()) { *v = 0.6; }
    if services.intel.len() == id.i() { services.intel.push(1.0); } else { services.intel[id.i()] = 1.0; }
    services.findings.clear();
    services.watched.clear();
    services.dossiers.clear();
    services.focus.clear();
    services.pressure = Default::default();
    services.points = 0.0;
    let mut econ = p.econ.clone();
    econ.reserves.iter_mut().for_each(|x| *x = 0.0);
    let mut society = p.society.clone();
    society.felt.clear();
    society.faith.sponsors.clear();
    society.faith.told.clear();
    let mut tech = p.tech.clone();
    tech.ventures.clear();
    tech.controls.clear();
    tech.built.clear();
    let _ = coin;
    Country {
        id, iso3: def.iso3.clone(), tier: p.tier, color: def.color.clone(), capital, currency: p.currency.clone(), blocs: vec![], controller: Controller::Algorithm,
        policies: p.policies.clone(), measures: p.measures.iter().filter(|m| keep(&m.op)).cloned().collect(), pending_ops: vec![], institutions: p.institutions.clone(), regions: vec![], firms: vec![],
        econ, society, politics: Politics::default(), services, military: Military::default(), forces: Forces::default(), tech, media: vec![], ai: AiState::default(), history: p.history.clone(), explain: Default::default(), why: Default::default(), market: Default::default(), bureaus: p.bureaus.clone(),
    }
}

pub fn carry(w: &mut World, data: &mut Arc<GameData>, mut h: Handover) -> Option<Change> {
    h.regions.retain(|r| r.i() < w.region_loc.len() && w.owner(*r) == h.from);
    h.regions.sort();
    h.regions.dedup();
    if h.regions.is_empty() || h.to == Some(h.from) { return None; }
    let old = w.country(h.from);
    let whole = old.regions.len() == h.regions.len();
    let inside = |r: &&Region| h.regions.contains(&r.id);
    let people = if whole { 1.0 } else { old.regions.iter().filter(inside).map(|r| r.pop.total()).sum::<f64>() / old.population().max(1e-9) };
    let output = if whole { 1.0 } else { old.regions.iter().filter(inside).map(weight).sum::<f64>() / old.regions.iter().map(weight).sum::<f64>().max(1e-12) };
    let (to, founded) = match h.to {
        Some(c) if w.countries.get(c.i()).is_some_and(|x| x.alive()) => (c, false),
        Some(_) => return None,
        None => {
            if whole { return None; }
            let again = h.state.as_deref().and_then(|k| data.find_country(k));
            if let Some(c) = again.filter(|c| *c != h.from && w.country(*c).alive()) { (c, false) } else {
                let def = match again { Some(c) => data.countries[c.i()].clone(), None => define(w, data, &h) };
                let capital = data.find_region(&def.capital_region).filter(|r| h.regions.contains(r)).unwrap_or(h.regions[0]);
                let id = again.unwrap_or(CountryId(w.countries.len() as u16));
                let mut c = blank(w, id, h.from, &def, capital, h.coin);
                for (k, v) in &mut c.history { if EXTENSIVE.contains(&k.as_str()) { let s = if k == "population" { people } else { output } as f32; v.iter_mut().for_each(|x| *x *= s); } }
                if again.is_some() { w.countries[id.i()] = c; } else {
                    w.countries.push(c);
                    join(w, h.from);
                    Arc::make_mut(data).enlist(def.clone());
                }
                w.territory.states.push(Statehood { country: id, parent: h.from, since: w.date, basis: h.basis, def, recognised: vec![id], ended: None, cause: h.cause });
                (id, true)
            }
        }
    };
    let old_capital = w.country(h.from).capital;
    let list = std::mem::take(&mut w.country_mut(h.from).regions);
    let (mut kept, mut moved, mut stay) = (vec![], vec![], vec![]);
    let base = w.country(to).regions.len();
    let mut taken = vec![];
    for (was, mut r) in list.into_iter().enumerate() {
        if h.regions.contains(&r.id) {
            if r.occupied_by.is_some_and(|x| x == to || Some(x) == h.by && founded) { r.occupied_by = None; }
            moved.push(Moved { region: r.id, was, now: base + taken.len() });
            kept.push(None);
            taken.push(r);
        } else {
            kept.push(Some(stay.len()));
            stay.push(r);
        }
    }
    w.country_mut(h.from).regions = stay;
    w.country_mut(to).regions.extend(taken);
    w.reindex_regions();
    let c = w.country_mut(h.from);
    if h.regions.contains(&old_capital) && let Some(r) = c.regions.iter().max_by(|a, b| (a.occupied_by.is_none(), a.pop.total()).partial_cmp(&(b.occupied_by.is_none(), b.pop.total())).unwrap_or(std::cmp::Ordering::Equal)) { c.capital = r.id; }
    let ended = !w.country(h.from).alive();
    let date = w.date;
    if ended { w.country_mut(h.from).controller = Controller::Algorithm; for s in w.territory.states.iter_mut().filter(|s| s.country == h.from && s.ended.is_none()) { s.ended = Some(date); } }
    w.territory.stamp += 1;
    for m in &moved { w.territory.past.push(Handed { region: m.region, from: h.from, to, date, kind: h.kind, basis: h.basis, cause: h.cause }); }
    Some(Change { id: h.id, kind: h.kind, basis: h.basis, from: h.from, to, by: h.by, founded, ended, moved, kept, old_capital, people, output, debt: h.debt.clamp(0.0, 2.0), coin: h.coin, army: h.army.clamp(0.0, 2.0), support: h.support, price: h.price, regime: h.regime, cause: h.cause, date })
}

pub fn restore(w: &World, data: &mut Arc<GameData>) {
    for s in &w.territory.states { if data.find_country(&s.def.iso3).is_none() { Arc::make_mut(data).enlist(s.def.clone()); } }
}

impl World {
    pub fn rename_firms(&mut self, map: &BTreeMap<FirmId, FirmId>) {
        if map.is_empty() { return; }
        let id = |f: &mut FirmId| if let Some(n) = map.get(f) { *f = *n; };
        let fix = |e: &mut EntityRef| if let EntityRef::Firm(f) = e && let Some(n) = map.get(f) { *f = *n; };
        let args = |a: &mut Args| for v in a.values_mut() { if let Some(EntityRef::Firm(f)) = v.as_str().filter(|s| s.starts_with("firm:")).and_then(|s| s.parse().ok()) && let Some(n) = map.get(&f) { *v = serde_json::json!(EntityRef::Firm(*n)); } };
        let mut ties = false;
        for t in &mut self.ties.list { for e in [&mut t.from, &mut t.to] { let was = *e; fix(e); ties |= *e != was; } }
        if ties { self.ties.reindex(); }
        for p in &mut self.people {
            if let Some(e) = &mut p.employer { fix(e); }
            for (a, b) in map { if let Some(v) = p.opinion.remove(&EntityRef::Firm(*a)) { p.opinion.insert(EntityRef::Firm(*b), v); } }
            for m in &mut p.memories { fix(&mut m.about); m.via.iter_mut().for_each(fix); args(&mut m.args); }
            for s in &mut p.secrets { s.known_by.iter_mut().for_each(fix); args(&mut s.args); }
        }
        for (a, b) in map {
            let old = &mut self.countries[a.country().i()].market;
            let Some(i) = old.at(a.idx()) else { continue };
            let mut l = old.list.remove(i);
            if a.country() != b.country() { match old.list.first_mut() { Some(k) => k.pot += l.pot, None => old.bought += l.pot } l.pot = 0.0; l.due = 0.0; }
            l.firm = b.idx() as u32;
            self.countries[b.country().i()].market.add(l);
        }
        for c in &mut self.countries {
            for f in &mut c.firms { for o in &mut f.owners { fix(&mut o.0); } }
            for m in &mut c.media { if let Some(e) = &mut m.owner { fix(e); } for q in &mut m.inquiries { fix(&mut q.about); } }
            for f in &mut c.services.findings { fix(&mut f.about); args(&mut f.args); }
            for b in &mut c.politics.bills { for o in &mut b.ops { if let crate::laws::LawOp::Nationalize { firm, .. } | crate::laws::LawOp::Privatize { firm, .. } = o { id(firm); } } }
        }
        for c in &mut self.crypto { for h in &mut c.holdings { fix(&mut h.0); } }
        for h in &mut self.trade.held { fix(&mut h.to); }
        for g in &mut self.gangs { g.fronts.iter_mut().for_each(id); }
        for p in &mut self.network.projects { if let Some(f) = &mut p.contractor { id(f); } }
        for o in &mut self.ops { fix(&mut o.target); }
        for p in &mut self.orgs.programmes { for c in &mut p.conditions { if let Some(f) = &mut c.firm { id(f); } } }
        for i in &mut self.impacts { fix(&mut i.target); }
        for p in &mut self.people { p.fortune.fronts.iter_mut().for_each(fix); for g in &mut p.fortune.goods { if let Some(e) = &mut g.target { fix(e); } } }
        for d in &mut self.interest.deals { fix(&mut d.payer); if let Some(f) = &mut d.firm { id(f); } }
        for o in &mut self.interest.offers { fix(&mut o.from); if let Some(f) = &mut o.firm { id(f); } }
    }
    pub fn borders(&self) -> Result<(), String> {
        for (i, (c, k)) in self.region_loc.iter().enumerate() {
            let r = self.countries.get(c.i()).and_then(|c| c.regions.get(*k as usize)).ok_or(format!("region {i} points outside state {}", c.0))?;
            if r.id.i() != i { return Err(format!("region {i} in state {} has index {}", c.0, r.id.0)); }
        }
        let n: usize = self.countries.iter().map(|c| c.regions.len()).sum();
        if n != self.region_loc.len() { return Err(format!("there are {n} regions instead of {}", self.region_loc.len())); }
        for c in self.countries.iter().filter(|c| c.alive()) { if self.region_loc[c.capital.i()].0 != c.id { return Err(format!("the capital of {} lies abroad", c.iso3)); } }
        Ok(())
    }
}
