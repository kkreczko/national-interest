use crate::{calib::{self, Solved}, month, net, stat::*, trade, week};
use ni_core::{ledger::Ledger, prelude::*};
use rayon::prelude::*;
use serde_json::Value;

pub const POWER_LOAD: [f64; 4] = [0.6, 0.5, 0.85, 0.95];
const MINE_LOAD: f64 = 0.92;

pub struct Names { v: Value }
impl Names {
    pub fn load(d: &GameData) -> Self { Names { v: d.extra("economy/names.json").unwrap_or(Value::Null) } }
    pub fn make(&self, st: &Stat, d: &GameData, iso: &str, industry: usize, state: bool, taken: &[Firm], rng: &mut Rng) -> String {
        let key = self.v["countries"][iso].as_str().unwrap_or("generic");
        let c = &self.v["cultures"][key];
        let words = &c["words"][kind(st, d, industry)];
        let pick = |v: &Value, rng: &mut Rng| -> String { let n = v.as_array().map_or(0, Vec::len); v[rng.below(n)].as_str().unwrap_or("").to_string() };
        let forms = if self.v["forms"][iso].is_array() { &self.v["forms"][iso] } else { &c["forms"] };
        let mut last = String::new();
        for round in 0..40 {
            let (r, w) = (pick(&c["roots"], rng), pick(words, rng));
            let name = if state && round < 3 {
                let pattern = self.v["state"][iso].as_str().or(c["state"].as_str()).unwrap_or("{w}");
                pattern.replace("{w}", &w)
            } else {
                let form = if round < 25 { pick(forms, rng) } else { format!("{} {}", pick(forms, rng), round - 23) };
                let name = c["pattern"].as_str().unwrap_or("{r} {w} {f}").replace("{r}", &r).replace("{w}", if key == "ru" { &w } else { w.as_str() }).replace("{f}", &form);
                name
            };
            if !taken.iter().any(|f| f.name == name) { return name; }
            last = name;
        }
        format!("{last} {}", taken.len())
    }
}
fn kind(st: &Stat, d: &GameData, i: usize) -> &'static str {
    let k = d.industries[i].id.as_str();
    if st.id.power.contains(&i) { return "energy"; }
    match k {
        "oil_extraction" | "gas_extraction" | "oil_refining" | "nuclear_fuel_ind" | "water_ind" => "energy",
        "steelmaking" | "aluminium_smelting" | "metal_refining" => "metal",
        "petrochemicals" | "fertilizer_plants" | "household_chem_ind" | "battery_materials_ind" | "advanced_materials" => "chem",
        "food_processing" | "meat_dairy_ind" | "beverage_ind" | "tobacco_ind" => "food",
        "textile_mills" | "clothing_ind" => "textile",
        "sawmills" | "paper_mills" | "furniture_ind" => "wood",
        "machinery_ind" | "transport_equipment" => "machine",
        "electronics_ind" | "chip_ind" | "advanced_chip_ind" | "chip_tools_ind" | "electrical_ind" | "appliance_ind" | "battery_ind" | "renewables_ind" => "tech",
        "car_ind" | "parts_ind" => "car",
        "aerospace" | "arms_ind" | "advanced_arms" => "arms",
        "construction_ind" | "cement_works" | "glassworks" => "build",
        "retail_ind" => "trade",
        "freight_ind" | "passenger_ind" => "transport",
        "telecom_ind" => "telecom",
        "software_ind" => "soft",
        "finance_ind" => "finance",
        "real_estate" => "estate",
        "media_ind" => "media",
        "hospitality_ind" => "hotel",
        "pharma_ind" | "medical_ind" | "healthcare_ind" => "pharma",
        _ if st.sec[i] == Sec::Agr => "farm",
        _ if st.sec[i] == Sec::Mining => "mining",
        _ => "service",
    }
}

fn concentration(st: &Stat, d: &GameData, i: usize) -> f64 {
    if st.id.power.contains(&i) { return 0.88; }
    match d.industries[i].id.as_str() {
        "arms_ind" | "advanced_arms" | "aerospace" | "chip_ind" | "advanced_chip_ind" | "chip_tools_ind" | "nuclear_fuel_ind" | "oil_refining" => 0.95,
        "finance_ind" | "telecom_ind" | "car_ind" | "oil_extraction" | "gas_extraction" | "steelmaking" | "aluminium_smelting" | "battery_ind" => 0.85,
        "retail_ind" => 0.35, "freight_ind" | "passenger_ind" => 0.5, "construction_ind" => 0.25, "software_ind" => 0.5, "media_ind" => 0.5, "business_ind" => 0.12,
        "real_estate" => 0.12, "hospitality_ind" => 0.12, "water_ind" => 0.6, "research_ind" => 0.3, "education_ind" | "healthcare_ind" | "public_ind" => 0.0,
        _ => match st.sec[i] { Sec::Agr => 0.1, Sec::Mining => 0.75, Sec::Manuf => if d.industries[i].sector == "light" { 0.45 } else { 0.7 }, Sec::Illegal => 0.0, _ => 0.3 },
    }
}

fn region_weights(st: &Stat, d: &GameData, c: &Country, s: &Solved) -> Vec<Vec<f64>> {
    let defs: Vec<&RegionDef> = c.regions.iter().map(|r| &d.regions[r.id.i()]).collect();
    let nr = defs.len();
    let share: Vec<f64> = defs.iter().map(|r| r.gdp_share.max(1e-6)).collect();
    let norm = |v: &mut Vec<f64>| { let t: f64 = v.iter().sum(); if t > 0.0 { v.iter_mut().for_each(|x| *x /= t); } else { v.clone_from(&share); let t: f64 = v.iter().sum(); v.iter_mut().for_each(|x| *x /= t); } };
    let mut w: Vec<Vec<f64>> = vec![vec![0.0; nr]; st.ni];
    let mut fixed = vec![false; st.ni];
    for i in 0..st.ni {
        let kin = match d.industries[i].id.as_str() { "advanced_chip_ind" | "chip_tools_ind" => "chip_ind", k => k };
        let spec = |r: &RegionDef| r.specialties.get(&d.industries[i].id).or_else(|| r.specialties.get(kin)).copied().unwrap_or(1.0);
        w[i] = if let Some(k) = st.id.power.iter().position(|x| *x == i) {
            fixed[i] = true;
            let keys: &[&str] = [&["coal"][..], &["gas", "oil"], &["nuclear"], &["hydro", "wind", "solar", "other"]][k];
            defs.iter().map(|r| keys.iter().map(|k| r.plants_mw.get(*k).copied().unwrap_or(0.0)).sum()).collect()
        } else if st.sec[i] == Sec::Mining {
            fixed[i] = true;
            defs.iter().map(|r| d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| s.mix[i][o] * r.minerals.get(&d.goods[g.i()].id).copied().unwrap_or(0.0)).sum::<f64>()).collect()
        } else if st.sec[i] == Sec::Agr {
            let land = |r: &RegionDef| match d.industries[i].id.as_str() { "forestry" => (r.area_km2 / 1e4).sqrt() * 0.1, "fishing" => if r.coastal { 1.0 } else { 0.02 }, _ => r.arable + 0.01 };
            defs.iter().map(|r| land(r) * spec(r) * (1.2 - r.urban).max(0.1)).collect()
        } else { defs.iter().zip(&share).map(|(r, g)| g * spec(r)).collect() };
        norm(&mut w[i]);
    }
    let total: f64 = share.iter().sum();
    let va: Vec<f64> = (0..st.ni).map(|i| s.x[i] * (1.0 - st.recipe(d, i, &s.intensity, s.gasless).iter().map(|v| v.1).sum::<f64>())).collect();
    let all: f64 = va.iter().sum();
    let mut pull = vec![1.0; nr];
    for _ in 0..30 {
        let mut got = vec![0.0; nr];
        for i in 0..st.ni { let t: f64 = if fixed[i] { 1.0 } else { (0..nr).map(|r| w[i][r] * pull[r]).sum() }; for r in 0..nr { got[r] += va[i] * w[i][r] * if fixed[i] { 1.0 } else { pull[r] } / t; } }
        for r in 0..nr { pull[r] = (pull[r] * (share[r] / total * all / got[r].max(1e-9)).clamp(0.3, 3.0).powf(0.6)).clamp(0.02, 50.0); }
    }
    for i in 0..st.ni { if !fixed[i] { for r in 0..nr { w[i][r] *= pull[r]; } norm(&mut w[i]); } }
    let free: Vec<bool> = c.regions.iter().map(|r| r.occupied_by.is_none()).collect();
    if free.iter().any(|f| *f) {
        for v in &mut w {
            let t: f64 = v.iter().zip(&free).filter(|x| *x.1).map(|x| *x.0).sum();
            if t > 1e-9 { v.iter_mut().for_each(|x| *x /= t); } else { let n = free.iter().filter(|f| **f).count() as f64; v.iter_mut().zip(&free).for_each(|(x, f)| *x = if *f { 1.0 / n } else { 0.0 }); }
        }
    }
    w
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Leader { pub industry: String, pub name: String, pub share: std::collections::BTreeMap<String, f64>, pub ownership: Ownership }
impl Leader {
    fn load(d: &GameData, iso: &str, industry: &str) -> Option<(String, Ownership, f64)> {
        let list: Vec<Leader> = serde_json::from_value(d.extra("economy/leaders.json")?.get(iso)?.clone()).ok()?;
        let x = list.into_iter().find(|x| x.industry == industry)?;
        let share = *x.share.get(&d.start.to_string())?;
        Some((x.name, x.ownership, share))
    }
}

#[derive(serde::Deserialize)]
struct Ages { ages: Vec<f64>, sizes: Vec<f64>, firms: std::collections::BTreeMap<String, Vec<Vec<f64>>> }
pub fn begun(d: &GameData, staff: f64, rng: &mut Rng) -> Date {
    let t = d.table(|d| serde_json::from_value::<Ages>(d.extra("economy/firm_ages.json").expect("economy/firm_ages.json")).expect("economy/firm_ages.json"));
    let row = &t.firms[&d.start.to_string()][t.sizes.iter().rposition(|s| *s <= staff).unwrap_or(0)];
    let i = rng.weighted(row).unwrap_or(t.ages.len() - 1);
    let years = t.ages[i] + t.ages.get(i + 1).map_or(0.0, |next| rng.f() * (next - t.ages[i]));
    Date::new(d.start, 1).plus(-(years * 12.0) as i32)
}

pub fn uref(st: &Stat, i: usize) -> f64 { match st.id.power.iter().position(|x| *x == i) { Some(k) => POWER_LOAD[k], None if st.sec[i] == Sec::Mining => MINE_LOAD, None => week::U0 } }

fn build(st: &Stat, d: &GameData, c: &mut Country, s: &Solved, names: &Names, lang: &str, rng: &mut Rng) {
    let def = &d.countries[c.id.i()];
    let ind = |k: &str| def.ind(k);
    let (nr, ng, ni) = (c.regions.len(), st.ng, st.ni);
    let gdp = s.gdp;
    let pop = c.population().max(1e-6);
    let kusd = gdp / pop;
    let w = region_weights(st, d, c, s);
    let free: Vec<bool> = c.regions.iter().map(|r| r.occupied_by.is_none()).collect();

    let lf = ind("labor_force") / 1000.0;
    let working: Vec<f64> = c.regions.iter().map(|r| r.pop.aged(15, 65)).collect();
    let free_pop: f64 = working.iter().zip(&free).filter(|x| *x.1).map(|x| *x.0).sum::<f64>().max(1e-9);
    let part = (lf / working.iter().sum::<f64>().max(1e-9)).clamp(0.2, 0.95);
    let lf = part * free_pop;
    let jobs = lf * (1.0 - ind("unemployment"));
    let shares = [ind("emp_agr"), ind("emp_ind"), ind("emp_srv")];
    let own = crate::own::start(st, d, &c.iso3, s, shares, jobs);
    let x_week: Vec<f64> = s.x.iter().zip(&own.part).map(|(x, p)| x * (1.0 - p) / WEEKS_PER_YEAR).collect();
    let away = own.trade / jobs.max(1e-9) / (shares[1] + shares[2]).max(1e-9);
    let mut crew = vec![0.0; ni];
    let mut pay = vec![0.0; ni];
    for (secs, share) in [(vec![Sec::Agr], shares[0] - own.farm / jobs.max(1e-9)), (vec![Sec::Mining, Sec::Manuf, Sec::Utility, Sec::Constr], shares[1] * (1.0 - away)), (vec![Sec::Service, Sec::Illegal], shares[2] * (1.0 - away))] {
        let set: Vec<usize> = (0..ni).filter(|i| secs.contains(&st.sec[*i])).collect();
        let bill = |i: usize| d.industries[i].labor * x_week[i];
        let weight = |i: usize| { let k = &d.industries[i].skills; bill(i) / (0.7 * k[0] + 1.0 * k[1] + 1.7 * k[2]) };
        let sum: f64 = set.iter().map(|i| weight(*i)).sum();
        for i in set {
            let people = jobs * share * weight(i) / sum.max(1e-12);
            crew[i] = if x_week[i] > 1e-9 { people / x_week[i] } else { 0.0 };
        }
    }
    let world_crew = |i: usize| d.industries[i].labor / (0.55 * gdp / WEEKS_PER_YEAR / jobs.max(1e-9));
    for i in 0..ni { if crew[i] <= 0.0 { crew[i] = world_crew(i); } pay[i] = d.industries[i].labor / crew[i]; }

    let public_share = |i: usize, g: usize| if d.industries[i].sector == "public" { ((s.gov[g] * 1.02) / s.demand[g].max(1e-9)).clamp(0.0, 1.0) } else { 0.0 };
    let (full, reg) = (c.tier == Tier::Full, ind("reg_quality"));
    let bn = gdp / 1000.0;
    let count = if full { (5.0 * bn.powf(0.35)).clamp(10.0, 130.0) } else { (2.0 * bn.powf(0.3)).clamp(2.0, 10.0) } as usize;
    let va: Vec<f64> = (0..ni).map(|i| (s.x[i] * (1.0 - d.industries[i].inputs.iter().map(|x| x.1).sum::<f64>())).max(0.0)).collect();
    let weight: Vec<f64> = (0..ni).map(|i| (va[i] * concentration(st, d, i)).powf(0.75)).collect();
    let mut quota = vec![0usize; ni];
    for _ in 0..count { if let Some(i) = (0..ni).filter(|i| weight[*i] > 0.0 && s.x[*i] > 1.0 && concentration(st, d, *i) > 0.0).max_by(|a, b| (weight[*a] / (quota[*a] as f64 + 0.6)).total_cmp(&(weight[*b] / (quota[*b] as f64 + 0.6)))) { quota[i] += 1; } }
    let mut plants: Vec<Plant> = vec![];
    let mut firms: Vec<Firm> = vec![];
    let state_pull = (1.25 - reg).clamp(0.2, 1.1);
    for i in 0..ni {
        if x_week[i] <= 1e-7 { continue; }
        let cap = x_week[i] / uref(st, i);
        let top = w[i].iter().copied().fold(0.0, f64::max);
        let mut left: Vec<f64> = w[i].iter().map(|v| if *v < 0.01 * top { 0.0 } else { *v }).collect();
        let kept: f64 = left.iter().zip(&free).filter(|x| *x.1).map(|x| *x.0).sum();
        left.iter_mut().for_each(|v| *v *= cap / kept.max(1e-12));
        let mut add = |r: usize, owner: Option<FirmId>, q: f64| { let run = free[r]; plants.push(Plant { region: r as u16, industry: IndustryId(i as u16), owner, capacity: q, tfp: 1.0, workers: if run { q * uref(st, i) * crew[i] } else { 0.0 }, utilization: if run { uref(st, i) } else { 0.0 }, profit: 0.0, building: 0.0, fitting: 0.0, broken: 0.0 }); };
        let own = public_share(i, d.industries[i].outputs[0].0.i());
        let special = own > 0.0;
        let n = if special { 1 } else { quota[i] };
        let conc = if special { own } else { concentration(st, d, i) * if n == 1 { 0.6 } else { 1.0 } };
        let zipf: f64 = (0..n).map(|k| 1.0 / (k as f64 + 1.5)).sum();
        let leader = if special { None } else { Leader::load(d, &c.iso3, &d.industries[i].id) };
        for k in 0..n {
            let mut target = match &leader {
                Some(x) if k == 0 => cap * x.2,
                Some(x) => cap * (conc - x.2).max(0.0) / (k as f64 + 1.5) / (zipf - 1.0 / 1.5).max(1e-9),
                None => cap * conc / (k as f64 + 1.5) / zipf,
            };
            let first = leader.as_ref().filter(|_| k == 0);
            let id = FirmId::new(c.id, firms.len());
            let mut order: Vec<usize> = (0..nr).filter(|r| left[*r] > 0.0).collect();
            order.sort_by(|a, b| left[*b].total_cmp(&left[*a]).then(a.cmp(b)));
            let Some(&hq) = order.first() else { break };
            let reach = if special || st.id.power.contains(&i) || matches!(d.industries[i].id.as_str(), "retail_ind" | "finance_ind" | "telecom_ind") || first.is_some() { nr } else { 1 + k % 3 };
            let spread = special || reach == nr;
            let pool: f64 = order.iter().take(reach).map(|r| left[*r]).sum();
            let mut workers = 0.0;
            for r in order.into_iter().take(reach) {
                let q = if spread { target * left[r] / pool } else { target }.min(left[r] * if special { 1.0 } else { 0.92 });
                if q <= cap * 1e-4 { continue; }
                left[r] -= q;
                if !spread { target -= q; }
                if free[r] { workers += q * uref(st, i) * crew[i]; }
                add(r, Some(id), q);
            }
            let sector = d.industries[i].sector.as_str();
            let p_state = state_pull * match (sector, d.industries[i].id.as_str()) { (_, "oil_extraction" | "gas_extraction") => 0.75, (_, "power_nuclear") => 0.9, ("utility", _) => 0.6, ("military", _) => 0.45, ("mining", _) => 0.35, (_, "passenger_ind") => 0.6, (_, "oil_refining") => 0.45, (_, "finance_ind" | "telecom_ind") => 0.22, ("heavy", _) => 0.15, _ => 0.04 } / (1.0 + k as f64 * 0.4);
            let p_foreign = c.policies[st.p.foreign_ownership] * match sector { "light" | "high" => 0.35, "heavy" => 0.3, "service" => 0.22, "mining" => 0.3, _ => 0.1 } * (1.3 - kusd / 120.0).clamp(0.3, 1.1);
            let roll = rng.f();
            let ownership = if special || roll < p_state { Ownership::State } else if roll < p_state + (1.0 - p_state) * p_foreign { Ownership::Foreign } else if rng.f() < (0.25 + kusd / 90.0).min(0.75) / (1.0 + k as f64 * 0.15) { Ownership::Listed } else { Ownership::Private };
            let ownership = first.map_or(ownership, |x| x.1);
            let name = if let Some(x) = first { x.0.clone() } else if special { d.text(lang, &format!("firm.{}", d.industries[i].id)).to_string() } else { names.make(st, d, &c.iso3, i, ownership == Ownership::State, &firms, rng) };
            let acc = c.econ.ledger.open(AccKind::Firm, false);
            let owners = match ownership { Ownership::State => vec![(EntityRef::Country(c.id), if special { 1.0 } else { rng.range(0.51, 1.0) })], _ => vec![] };
            firms.push(Firm { id, name, industry: IndustryId(i as u16), hq: c.regions[hq].id, ownership, acc, debt: 0.0, owners, ceo: None, share_price: 100.0, shares: 1.0, revenue_y: 0.0, profit_y: 0.0, workers, bankrupt: false,
                tax_evasion: if special { 0.0 } else { ((1.0 - ind("corruption")) * 0.3 * rng.range(0.1, 1.8)).min(0.6) }, profit_hist: vec![], pnl: Pnl::default(), pnl_avg: Pnl::default(), hidden: 0.0, since: None });
        }
        for r in 0..nr { if left[r] > cap * 1e-5 { add(r, None, left[r]); } }
    }

    let dem: Vec<f64> = (0..ng).map(|g| s.demand[g] / WEEKS_PER_YEAR).collect();
    let merchant = c.econ.ledger.open(AccKind::Other, false);
    let capex = c.econ.ledger.open(AccKind::Other, false);
    let crime = c.econ.ledger.open(AccKind::Gang, false);
    let shadow = |k: &str| def.shadow.get(k).copied().unwrap_or(0.0);
    let sold: f64 = (0..ni).filter(|i| st.sec[*i] != Sec::Agr).map(|i| s.x[i] * own.part[i] * (1.0 - d.industries[i].inputs.iter().map(|v| v.1).sum::<f64>())).sum::<f64>() / gdp;
    let undeclared = ((shadow("share_gdp") - sold) * 0.9).clamp(0.02, 0.6);
    let scale = { let v = |k: &dyn Fn(usize) -> f64| (0..ni).filter(|i| st.sec[*i] != Sec::Illegal).map(|i| d.industries[i].capital * k(i)).sum::<f64>(); v(&|i| s.x[i]) / v(&|i| s.x[i] * (1.0 - own.part[i])).max(1e-9) };
    let per_adult = |g: usize| s.cons[g] / WEEKS_PER_YEAR / c.regions.iter().zip(&free).filter(|x| *x.1).flat_map(|x| x.0.groups.iter().map(|g| g.size)).sum::<f64>().max(1e-9);
    let mut raw = vec![0.0; ng];
    for i in 0..ni { if st.sec[i] != Sec::Illegal { let v = d.industries[i].capital * s.x[i] * (st.dep[i] + s.growth.max(0.0)); st.invest(i, |g, a| raw[g] += v * a); } }
    let tilt: Vec<f64> = (0..ng).map(|g| if raw[g] > 0.0 { (s.inv[g] / raw[g] / s.cap_scale.max(1e-9)).clamp(0.02, 50.0) } else { 1.0 }).collect();
    let street = |g: usize| if st.illegal[g] { crate::shadow::markup(&d.goods[g].id) } else { 0.0 };
    let mut x = EconX {
        merchant: Some(merchant), capex: Some(capex), crime: Some(crime), pd: vec![1.0; ng], landed: vec![1.0; ng], landed0: vec![1.0; ng], price0: vec![1.0; ng],
        dem: dem.clone(), dem_ex: s.e.iter().map(|v| v / WEEKS_PER_YEAR).collect(), dem0: dem.clone(), pool: vec![0.0; ng], payout: vec![1.0; ng],
        import_bill: vec![0.0; ng], import_duty: vec![0.0; ng], import_freight: vec![0.0; ng], import_qty: s.m.iter().map(|v| v / WEEKS_PER_YEAR).collect(), order: s.m.iter().map(|v| v / WEEKS_PER_YEAR).collect(),
        ex_order: s.e.iter().map(|v| v / WEEKS_PER_YEAR).collect(), ex_out: vec![0.0; ng], ex_fill: vec![1.0; ng], ex_paid: vec![0.0; ng], import_ref: vec![1.0; ng], mu: s.mu.clone(), mu0: s.mu.clone(), range: 1.0, rivals: vec![1.0; ng], force0: 0.0,
        intensity: s.intensity.clone(), intensity0: s.intensity.clone(), gasless: s.gasless, fill: vec![1.0; ng], cost: vec![1.0; ni], cost0: vec![1.0; ni], mix: s.mix.clone(), mix0: s.mix.clone(), crew, pay, margin0: vec![0.0; ni], margin: vec![0.0; ni], outlook: vec![0.0; ni],
        output: x_week.clone(), output0: x_week.clone(), knowhow: vec![1.0; ni], ind_pnl: vec![Pnl::default(); ni], ind_avg: vec![Pnl::default(); ni], infeed: vec![1.0; ni], va_base: vec![0.0; ni], cpi_base: vec![1.0; ng],
        wage: [1.0; 3], cap_scale: s.cap_scale * scale, labor_force: lf, participation: part, retire0: c.policies[st.p.retirement_age], hours0: c.policies[st.p.working_week], rivals0: Some(c.policies[st.p.antitrust]), pw0: c.policies[st.p.public_wages], employed0: jobs,
        expected: foreseen(ind("inflation").clamp(0.0, 0.6), c.policies[st.p.inflation_target], c.policies[st.p.cb_independence]), credit: 1.0, funding: 1.0, trust_bank: 0.8, logistics: 1.0, gwh: s.gwh, tax_effort: 0.8, welfare_cov: 1.0, dispatch: POWER_LOAD, grip: [1.0; 4], policy_ref_corporate: c.policies[st.p.corporate_tax],
        capex_plan: s.inv.iter().map(|v| v / WEEKS_PER_YEAR).collect(), gov_plan: vec![0.0; ng], cpi_now: 1.0, u_natural: ind("unemployment"), depreciation: 0.06,
        swing: d.extra("economy/makers.json").and_then(|v| v["spare_pumping"][&c.iso3].as_f64()).unwrap_or(0.0), policy_prev: c.policies.clone(), policy_cause: vec![None; c.policies.len()], logistics0: 1.0, haul: 1.0, fund: 0.0, energy_sub0: 0.0, fuel_rule: c.policies[st.p.fuel_price], lng_in: crate::gas::ways(d).lands[c.id.i()] / WEEKS_PER_YEAR, lng_out: crate::gas::ways(d).sells[c.id.i()] / WEEKS_PER_YEAR, invest_tilt: tilt, norm: vec![], run0: vec![], plan_gdp: 0.0, plan_k: 1.0, mood0: [0.0; 2], busy: vec![1.0; ni], drive0: 0.0, calm0: 1.0, rate_gap: 0.0, mil0: ind("mil_personnel"), program_goods: vec![0.0; ng], gdp0: gdp,
        ..Default::default()
    };
    for g in 0..ng { let q = if g == st.id.retail { 0.0 } else { per_adult(g) }; x.gamma.push(q * if st.illegal[g] { 0.5 } else { st.need[g] }); x.beta.push(q * (1.0 - if st.illegal[g] { 0.5 } else { st.need[g] }) * (if g == st.id.motor { x.fuel_rule } else { 1.0 } + st.margin[g] + street(g))); }
    let sum: f64 = x.beta.iter().sum::<f64>().max(1e-12);
    x.beta.iter_mut().for_each(|b| *b /= sum);
    x.shadow = Shadow { undeclared, undeclared0: undeclared, interdiction: 0.0, markup: (0..ng).map(street).collect(), transit: shadow("transit"), organized: shadow("organized_crime"), black_market: vec![0.0; ng], ..Default::default() };
    let coef = week::coefs(st, d, &x);
    let carbon = c.policies[st.p.carbon_tax];
    for i in 0..ni {
        let base: f64 = coef[i].iter().map(|v| v.1).sum();
        let input: f64 = coef[i].iter().map(|(g, a)| a * (1.0 + carbon * st.carbon(*g))).sum();
        x.va_base[i] = 1.0 - base;
        x.margin[i] = 1.0 - input - d.industries[i].labor;
        x.margin0[i] = x.margin[i].max(0.03);
        x.cost0[i] = input + d.industries[i].labor + x.margin0[i];
    }
    for k in 0..2 { x.fuel_ref[k] = coef[st.id.power[k]].iter().map(|(g, a)| a * (1.0 + carbon * st.carbon(*g))).sum(); }
    let mut claims = vec![vec![0.0; ng]; nr];
    for p in &plants { for (g, a) in &coef[p.industry.i()] { claims[p.region as usize][*g] += a * p.capacity * uref(st, p.industry.i()) * f64::from(u8::from(free[p.region as usize])); } }
    let adults: Vec<f64> = c.regions.iter().zip(&free).map(|(r, f)| if *f { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all_adults: f64 = adults.iter().sum::<f64>().max(1e-9);
    for (ri, r) in c.regions.iter_mut().enumerate() {
        let gshare = d.regions[r.id.i()].gdp_share;
        let e = &mut r.econ;
        e.labor = if free[ri] { working[ri] / free_pop * lf } else { 0.0 };
        e.participation = part;
        e.wage_rel = 1.0;
        e.eff = if free[ri] { 1.0 } else { 0.0 };
        e.eff0 = 1.0;
        e.damage0 = r.damage;
        e.gdp_y = gdp * gshare;
        e.quality = [e.transport, e.power, e.digital, e.housing];
        e.demand = (0..ng).map(|g| claims[ri][g] + (s.cons[g] + s.gov[g] + s.inv_pub[g] + s.inv[g]) / WEEKS_PER_YEAR * adults[ri] / all_adults).collect();
    }
    for g in 0..ng {
        if !st.storable[g] { continue; }
        let total = (x.dem[g] + x.dem_ex[g]) * (1.0 + st.cover[g]);
        let sum: f64 = c.regions.iter().map(|r| r.econ.demand[g]).sum();
        for r in &mut c.regions { r.econ.stock[g] = if sum > 0.0 { total * r.econ.demand[g] / sum } else { 0.0 }; }
    }
    let l: &mut Ledger = &mut c.econ.ledger;
    for g in 0..ng { let v = 2.0 * (x.dem[g] + x.dem_ex[g]); x.pool[g] = v; }
    l.issue(merchant, x.pool.iter().sum(), Flow::Loan);
    let mut money = x.pool.iter().sum::<f64>();
    let costs = |i: usize| coef[i].iter().map(|v| v.1).sum::<f64>() + d.industries[i].labor;
    let mut need = vec![0.0; firms.len()];
    let mut small = vec![0.0; nr];
    let mut value = vec![0.0; firms.len()];
    let mut small_value = vec![0.0; nr];
    for p in &plants {
        let i = p.industry.i();
        if st.sec[i] == Sec::Illegal || !free[p.region as usize] { continue; }
        let c = p.capacity * uref(st, i) * costs(i) * 9.0;
        let k = d.industries[i].capital * x.cap_scale * p.capacity * uref(st, i) * WEEKS_PER_YEAR;
        match p.owner { Some(f) => { need[f.idx()] += c; value[f.idx()] += k; } None => { small[p.region as usize] += c; small_value[p.region as usize] += k; } }
    }
    for (f, n) in firms.iter_mut().zip(&need) { money += l.issue(f.acc, *n, Flow::Loan); }
    for (r, n) in c.regions.iter().zip(&small) { if let Some(a) = r.econ.small_acc { money += l.issue(a, *n, Flow::Loan); } }
    let v = s.inv.iter().sum::<f64>() / WEEKS_PER_YEAR * 12.0;
    money += l.issue(capex, v, Flow::Loan);
    let thrift = ((1.0 - ind("priv_cons") - ind("gov_cons")).clamp(0.08, 0.5) / 0.23).powf(0.7);
    let nest = ((2.5 + 0.12 * kusd) * thrift).clamp(3.0, 12.0);
    let flow = gdp * ind("priv_cons").clamp(0.3, 0.95) / 12.0;
    for (ri, r) in c.regions.iter().enumerate() {
        for (k, g) in r.groups.iter().enumerate() {
            if !free[ri] { continue; }
            let rich = [0.6, 0.6, 0.45, 1.4, 2.0, 0.8, 2.8, 0.2, 1.5, 0.1][k];
            money += l.issue(g.acc, flow * nest * g.size / all_adults * rich, Flow::Loan);
        }
    }
    money += l.issue(c.econ.gov, gdp * 0.03, Flow::Loan);
    let debt = ind("debt_gdp") * gdp;
    let abroad = (0.35 - 0.12 * reg).max(crate::money::abroad(d, c.id, &c.currency.code) / 0.85).min(0.85);
    let mut b = Bonds { bank: debt * (0.85 * (1.0 - abroad)).min(0.42), central: debt * (0.12 * (1.0 - abroad)).min(0.08), foreign: debt * abroad, domestic: 0.0 };
    b.domestic = debt - b.bank - b.central - b.foreign;
    x.bonds = b;
    let reserves = ind("reserves_musd");
    let equity = def.ind.get("bank_capital").copied().unwrap_or(0.1) * (ind("credit_gdp") * gdp).max(0.1 * gdp);
    l.issue(c.econ.bank, equity, Flow::Loan);
    money += equity;
    let gap = money - b.bank - b.central - reserves;
    let loans = gap.max(0.12 * gdp);
    c.econ.loans = loans;
    c.econ.bank_equity = equity;
    x.hh_loans = match def.ind.get("hh_debt_gdp") { Some(v) => (v * gdp).min(0.7 * loans), None => loans * (0.25 + 0.35 * (kusd / 60.0).min(1.0)) };
    x.homes.over = def.ind.get("house_gap").copied().unwrap_or(0.0);
    let firm_debt = loans - x.hh_loans;
    let all_value: f64 = value.iter().sum::<f64>() + small_value.iter().sum::<f64>() + 1e-9;
    for (f, v) in firms.iter_mut().zip(&value) { f.debt = firm_debt * v / all_value; }
    for (r, v) in c.regions.iter_mut().zip(&small_value) { r.econ.small_debt = firm_debt * v / all_value; }
    let grown = 1.0 + ind("growth");
    x.gdp_months = vec![gdp / 12.0; 24];
    x.gdp_real_months = (0..24).map(|k| if k < 12 { gdp / 12.0 / grown } else { gdp / 12.0 }).collect();
    x.real_years = (0..24).map(|k| gdp * grown.powf((k as f64 - 23.0) / 12.0)).collect();
    let infl = ind("inflation");
    x.cpi_months = (0..13).map(|k| (1.0 + infl).powf((k as f64 - 12.0) / 12.0)).collect();
    x.debt_ref = ind("debt_gdp");
    x.foreign_assets = 0.0;
    c.econ.plants = plants;
    crate::own::settle_people(st, d, c, own.farm, own.trade);
    x.own = OwnTrades { unit: own.unit, loose: own.loose, feed: vec![1.0; ni], out: vec![0.0; ng], ..Default::default() };
    c.firms = firms;
    c.econ.supply = (0..ng).map(|g| (s.q[g] + s.m[g]) / WEEKS_PER_YEAR).collect();
    c.econ.demand = (0..ng).map(|g| x.dem[g] + x.dem_ex[g]).collect();
    c.econ.imports = x.import_qty.clone();
    c.econ.exports = x.dem_ex.clone();
    let m = &mut c.econ.m;
    (m.policy_rate, m.bond_yield) = calib::yields(&st.debt, def);
    let term = crate::state::term(&st.yields, x.expected, m.policy_rate);
    m.loan_rate = m.policy_rate + 0.02 + 0.6 * (m.bond_yield - m.policy_rate - term).max(1e-4);
    m.wage = x.pay.iter().zip(&x.crew).zip(&x_week).map(|((p, c), q)| p * c * q).sum::<f64>() / (jobs - own.farm - own.trade).max(1e-9) * 4000.0;
    m.stock_index = 100.0;
    m.shadow_share = shadow("share_gdp");
    m.consumer_confidence = 0.5;
    m.business_confidence = 0.5;
    m.energy_security = 0.7;
    m.exports = s.e.iter().sum();
    m.imports = s.m.iter().sum();
    m.revenue = crate::calib::budget(def)[0] * gdp;
    m.spending = crate::calib::budget(def)[1] * gdp;
    x.cheap = [calib::cheap_debt(&st.debt, def), 1.0 - c.policies[st.p.capital_controls], c.policies[st.p.cb_independence]];
    x.reach = [1.5, 1.6, 1.5, 1.3, 0.6, 1.0];
    x.avg_yield = m.bond_yield * 0.8 * x.cheap[0];
    x.neutral = (calib::usual_yields(def).0 - x.expected - 0.9 * (0.5 * (infl + x.expected) - c.policies[st.p.inflation_target].max(0.6 * infl))).clamp(-0.6, 0.02);
    let held = x.neutral + calib::lasting_rate(&st.debt, def) - calib::usual_yields(def).0;
    x.neutral = held.max(x.neutral.min(st.debt.neutral_least));
    let now = crate::state::fisher(m.loan_rate, x.expected);
    let usual = x.neutral + m.loan_rate - m.policy_rate - now;
    x.real_rate0 = now + 0.3 * usual.max(0.0) + 0.5 * (usual - 0.015).max(0.0);
    c.econ.x = x;
}

fn foreseen(infl: f64, target: f64, indep: f64) -> f64 { let k = (1.0 - 0.75 * indep + 4.0 * (infl - 0.12).max(0.0)).min(1.0); if infl > target { target + (infl - target) * k } else { infl } }

pub fn init(w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let st = &Stat::new(d);
    for (c, def) in w.countries.iter_mut().zip(&d.countries) { calib::fit_government(st, d, c.id, def, &mut c.policies); }
    let pol: Vec<Vec<f64>> = w.countries.iter().map(|c| c.policies.clone()).collect();
    let mut s = calib::solve(st, d, &pol);
    calib::illegal(st, d, &mut s);
    trade::bilateral(st, d, w, &mut s);
    calib::refine(st, d, &mut s, 40);
    let names = Names::load(d);
    let lang = w.settings.lang.clone();
    w.countries.par_iter_mut().zip(&s).for_each(|(c, s)| { let mut rng = ctx.rng("economy.genesis", c.id.0 as u64); build(st, d, c, s, &names, &lang, &mut rng); let mut rng = ctx.rng("economy.ages", c.id.0 as u64); for f in &mut c.firms { f.since = Some(begun(d, f.workers * 1000.0, &mut rng)); } });
    parents(w, ctx);
    crate::shares::seed(st, w, ctx);
    let n = w.countries.len();
    w.trade.shares = s.iter().map(|c| c.shares.clone()).collect();
    w.trade.pref = w.trade.shares.clone();
    w.trade.plan = s.iter().map(|c| (0..st.ng).map(|g| c.shares[g].iter().map(|x| (c.m[g] / WEEKS_PER_YEAR * x.1 as f64) as f32).collect()).collect()).collect();
    w.trade.flow = vec![vec![0.0; n]; n];
    w.trade.world_price = vec![1.0; st.ng];
    w.trade.world_value = vec![(0.0, 0.0); st.ng];
    w.trade.gwh_per_unit = calib::GWH_ELECTRICITY;
    let risk = crate::lanes::Risk::new(w);
    net::reroute(st, w, net::Scope::All, &risk);
    trade::reachable(st, w);
    crate::shadow::init(st, w, ctx);
    crate::money::debt_terms(&st.debt, &st.yields, d, w);
    month::tune(st, w, ctx);
    crate::money::start(st, d, w);
    crate::procedure::start(d, w);
    crate::housing::start(w, ctx.data);
}

fn parents(w: &mut World, ctx: &Ctx) {
    let pool: Vec<(FirmId, IndustryId, f64)> = w.countries.iter().flat_map(|c| { let g = c.econ.m.gdp; let k = ctx.data.countries[c.id.i()].ind("reg_quality"); c.firms.iter().filter(|f| matches!(f.ownership, Ownership::Listed | Ownership::Private)).map(move |f| (f.id, f.industry, g.sqrt() * k * f.workers.max(0.01).sqrt())) }).collect();
    let mut set = vec![];
    for c in &w.countries {
        let mut rng = ctx.rng("economy.parents", c.id.0 as u64);
        for f in c.firms.iter().filter(|f| f.ownership == Ownership::Foreign) {
            let v: Vec<f64> = pool.iter().map(|(id, i, k)| if *i == f.industry && id.country() != c.id { k * (1.0 + (w.diplomacy.score(c.id, id.country()) / 60.0)).max(0.0) } else { 0.0 }).collect();
            set.push((f.id, rng.weighted(&v).map(|i| pool[i].0), rng.range(0.51, 1.0)));
        }
    }
    for (f, p, share) in set { let f = w.firm_mut(f); match p { Some(p) => f.owners.push((EntityRef::Firm(p), share)), None => f.ownership = Ownership::Private } }
}
