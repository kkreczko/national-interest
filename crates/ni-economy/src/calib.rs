use crate::stat::*;
use ni_core::prelude::*;
use rayon::prelude::*;

fn commodities(d: &GameData) -> Vec<(String, f64)> {
    let table: std::collections::BTreeMap<String, serde_json::Value> = serde_json::from_value(d.extra("economy/commodities.json").expect("data/economy/commodities.json")).expect("data/economy/commodities.json");
    let years: Vec<(i32, std::collections::BTreeMap<String, f64>)> = table.into_iter().filter_map(|(y, v)| Some((y.parse().ok()?, serde_json::from_value(v).ok()?))).collect();
    let k = years.iter().rposition(|v| v.0 <= d.start).unwrap_or(0);
    let (from, to) = (&years[k], &years[(k + 1).min(years.len() - 1)]);
    let t = if to.0 > from.0 { (f64::from(d.start - from.0) / f64::from(to.0 - from.0)).clamp(0.0, 1.0) } else { 0.0 };
    from.1.iter().map(|(g, v)| (g.clone(), v + (to.1[g] - v) * t)).collect()
}
const WORLD: &[(&str, f64)] = &[
    ("aggregates", 0.35),
    ("nuclear_fuel", 0.03), ("steel", 1.2), ("aluminium", 0.2), ("copper", 0.24), ("other_metals", 0.15), ("battery_materials", 0.07), ("cement", 0.36), ("glass_ceramics", 0.36), ("lumber", 0.4), ("paper", 0.36), ("plastics", 0.72),
    ("basic_chemicals", 1.4), ("fertilizers", 0.18), ("textiles", 0.55), ("composites", 0.1), ("clothing", 0.95), ("cigarettes", 0.33), ("pharmaceuticals", 1.1), ("medical_equipment", 0.46), ("machinery", 2.3), ("electrical_equipment", 1.4),
    ("semiconductors", 0.43), ("advanced_chips", 0.27), ("chip_equipment", 0.12), ("computers", 0.62), ("telecom_equipment", 0.4), ("batteries", 0.2), ("instruments", 0.45), ("robots", 0.1), ("cars", 1.8), ("trucks_buses", 0.4), ("vehicle_parts", 1.25), ("trains", 0.07), ("ships", 0.16),
    ("aircraft", 0.3), ("renewables_equipment", 0.24), ("consumer_electronics", 0.75), ("appliances", 0.42), ("furniture", 0.6), ("household_chemicals", 0.6), ("software", 4.2), ("research", 2.6), ("construction", 8.7), ("hospitality", 5.0), ("telecom", 2.0), ("water_waste", 0.8),
];
pub const GWH_ELECTRICITY: f64 = 7.1;
const MWH_TONNE_CRUDE: f64 = 11.63;

fn weight(d: &GameData, good: &str, output: impl Fn(&CountryDef) -> f64) -> f64 {
    let gdp: f64 = d.countries.iter().map(|c| c.ind("gdp_musd")).sum();
    let worth = commodities(d).iter().find(|v| v.0 == good).map_or(0.0, |v| v.1 / 100.0 * gdp);
    d.countries.iter().map(output).sum::<f64>() / worth.max(1e-9)
}
pub fn gwh_gas(d: &GameData) -> f64 { *d.table(|d| weight(d, "natural_gas", |c| c.production.natural_gas_twh * 1e3)) }
pub fn tonnes_crude(d: &GameData) -> f64 { *d.table(|d| weight(d, "crude_oil", |c| c.production.crude_oil_twh * 1e6 / MWH_TONNE_CRUDE)) }
pub const GWH_CRUDE: f64 = 21.5;

pub struct Solved {
    pub gdp: f64, pub product_tax: f64,
    pub x: Vec<f64>, pub q: Vec<f64>, pub mix: Vec<Vec<f64>>, pub intensity: Vec<f64>,
    pub cons: Vec<f64>, pub gov: Vec<f64>, pub inv_pub: Vec<f64>, pub inv: Vec<f64>, pub demand: Vec<f64>, pub m: Vec<f64>, pub e: Vec<f64>,
    pub cap_scale: f64, pub growth: f64,
    pub shares: Vec<Vec<(CountryId, f32)>>,
    k_m: f64, k_x: f64, k_ms: f64, k_xs: f64, k_man: f64, k_agr: f64, k_srv: f64, tilt_man: f64, tilt_agr: f64, k_mine: f64, coal: f64,
    pub gwh: f64, pub extra: Vec<f64>, pub mu: Vec<f64>, pub gasless: f64,
}

pub const SITES: f64 = 0.05;
pub fn gov_demand(st: &Stat, d: &GameData, pol: &[f64], army: &crate::army::Basket, mut cons: impl FnMut(usize, f64, &'static str), mut inv: impl FnMut(usize, f64, &'static str)) {
    let p = |k: &str| pol[d.policy(k).i()];
    let g = |k: &str| d.good(k).i();
    cons(st.id.education, p("spend_education") * (1.0 - SITES), "education");
    inv(st.id.construction, p("spend_education") * SITES, "education");
    cons(st.id.healthcare, p("spend_health") * (1.0 - SITES), "health");
    inv(st.id.construction, p("spend_health") * SITES, "health");
    for (k, key) in [("spend_administration", "administration"), ("spend_police", "police"), ("spend_intelligence", "intelligence")] {
        cons(st.id.public, p(k) * 0.92, key);
        cons(g("software"), p(k) * 0.05, key);
        cons(g("cars"), p(k) * 0.03, key);
    }
    cons(g("media"), p("spend_culture") * 0.6, "culture");
    cons(st.id.public, p("spend_culture") * 0.4, "culture");
    cons(st.id.research, p("spend_research"), "research");
    for (x, v) in &army.keep { cons(*x, *v, "military"); }
    for (x, v) in &army.build { inv(*x, *v, "military"); }
    inv(st.id.construction, p("spend_infrastructure") * 0.93, "infrastructure");
    inv(st.id.machinery, p("spend_infrastructure") * 0.07, "infrastructure");
    inv(st.id.construction, p("spend_housing"), "housing");
}

pub fn yields(b: &Debt, def: &CountryDef) -> (f64, f64) {
    let (rate, long) = usual_yields(def);
    match def.ind.get("policy_rate") { Some(v) => (*v, (lasting_rate(b, def) + long - rate).max(v + 0.002)), None => (rate, long) }
}

pub fn lasting_rate(b: &Debt, def: &CountryDef) -> f64 {
    let rate = usual_yields(def).0;
    def.ind.get("policy_rate").map_or(rate, |v| b.held_rate * v + (1.0 - b.held_rate) * rate)
}

pub fn usual_yields(def: &CountryDef) -> (f64, f64) {
    let infl = def.ind("inflation").clamp(0.0, 0.6);
    let risk = ((0.6 - def.ind("reg_quality")).max(0.0) * 0.08 + (def.ind("debt_gdp") - 0.6).max(0.0) * 0.01).min(0.09);
    let rate = (0.01 + infl.min(0.4) * 0.9).clamp(0.005, 0.45);
    (rate, (rate + 0.008 + risk).max(0.01))
}

pub fn budget(def: &CountryDef) -> [f64; 2] {
    let (rev, exp) = (def.ind("gov_rev_gdp"), def.ind("gov_exp_gdp"));
    let pass = 0.8 * (rev.min(exp) - 0.55).max(0.0);
    [rev - pass, exp - pass]
}
pub fn cheap_debt(b: &Debt, def: &CountryDef) -> f64 { (b.interest_cap * budget(def)[1] / (def.ind("debt_gdp") * b.seasoned * yields(b, def).1).max(1e-6)).min(1.0) }
pub fn debt_cost(b: &Debt, def: &CountryDef) -> f64 { def.ind("debt_gdp") * def.ind.get("debt_rate").copied().unwrap_or_else(|| b.seasoned * yields(b, def).1 * cheap_debt(b, def)) }

const LOOSE: [&str; 8] = ["spend_infrastructure", "spend_housing", "spend_foreign_aid", "subsidy_farming", "subsidy_energy", "subsidy_industry", "subsidy_hightech", "subsidy_renewables"];

#[derive(serde::Deserialize)]
struct Start { consumption_floor: f64, planned: f64, squeeze_floor: f64, order_floor: f64, order_least: f64, services_least: f64, police_least: f64, administration_least: f64, police_part: f64, police_most: f64, overflow: f64, overflow_health: f64, overflow_education: f64 }

#[derive(serde::Deserialize)]
pub struct Pump { pub home: f64, pub cost: f64 }

#[derive(serde::Deserialize)]
struct Pumps { thrift: f64, #[serde(flatten)] rest: std::collections::BTreeMap<String, serde_json::Value> }

fn pumps(d: &GameData) -> &'static (f64, std::collections::BTreeMap<String, Pump>) {
    d.table(|d| { let all: Pumps = crate::tables::read(d, "fuel_prices"); (all.thrift, all.rest.get(&d.start.to_string()).map(|v| serde_json::from_value(v.clone()).expect("data/economy/fuel_prices.json")).unwrap_or_default()) })
}
pub fn gas_margin(d: &GameData) -> f64 { *d.table(|d| crate::tables::read::<Opening>(d, "opening").gas_margin) }
pub fn pump(d: &GameData, def: &CountryDef) -> Option<&'static Pump> { pumps(d).1.get(&def.iso3) }

pub fn fit_government(st: &Stat, d: &GameData, id: CountryId, def: &CountryDef, pol: &mut [f64]) {
    if let Some(p) = pump(d, def) {
        let (price, help) = (d.policy("fuel_price"), d.policy("subsidy_energy").i());
        pol[price.i()] = p.home.max(d.policies[price.i()].min);
        pol[help] = (pol[help] - p.cost).max(0.0);
    }
    let army = d.policy("spend_military").i();
    let fitted = |share: f64| { let mut p = pol.to_vec(); p[army] *= share; let kept = squeeze(st, d, id, def, &mut p); (p, kept) };
    let (mut best, kept) = fitted(1.0);
    if kept < 1.0 && def.guessed.iter().any(|k| k == "mil_gdp") {
        let (mut low, mut high) = (kept, 1.0);
        for _ in 0..HALVES {
            let share = (low + high) / 2.0;
            let (p, kept) = fitted(share);
            if kept > share { low = share; } else { high = share; }
            best = p;
        }
    }
    pol.copy_from_slice(&best);
}

const HALVES: usize = 16;

fn squeeze(st: &Stat, d: &GameData, id: CountryId, def: &CountryDef, pol: &mut [f64]) -> f64 {
    let n = d.table(|d| crate::tables::read::<Start>(d, "start"));
    let set = |pol: &mut [f64], k: &str, x: f64| { let p = d.policy(k); let q = &d.policies[p.i()]; pol[p.i()] = x.clamp(q.min, q.max); };
    let asked = def.ind("gov_cons").max(n.consumption_floor);
    let left = budget(def)[1] - debt_cost(&st.debt, def);
    let loose: f64 = LOOSE.iter().map(|k| pol[d.policy(k).i()]).sum();
    let army = crate::army::initial(st, d, id, pol);
    let whole: f64 = army.all().map(|v| v.1).sum();
    let forces: f64 = army.keep.iter().map(|v| v.1).sum();
    let civil = (asked - forces).max(n.consumption_floor);
    let fit = ((n.planned * left - whole) / (civil + loose).max(1e-6)).clamp(n.squeeze_floor, 1.0);
    if fit < 1.0 { for k in LOOSE { let v = pol[d.policy(k).i()]; set(pol, k, v * fit); } }
    let target = civil * fit + forces;
    let mut kept = 1.0;
    for _ in 0..4 {
        let mut sum = 0.0;
        gov_demand(st, d, pol, &army, |_, x, _| sum += x, |_, _, _| {});
        let flexible = pol[d.policy("spend_administration").i()] + pol[d.policy("spend_police").i()];
        let want = target - (sum - flexible);
        if want < n.order_floor * fit {
            let k = ((target - n.order_least * fit - forces).max(n.services_least * fit) / (sum - flexible - forces).max(1e-6)).min(1.0);
            kept *= k;
            for s in ["spend_education", "spend_health", "spend_culture", "spend_research"] { let v = pol[d.policy(s).i()]; set(pol, s, v * k); }
            set(pol, "spend_police", n.police_least * fit);
            set(pol, "spend_administration", n.administration_least * fit);
        } else {
            let police = (want * n.police_part).min(n.police_most);
            set(pol, "spend_police", police);
            set(pol, "spend_administration", want - police);
            let over = want - police - pol[d.policy("spend_administration").i()];
            if over > n.overflow { for (s, w) in [("spend_health", n.overflow_health), ("spend_education", n.overflow_education)] { let v = pol[d.policy(s).i()]; set(pol, s, v + over * w); } }
        }
    }
    kept
}

fn wired(d: &GameData) -> Vec<bool> {
    let mut v = vec![false; d.countries.len()];
    for e in d.network.edges.iter().filter(|e| e.mode == "power") { for n in [&e.a, &e.b] { if let Some(c) = d.find_region(n).and_then(|r| d.find_country(&d.regions[r.i()].iso3)) { v[c.i()] = true; } } }
    v
}

#[derive(serde::Deserialize)]
struct Opening { slack: f64, free: f64, felt: f64, bought: f64, steps: Steps, bounds: Bounds, mine_back: [f64; 2], tilt_back: f64, gas_margin: f64 }

#[derive(serde::Deserialize)]
struct Turn { power: f64, low: f64, high: f64 }
impl Turn { fn by(&self, k: f64, ratio: f64) -> f64 { (k * ratio.powf(self.power)).clamp(self.low, self.high) } }

#[derive(serde::Deserialize)]
struct Steps {
    rounds: usize, early: usize, first: f64, later: f64, ratio: [f64; 2],
    exports: Turn, imports: Turn, manufacturing: Turn, manufacturing_taste: Turn, farming: Turn, farming_taste: Turn, services: Turn, mining: Turn,
    world_fuel: Turn, world_gas: Turn, world_manufacturing: Turn, world_farming: Turn, world_goods: Turn, world_goods_early: usize, world_goods_first: f64, electricity: Turn, gas: Turn, coal: Turn,
}

#[derive(serde::Deserialize)]
struct Bounds { investment_least: f64, consumption_least: f64, capital: [f64; 2], exports_least: f64, unanchored_least: f64, sold_most: f64, mining_least: f64, exports_met: f64, imports_met: f64, import_part: [f64; 3], services_least: f64 }

const OIL_FOR_GAS: f64 = 1.25;

fn served(field: f64, used: f64, now: f64) -> f64 { if used > 0.0 { (now * (field / used).powf(0.4)).min(1.0) } else { now } }

struct Glob { theta: Vec<f64>, fuel: f64, gas: f64, man: f64, agr: f64, pool: Vec<f64>, wx: Vec<f64>, world: Vec<f64>, anchor_sum: Vec<f64>, dug_gas: f64 }

pub fn recorded(st: &Stat, d: &GameData) -> (Vec<Vec<f64>>, Vec<bool>) {
    let prod = |c: &CountryDef, g: usize| -> f64 {
        if g == st.id.crude { return c.production.crude_oil_twh; }
        if g == st.id.gas { return c.production.natural_gas_twh; }
        if g == st.id.coal { return c.production.coal_twh; }
        let k = d.goods[g].id.as_str();
        if g == d.good("aggregates").i() { return 0.0; }
        if k == "timber" { return c.ind("forest") * c.ind("gdp_musd").powf(0.5) * (c.ind("population") / 1e6).powf(0.3) * c.specialties.get("forestry").copied().unwrap_or(1.0); }
        c.minerals.get(k).or_else(|| c.crops.get(k)).copied().unwrap_or(0.0)
    };
    let mut anchor = vec![vec![0.0; st.ng]; d.countries.len()];
    let makers = d.extra("economy/makers.json").unwrap_or_default();
    let mut anchored = vec![false; st.ng];
    for g in 0..st.ng {
        let table = makers[d.start.to_string()][&d.goods[g].id].as_object();
        let prod = |c: &CountryDef, g: usize| match table { Some(t) => t.get(&c.iso3).and_then(|v| v.as_f64()).unwrap_or(0.0), None => prod(c, g) };
        let s: f64 = d.countries.iter().map(|c| prod(c, g)).sum();
        if s > 0.0 { anchored[g] = true; for (ci, c) in d.countries.iter().enumerate() { anchor[ci][g] = prod(c, g) / s; } }
    }
    (anchor, anchored)
}

pub fn solve(st: &Stat, d: &GameData, policies: &[Vec<f64>]) -> Vec<Solved> {
    let world_gdp: f64 = d.countries.iter().map(|c| c.ind("gdp_musd")).sum();
    let (anchor, anchored) = recorded(st, d);
    let agr_good: Vec<bool> = (0..st.ng).map(|g| st.makers[g].iter().any(|m| st.sec[m.0] == Sec::Agr)).collect();
    let mine_good: Vec<bool> = (0..st.ng).map(|g| st.makers[g].iter().any(|m| st.sec[m.0] == Sec::Mining)).collect();
    let man_good: Vec<bool> = (0..st.ng).map(|g| st.makers[g].iter().any(|m| st.sec[m.0] == Sec::Manuf)).collect();
    let refining = d.industry("oil_refining").i();
    let petro = d.industry("petrochemicals").i();
    let chem = d.good("basic_chemicals").i();
    let places = d.extra("economy/makers.json").unwrap_or_default();
    let plants: Vec<Option<Vec<String>>> = (0..st.ni).map(|i| d.industries[i].outputs.iter().find_map(|(g, _)| serde_json::from_value(places["plants"][&d.goods[g.i()].id][d.start.to_string()].clone()).ok())).collect();
    let spec = |c: &CountryDef, i: usize| if plants[i].as_ref().is_some_and(|v| !v.contains(&c.iso3)) { 0.0 } else { c.specialties.get(&d.industries[i].id).copied().unwrap_or(1.0) };

    let mut s: Vec<Solved> = d.countries.iter().map(|c| {
        let gdp = c.ind("gdp_musd");
        let growth = c.ind("growth").clamp(-0.02, 0.06);
        Solved {
            gdp, product_tax: (0.32 * budget(c)[0]).min(0.14) * gdp, x: vec![0.0; st.ni], q: vec![0.0; st.ng], mix: d.industries.iter().map(|i| i.outputs.iter().map(|o| o.1).collect()).collect(),
            intensity: vec![1.0; st.ng], cons: vec![0.0; st.ng], gov: vec![0.0; st.ng], inv_pub: vec![0.0; st.ng], inv: vec![0.0; st.ng], demand: vec![0.0; st.ng], m: vec![0.0; st.ng], e: vec![0.0; st.ng],
            cap_scale: 1.0, growth, shares: vec![vec![]; st.ng], k_m: 1.0, k_x: 1.0, k_ms: 1.0, k_xs: 1.0, k_man: 1.0, k_agr: 1.0, k_srv: 1.0, tilt_man: 1.0, tilt_agr: 1.0, k_mine: 1.0, coal: 1.0, gwh: GWH_ELECTRICITY, extra: vec![0.0; st.ng], mu: vec![0.0; st.ng], gasless: 0.0,
        }
    }).collect();
    let mut gl = Glob { theta: vec![1.0; st.ng], fuel: 1.0, gas: 1.0, man: 1.0, agr: 1.0, pool: vec![0.0; st.ng], wx: vec![1.0; st.ng], world: vec![world_gdp * 0.01; st.ng], anchor_sum: vec![1.0; st.ng], dug_gas: 1.0 };
    for (ci, c) in s.iter_mut().enumerate() {
        let gdp = c.gdp;
        let (gov, inv) = (&mut c.gov, &mut c.inv_pub);
        gov_demand(st, d, &policies[ci], &crate::army::initial(st, d, CountryId(ci as u16), &policies[ci]), |g, x, _| gov[g] += x * gdp, |g, x, _| inv[g] += x * gdp);
    }
    let (links, ways) = (wired(d), crate::gas::ways(d));
    let book = crate::customs::customs(d);
    let goods: Vec<bool> = (0..st.ng).map(|g| st.storable[g] && !st.illegal[g]).collect();
    let among = |c: &Solved, g: usize, group: usize| { let all: f64 = (0..st.ng).filter(|o| book.goods[*o].as_ref().is_some_and(|f| f.group == group)).map(|o| c.demand[o]).sum(); if all > 0.0 { c.demand[g] / all } else { 0.0 } };
    let held = |ci: usize, g: usize| book.whole[ci].and(book.goods[g].as_ref()).filter(|_| goods[g] && !anchored[g]);
    let scale: Vec<f64> = book.whole.iter().zip(&s).enumerate().map(|(ci, (w, c))| w.map_or(0.0, |w| {
        let whole: f64 = book.goods.iter().enumerate().filter_map(|(g, f)| f.as_ref().filter(|f| f.group == g)).map(|f| f.bought[ci]).sum();
        w[0] * c.gdp / whole.max(1e-9)
    })).collect();
    let asked: Vec<f64> = policies.iter().map(|p| p[st.p.fuel_price]).collect();
    let burn: Vec<f64> = asked.iter().map(|h| h.powf(-pumps(d).0)).collect();
    let rule: Opening = serde_json::from_value(d.extra("economy/opening.json").expect("data/economy/opening.json")).expect("data/economy/opening.json");
    let fits: Vec<f64> = book.whole.iter().zip(&d.countries).map(|(w, c)| w.map_or(1.0, |w| ((1.0 - rule.bounds.services_least) * c.ind("exports_gdp") * rule.bounds.exports_met / w[1].max(1e-9)).min(1.0))).collect();
    let world: Vec<(usize, f64)> = WORLD.iter().map(|(k, v)| (d.good(k).i(), *v)).chain(commodities(d).into_iter().map(|(k, v)| (d.good(&k).i(), v))).collect();
    let worth = |g: usize| world.iter().find(|v| v.0 == g).map_or(0.0, |v| v.1 / 100.0 * world_gdp);
    let (crude_worth, gas_worth) = (worth(st.id.crude), worth(st.id.gas));
    let world: Vec<(usize, f64)> = world.into_iter().filter(|v| v.0 != st.id.crude && v.0 != st.id.gas).collect();
    let fuel = [st.id.crude, st.id.gas, st.id.coal];
    let outlet = |c: &Solved, ci: usize| if ways.pipe[ci].is_some() { f64::INFINITY } else { c.demand[st.id.gas] + ways.sells[ci] };
    let burnt = |c: &Solved, gl: &Glob, ci: usize, g: usize| { let whole = anchor[ci][g]; let v = (whole * c.k_mine).max(whole.min(c.demand[g] / gl.world[g].max(1e-9))); if g == st.id.gas { v.min(outlet(c, ci) / gl.world[g].max(1e-9) * gl.dug_gas) } else { v } };
    let dug = |c: &Solved, gl: &Glob, ci: usize, g: usize| {
        let whole = anchor[ci][g];
        if agr_good[g] { return whole * c.k_agr; }
        if !mine_good[g] { return whole; }
        if fuel.contains(&g) { return burnt(c, gl, ci, g); }
        let (kept, all) = (0..st.ng).filter(|o| mine_good[*o] && anchored[*o]).fold((0.0, 0.0), |a, o| (a.0 + gl.world[o] * if fuel.contains(&o) { burnt(c, gl, ci, o) } else { anchor[ci][o] * c.k_mine }, a.1 + gl.world[o] * anchor[ci][o]));
        whole * if all > 0.0 { c.k_mine.max(kept / all) } else { c.k_mine }
    };
    let (turns, bounds) = (&rule.steps, &rule.bounds);
    for round in 0..turns.rounds {
        let step = if round < turns.early { turns.first } else { turns.later };
        s.par_iter_mut().enumerate().for_each(|(ci, c)| {
            let def = &d.countries[ci];
            let kusd = c.gdp / def.ind("population") * 1e3;
            let mixp = |k: &str| def.production.mix.get(k).copied().unwrap_or(0.0);
            for g in 0..st.ng { if !st.energy[g] || g == st.id.coal { c.intensity[g] = gl.theta[g] * if g == st.id.coal { c.coal } else { 1.0 } * if man_good[g] { c.tilt_man.powf(0.5) } else { 1.0 }; } }
            c.intensity[st.id.motor] = gl.fuel * burn[ci];
            c.intensity[st.id.aviation] = gl.fuel;
            let field = def.production.natural_gas_twh / gwh_gas(d) * 1e3;
            let burns = ways.record[ci].map(|v| v.r#use / gwh_gas(d) * 1e3);
            if burns == Some(0.0) { (c.gasless, c.intensity[st.id.gas]) = (1.0, 0.0); }
            else if burns.is_none() { c.intensity[st.id.gas] = gl.gas; }
            if !ways.landed(ci) {
                if field > 0.0 { c.gasless = 1.0 - served(field, c.demand[st.id.gas], 1.0 - c.gasless); } else { (c.gasless, c.intensity[st.id.gas]) = (1.0, 0.0); }
                c.intensity[st.id.motor] *= 1.0 + (OIL_FOR_GAS - 1.0) * c.gasless;
            }
            let aim = (def.ind("exports_gdp") - def.ind("imports_gdp")) * c.gdp;
            let nx = aim + (c.e.iter().sum::<f64>() - c.m.iter().sum::<f64>() - aim).clamp(-rule.slack * c.gdp, rule.slack * c.gdp);
            let (g_sum, ip): (f64, f64) = (c.gov.iter().sum(), c.inv_pub.iter().sum());
            let i_priv = (def.ind("invest") * c.gdp - ip).max(bounds.investment_least * c.gdp);
            let c_basic = (c.gdp - c.product_tax - g_sum - ip - i_priv - nx + (1.0 - asked[ci]) * c.cons[st.id.motor]).max(bounds.consumption_least * c.gdp);
            let mut w = vec![0.0; st.ng];
            let mut sum = 0.0;
            for g in 0..st.ng {
                let mut b = by_income(&st.basket[g], kusd);
                if b <= 0.0 { continue; }
                if g == st.id.electricity { b *= c.intensity[g].powf(0.7); }
                else if g == st.id.gas { b *= c.intensity[g] * (1.0 - c.gasless); }
                else if g == st.id.motor { b *= gl.fuel * burn[ci]; }
                else if g == st.id.coal { b *= 3.0 * mixp("coal"); }
                else if g == st.id.healthcare { b *= 0.35 + 2.2 * policies[ci][d.policy("private_healthcare").i()]; }
                else {
                    if gl.theta[g] != 1.0 { b *= gl.theta[g]; }
                    if agr_good[g] { b *= gl.agr * if st.kcal[g] > 0.0 && c.tilt_agr > 1.0 { 1.0 + (c.tilt_agr - 1.0) * (c.q[g] / c.demand[g].max(1e-9)).min(1.0) } else { c.tilt_agr.min(1.0) }; }
                    if man_good[g] { b *= gl.man * c.tilt_man; }
                }
                w[g] = b;
                sum += b * (1.0 + st.margin[g]);
            }
            let k = c_basic / sum;
            let mut retail = 0.0;
            for g in 0..st.ng { c.cons[g] = w[g] * k; retail += c.cons[g] * st.margin[g]; }
            c.cons[st.id.retail] += retail;
            let need: f64 = (0..st.ni).filter(|i| st.sec[*i] != Sec::Illegal).map(|i| d.industries[i].capital * c.x[i] * (st.dep[i] + c.growth.max(0.0))).sum();
            c.cap_scale = if need > 0.0 { (i_priv / need).clamp(bounds.capital[0], bounds.capital[1]) } else { 1.0 };
            let norm = if need > 0.0 { i_priv / need } else { 0.0 };
            c.inv.fill(0.0);
            if need > 0.0 { for i in 0..st.ni { if st.sec[i] != Sec::Illegal { let v = norm * d.industries[i].capital * c.x[i] * (st.dep[i] + c.growth.max(0.0)); st.invest(i, |g, a| c.inv[g] += v * a); } } }
            else { st.invest(st.id.i_construction, |g, a| c.inv[g] += i_priv * a); }
            let total: f64 = c.inv.iter().sum();
            for g in 0..st.ng { if man_good[g] { c.inv[g] *= gl.theta[g] * c.tilt_man; } else { c.inv[g] *= gl.theta[g]; } }
            let k = total / c.inv.iter().sum::<f64>().max(1e-9);
            c.inv.iter_mut().for_each(|x| *x *= k);
            for g in 0..st.ng { c.demand[g] = c.cons[g] + c.gov[g] + c.inv_pub[g] + c.inv[g]; }
            for i in 0..st.ni { if st.sec[i] != Sec::Illegal && c.x[i] > 0.0 { for (g, a) in st.recipe(d, i, &c.intensity, c.gasless) { c.demand[g] += a * c.x[i]; } } }
            for g in 0..st.ng { if st.storable[g] { c.demand[g] *= 1.0 + st.cover[g] * (1.0 - st.keep[g]); } }
            let phys = def.production.electricity_twh * 1e3 / GWH_ELECTRICITY;
            let el = if phys > 0.05 * c.gdp { 0.05 * c.gdp * (phys / (0.05 * c.gdp)).powf(0.4) } else { phys };
            c.gwh = GWH_ELECTRICITY * if el > 0.0 { phys / el } else { 1.0 };
            if let Some(v) = burns && v > 0.0 { let i = &mut c.intensity[st.id.gas]; *i = turns.gas.by(*i, v / c.demand[st.id.gas].max(1e-9)); }
            if el > 0.0 { let i = &mut c.intensity[st.id.electricity]; *i = turns.electricity.by(*i, el / c.demand[st.id.electricity].max(1e-9)); }
        });
        gl.world.fill(0.0);
        gl.dug_gas = gl.anchor_sum[st.id.gas];
        gl.anchor_sum.fill(0.0);
        for c in &s { for g in 0..st.ng { gl.world[g] += c.demand[g]; } }
        for (ci, c) in s.iter().enumerate() { for g in 0..st.ng { gl.anchor_sum[g] += dug(c, &gl, ci, g); } }
        s.par_iter_mut().enumerate().for_each(|(ci, c)| {
            let def = &d.countries[ci];
            for g in 0..st.ng {
                let t = st.trad[g];
                if st.illegal[g] || t <= 0.0 { c.m[g] = 0.0; continue; }
                let dem = c.demand[g];
                if g == st.id.gas {
                    let y = (gl.world[g] * dug(c, &gl, ci, g) / gl.anchor_sum[g].max(1e-12)).min(outlet(c, ci));
                    let both = if ways.sold(ci) && ways.landed(ci) { ways.both(ci) * dem } else { 0.0 };
                    c.e[g] = if ways.sold(ci) { (y - dem).max(0.0) + both } else { 0.0 };
                    c.m[g] = if ways.landed(ci) { (dem - y).max(0.0) + both } else { 0.0 };
                } else if anchored[g] {
                    let raw = gl.world[g] * dug(c, &gl, ci, g) / gl.anchor_sum[g].max(1e-12);
                    let y = raw * t + dem * (1.0 - t);
                    if g == st.id.coal && dem > 0.0 && let Some(f) = book.whole[ci].and(book.goods[g].as_ref()) {
                        let sold = (f.sold[ci] - f.bought[ci]) * scale[ci] * among(c, g, f.group);
                        c.coal = turns.coal.by(c.coal, ((raw - sold / t) / dem).max(0.0));
                    }
                    let two_way = match book.whole[ci].and(book.goods[g].as_ref()) { Some(f) => f.bought[ci].min(f.sold[ci]) * scale[ci] * among(c, g, f.group), None => 0.12 * t * y.min(dem) };
                    c.m[g] = (dem - y).max(0.0) + two_way;
                    c.e[g] = c.m[g] + y - dem;
                } else {
                    let i = st.makers[g][0].0;
                    let sp = spec(def, i);
                    let mult = match st.sec[i] { Sec::Manuf => c.k_man, Sec::Service => c.k_srv, _ => 1.0 };
                    let odds = c.k_m * 0.6 * t.powf(1.5) / (sp.powf(0.7) * mult.powf(0.8));
                    let most = (bounds.import_part[0] * t + bounds.import_part[1]).min(bounds.import_part[2]);
                    if let Some(f) = held(ci, g) { c.m[g] = if sp <= 0.0 { dem } else { { let part = scale[ci] * among(c, g, f.group); (f.bought[ci] * part * c.k_m).min(dem * most + (f.bought[ci].min(f.sold[ci]) * part).min(c.e[g] * most)) } }; continue; }
                    let odds = if book.whole[ci].is_some() && !goods[g] { odds / c.k_m * c.k_ms } else { odds };
                    c.m[g] = if g == st.id.electricity { if links[ci] { 0.04 * dem } else { 0.0 } } else if sp <= 0.0 { dem } else { dem * (odds / (1.0 + odds)).min(most) };
                }
            }
        });
        gl.pool.fill(0.0);
        gl.wx.fill(0.0);
        let weight = |ci: usize, c: &Solved, g: usize| { if let Some(f) = held(ci, g) { return if spec(&d.countries[ci], st.makers[g][0].0) > 0.0 { f.sold[ci] * scale[ci] * if st.energy[g] { fits[ci] } else { c.k_x } } else { 0.0 }; } let i = st.makers[g][0].0; let mult = match st.sec[i] { Sec::Manuf => c.k_man, Sec::Service => c.k_srv, _ => 1.0 }; c.gdp * spec(&d.countries[ci], i) * mult * if book.whole[ci].is_some() && !goods[g] { c.k_xs } else { c.k_x } };
        for (ci, c) in s.iter().enumerate() { for g in 0..st.ng { if !anchored[g] && st.trad[g] > 0.0 && !st.illegal[g] { gl.pool[g] += c.m[g]; gl.wx[g] += if g == st.id.electricity { if links[ci] { c.demand[g] } else { 0.0 } } else { weight(ci, c, g) }; } } }
        let va_world = |sec: Sec, s: &[Solved]| -> f64 { s.iter().map(|c| va(st, d, c, sec)).sum() };
        s.par_iter_mut().enumerate().for_each(|(ci, c)| {
            let def = &d.countries[ci];
            for g in 0..st.ng { if !anchored[g] && st.trad[g] > 0.0 && !st.illegal[g] { let w = if g == st.id.electricity { if links[ci] { c.demand[g] } else { 0.0 } } else { weight(ci, c, g) }; c.e[g] = gl.pool[g] * w / gl.wx[g].max(1e-9); } }
            for g in 0..st.ng { c.q[g] = (c.demand[g] - c.m[g] + c.e[g]).max(0.0); }
            outputs(st, d, c, def, refining, petro, chem);
            let basic = c.gdp - c.product_tax;
            let fix = |k: &mut f64, target: f64, now: f64, t: &Turn| if now > 0.0 && target > 0.0 { *k = (*k * (target / now).clamp(turns.ratio[0], turns.ratio[1]).powf(t.power * step * 2.0)).clamp(t.low, t.high) };
            let (x_sum, m_sum): (f64, f64) = (c.e.iter().sum(), c.m.iter().sum());
            let fixed_x: f64 = (0..st.ng).filter(|g| anchored[*g]).map(|g| c.e[g]).sum();
            let fixed_m: f64 = (0..st.ng).filter(|g| anchored[*g]).map(|g| c.m[g]).sum();
            let xt = def.ind("exports_gdp") * c.gdp * bounds.exports_met;
            let mt = def.ind("imports_gdp") * c.gdp * bounds.imports_met;
            let xt = if m_sum < mt { xt.min((m_sum + xt - mt).max(bounds.exports_least * c.gdp)) } else { xt };
            if let Some([bought, sold]) = book.whole[ci] {
                let part = |v: &[f64]| (0..st.ng).filter(|g| !goods[*g] && !st.illegal[*g]).map(|g| v[g]).sum::<f64>();
                let (served_x, served_m) = (part(&c.e), part(&c.m));
                let fuel: f64 = (0..st.ng).filter(|g| st.energy[*g] && held(ci, *g).is_some()).map(|g| c.e[g]).sum();
                let crossing = |share: f64, whole: f64| (share * c.gdp).min((1.0 - bounds.services_least) * whole);
                let (gx, gm) = (crossing(sold, xt), crossing(bought, mt));
                fix(&mut c.k_x, (gx - fixed_x - fuel).max(bounds.unanchored_least * gx), x_sum - fixed_x - served_x - fuel, &turns.exports);
                fix(&mut c.k_m, (gm - fixed_m).max(bounds.unanchored_least * gm), m_sum - fixed_m - served_m, &turns.imports);
                fix(&mut c.k_xs, (xt - gx.max(x_sum - served_x)).max(bounds.services_least * xt), served_x, &turns.exports);
                fix(&mut c.k_ms, (mt - gm.max(m_sum - served_m)).max(bounds.services_least * mt), served_m, &turns.imports);
            } else {
                fix(&mut c.k_x, (xt - fixed_x).max(bounds.unanchored_least * xt), x_sum - fixed_x, &turns.exports);
                fix(&mut c.k_m, (mt - fixed_m).max(bounds.unanchored_least * mt), m_sum - fixed_m, &turns.imports);
            }
            let man = va(st, d, c, Sec::Manuf);
            fix(&mut c.k_man, def.ind("va_manuf") * basic, man, &turns.manufacturing);
            fix(&mut c.tilt_man, def.ind("va_manuf") * basic, man, &turns.manufacturing_taste);
            let (agr, srv) = (va(st, d, c, Sec::Agr), va(st, d, c, Sec::Service));
            let both: f64 = (0..st.ng).filter(|g| anchored[*g]).map(|g| c.e[g].min(c.m[g])).sum();
            let sold = (((1.0 - rule.free) * xt - both).max(0.0) / (fixed_x - both).max(1e-9)).min(bounds.sold_most);
            let part = |of: &[bool], v: &[f64]| (0..st.ng).filter(|g| anchored[*g] && of[*g]).map(|g| v[g]).sum::<f64>();
            let surplus: Vec<f64> = c.e.iter().zip(&c.m).map(|(e, m)| (e - m).max(0.0)).collect();
            let (agr_x, agr_m, wanted) = (part(&agr_good, &surplus), part(&agr_good, &c.m), def.ind("va_agr") * basic / agr.max(1e-9));
            let bound = agr_x > rule.felt * c.gdp && sold < wanted;
            let kept = 1.0 - (1.0 - sold) * (agr_x / part(&agr_good, &c.q).max(1e-9)).min(1.0);
            fix(&mut c.k_agr, if bound { kept.min(wanted) } else { wanted }, 1.0, &turns.farming);
            fix(&mut c.k_srv, def.ind("va_srv") * basic, srv, &turns.services);
            let bought = ((1.0 - rule.free) * mt - both).max(0.0) / (fixed_m - both).max(1e-9);
            if bound { fix(&mut c.tilt_agr, wanted, 1.0, &turns.farming_taste); } else if bought < 1.0 && agr_m > rule.bought * c.gdp { fix(&mut c.tilt_agr, bought, 1.0, &turns.farming_taste); } else { c.tilt_agr += (1.0 - c.tilt_agr) * rule.tilt_back; }
            let mine = va(st, d, c, Sec::Mining);
            let room = ((def.ind("va_ind") - def.ind("va_manuf")) * basic - 0.6 * va(st, d, c, Sec::Constr) - 0.6 * va(st, d, c, Sec::Utility) + (1.0 - asked[ci]) * c.demand[st.id.motor]).max(bounds.mining_least * basic);
            let ratio = if part(&mine_good, &c.e) > rule.felt * c.gdp { sold } else { 1.0 }.min(room / mine.max(1e-9));
            if ratio < 1.0 { fix(&mut c.k_mine, ratio, 1.0, &turns.mining); } else { c.k_mine += (1.0 - c.k_mine) * (rule.mine_back[0] * (ratio - 1.0)).min(rule.mine_back[1]); }
        });
        let level = |sec: Sec, k: &dyn Fn(&Solved) -> f64| { let v = s.iter().map(|c| { let v = va(st, d, c, sec).max(0.0); (v, v * k(c).ln()) }).fold((1e-9, 0.0), |a, b| (a.0 + b.0, a.1 + b.1)); (v.1 / v.0).exp() };
        let avg_agr = level(Sec::Agr, &|c| c.k_agr);
        let avg_xs = (s.iter().map(|c| c.k_xs.ln() * c.gdp).sum::<f64>() / world_gdp).exp();
        let avg_x = (s.iter().map(|c| c.k_x.ln() * c.gdp).sum::<f64>() / world_gdp).exp();
        s.iter_mut().for_each(|c| { c.k_agr /= avg_agr; c.k_x /= avg_x; c.k_xs /= avg_xs; });
        gl.fuel = turns.world_fuel.by(gl.fuel, crude_worth / gl.world[st.id.crude]);
        gl.gas = turns.world_gas.by(gl.gas, gas_worth / gl.world[st.id.gas]);
        for &(g, v) in &world { gl.theta[g] = (gl.theta[g] * (v / 100.0 * world_gdp / gl.world[g].max(1e-9)).powf(if round < turns.world_goods_early { turns.world_goods_first } else { turns.world_goods.power })).clamp(turns.world_goods.low, turns.world_goods.high); }
        let target = |k: &str| -> f64 { s.iter().zip(&d.countries).map(|(c, f)| f.ind(k) * (c.gdp - c.product_tax)).sum() };
        gl.man = turns.world_manufacturing.by(gl.man, target("va_manuf") / va_world(Sec::Manuf, &s));
        gl.agr = turns.world_farming.by(gl.agr, target("va_agr") / va_world(Sec::Agr, &s));
    }
    for (ci, (c, def)) in s.iter_mut().zip(&d.countries).enumerate() {
        let (x, m): (f64, f64) = (c.e.iter().sum(), c.m.iter().sum());
        let r = (def.ind("exports_gdp") * c.gdp - x).min(def.ind("imports_gdp") * c.gdp - m);
        if r < 0.01 * c.gdp { continue; }
        let w: Vec<f64> = (0..st.ng).map(|g| if st.illegal[g] || g == st.id.electricity || g == st.id.gas || anchored[g] && book.whole[ci].is_some() { 0.0 } else { c.m[g].min(c.e[g] * 4.0) * st.trad[g] }).collect();
        let sum: f64 = w.iter().sum();
        for g in 0..st.ng { let v = r * w[g] / sum.max(1e-9); c.m[g] += v; c.e[g] += v; }
    }
    s
}

fn outputs(st: &Stat, d: &GameData, c: &mut Solved, def: &CountryDef, refining: usize, petro: usize, chem: usize) {
    c.x.fill(0.0);
    let mut per: Vec<Vec<f64>> = d.industries.iter().map(|i| vec![0.0; i.outputs.len()]).collect();
    for g in 0..st.ng {
        let q = c.q[g];
        if q <= 0.0 || st.illegal[g] { continue; }
        if g == st.id.electricity {
            let m = |k: &str| def.production.mix.get(k).copied().unwrap_or(0.0);
            let thermal = m("gas") + m("oil");
            let dry = c.gasless > 0.0;
            let rest = [m("nuclear"), m("hydro") + m("wind") + m("solar") + m("other")];
            let sum = m("coal") + thermal + rest[0] + rest[1];
            let fired = thermal * (1.0 - c.gasless);
            let w = [m("coal") + (thermal - fired), fired, rest[0], rest[1]];
            for k in 0..4 { per[st.id.power[k]][0] = if sum > 0.0 { q * w[k] / sum } else if k == usize::from(!dry) { q } else { 0.0 }; }
        } else if g != chem { let (i, o) = st.makers[g][0]; per[i][o] += q; }
    }
    let fuels: f64 = per[refining].iter().sum();
    let from_ref = (fuels * 0.14 / 0.86).min(0.75 * c.q[chem]);
    for (i, v) in [(refining, from_ref), (petro, c.q[chem] - from_ref)] { if let Some(o) = d.industries[i].outputs.iter().position(|o| o.0.i() == chem) { per[i][o] = v; } }
    for i in 0..st.ni {
        let sum: f64 = per[i].iter().sum();
        c.x[i] = sum;
        if sum > 0.0 { c.mix[i] = per[i].iter().map(|v| v / sum).collect(); }
    }
}

pub fn va(st: &Stat, d: &GameData, c: &Solved, sec: Sec) -> f64 {
    (0..st.ni).filter(|i| st.sec[*i] == sec).map(|i| c.x[i] * (1.0 - st.recipe(d, i, &c.intensity, c.gasless).iter().map(|v| v.1).sum::<f64>())).sum()
}
impl Solved { pub fn multipliers(&self) -> [f64; 7] { [self.k_m, self.k_x, self.k_man, self.k_mine, self.tilt_man, self.k_agr, self.tilt_agr] } }

const ILLEGAL: &[(&str, f64)] = &[("opiates", 0.0005), ("cocaine", 0.0008), ("cannabis", 0.0011), ("synthetic_drugs", 0.0007), ("illicit_arms", 0.0001), ("contraband", 0.0026), ("counterfeits", 0.0034)];
pub fn illegal(st: &Stat, d: &GameData, s: &mut [Solved]) {
    for (k, share) in ILLEGAL {
        let g = d.good(k).i();
        let (i, o) = st.makers[g][0];
        let need: Vec<f64> = s.iter().zip(&d.countries).map(|(c, f)| c.cons.iter().sum::<f64>() * share * (0.4 + 1.2 * f.shadow.get("organized_crime").copied().unwrap_or(0.4))).collect();
        let world: f64 = need.iter().sum();
        let make: Vec<f64> = s.iter().zip(&d.countries).map(|(c, f)| match f.shadow.get(*k) { Some(x) => *x, None => c.gdp.powf(0.85) * (0.1 + f.shadow.get("organized_crime").copied().unwrap_or(0.4)) * f.specialties.get(&d.industries[i].id).copied().unwrap_or(1.0) }).collect();
        let sum: f64 = make.iter().sum::<f64>().max(1e-12);
        for (c, (n, m)) in s.iter_mut().zip(need.iter().zip(&make)) {
            let y = world * m / sum;
            c.cons[g] = *n;
            c.demand[g] = *n;
            c.q[g] = y;
            c.m[g] = (n - y).max(0.0) + 0.05 * n.min(y);
            c.e[g] = c.m[g] + y - n;
            c.x[i] += y;
            c.mix[i][o] = y;
        }
    }
    for c in s.iter_mut() { for i in 0..st.ni { if st.sec[i] == Sec::Illegal { let t: f64 = c.mix[i].iter().sum(); if t > 0.0 { c.mix[i].iter_mut().for_each(|v| *v /= t); } else { c.mix[i] = d.industries[i].outputs.iter().map(|o| o.1).collect(); } } } }
}

pub fn refine(st: &Stat, d: &GameData, s: &mut [Solved], rounds: usize) {
    let (refining, petro, chem) = (d.industry("oil_refining").i(), d.industry("petrochemicals").i(), d.good("basic_chemicals").i());
    if s.iter().all(|c| c.mu.iter().all(|m| *m == 0.0)) { for c in s.iter_mut() { for g in 0..st.ng { let t = c.demand[g] + c.e[g]; c.mu[g] = if t > 0.0 { (c.m[g] / t).clamp(0.0, 1.0) } else { 0.0 }; } } }
    for _ in 0..rounds {
        let mut e = vec![vec![0.0; st.ng]; s.len()];
        for c in s.iter() { for g in 0..st.ng { for (k, v) in &c.shares[g] { e[k.i()][g] += c.m[g] * *v as f64; } } }
        s.par_iter_mut().zip(e).enumerate().for_each(|(ci, (c, e))| {
            c.e = e;
            for g in 0..st.ng { c.demand[g] = c.cons[g] + c.gov[g] + c.inv_pub[g] + c.inv[g] + c.extra[g]; }
            for i in 0..st.ni { if c.x[i] > 0.0 { for (g, a) in st.recipe(d, i, &c.intensity, c.gasless) { c.demand[g] += a * c.x[i]; } } }
            if c.gasless > 0.0 && c.gasless < 1.0 {
                let (gas, was) = (st.id.gas, c.gasless);
                c.gasless = 1.0 - served(d.countries[ci].production.natural_gas_twh / gwh_gas(d) * 1e3, c.demand[gas] * (1.0 + st.cover[gas] * (1.0 - st.keep[gas])), 1.0 - was);
                c.cons[gas] *= (1.0 - c.gasless) / (1.0 - was);
                c.intensity[st.id.motor] *= (1.0 + (OIL_FOR_GAS - 1.0) * c.gasless) / (1.0 + (OIL_FOR_GAS - 1.0) * was);
            }
            for g in 0..st.ng {
                if st.storable[g] { c.demand[g] *= 1.0 + st.cover[g] * (1.0 - st.keep[g]); }
                c.m[g] = if c.shares[g].is_empty() { 0.0 } else { c.mu[g] * (c.demand[g] + c.e[g]) };
                c.q[g] = (c.demand[g] + c.e[g] - c.m[g]).max(0.0);
            }
            let hidden: Vec<(usize, Vec<f64>)> = (0..st.ni).filter(|i| st.sec[*i] == Sec::Illegal).map(|i| (i, d.industries[i].outputs.iter().map(|(g, _)| c.q[g.i()]).collect())).collect();
            outputs(st, d, c, &d.countries[ci], refining, petro, chem);
            for (i, v) in hidden { let t: f64 = v.iter().sum(); c.x[i] = t; if t > 0.0 { c.mix[i] = v.iter().map(|x| x / t).collect(); } }
        });
    }
    for c in s.iter_mut() { for g in 0..st.ng { if c.shares[g].is_empty() { c.mu[g] = 0.0; } } }
}
