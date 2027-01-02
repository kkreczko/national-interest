use crate::{net, shadow, stat::*, state::Quiet};
use ni_core::prelude::*;

pub const KINDS: [&str; 13] = ["road", "rail", "port", "lng", "pipeline_oil", "pipeline_gas", "power_line", "power_plant", "factory", "housing", "digital", "hospital", "university"];
const LINKS: [&str; 5] = ["road", "rail", "pipeline_oil", "pipeline_gas", "power_line"];

pub struct Plan { pub kind: ProjectKind, pub id: &'static str, pub region: RegionId, pub to: Option<u16>, pub size: f64, pub km: f64, pub cost: f64, pub months: i32, pub price: f64 }

pub fn kind_id(k: ProjectKind) -> &'static str {
    match k { ProjectKind::Road => "road", ProjectKind::Rail => "rail", ProjectKind::Port => "port", ProjectKind::Lng => "lng", ProjectKind::PipelineOil => "pipeline_oil", ProjectKind::PipelineGas => "pipeline_gas", ProjectKind::PowerLine => "power_line", ProjectKind::PowerPlant(_) => "power_plant", ProjectKind::Factory(_) => "factory", ProjectKind::Housing => "housing", ProjectKind::Digital => "digital", ProjectKind::Hospital => "hospital", ProjectKind::University => "university", ProjectKind::MilitaryBase => "military_base" }
}
pub fn kind_industry(k: ProjectKind) -> Option<IndustryId> { match k { ProjectKind::PowerPlant(i) | ProjectKind::Factory(i) => Some(i), _ => None } }
pub fn limits(id: &str) -> (f64, f64, f64, &'static str) {
    match id {
        "road" => (2.0, 200.0, 25.0, "mt"), "rail" => (2.0, 200.0, 20.0, "mt"), "port" => (2.0, 300.0, 30.0, "mt"), "lng" => (5.0, 800.0, 80.0, "twh"),
        "pipeline_oil" => (10.0, 1500.0, 200.0, "twh"), "pipeline_gas" => (5.0, 1000.0, 100.0, "twh"), "power_line" => (100.0, 12000.0, 1500.0, "mw"), "power_plant" => (50.0, 12000.0, 1000.0, "mw"),
        "factory" => (20.0, 50000.0, 1000.0, "money"), "housing" => (1.0, 1000.0, 20.0, "flats"), "digital" => (0.02, 0.5, 0.15, "coverage"), "hospital" => (100.0, 20000.0, 800.0, "beds"), "university" => (1.0, 200.0, 15.0, "places"),
        _ => (0.0, 1.0, 1.0, ""),
    }
}
fn mode_of(id: &str) -> Option<Mode> { Some(match id { "road" => Mode::Road, "rail" => Mode::Rail, "pipeline_oil" => Mode::PipelineOil, "pipeline_gas" => Mode::PipelineGas, "power_line" => Mode::Power, _ => return None }) }
fn needs(kind: ProjectKind, st: &Stat, d: &GameData) -> Vec<(usize, f64)> {
    let pick = |v: &[(&str, f64)]| v.iter().map(|(g, s)| (d.good(g).i(), *s)).collect::<Vec<_>>();
    match kind {
        ProjectKind::Road => pick(&[("construction", 0.88), ("cement", 0.06), ("business_services", 0.06)]),
        ProjectKind::Rail => pick(&[("construction", 0.66), ("steel", 0.12), ("trains", 0.12), ("electrical_equipment", 0.1)]),
        ProjectKind::Port => pick(&[("construction", 0.75), ("machinery", 0.25)]),
        ProjectKind::Lng => pick(&[("construction", 0.5), ("machinery", 0.35), ("steel", 0.15)]),
        ProjectKind::PipelineOil | ProjectKind::PipelineGas => pick(&[("construction", 0.5), ("steel", 0.35), ("machinery", 0.15)]),
        ProjectKind::PowerLine => pick(&[("electrical_equipment", 0.5), ("construction", 0.4), ("steel", 0.1)]),
        ProjectKind::PowerPlant(i) | ProjectKind::Factory(i) => { let mut v = vec![]; st.invest(i.i(), |g, a| v.push((g, a))); v }
        ProjectKind::Housing | ProjectKind::MilitaryBase => pick(&[("construction", 0.94), ("business_services", 0.06)]),
        ProjectKind::Digital => pick(&[("telecom_equipment", 0.5), ("construction", 0.35), ("software", 0.15)]),
        ProjectKind::Hospital => pick(&[("construction", 0.6), ("medical_equipment", 0.35), ("computers", 0.05)]),
        ProjectKind::University => pick(&[("construction", 0.62), ("instruments", 0.2), ("computers", 0.18)]),
    }
}
fn km(a: &Region, b: &Region) -> f64 {
    let (p, q) = (a.lat.to_radians(), b.lat.to_radians());
    let h = ((p - q) / 2.0).sin().powi(2) + p.cos() * q.cos() * ((a.lon - b.lon).to_radians() / 2.0).sin().powi(2);
    12742.0 * h.sqrt().min(1.0).asin()
}
fn region(d: &GameData, cmd: &Command, k: &str) -> Result<RegionId, String> {
    if let Some(n) = cmd.params.get(k).and_then(Value::as_u64) { return if (n as usize) < d.regions.len() { Ok(RegionId(n as u16)) } else { Err("unknown region".into()) }; }
    let s = cmd.str(k)?;
    d.find_region(s).or(match s.parse() { Ok(EntityRef::Region(r)) if r.i() < d.regions.len() => Some(r), _ => None }).ok_or(format!("unknown region {s}"))
}
pub fn price_level(st: &Stat, d: &GameData, c: &Country, kind: ProjectKind) -> f64 {
    let v = needs(kind, st, d);
    let sum: f64 = v.iter().map(|x| x.1).sum::<f64>().max(1e-9);
    v.iter().map(|(g, a)| a * c.econ.price[*g]).sum::<f64>() / sum
}

pub fn plan(st: &Stat, d: &GameData, w: &World, me: CountryId, id: &str, reg: RegionId, to: Option<RegionId>, industry: Option<IndustryId>, size: Option<f64>) -> Result<Plan, String> {
    let id = KINDS.iter().copied().find(|k| *k == id).ok_or(format!("unknown type of construction {id}"))?;
    let c = w.country(me);
    let r = c.regions.iter().find(|r| r.id == reg).ok_or("this is not our region")?;
    if r.occupied_by.is_some() { return Err("the region is occupied".into()); }
    let (lo, hi, std, _) = limits(id);
    let size = size.unwrap_or(std).clamp(lo, hi);
    let y = c.econ.m.gdp / c.econ.m.fx / c.population().max(1e-9);
    let rich = 0.3 + 0.7 * (y / 45.0).min(1.4);
    let mut length = 0.0;
    let mut other = None;
    if LINKS.contains(&id) {
        if let Some(t) = to {
            if t == reg { return Err("choose two different regions".into()); }
            let b = w.region(t);
            length = km(r, b) * 1.25;
            let limit = match id { "road" | "rail" => 900.0, "power_line" => 1200.0, _ => 3500.0 };
            if length > limit { return Err(format!("too far: {length:.0} km")); }
            let owner = w.region_loc[t.i()].0;
            if owner != me && w.diplomacy.score(me, owner) < -20.0 { return Err("the neighbour will not agree to this project".into()); }
            other = Some(t.0);
        } else if id == "pipeline_oil" || id == "pipeline_gas" || id == "power_line" { return Err("choose the destination region".into()); }
    }
    let wild = 1.0 + 0.4 * (1.0 - r.econ.transport.min(1.0));
    let near = (r.area / 500.0).sqrt().clamp(4.0, 40.0) * 10.0;
    let (kind, usd, months) = match id {
        "road" => (ProjectKind::Road, 9.0 * if length > 0.0 { length } else { near } * (size / 30.0).powf(0.7) * wild, 18 + (length / 40.0) as i32),
        "rail" => (ProjectKind::Rail, 13.0 * if length > 0.0 { length } else { near } * (size / 20.0).powf(0.65) * wild, 26 + (length / 30.0) as i32),
        "port" => { if !r.coastal { return Err("this region has no access to the sea".into()); } (ProjectKind::Port, 28.0 * size, 30 + (size / 10.0) as i32) }
        "lng" => { if !r.coastal { return Err("this region has no access to the sea".into()); } if net::landlocked(&w.network, r.id.0) { return Err("no gas ship can sail into this sea".into()); } (ProjectKind::Lng, 12.0 * size.powf(0.95), 28 + (size / 25.0) as i32) }
        "pipeline_oil" => (ProjectKind::PipelineOil, 2.6 * length * (size / 200.0).powf(0.6) * wild, 16 + (length / 60.0) as i32),
        "pipeline_gas" => (ProjectKind::PipelineGas, 3.0 * length * (size / 100.0).powf(0.6) * wild, 16 + (length / 60.0) as i32),
        "power_line" => (ProjectKind::PowerLine, 1.6 * length * (size / 1500.0).powf(0.7) * wild, 18 + (length / 50.0) as i32),
        "power_plant" => {
            let i = industry.unwrap_or(IndustryId(st.id.power[3] as u16));
            let k = st.id.power.iter().position(|x| *x == i.i()).ok_or("this is not a type of power plant")?;
            if k == 2 && c.policies[st.p.nuclear_power] < 0.5 { return Err("nuclear power is banned".into()); }
            (ProjectKind::PowerPlant(i), size * [2.6, 1.0, 6.2, 1.25][k], [44, 28, 78, 16][k] + (size / 600.0) as i32)
        }
        "factory" => {
            let i = industry.ok_or("choose an industry")?;
            let def = &d.industries[i.i()];
            if matches!(st.sec[i.i()], Sec::Illegal | Sec::Mining | Sec::Agr) || st.id.power.contains(&i.i()) || def.sector == "public" { return Err("the state does not build factories in this industry".into()); }
            (ProjectKind::Factory(i), size * def.capital * c.econ.x.cap_scale * 1.1, 14 + (size.sqrt() / 6.0) as i32)
        }
        "housing" => (ProjectKind::Housing, 130.0 * size, 18 + (size / 40.0) as i32),
        "digital" => (ProjectKind::Digital, size * r.econ.gdp_y / c.econ.m.fx * 0.03 + size * r.area / 4000.0, 12 + (size * 30.0) as i32),
        "hospital" => (ProjectKind::Hospital, 0.45 * size, 26 + (size / 800.0) as i32),
        _ => (ProjectKind::University, 32.0 * size, 26 + (size / 20.0) as i32),
    };
    let level = price_level(st, d, c, kind);
    let traded = if matches!(id, "power_plant" | "factory" | "lng") { 0.55 + 0.45 * rich } else { rich };
    Ok(Plan { kind, id, region: reg, to: other, size, km: length, cost: usd * traded * level, months: months.clamp(6, 140), price: level })
}

fn from_cmd(st: &Stat, d: &GameData, w: &World, cmd: &Command) -> Result<Vec<Plan>, String> {
    let to = if cmd.params.get("to").is_some_and(|v| !v.is_null() && v.as_str() != Some("")) { Some(region(d, cmd, "to")?) } else { None };
    let ind = match cmd.str("industry") { Ok(s) if !s.is_empty() => Some(industry(d, s)?), _ => None };
    let kind = cmd.str("kind")?;
    let size = cmd.num("size").ok().filter(|x| *x > 0.0);
    let count = cmd.num("count").ok().map_or(1, |n| n.round().clamp(1.0, 1000.0) as usize);
    let given = cmd.params.get("region").is_some_and(|v| !v.is_null() && v.as_str() != Some(""));
    let places = if given { vec![(region(d, cmd, "region")?, count)] } else { spread(st, d, w, cmd.actor, kind, ind, size, count)? };
    let mut out = vec![];
    for (r, n) in places {
        let one = plan(st, d, w, cmd.actor, kind, r, to, ind, size)?;
        let most = limits(one.id).1;
        let mut left = one.size * n as f64;
        while left > 1e-9 {
            let part = left.min(most);
            left -= part;
            let mut p = plan(st, d, w, cmd.actor, kind, r, to, ind, Some(part))?;
            p.months = p.months.max(one.months);
            p.cost = p.cost.max(one.cost * part / one.size.max(1e-9) * 0.8);
            out.push(p);
        }
    }
    Ok(out)
}
#[allow(clippy::too_many_arguments)]
fn spread(st: &Stat, d: &GameData, w: &World, me: CountryId, kind: &str, ind: Option<IndustryId>, size: Option<f64>, count: usize) -> Result<Vec<(RegionId, usize)>, String> {
    let kind = KINDS.iter().copied().find(|k| *k == kind).ok_or(format!("unknown type of construction {kind}"))?;
    if matches!(kind, "pipeline_oil" | "pipeline_gas" | "power_line") { return Err("name the origin and destination regions".into()); }
    let c = w.country(me);
    let mut last = "we have no free region".to_string();
    let mut list: Vec<(RegionId, f64, usize)> = vec![];
    for r in c.regions.iter().filter(|r| r.occupied_by.is_none()) {
        if let Err(e) = plan(st, d, w, me, kind, r.id, None, ind, size) { last = e; continue; }
        let (n, e) = (r.pop.total().max(1e-6), &r.econ);
        let need = match kind {
            "housing" => n * (0.6 * e.home.strain.clamp(-0.5, 1.0) + 1.2 - 0.5 * e.housing.min(1.6)).max(0.1).exp(),
            "road" | "rail" => n * (1.6 - e.transport).max(0.05),
            "digital" => n * (1.05 - e.digital).max(0.02),
            "power_plant" => e.gdp_y * (1.7 - e.power).max(0.1),
            "factory" => n * (0.02 + e.unemployment) * (0.4 + e.transport.min(1.5)),
            "port" | "lng" => e.gdp_y,
            _ => n,
        };
        let busy = w.network.projects.iter().filter(|p| p.owner == me && p.region == r.id && !p.done && !p.cancelled && kind_id(p.kind) == kind).count();
        list.push((r.id, need / (1.0 + busy as f64), 0));
    }
    for _ in 0..count { if let Some(best) = list.iter_mut().max_by(|a, b| (a.1 / (1.0 + a.2 as f64)).total_cmp(&(b.1 / (1.0 + b.2 as f64))).then(b.0.cmp(&a.0))) { best.2 += 1; } }
    list.retain(|v| v.2 > 0);
    if list.is_empty() { return Err(last); }
    Ok(list.into_iter().map(|v| (v.0, v.2)).collect())
}
fn industry(d: &GameData, s: &str) -> Result<IndustryId, String> { d.find_industry(s).or(match s.parse() { Ok(EntityRef::Industry(_, i)) if i.i() < d.industries.len() => Some(i), _ => None }).ok_or(format!("unknown industry {s}")) }
fn firm_of(w: &World, cmd: &Command, k: &str) -> Result<FirmId, String> {
    let f = match cmd.params.get(k) { Some(Value::Number(n)) => FirmId(n.as_u64().unwrap_or(u64::MAX) as u32), _ => match cmd.entity(k)? { EntityRef::Firm(f) => f, e => return Err(format!("{e} is not a company")) } };
    let ok = w.countries.get(f.country().i()).and_then(|c| c.firms.get(f.idx())).is_some_and(|f| !f.bankrupt);
    if ok { Ok(f) } else { Err("unknown or bankrupt company".into()) }
}
fn ruined(d: &GameData, w: &World, cmd: &Command) -> Result<(RegionId, IndustryId, f64), String> {
    let r = region(d, cmd, "region")?;
    if r.i() >= w.region_loc.len() { return Err("unknown region".into()); }
    Ok((r, industry(d, cmd.str("industry")?)?, cmd.num("share")?.clamp(0.1, 1.0)))
}
pub fn builder(st: &Stat, c: &Country) -> Option<FirmId> { c.firms.iter().filter(|f| !f.bankrupt && f.industry.i() == st.id.i_construction).max_by(|a, b| a.workers.total_cmp(&b.workers).then(b.id.cmp(&a.id))).map(|f| f.id) }
pub fn bank_need(st: &Stat, c: &Country) -> f64 { (c.policies[st.p.bank_capital].max(0.04) * (c.econ.loans + 0.15 * c.econ.x.bonds.bank)).max(1e-9) }
pub fn bank_hole(st: &Stat, c: &Country) -> f64 { (1.05 * bank_need(st, c) - c.econ.ledger.balance(c.econ.bank)).max(0.0) }

pub fn soothed(share: f64) -> f64 { 1.0 - 0.7 * share.clamp(0.0, 1.0) }
pub(crate) fn effort(share: f64) -> f64 { (1.0 + 3.0 * (share / 0.005).max(0.0).sqrt()).min(14.0) }
fn graft(c: &Country) -> f64 { 0.04 + 0.14 * (1.0 - c.bureaus.honest(TENDERS)).clamp(0.0, 1.0) * (1.2 - c.honesty()) }
pub fn value(f: &Firm) -> f64 { (f.share_price * f.shares).max(0.0) }
fn state_share(c: &Country, f: &Firm) -> f64 { f.owners.iter().filter(|o| o.0 == EntityRef::Country(c.id)).map(|o| o.1).sum::<f64>().min(1.0) }

pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|s| s.to_string()).collect() };
    let firm = || ParamKind::Entity { kinds: vec!["firm".into()] };
    let coins = shadow::COINS.iter().map(|c| c.1).collect::<Vec<_>>();
    let mut v = vec![
        action("economy.project", "industry", false, vec![param("kind", choice(&KINDS)), optional("region", ParamKind::Region), optional("to", ParamKind::Region), optional("industry", ParamKind::Industry), optional("size", num(0.0, 50000.0, "")), optional("count", num(1.0, 1000.0, "count")), optional("contractor", firm())]),
        action("economy.cancel_project", "industry", false, vec![param("project", num(0.0, 1e6, ""))]),
        action("economy.reserve", "trade", false, vec![param("good", ParamKind::Good), param("weeks", num(-26.0, 26.0, "weeks"))]),
        action("economy.disable_plants", "industry", false, vec![param("region", ParamKind::Region), param("industry", ParamKind::Industry), param("share", num(0.1, 1.0, "share"))]),
        action("economy.inspect_firm", "finance", false, vec![param("firm", firm())]),
        action("economy.rescue_firm", "finance", false, vec![param("firm", firm()), param("amount", num(0.0, 1e6, "money")), optional("shares", ParamKind::Bool)]),
        action("economy.rescue_bank", "finance", false, vec![param("amount", num(0.0001, 0.1, "gdp"))]),
        action("economy.print_money", "finance", false, vec![param("amount", num(0.001, 0.2, "gdp"))]),
        action("economy.crypto_mine", "finance", false, vec![param("coin", choice(&coins)), param("amount", num(0.0, 0.002, "gdp"))]),
        action("economy.crypto_trade", "finance", false, vec![param("coin", choice(&coins)), param("side", choice(&["buy", "sell"])), param("amount", num(0.0, 1e6, "money"))]),
    ];
    v.extend(crate::bank::defs());
    v.extend(crate::arms::defs());
    v.extend(crate::ahead::defs());
    v
}
fn armed(action: &str) -> Option<&'static str> { let k = action.trim_start_matches("economy."); crate::arms::ACTIONS.into_iter().find(|a| *a == k) }
fn monetary(action: &str) -> bool { crate::bank::ACTIONS.contains(&action.trim_start_matches("economy.")) }

fn coin(w: &World, cmd: &Command) -> Result<usize, String> { let s = cmd.str("coin")?; w.crypto.iter().position(|c| c.code == s).ok_or(format!("unknown cryptocurrency {s}")) }

pub fn preview(st: &Stat, d: &GameData, w: &World, cmd: &Command) -> Result<Preview, String> {
    if monetary(&cmd.action) { return crate::bank::preview(st, d, w, cmd); }
    if cmd.action == crate::ahead::ACTION { return crate::ahead::preview(st, w, cmd); }
    if let Some(k) = armed(&cmd.action) { return crate::arms::preview(st, d, w, cmd, k); }
    let me = cmd.actor;
    let c = w.country(me);
    let y = c.econ.m.gdp.max(1e-9);
    let mut p = Preview::default();
    let win = |p: &mut Preview, e: EntityRef, m: f64, k: &str| p.winners.push((e, m, k.into()));
    match cmd.action.as_str() {
        "economy.project" => {
            let all = from_cmd(st, d, w, cmd)?;
            let cost: f64 = all.iter().map(|q| q.cost).sum();
            let monthly: f64 = all.iter().map(|q| q.cost / q.months as f64).sum();
            let q = all.iter().max_by(|a, b| a.cost.total_cmp(&b.cost)).ok_or("there is nowhere to build")?;
            p.cost = Cost { capital: effort(cost / y * 0.3), money: cost * (1.0 + graft(c)), covert: 0.0 };
            p.effects.insert("cost".into(), cost);
            p.effects.insert("months".into(), all.iter().map(|q| q.months).max().unwrap_or(0) as f64);
            p.effects.insert("monthly".into(), monthly);
            p.effects.insert("size".into(), all.iter().map(|q| q.size).sum());
            if all.len() > 1 { p.effects.insert("sites".into(), all.len() as f64); }
            if q.km > 0.0 { p.effects.insert("km".into(), q.km); }
            let who = match firm_of(w, cmd, "contractor") { Ok(f) => Some(f), Err(_) => builder(st, c) };
            if let Some(f) = who { win(&mut p, EntityRef::Firm(f), 0.35, "why.contract"); }
            for r in all.iter().map(|q| q.region).collect::<std::collections::BTreeSet<_>>().into_iter().take(8) { win(&mut p, EntityRef::Region(r), 0.4, "why.new_building"); }
            win(&mut p, EntityRef::Industry(me, IndustryId(st.id.i_construction as u16)), (cost / y * 20.0).min(0.6), "why.contract");
            if let Some(i) = kind_industry(q.kind) { for f in c.firms.iter().filter(|f| !f.bankrupt && f.industry == i && f.ownership != Ownership::State).take(4) { p.losers.push((EntityRef::Firm(f.id), -0.2, "why.state_competitor".into())); } }
            if monthly * 12.0 > 0.01 * y { p.warnings.push("warn.costly_project".into()); }
            if c.econ.x.funding < 0.95 { p.warnings.push("warn.no_credit".into()); }
            if c.bureaus.honest(TENDERS) < 0.4 { p.warnings.push("warn.graft".into()); }
        }
        "economy.cancel_project" => { let j = &w.network.projects.get(cmd.num("project")? as usize).filter(|j| j.owner == me && !j.done && !j.cancelled).ok_or("unknown project")?; p.cost.capital = 3.0 + 6.0 * j.progress; p.losers.push((EntityRef::Region(j.region), -0.4, "why.abandoned".into())); if let Some(f) = j.contractor { p.losers.push((EntityRef::Firm(f), -0.4, "why.contract_lost".into())); } }
        "economy.reserve" => {
            let g = d.find_good(cmd.str("good")?).ok_or("unknown good")?.i();
            if !st.storable[g] || st.illegal[g] { return Err("this good cannot be kept in reserve".into()); }
            let weeks = cmd.num("weeks")?.clamp(-26.0, 26.0);
            let q = weeks * c.econ.x.dem[g];
            p.cost.capital = 1.0;
            if q > 0.0 { p.cost.money = q * c.econ.price[g]; if q > 0.15 * c.econ.x.dem[g] * 6.0 * 4.0 { p.warnings.push("warn.price_push".into()); } } else if c.econ.reserves[g] <= 0.0 { return Err("the reserve of this good is empty".into()); }
            p.effects.insert("weeks_after".into(), (c.econ.reserves[g] / c.econ.x.dem[g].max(1e-9) + weeks).max(0.0));
        }
        "economy.disable_plants" => {
            let (r, i, share) = ruined(d, w, cmd)?;
            let owner = crate::ruin::allowed(w, me, r)?;
            let v = crate::ruin::weigh(st, d, w, &[r], &[i.i()], share);
            if v.here <= 0.0 { return Err("nothing of this kind is produced there".into()); }
            p.cost.capital = 8.0 + 12.0 * share;
            for (k, x) in [("world_output", v.world), ("rebuild_cost", v.cost * c.econ.m.fx), ("rebuild_months", v.months), ("jobs", -v.workers)] { p.effects.insert(k.into(), x); }
            p.losers.push((EntityRef::Region(r), -0.8 * share, "why.plants_disabled".into()));
            for f in w.country(owner).firms.iter().filter(|f| !f.bankrupt && f.industry == i).take(4) { p.losers.push((EntityRef::Firm(f.id), -0.9 * share, "why.plants_disabled".into())); }
            if owner != me { p.warnings.push("warn.ally_plants".into()); }
        }
        "economy.inspect_firm" => {
            let f = firm_of(w, cmd, "firm")?;
            if f.country() != me { return Err("this company is not under our tax office".into()); }
            let fi = w.firm(f);
            if d.industries[fi.industry.i()].sector == "public" { return Err("the tax office does not audit this institution".into()); }
            p.cost.capital = 1.5 + if fi.ownership == Ownership::State { 0.0 } else { (fi.revenue_y / y * 60.0).min(4.0) };
            p.losers.push((EntityRef::Firm(f), -0.5, "why.audit".into()));
            for (o, s) in &fi.owners { if !matches!(o, EntityRef::Country(_)) { p.losers.push((*o, -0.5 * s, "why.audit".into())); } }
            p.success = Some((0.25 + 0.45 * c.policies[st.p.audit_large] + 0.2 * c.bureaus.honest(TAX)).min(0.95));
            p.warnings.push("warn.audit_enemies".into());
        }
        "economy.rescue_firm" => {
            let f = firm_of(w, cmd, "firm")?;
            if f.country() != me { return Err("this is a foreign company".into()); }
            let v = cmd.num("amount")?.max(0.0);
            p.cost = Cost { capital: 2.0 + effort(v / y) * if cmd.flag("shares") { 0.6 } else { 1.0 }, money: v, covert: 0.0 };
            win(&mut p, EntityRef::Firm(f), (v / (w.firm(f).revenue_y * 0.1 + 1e-9)).clamp(0.1, 0.8), "why.rescue");
            if cmd.flag("shares") { p.effects.insert("state_share".into(), state_share(c, w.firm(f)) + (1.0 - state_share(c, w.firm(f))) * v / (v + value(w.firm(f))).max(1e-9)); }
        }
        "economy.rescue_bank" => {
            let v = (cmd.num("amount")?.clamp(0.0, 0.1) * y).min(bank_hole(st, c));
            p.cost = Cost { capital: 3.0 + effort(v / y) * 0.6, money: v, covert: 0.0 };
            win(&mut p, EntityRef::Industry(me, IndustryId(st.id.i_finance as u16)), 0.5, "why.rescue");
            p.losers.push((EntityRef::Group(me, 0), -0.15, "why.bankers_first".into()));
            if c.econ.x.panic < 0.1 { p.warnings.push("warn.banks_healthy".into()); }
        }
        "economy.print_money" => {
            if let Some(k) = crate::bank::closed(st, w, c, "print_money") { return Err(d.text(&w.settings.lang, k).to_string()); }
            let k = cmd.num("amount")?.clamp(0.0, 0.2);
            p.cost.capital = 2.0 + 14.0 * c.policies[st.p.cb_independence] * (0.4 + (k / 0.05).min(2.0));
            p.effects.insert("money".into(), k * y);
            p.effects.insert("inflation".into(), 0.5 * k);
            p.warnings.push("warn.inflation".into());
            if k > 0.05 { p.warnings.push("warn.hyperinflation".into()); }
            for g in [8, 5, 0] { p.losers.push((EntityRef::Group(me, g), -(k * 6.0).min(0.8), "why.prices".into())); }
        }
        "economy.crypto_mine" => {
            coin(w, cmd)?;
            let v = cmd.num("amount")?.clamp(0.0, 0.002) * y;
            p.cost = Cost { capital: 1.0, money: v, covert: 0.0 };
            p.effects.insert("electricity_twh".into(), v / c.econ.price[st.id.electricity].max(1e-6) * c.econ.x.gwh / 1000.0);
            if c.econ.x.fill[st.id.electricity] < 0.97 { p.warnings.push("warn.power_shortage".into()); }
        }
        "economy.crypto_trade" => {
            let k = coin(w, cmd)?;
            let v = cmd.num("amount")?.max(0.0);
            p.cost.capital = 1.0;
            let held = w.crypto[k].holdings.iter().find(|h| h.0 == EntityRef::Country(me)).map_or(0.0, |h| h.1) * w.crypto[k].price * c.econ.m.fx;
            if cmd.str("side")? == "buy" { p.cost.money = v; p.warnings.push("warn.volatile".into()); } else if held <= 0.0 { return Err("we do not hold this cryptocurrency".into()); }
            p.effects.insert("held".into(), held);
        }
        a => return Err(format!("unknown action {a}")),
    }
    Ok(p)
}

pub fn apply(st: &Stat, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    if monetary(&cmd.action) { return crate::bank::apply(st, w, ctx, cmd); }
    if cmd.action == crate::ahead::ACTION { return crate::ahead::apply(st, w, cmd); }
    if let Some(k) = armed(&cmd.action) { return crate::arms::apply(st, ctx.data, w, cmd, k); }
    let d = ctx.data;
    preview(st, d, w, cmd)?;
    let me = cmd.actor;
    let home = EntityRef::Country(me);
    let y = w.country(me).econ.m.gdp.max(1e-9);
    match cmd.action.as_str() {
        "economy.project" => {
            let all = from_cmd(st, d, w, cmd)?;
            let who = match firm_of(w, cmd, "contractor") { Ok(f) => Some(f), Err(_) => builder(st, w.country(me)) };
            let cost: f64 = all.iter().map(|q| q.cost).sum();
            let months = all.iter().map(|q| q.months).max().unwrap_or(0);
            let top = all.iter().max_by(|a, b| a.cost.total_cmp(&b.cost)).ok_or("there is nowhere to build")?;
            let many = all.len() > 1;
            let mut a = args! {"country" => home, "region" => EntityRef::Region(top.region), "what" => format!("#project.{}", top.id), "cost" => cost.round(), "months" => months};
            if many { a.insert("sites".into(), json!(all.len())); }
            let cause = w.cause(Some(me), if many { "cause.projects" } else { "cause.project" }, a.clone(), false);
            let date = w.date;
            let first = w.network.projects.len();
            let mut event = Event::new(if many { "projects_start" } else { "project_start" }, 18.0 + (cost / y * 2000.0).min(30.0)).country(me).cause(cause).args(a.clone());
            for r in all.iter().map(|q| q.region).collect::<std::collections::BTreeSet<_>>().into_iter().take(6) { event = event.region(r); }
            for q in all { w.network.projects.push(Project { kind: q.kind, owner: me, region: q.region, to: q.to, size: q.size, cost: q.cost, spent: 0.0, started: date, months: q.months, contractor: who, cause, done: false, progress: 0.0, price: q.price, cancelled: false }); }
            if let Some(f) = who { w.impact(EntityRef::Firm(f), 0.3, cost * 0.08, cause); }
            w.emit(event);
            Ok(Outcome { cause: Some(cause), key: if many { "result.projects" } else { "result.project" }.into(), args: a, data: json!({"project": first, "projects": (first..w.network.projects.len()).collect::<Vec<_>>()}) })
        }
        "economy.cancel_project" => {
            let n = cmd.num("project")? as usize;
            let j = w.network.projects[n].clone();
            let a = args! {"region" => EntityRef::Region(j.region), "what" => format!("#project.{}", kind_id(j.kind)), "country" => home};
            let cause = w.cause(Some(me), "cause.project_cancelled", a.clone(), false);
            w.network.projects[n].cancelled = true;
            if let Some(f) = j.contractor { w.impact(EntityRef::Firm(f), -0.4, -(j.cost - j.spent) * 0.08, cause); }
            w.emit(Event::new("project_cancelled", 26.0).country(me).region(j.region).cause(cause).args(a.clone()));
            Ok(Outcome { cause: Some(cause), key: "result.project_cancelled".into(), args: a, ..Default::default() })
        }
        "economy.reserve" => {
            let g = d.good(cmd.str("good")?);
            let c = w.country_mut(me);
            let q = cmd.num("weeks")?.clamp(-26.0, 26.0) * c.econ.x.dem[g.i()];
            let q = q.max(-c.econ.reserves[g.i()]);
            c.econ.x.reserve_plan.retain(|r| r.0 != g);
            c.econ.x.reserve_plan.push((g, q));
            let a = args! {"country" => home, "good" => format!("#good.{}", d.goods[g.i()].id)};
            let key = if q > 0.0 { "cause.reserve_buy" } else { "cause.reserve_release" };
            let cause = w.cause(Some(me), key, a.clone(), false);
            Ok(Outcome { cause: Some(cause), key: if q > 0.0 { "result.reserve_buy" } else { "result.reserve_release" }.into(), args: a, ..Default::default() })
        }
        "economy.disable_plants" => {
            let (r, i, share) = ruined(d, w, cmd)?;
            let owner = crate::ruin::allowed(w, me, r)?;
            if crate::ruin::weigh(st, d, w, &[r], &[i.i()], share).here <= 0.0 { return Err("nothing of this kind is produced there".into()); }
            let a = args! {"country" => home, "region" => EntityRef::Region(r), "industry" => EntityRef::Industry(owner, i), "share" => (share * 100.0).round()};
            let cause = w.cause(Some(me), "cause.plants_disabled", a.clone(), false);
            crate::ruin::wreck(w, &[r], &[i.i()], share);
            w.impact(EntityRef::Region(r), -0.8 * share, 0.0, cause);
            let firms: Vec<FirmId> = w.country(owner).firms.iter().filter(|f| !f.bankrupt && f.industry == i).map(|f| f.id).collect();
            for f in firms { w.impact(EntityRef::Firm(f), -0.9 * share, 0.0, cause); }
            if owner != me { w.diplomacy.add_score(me, owner, -20.0 * share); }
            w.emit(Event::new("plants_disabled", 55.0).country(owner).region(r).cause(cause).args(a.clone()));
            Ok(Outcome { cause: Some(cause), key: "result.plants_disabled".into(), args: a, ..Default::default() })
        }
        "economy.inspect_firm" => {
            let f = firm_of(w, cmd, "firm")?;
            let p = preview(st, d, w, cmd)?;
            let lucky = ctx.rng("economy.inspect", f.0 as u64).chance(p.success.unwrap_or(0.5));
            let c = w.country_mut(me);
            let (corp, gov) = (c.policies[st.p.corporate_tax], c.econ.gov);
            let fi = &mut c.firms[f.idx()];
            let caught = if lucky { fi.hidden * 0.7 } else { fi.hidden * 0.08 };
            let fine = c.econ.ledger.pay(fi.acc, gov, caught * (corp + 0.3), Flow::AuditFines);
            fi.hidden -= caught;
            fi.tax_evasion *= if lucky { 0.4 } else { 0.9 };
            c.econ.x.month_budget.push(("audit_found".into(), caught));
            let a = args! {"country" => home, "firm" => EntityRef::Firm(f), "amount" => fine.round()};
            let cause = w.cause(Some(me), "cause.inspection", a.clone(), false);
            let big = fine > 0.00002 * y;
            w.impact(EntityRef::Firm(f), if big { -0.6 } else { -0.35 }, -fine, cause);
            w.emit(Event::new(if big { "tax_fraud" } else { "audit_clean" }, if big { 34.0 } else { 20.0 }).country(me).entity(EntityRef::Firm(f)).cause(cause).args(a.clone()));
            Ok(Outcome { cause: Some(cause), key: if big { "result.inspection_found" } else { "result.inspection_clean" }.into(), args: a, data: json!({"fine": fine}) })
        }
        "economy.rescue_firm" => {
            let f = firm_of(w, cmd, "firm")?;
            let v = cmd.num("amount")?.max(0.0);
            let shares = cmd.flag("shares");
            let c = w.country_mut(me);
            let had = state_share(c, &c.firms[f.idx()]);
            let gov = c.econ.gov;
            let fi = &mut c.firms[f.idx()];
            let worth = value(fi);
            let paid = c.econ.ledger.pay(gov, fi.acc, v, Flow::Bailout);
            if shares {
                let k = (1.0 - had) * paid / (paid + worth).max(1e-9);
                for o in fi.owners.iter_mut().filter(|o| o.0 != home) { o.1 *= 1.0 - k / (1.0 - had).max(1e-9); }
                fi.owners.retain(|o| o.0 != home);
                fi.owners.push((home, had + k));
                fi.share_price *= (worth + paid) / worth.max(1e-9).min(worth + paid);
                if had + k > 0.5 { fi.ownership = Ownership::State; }
            }
            let a = args! {"country" => home, "firm" => EntityRef::Firm(f), "amount" => paid.round()};
            let cause = w.cause(Some(me), "cause.rescue_firm", a.clone(), false);
            w.impact(EntityRef::Firm(f), (paid / (w.firm(f).revenue_y * 0.1 + 1e-9)).clamp(0.1, 0.8), paid, cause);
            w.emit(Event::new("rescue_firm", 25.0 + (paid / y * 3000.0).min(25.0)).country(me).entity(EntityRef::Firm(f)).cause(cause).args(a.clone()));
            Ok(Outcome { cause: Some(cause), key: "result.rescue_firm".into(), args: a, ..Default::default() })
        }
        "economy.rescue_bank" => {
            let c = w.country_mut(me);
            let hole = bank_hole(st, c);
            let v = (cmd.num("amount")?.clamp(0.0, 0.1) * y).min(hole);
            let v = c.econ.ledger.issue(c.econ.bank, v, Flow::BondSale);
            c.econ.x.owing.run.assumed += v;
            if c.econ.x.funding > 0.8 { c.econ.x.bonds.bank += v; } else { c.econ.x.bonds.central += v; c.econ.x.printed += v; }
            c.econ.m.debt = c.econ.x.debt(c.econ.m.fx);
            c.econ.x.panic *= soothed(v / hole.max(1e-9));
            let a = args! {"country" => home, "amount" => v.round()};
            let cause = w.cause(Some(me), "cause.rescue_bank", a.clone(), false);
            w.impact(EntityRef::Industry(me, IndustryId(st.id.i_finance as u16)), 0.5, v, cause);
            w.impact(EntityRef::Group(me, 0), -0.12, 0.0, cause);
            w.emit(Event::new("rescue_bank", 44.0).country(me).cause(cause).args(a.clone()));
            Ok(Outcome { cause: Some(cause), key: "result.rescue_bank".into(), args: a, ..Default::default() })
        }
        "economy.print_money" => {
            let k = cmd.num("amount")?.clamp(0.0, 0.2);
            let c = w.country_mut(me);
            let v = c.econ.ledger.issue(c.econ.gov, k * y, Flow::BondSale);
            let x = &mut c.econ.x;
            x.bonds.central += v;
            x.printed += v;
            x.expected += 0.35 * k;
            let a = args! {"country" => home, "amount" => v.round()};
            let cause = w.cause(Some(me), "cause.print_money", a.clone(), false);
            w.emit(Event::new("money_printing", 35.0 + (k * 300.0).min(20.0)).country(me).cause(cause).args(a.clone()));
            for g in [8u8, 5, 0] { w.impact(EntityRef::Group(me, g), -(k * 3.0).min(0.5), 0.0, cause); }
            Ok(Outcome { cause: Some(cause), key: "result.print_money".into(), args: a, ..Default::default() })
        }
        "economy.crypto_mine" => {
            let k = coin(w, cmd)?;
            let v = cmd.num("amount")?.clamp(0.0, 0.002);
            let name = w.crypto[k].name.clone();
            let x = &mut w.country_mut(me).econ.x;
            x.state_mining = v;
            x.state_coin = k as u16;
            let a = args! {"country" => home, "coin" => name};
            let cause = w.cause(Some(me), "cause.crypto_mine", a.clone(), false);
            Ok(Outcome { cause: Some(cause), key: if v > 0.0 { "result.crypto_mine" } else { "result.crypto_mine_stop" }.into(), args: a, ..Default::default() })
        }
        "economy.crypto_trade" => {
            let k = coin(w, cmd)?;
            let buy = cmd.str("side")? == "buy";
            let v = cmd.num("amount")?.max(0.0);
            let c = &mut w.countries[me.i()];
            let y = &mut w.crypto[k];
            let (gov, dealer, fx) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx);
            let had = y.holdings.iter().find(|h| h.0 == home).map_or(0.0, |h| h.1);
            let (paid, q) = if buy { let p = c.econ.ledger.pay(gov, dealer, v, Flow::CryptoTrade); (p, p / fx / y.price) } else { let q = (v / fx / y.price).min(had); (c.econ.ledger.pay(dealer, gov, q * y.price * fx * 0.985, Flow::CryptoTrade), -q) };
            match y.holdings.iter_mut().find(|h| h.0 == home) { Some(h) => h.1 = (h.1 + q).max(0.0), None => y.holdings.push((home, q)) }
            y.held += q;
            if y.code != "SWD" { y.price *= (3.0 * q / y.supply.max(1e-9)).clamp(-0.5, 0.5).exp(); }
            let name = y.name.clone();
            let a = args! {"country" => home, "coin" => name, "amount" => paid.round()};
            let cause = w.cause(Some(me), if buy { "cause.crypto_buy" } else { "cause.crypto_sell" }, a.clone(), false);
            if paid > 0.0001 * w.country(me).econ.m.gdp { w.emit(Event::new(if buy { "crypto_buy" } else { "crypto_sell" }, 24.0).country(me).cause(cause).args(a.clone())); }
            Ok(Outcome { cause: Some(cause), key: if buy { "result.crypto_buy" } else { "result.crypto_sell" }.into(), args: a, ..Default::default() })
        }
        a => Err(format!("unknown action {a}")),
    }
}

pub fn pending(st: &Stat, w: &mut World, _ctx: &Ctx) {
    for ci in 0..w.countries.len() {
        let id = CountryId(ci as u16);
        let queue = std::mem::take(&mut w.countries[ci].pending_ops);
        for (k, (op, cause)) in queue.iter().enumerate() {
            match op {
                LawOp::Nationalize { firm, compensation } => {
                    let later = queue[k + 1..].iter().any(|(o, _)| matches!(o, LawOp::Nationalize { firm: f, .. } | LawOp::Privatize { firm: f, .. } if f == firm));
                    let c = &w.countries[ci];
                    let Some(f) = c.firms.get(firm.idx()).filter(|f| !f.bankrupt && !later && state_share(c, f) < 0.999) else { continue };
                    let price = value(f) * (1.0 - state_share(c, f)) * compensation / c.econ.m.gdp.max(1e-9);
                    if price > 1e-6 && c.econ.x.buyout > 0.0 { w.countries[ci].pending_ops.push((op.clone(), *cause)); continue; }
                    w.countries[ci].econ.x.buyout += price;
                    nationalize(w, id, *firm, *compensation, *cause);
                }
                LawOp::Privatize { firm, share } => privatize(st, w, id, *firm, *share, *cause),
                _ => {}
            }
        }
    }
}
fn heads(c: &Country) -> (Vec<f64>, f64) { let h: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect(); let s = h.iter().sum::<f64>().max(1e-9); (h, s) }

fn nationalize(w: &mut World, id: CountryId, firm: FirmId, compensation: f64, cause: CauseId) {
    let me = EntityRef::Country(id);
    let c = w.country_mut(id);
    let Some(f) = c.firms.get(firm.idx()).filter(|f| !f.bankrupt).cloned() else { return };
    let mine = state_share(c, &f);
    let worth = value(&f) * (1.0 - mine);
    let pay = worth * compensation;
    let (gov, dealer, fx) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx);
    let mut out = vec![];
    let abroad: f64 = f.owners.iter().filter(|o| matches!(o.0, EntityRef::Firm(x) if x.country() != id)).map(|o| o.1).sum();
    let quote = pay / (1.0 - mine).max(1e-9);
    for (o, s) in &f.owners { if let EntityRef::Firm(x) = o { if x.country() != id { let q = c.econ.ledger.pay(gov, dealer, quote * s, Flow::Bailout); out.push((*x, q / fx, value(&f) * s / fx, f.profit_y.max(0.0) * s * (1.0 - compensation).max(0.0) / fx)); } else if let Some(a) = c.firms.get(x.idx()).map(|f| f.acc) { c.econ.ledger.pay(gov, a, quote * s, Flow::Bailout); } } }
    let rest = quote * (1.0 - mine - abroad).max(0.0);
    c.econ.x.bonds.domestic += rest;
    c.econ.x.owing.run.assumed += rest;
    c.econ.m.debt = c.econ.x.debt(c.econ.m.fx);
    let fi = &mut c.firms[firm.idx()];
    fi.ownership = Ownership::State;
    fi.owners = vec![(me, 1.0)];
    c.econ.m.business_confidence = (c.econ.m.business_confidence - (0.25 * (1.0 - compensation) * (1.0 + (f.revenue_y / c.econ.m.gdp * 30.0).min(1.0))).min(0.4)).max(0.05);
    w.impact(EntityRef::Firm(firm), -0.6 * (1.0 - 0.7 * compensation), pay - worth, cause);
    w.impact(EntityRef::Group(id, 6), -0.3 * (1.0 - 0.6 * compensation), 0.0, cause);
    w.impact(EntityRef::Industry(id, f.industry), -0.3 * (1.0 - 0.6 * compensation), 0.0, cause);
    for o in &f.owners { if matches!(o.0, EntityRef::Person(_) | EntityRef::Gang(_)) { w.impact(o.0, -(1.0 - compensation) * (0.3 + o.1).min(1.0), -(1.0 - compensation) * value(&f) * o.1, cause); } }
    let mut e = Event::new("nationalized", 32.0 + (f.revenue_y / w.country(id).econ.m.gdp * 800.0).min(26.0)).country(id).entity(EntityRef::Firm(firm)).cause(cause).args(args! {"firm" => EntityRef::Firm(firm), "country" => me, "amount" => pay.round()});
    for (x, usd, worth, yearly) in out {
        if yearly > 0.0 { w.diplomacy.takings.push(Taking { by: id, on: x.country(), yearly, cause }); }
        let shut = crate::held::closed(w, id, x.country());
        if shut { crate::held::lock(w, id, EntityRef::Firm(x), usd); }
        let p = &mut w.countries[x.country().i()];
        let (dealer, fx) = (p.econ.fx_dealer, p.econ.m.fx);
        if !shut && let Some(a) = p.firms.get(x.idx()).map(|f| f.acc) { p.econ.ledger.pay(dealer, a, usd * fx, Flow::Shares); }
        e = e.country(x.country()).entity(EntityRef::Firm(x));
        w.impact(EntityRef::Firm(x), -0.5 * (1.0 - 0.8 * compensation), (usd - worth) * w.countries[x.country().i()].econ.m.fx, cause);
    }
    w.emit(e);
}

fn privatize(st: &Stat, w: &mut World, id: CountryId, firm: FirmId, share: f64, cause: CauseId) {
    let me = EntityRef::Country(id);
    let world_cash = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum::<f64>();
    let date = w.date;
    let c = w.country_mut(id);
    let (h, all) = heads(c);
    let Some(f) = c.firms.get(firm.idx()).filter(|f| !f.bankrupt).cloned() else { return };
    let had = state_share(c, &f);
    let sold = share.min(had);
    if sold <= 0.0 { return; }
    if c.market.awake(date) && !c.market.city[0].is_empty() {
        if c.market.sales.iter().any(|s| s.firm as usize == firm.idx()) { return; }
        c.market.sales.push(ni_core::model::market::Sale { firm: firm.idx() as u32, left: sold, pace: sold / 3.0, cause: Some(cause), got: 0.0 });
        w.impact(EntityRef::Firm(firm), 0.15, 0.0, cause);
        w.impact(EntityRef::Group(id, 6), 0.2, 0.0, cause);
        w.impact(EntityRef::Group(id, 5), -0.12, 0.0, cause);
        w.emit(Event::new("market.float", 34.0).country(id).entity(EntityRef::Firm(firm)).cause(cause).args(args! {"country" => me, "firm" => EntityRef::Firm(firm), "share" => (sold * 100.0).round() as i64, "months" => 3}));
        return;
    }
    let ask = value(&f) * sold * (0.62 + 0.38 * c.bureaus.honest(TENDERS).clamp(0.0, 1.0));
    let (gov, dealer) = (c.econ.gov, c.econ.fx_dealer);
    let foreign = (0.45 * c.policies[st.p.foreign_ownership]).min(world_cash * 1e-4 / ask.max(1e-9) * c.econ.m.fx).min(0.6);
    let mut got = c.econ.ledger.pay(dealer, gov, ask * foreign, Flow::Shares);
    const WHO: [(usize, f64); 5] = [(6, 0.45), (3, 0.2), (4, 0.25), (8, 0.08), (0, 0.02)];
    for (r, n) in c.regions.iter().zip(&h) { if *n > 0.0 { for (k, s) in WHO { let a = r.groups[k].acc; let v = (ask * (1.0 - foreign) * n / all * s).min(c.econ.ledger.balance(a) * 0.25); got += c.econ.ledger.pay(a, gov, v, Flow::Shares); } } }
    c.econ.x.enter("privatization", got, Flow::Shares);
    let done = sold * (got / ask.max(1e-9)).min(1.0);
    let left = had - done;
    let fi = &mut c.firms[firm.idx()];
    fi.owners.retain(|o| o.0 != me);
    if left > 0.01 { fi.owners.push((me, left)); }
    if left < 0.5 { fi.ownership = Ownership::Listed; }
    w.impact(EntityRef::Firm(firm), 0.15, 0.0, cause);
    w.impact(EntityRef::Group(id, 6), 0.2, 0.0, cause);
    w.impact(EntityRef::Group(id, 5), -0.12, 0.0, cause);
    let y = w.country(id).econ.m.gdp;
    w.emit(Event::new("privatized", 26.0 + (f.revenue_y / y * 600.0).min(20.0)).country(id).entity(EntityRef::Firm(firm)).cause(cause).args(args! {"firm" => EntityRef::Firm(firm), "country" => me, "amount" => got.round(), "share" => (done * 100.0).round()}));
}

pub fn projects(st: &Stat, w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    for c in &mut w.countries { c.econ.x.program_goods.fill(0.0); (c.econ.x.named.works, c.econ.x.named.arms) = ([0.0; 4], 0.0); reserves(st, d, c); }
    let (mut finished, mut stuck) = (vec![], vec![]);
    for n in 0..w.network.projects.len() {
        let j = w.network.projects[n].clone();
        if j.done || j.cancelled { continue; }
        let blocked = w.region(j.region).occupied_by.is_some();
        let c = w.country_mut(j.owner);
        if blocked { continue; }
        let list = needs(j.kind, st, d);
        let sum: f64 = list.iter().map(|v| v.1).sum::<f64>().max(1e-9);
        let level = price_level(st, d, c, j.kind) / j.price.max(1e-9);
        let monthly = j.cost / j.months as f64 * level;
        let worst = list.iter().map(|(g, a)| c.econ.x.fill[*g] * a).sum::<f64>() / sum;
        let part = (crate::fiscal::paid(&c.econ.x) * worst).clamp(0.0, 1.0);
        for (g, a) in &list { c.econ.x.program_goods[*g] += monthly * a / sum; }
        if let Some(k) = crate::works::line(d, j.kind) { c.econ.x.named.works[k] += monthly * 12.0 / c.econ.x.plan_gdp.max(1e-9); }
        let gov = c.econ.gov;
        let cut = monthly * graft(c) * part;
        let builder = j.contractor.filter(|f| f.country() == j.owner);
        if let Some(f) = builder { let fi = &mut c.firms[f.idx()]; let q = c.econ.ledger.pay(gov, fi.acc, cut, Flow::GovInvestment); if let Some(l) = fi.profit_hist.last_mut() { *l += q as f32; } }
        let p = &mut w.network.projects[n];
        p.progress += part / j.months as f64;
        p.spent += monthly * part + cut;
        if p.progress >= 0.999 { p.done = true; p.progress = 1.0; finished.push(n); }
        else if part < 0.5 { stuck.push(n); }
    }
    let mut moved = false;
    for n in finished { moved |= complete(st, d, w, n); }
    if moved { let risk = crate::lanes::Risk::new(w); net::reroute(st, w, net::Scope::All, &risk); }
    for n in stuck {
        let j = w.network.projects[n].clone();
        let date = w.date;
        let x = &mut w.country_mut(j.owner).econ.x;
        let key = format!("stuck.{n}");
        if !x.quiet_ok(&key, date) { continue; }
        x.quiet.push((key, date.plus(18)));
        w.emit(Event::new("project_stuck", 24.0).country(j.owner).region(j.region).cause(j.cause).args(args! {"country" => EntityRef::Country(j.owner), "region" => EntityRef::Region(j.region), "what" => format!("#project.{}", kind_id(j.kind))}));
    }
}

fn reserves(st: &Stat, d: &GameData, c: &mut Country) {
    let plan = std::mem::take(&mut c.econ.x.reserve_plan);
    let mut keep = vec![];
    let mut spent = 0.0;
    let mut todo: Vec<(GoodId, f64, bool)> = plan.into_iter().map(|p| (p.0, p.1, true)).collect();
    for g in 0..st.ng {
        let r = c.econ.reserves[g];
        if r <= 0.0 { continue; }
        c.econ.reserves[g] *= if st.keep[g] < 0.99 { st.keep[g].powi(4) } else { 0.999 };
        if c.econ.x.fill[g] < 0.88 && (st.food[g] || st.energy[g] || d.goods[g].id == "pharmaceuticals") && !todo.iter().any(|t| t.0.i() == g) { todo.push((GoodId(g as u16), -(1.0 - c.econ.x.fill[g]) * c.econ.x.dem[g] * 4.0, false)); }
    }
    let Country { regions, econ, .. } = c;
    let Econ { ledger, gov, x, price, reserves, .. } = econ;
    let Some(m) = x.merchant else { return };
    for (g, q, ordered) in todo {
        let g = g.i();
        if q > 0.0 {
            let stock: f64 = regions.iter().map(|r| r.econ.stock[g]).sum();
            let take = (q / 5.0).max(x.dem[g] * 0.2).min(q).min(stock * 0.12);
            if stock <= 0.0 || take <= 0.0 { continue; }
            let paid = ledger.pay(*gov, m, take * price[g], Flow::GovPurchase);
            x.settle(-paid, Flow::GovPurchase);
            let take = paid / price[g].max(1e-9);
            for r in regions.iter_mut() { r.econ.stock[g] -= r.econ.stock[g] / stock * take; }
            x.pool[g] += paid;
            reserves[g] += take;
            spent += paid;
            if q - take > 1e-6 * x.dem[g].max(1e-9) { keep.push((GoodId(g as u16), q - take)); }
        } else {
            let give = (-q * if ordered { 0.4 } else { 1.0 }).max(if ordered { x.dem[g] * 0.3 } else { 0.0 }).min(-q).min(reserves[g]);
            if give <= 0.0 { continue; }
            let paid = ledger.pay(m, *gov, (give * price[g] * 0.9).min(x.pool[g].max(0.0) * 0.5), Flow::AssetSale);
            x.settle(paid, Flow::AssetSale);
            x.pool[g] -= paid;
            reserves[g] -= give;
            let sum: f64 = regions.iter().map(|r| r.econ.demand[g]).sum::<f64>().max(1e-12);
            for r in regions.iter_mut() { r.econ.stock[g] += give * r.econ.demand[g] / sum; }
            spent -= paid;
            if ordered && -q - give > 1e-9 { keep.push((GoodId(g as u16), q + give)); }
        }
    }
    x.reserve_plan = keep;
    if spent != 0.0 { x.month_budget.push(("reserves".into(), -spent)); }
}

fn state_firm(st: &Stat, d: &GameData, c: &mut Country, i: IndustryId, region: RegionId, rng: &mut Rng) -> FirmId {
    if let Some(f) = c.firms.iter().filter(|f| !f.bankrupt && f.industry == i && f.ownership == Ownership::State).max_by(|a, b| a.workers.total_cmp(&b.workers).then(b.id.cmp(&a.id))) { return f.id; }
    let names = crate::init::Names::load(d);
    let name = names.make(st, d, &c.iso3, i.i(), true, &c.firms, rng);
    let acc = c.econ.ledger.open(AccKind::Firm, false);
    let id = FirmId::new(c.id, c.firms.len());
    c.firms.push(Firm { id, name, industry: i, hq: region, ownership: Ownership::State, acc, debt: 0.0, owners: vec![(EntityRef::Country(c.id), 1.0)], ceo: None, share_price: 1.0, shares: 1.0, revenue_y: 0.0, profit_y: 0.0, workers: 0.0, bankrupt: false, tax_evasion: 0.02, profit_hist: vec![], pnl: Pnl::default(), pnl_avg: Pnl::default(), hidden: 0.0, since: None });
    id
}
fn add_plant(c: &mut Country, region: u16, i: IndustryId, owner: Option<FirmId>, capacity: f64) {
    let tfp = { let (a, b) = c.econ.plants.iter().filter(|p| p.industry == i).fold((0.0, 0.0), |s, p| (s.0 + p.tfp * p.capacity, s.1 + p.capacity)); if b > 0.0 { a / b } else { c.econ.x.tfp_index.max(1.0) } };
    match c.econ.plants.iter_mut().find(|p| p.region == region && p.industry == i && p.owner == owner) { Some(p) => p.capacity += capacity, None => c.econ.plants.push(Plant { region, industry: i, owner, capacity, tfp, workers: 0.0, utilization: 0.0, profit: 0.0, building: 0.0, fitting: 0.0, broken: 0.0 }) }
}

fn complete(st: &Stat, d: &GameData, w: &mut World, n: usize) -> bool {
    let j = w.network.projects[n].clone();
    let id = kind_id(j.kind);
    let slot = w.region_loc[j.region.i()].1;
    if let Some(m) = mode_of(id) {
        match j.to {
            Some(t) => {
                let length = km(w.region(j.region), w.region(RegionId(t))) * 1.25;
                match w.network.edges.iter_mut().find(|e| e.mode == m && ((e.a, e.b) == (j.region.0, t) || (e.b, e.a) == (j.region.0, t))) { Some(e) => { e.load *= e.capacity / (e.capacity + j.size); e.capacity += j.size; e.damage *= 0.5; } None => w.network.edges.push(Edge { shoal: false, a: j.region.0, b: t, mode: m, km: length, capacity: j.size, load: 0.0, damage: 0.0, closed: false, def: None, hold: 0.0, narrow: false, dues: 0.0, keeper: None }) }
            }
            None => { for e in w.network.edges.iter_mut().filter(|e| e.mode == m && (e.a == j.region.0 || e.b == j.region.0)) { e.load *= e.capacity / (e.capacity + j.size * 0.6); e.capacity += j.size * 0.6; } }
        }
    }
    let seed = w.seed ^ (n as u64) << 8;
    let mut rng = Rng::derive(seed, w.date.0 as u64, "economy.plant", n as u64);
    if j.kind == ProjectKind::Port {
        let sea = w.network.edges.iter().filter(|e| e.mode == Mode::Sea && (e.a == j.region.0 || e.b == j.region.0)).map(|e| (e.a, e.b, e.km)).next();
        match sea {
            Some(_) => for e in w.network.edges.iter_mut().filter(|e| e.mode == Mode::Sea && (e.a == j.region.0 || e.b == j.region.0)) { e.load *= e.capacity / (e.capacity + j.size); e.capacity += j.size; },
            None => if let Some(b) = d.regions[j.region.i()].sea.as_ref().and_then(|s| d.network.basins.iter().position(|b| b.id == *s)) { let (a, b) = (j.region.0, w.network.regions + b as u16); let shoal = net::landlocked(&w.network, b); w.network.edges.push(Edge { shoal, a, b, mode: Mode::Sea, km: 60.0, capacity: j.size, load: 0.0, damage: 0.0, closed: false, def: None, hold: 0.0, narrow: false, dues: 0.0, keeper: None }); },
        }
    }
    let area = w.region(j.region).area.max(100.0);
    let c = w.country_mut(j.owner);
    let r = slot as usize;
    let people = c.regions[r].pop.total().max(1.0);
    let y = c.econ.m.gdp / c.econ.m.fx;
    if let Some(k) = match j.kind { ProjectKind::Road => Some(ROADS), ProjectKind::Rail | ProjectKind::Port => Some(RAIL), ProjectKind::PowerLine => Some(GRID), ProjectKind::Hospital | ProjectKind::University => Some(BUILDINGS), _ => None } { crate::upkeep::ends(st, c, r, k, j.spent); }
    match j.kind {
        ProjectKind::Road | ProjectKind::Rail => { let k = j.size / 30.0 / (area / 20000.0).sqrt().clamp(0.7, 4.0); let targets: Vec<usize> = std::iter::once(r).chain(j.to.and_then(|t| c.regions.iter().position(|x| x.id.0 == t))).collect(); for t in targets { let e = &mut c.regions[t].econ; e.transport = (e.transport + 0.09 * k.min(3.0)).min(2.0); } }
        ProjectKind::Port => { let e = &mut c.regions[r].econ; e.transport = (e.transport + 0.05).min(2.0); }
        ProjectKind::PowerLine => { let share = j.size * 8.76 / 48.0 / c.econ.x.gwh / c.econ.x.dem[st.id.electricity].max(1e-9); let e = &mut c.regions[r].econ; e.power = (e.power + (0.3 * share).clamp(0.02, 0.15)).min(2.0); }
        ProjectKind::Lng => { let q = j.size * 1000.0 / 48.0 / crate::calib::gwh_gas(d); if c.econ.exports[st.id.gas] > c.econ.imports[st.id.gas] { c.econ.x.lng_out += q; } else { c.econ.x.lng_in += q; } }
        ProjectKind::PowerPlant(i) => { let f = state_firm(st, d, c, i, j.region, &mut rng); add_plant(c, slot, i, Some(f), j.size * 8.76 / 48.0 / c.econ.x.gwh * if i.i() == st.id.power[3] { 0.35 } else { 1.0 }); }
        ProjectKind::Factory(i) => { let f = state_firm(st, d, c, i, j.region, &mut rng); add_plant(c, slot, i, Some(f), j.size / 48.0); let k = &mut c.econ.x.knowhow[i.i()]; *k = (*k * (1.0 + (j.size / (c.econ.x.output0[i.i()] * 48.0 + j.size)) * 0.12)).min(4.0); }
        ProjectKind::Housing => { let e = &mut c.regions[r].econ; e.home.extra += j.size; e.housing = (e.housing + j.size * 2.4 / people * 2.0).min(1.6); add_plant(c, slot, IndustryId(st.id.i_real_estate as u16), None, j.size * 6.0 * (y / c.population().max(1.0) / 30.0).clamp(0.15, 2.5) / 48.0); }
        ProjectKind::Digital => { let e = &mut c.regions[r].econ; e.digital = (e.digital + j.size).min(1.0); }
        ProjectKind::Hospital => { let w = &mut c.regions[r].ward; w.beds += j.size; w.plan += j.size / people; let i = IndustryId(st.id.i_health as u16); let f = c.firms.iter().find(|f| f.industry == i && f.ownership == Ownership::State && !f.bankrupt).map(|f| f.id); let q = c.econ.plants.iter().filter(|p| p.industry == i).map(|p| p.capacity).sum::<f64>(); let beds = c.population() * 4.0; add_plant(c, slot, i, f, q * (j.size / beds.max(1.0)).min(0.2)); }
        ProjectKind::University => {
            let k = (j.size / (c.population() * 0.03).max(0.1)).min(0.6);
            for i in 0..st.ni { let s = d.industries[i].skills[2]; if s > 0.15 { c.econ.x.knowhow[i] = (c.econ.x.knowhow[i] * (1.0 + 0.25 * k * s)).min(4.0); } }
            let i = IndustryId(st.id.i_education as u16);
            let f = c.firms.iter().find(|f| f.industry == i && f.ownership == Ownership::State && !f.bankrupt).map(|f| f.id);
            let q = c.econ.plants.iter().filter(|p| p.industry == i).map(|p| p.capacity).sum::<f64>();
            add_plant(c, slot, i, f, q * 0.15 * k);
        }
        _ => {}
    }
    let a = args! {"country" => EntityRef::Country(j.owner), "region" => EntityRef::Region(j.region), "what" => format!("#project.{id}"), "cost" => j.spent.round()};
    let y = w.country(j.owner).econ.m.gdp;
    w.emit(Event::new("project_done", 22.0 + (j.cost / y * 3000.0).min(26.0)).country(j.owner).region(j.region).cause(j.cause).args(a));
    w.impact(EntityRef::Region(j.region), 0.4, 0.0, j.cause);
    if let Some(f) = j.contractor { w.impact(EntityRef::Firm(f), 0.15, 0.0, j.cause); }
    mode_of(id).is_some() || j.kind == ProjectKind::Port || j.kind == ProjectKind::Lng
}

pub fn candidates(st: &Stat, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let d = ctx.data;
    let c = w.country(me);
    let (x, m) = (&c.econ.x, &c.econ.m);
    let y = m.gdp.max(1e-9);
    let mut out: Vec<Candidate> = vec![];
    let mut add = |action: &str, params: Value, key: &str, args: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("economy.{action}"), params, key: format!("option.{key}"), args, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    if x.pd.is_empty() { return out; }
    let extra = crate::bank::candidates(st, w, me);
    let calm = x.funding > 0.97 && (m.debt / y - x.debt_ref) < 0.25;
    let busy = w.network.projects.iter().filter(|j| j.owner == me && !j.done && !j.cancelled).count();
    let free: Vec<&Region> = c.regions.iter().filter(|r| r.occupied_by.is_none()).collect();
    if calm && busy < 3 && !free.is_empty() {
        let budget = 0.0032 * y / (1.0 + graft(c));
        let mut offer = |id: &str, r: RegionId, to: Option<RegionId>, ind: Option<IndustryId>, key: &str, v: &[(&str, f64)]| {
            let Ok(p) = plan(st, d, w, me, id, r, to, ind, None) else { return };
            let (lo, _, std, _) = limits(id);
            let room = crate::works::line(d, p.kind).map_or(0.0, |k| x.named.room[k]) * y / 12.0 * p.months as f64;
            let budget = budget.min(room);
            let size = if p.cost > budget { p.size * (budget / p.cost).powf(1.35) } else { std };
            if size < lo { return; }
            let mut a = json!({"kind": id, "region": d.regions[r.i()].id, "size": (size * 100.0).round() / 100.0});
            if let Some(t) = to { a["to"] = json!(d.regions[t.i()].id); }
            if let Some(i) = ind { a["industry"] = json!(d.industries[i.i()].id); }
            add("project", a, key, args! {"region" => EntityRef::Region(r), "what" => format!("#project.{id}")}, v);
        };
        let power = 1.0 - x.fill[st.id.electricity] + (c.econ.price[st.id.electricity] / x.price0[st.id.electricity].max(1e-9) / m.cpi - 1.15).max(0.0) * 0.5;
        if power > 0.03 {
            let best = free.iter().max_by(|a, b| a.econ.gdp_y.total_cmp(&b.econ.gdp_y)).map(|r| r.id);
            let k = if c.policies[st.p.nuclear_power] > 0.5 && y > 4e5 { 2 } else if c.policies[st.p.environment_regulation] > 0.4 { 3 } else { 1 };
            if let Some(r) = best { offer("power_plant", r, None, Some(IndustryId(st.id.power[k] as u16)), "build_power", &[("growth", 0.25 + power.min(0.6)), ("security", 0.2)]); }
        }
        let gas_short = (1.0 - x.fill[st.id.gas] + (x.lng_need[0] / x.lng_in.max(1e-9) - 1.0).clamp(0.0, 1.0)).max(crate::needs::risk(w, d, me, st.id.gas));
        if gas_short > 0.05 && let Some(r) = free.iter().filter(|r| r.coastal && !net::landlocked(&w.network, r.id.0)).max_by(|a, b| a.econ.gdp_y.total_cmp(&b.econ.gdp_y)) { offer("lng", r.id, None, None, "build_lng", &[("security", 0.35 + gas_short.min(0.5)), ("growth", 0.2)]); }
        let tight = w.network.edges.iter().filter(|e| matches!(e.mode, Mode::Road | Mode::Rail) && e.load > 1.05 && e.a < w.network.regions && e.b < w.network.regions && w.region_loc[e.a as usize].0 == me).max_by(|a, b| a.load.total_cmp(&b.load));
        if let Some(e) = tight { offer(if e.mode == Mode::Road { "road" } else { "rail" }, RegionId(e.a), Some(RegionId(e.b)), None, "build_link", &[("growth", 0.3 + 0.2 * (e.load - 1.0).min(1.0))]); }
        if let Some(r) = free.iter().min_by(|a, b| (a.econ.transport * (1.0 + a.unrest)).total_cmp(&(b.econ.transport * (1.0 + b.unrest)))) { offer("road", r.id, None, None, "build_road", &[("growth", 0.12 + 0.2 * (0.8 - r.econ.transport).max(0.0)), ("stability", 0.08)]); }
        if let Some(r) = free.iter().filter(|r| r.econ.digital < 0.8).max_by(|a, b| ((0.9 - a.econ.digital) * a.pop.total()).total_cmp(&((0.9 - b.econ.digital) * b.pop.total()))) { offer("digital", r.id, None, None, "build_digital", &[("growth", 0.1 + 0.25 * (0.8 - r.econ.digital)), ("prestige", 0.05)]); }
        let home_price = (c.econ.price[st.id.housing] / x.price0[st.id.housing].max(1e-9) / m.cpi).max(1.0 + 0.5 * (crate::housing::price(c) / m.cpi - 1.15));
        if home_price > 1.06 && let Some(r) = free.iter().min_by(|a, b| a.econ.housing.total_cmp(&b.econ.housing)) { offer("housing", r.id, None, None, "build_housing", &[("stability", 0.15 + (home_price - 1.0).min(0.4)), ("growth", 0.05)]); }
        if let Some(r) = free.iter().filter(|r| r.ward.load > 1.0).max_by(|a, b| ((a.ward.load - 1.0) * a.pop.total()).total_cmp(&((b.ward.load - 1.0) * b.pop.total()))) { offer("hospital", r.id, None, None, "build_hospital", &[("survival", 0.2 + 0.4 * (r.ward.load - 1.0).min(1.0)), ("stability", 0.12)]); }
        if x.tfp_trend < 0.035 && c.society.education > 0.45 && let Some(r) = free.iter().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total())) { offer("university", r.id, None, None, "build_university", &[("growth", 0.16), ("prestige", 0.1)]); }
    }
    let health = c.econ.bank_equity / bank_need(st, c);
    let hole = bank_hole(st, c) / y;
    if health < 0.45 && hole > 0.0005 { let k = hole.min(0.05); add("rescue_bank", json!({"amount": k}), "rescue_bank", args! {}, &[("stability", 0.35 + x.panic), ("survival", 0.3), ("growth", 0.25)]); }
    if x.funding < 0.85 && c.policies[st.p.cb_independence] < 0.75 { add("print_money", json!({"amount": ((m.spending - m.revenue) / y * 0.25).clamp(0.002, 0.03)}), "print_money", args! {}, &[("survival", 0.5 * (1.0 - x.funding) + 0.1), ("stability", 0.1), ("growth", -0.15)]); }
    if let Some(f) = c.firms.iter().filter(|f| !f.bankrupt && f.revenue_y > 0.002 * y && f.profit_y < 0.0 && c.econ.ledger.balance(f.acc) < f.revenue_y / 48.0 * 1.2 && d.industries[f.industry.i()].sector != "public").max_by(|a, b| a.workers.total_cmp(&b.workers)) {
        let v = (f.revenue_y * 0.12).min(0.0035 * y);
        add("rescue_firm", json!({"firm": EntityRef::Firm(f.id), "amount": v.round(), "shares": true}), "rescue_firm", args! {"firm" => EntityRef::Firm(f.id)}, &[("stability", 0.12 + (f.workers / x.labor_force.max(1e-9) * 30.0).min(0.4)), ("wealth", -0.05)]);
    }
    let deficit = (m.spending - m.revenue) / y;
    if c.policies[st.p.anticorruption] > 0.35 && deficit > 0.02 && let Some(f) = c.firms.iter().filter(|f| !f.bankrupt && f.hidden * 0.4 > 0.00005 * y).max_by(|a, b| a.hidden.total_cmp(&b.hidden)) { add("inspect_firm", json!({"firm": EntityRef::Firm(f.id)}), "inspect_firm", args! {"firm" => EntityRef::Firm(f.id)}, &[("wealth", 0.12 + (deficit - 0.02).min(0.1)), ("stability", 0.02)]); }
    for g in [st.id.gas, st.id.crude, d.good("cereals").i()] {
        if x.mu[g] < 0.3 || x.dem[g] <= 0.0 { continue; }
        let risk: f64 = if st.energy[g] { crate::needs::risk(w, d, me, g) } else { w.trade.shares[me.i()][g].iter().map(|(e, s)| *s as f64 * crate::needs::doubt(w, d, me, *e)).sum::<f64>() * x.mu[g] } + if x.embargo.is_some() { 0.1 } else { 0.0 };
        let have = c.econ.reserves[g] / x.dem[g];
        let good = args! {"good" => format!("#good.{}", d.goods[g].id)};
        if risk > 0.12 && have < 8.0 && x.fill[g] > 0.95 { let weeks = (0.0035 * y / (x.dem[g] * c.econ.price[g]).max(1e-9)).min(4.0); add("reserve", json!({"good": d.goods[g].id, "weeks": weeks}), "reserve", good, &[("security", 0.15 + risk.min(0.6))]); }
        else if x.fill[g] < 0.9 && have > 0.5 { add("reserve", json!({"good": d.goods[g].id, "weeks": -have.min(6.0)}), "reserve_release", good, &[("stability", 0.5), ("growth", 0.3)]); }
    }
    let cut_off = w.countries.iter().filter(|o| o.id != me && o.econ.m.gdp > 1e6 && w.diplomacy.score(me, o.id) < -60.0).count();
    if cut_off >= 2 && c.policies[st.p.crypto_policy] > 0.15 && x.state_mining <= 0.0 && x.fill[st.id.electricity] > 0.985 { add("crypto_mine", json!({"coin": "VRD", "amount": 0.0006}), "crypto_mine", args! {}, &[("wealth", 0.2), ("survival", 0.12)]); }
    out.extend(extra);
    out.extend(crate::arms::candidates(st, d, w, me));
    out
}
