use ni_core::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sec { Agr = 0, Mining = 1, Manuf = 2, Utility = 3, Constr = 4, Service = 5, Illegal = 6 }

pub struct Ids {
    pub crude: usize, pub gas: usize, pub coal: usize, pub uranium: usize, pub electricity: usize, pub motor: usize, pub aviation: usize, pub nuclear: usize,
    pub retail: usize, pub hospitality: usize, pub freight: usize, pub housing: usize, pub education: usize, pub healthcare: usize, pub public: usize, pub construction: usize, pub machinery: usize,
    pub research: usize, pub alcohol: usize, pub cigarettes: usize, pub cannabis: usize, pub contraband: usize, pub counterfeits: usize, pub arms: usize, pub small_arms: usize,
    pub i_public: usize, pub i_education: usize, pub i_health: usize, pub i_real_estate: usize, pub i_construction: usize, pub i_finance: usize, pub finance: usize,
    pub power: [usize; 4], pub precious: usize,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Cash { pub lent: f64, pub door: f64, pub rebuild: f64, pub diverted: f64, pub patience: f64, pub shy: f64, pub dear: f64, pub leap: f64, pub notes: f64 }
impl Cash { pub fn load(d: &GameData) -> Self { serde_json::from_value(d.extra("economy/currency.json").expect("data/economy/currency.json")).expect("data/economy/currency.json") } }

pub struct Stat {
    pub ng: usize, pub ni: usize, pub id: Ids, pub p: Pol,
    pub storable: Vec<bool>, pub illegal: Vec<bool>, pub energy: Vec<bool>, pub food: Vec<bool>, pub staple: Vec<usize>,
    pub cover: Vec<f64>, pub keep: Vec<f64>,
    pub sigma: Vec<f64>, pub crit: Vec<f64>,
    pub fly: Vec<f64>, pub flex: Vec<f64>, pub lag: Vec<f64>, pub wells: Vec<usize>, pub feed: Vec<bool>, pub spare: Vec<f64>, pub trad: Vec<f64>, pub tonnes: Vec<f64>, pub kcal: Vec<f64>,
    pub sec: Vec<Sec>, pub contact: Vec<bool>, pub vital: Vec<bool>, pub roaming: Vec<bool>, pub sky: Vec<u8>,
    pub basket: Vec<[f64; 3]>, pub need: Vec<f64>,
    pub margin: Vec<f64>,
    pub build: Vec<(usize, f64)>, pub equip: Vec<Vec<(usize, f64)>>, pub build_share: Vec<f64>,
    pub army: Vec<(usize, f64)>, pub lasting: Vec<bool>, pub debt: Debt, pub yields: Yields, pub bank: BankRule,
    pub makers: Vec<Vec<(usize, usize)>>,
    pub pay_to: Vec<[[f64; 10]; 3]>,
    pub own_to: [[f64; 10]; 7],
    pub dep: Vec<f64>,
    pub laws: crate::laws::Table, pub rivalry: f64, pub tails: ni_core::tail::Tails, pub programmes: crate::programmes::Programmes,
    pub cash: Cash,
    pub public: Vec<usize>,
    pub inputs: Vec<Vec<(usize, f64)>>,
}

pub fn by_income(b: &[f64; 3], kusd: f64) -> f64 {
    let x = kusd.max(0.3).ln();
    let (a, m, h) = (1f64.ln(), 10f64.ln(), 60f64.ln());
    if x <= m { let t = ((x - a) / (m - a)).clamp(0.0, 1.0); b[0] + (b[1] - b[0]) * t } else { let t = ((x - m) / (h - m)).clamp(0.0, 1.0); b[1] + (b[2] - b[1]) * t }
}

const BASKET: &[(&str, f64, f64, f64, f64)] = &[
    ("cereals", 5.0, 0.9, 0.3, 0.7), ("rice", 5.0, 0.7, 0.12, 0.7), ("fruit_veg", 8.0, 3.6, 1.6, 0.5), ("fish", 2.2, 0.9, 0.5, 0.35), ("livestock", 1.6, 0.1, 0.0, 0.4),
    ("sugar_crops", 0.6, 0.2, 0.1, 0.4), ("coffee_cocoa", 0.6, 0.5, 0.35, 0.2), ("processed_food", 8.0, 6.5, 4.0, 0.55), ("meat_dairy", 6.0, 4.6, 2.5, 0.4), ("beverages", 1.4, 1.4, 0.9, 0.3),
    ("alcohol", 1.1, 1.5, 1.1, 0.35), ("cigarettes", 1.1, 1.0, 0.6, 0.6), ("clothing", 3.8, 3.2, 2.2, 0.25), ("furniture", 1.0, 1.3, 1.3, 0.05), ("appliances", 0.8, 1.0, 0.8, 0.1),
    ("consumer_electronics", 0.8, 1.4, 1.3, 0.05), ("household_chemicals", 1.7, 1.8, 1.4, 0.3), ("pharmaceuticals", 1.4, 1.6, 1.6, 0.65), ("cars", 0.9, 3.2, 3.6, 0.05), ("vehicle_parts", 0.3, 0.5, 0.5, 0.3),
    ("motor_fuels", 2.2, 3.0, 1.9, 0.5), ("electricity", 1.8, 2.4, 1.7, 0.6), ("natural_gas", 0.3, 0.8, 0.7, 0.65), ("coal", 0.5, 0.25, 0.02, 0.6), ("timber", 1.0, 0.1, 0.04, 0.5),
    ("housing", 9.0, 13.0, 17.0, 0.55), ("water_waste", 0.8, 1.4, 1.4, 0.7), ("telecom", 2.0, 2.6, 2.1, 0.4), ("media", 0.5, 1.4, 2.3, 0.05), ("hospitality", 4.0, 6.0, 8.0, 0.05),
    ("passenger_transport", 3.3, 3.0, 2.8, 0.3), ("finance", 1.4, 4.0, 5.5, 0.2), ("healthcare", 2.2, 3.0, 4.5, 0.5), ("education", 1.8, 2.0, 2.2, 0.35), ("business_services", 1.0, 1.6, 2.0, 0.1),
    ("software", 0.1, 0.5, 1.0, 0.05), ("construction", 1.0, 0.8, 0.8, 0.15), ("glass_ceramics", 0.3, 0.2, 0.2, 0.1), ("paper", 0.3, 0.3, 0.3, 0.2), ("computers", 0.1, 0.4, 0.5, 0.05), ("precious_metals", 0.4, 0.5, 0.4, 0.0),
];

macro_rules! pols { ($($n:ident),* $(,)?) => {
    pub struct Pol { $(pub $n: usize),* }
    impl Pol {
        fn new(d: &GameData) -> Self { Pol { $($n: d.policy(stringify!($n)).i()),* } }
        pub const NAMES: &'static [&'static str] = &[$(stringify!($n)),*];
    }
} }
pols!(integration_programs, income_tax_low, income_tax_mid, income_tax_high, social_contributions, corporate_tax, vat, vat_food, excise_fuel, excise_alcohol_tobacco, property_tax, wealth_tax, capital_gains_tax, bank_levy, resource_royalty, carbon_tax, windfall_tax,
    audit_large, audit_small, tariff_general, export_controls, capital_controls, foreign_ownership, pension_level, retirement_age, unemployment_benefit, child_benefit, social_assistance, minimum_wage, labor_protection, union_rights, working_week, public_wages,
    spend_education, spend_health, spend_infrastructure, spend_research, spend_military, spend_police, spend_intelligence, spend_administration, spend_culture, spend_housing, spend_foreign_aid,
    subsidy_farming, subsidy_energy, subsidy_industry, subsidy_hightech, subsidy_renewables, fuel_price, business_regulation, environment_regulation, antitrust, nuclear_power, crypto_policy, bank_capital, cb_independence, inflation_target, deposit_guarantee, fx_intervention, down_payment, debt_service_limit, down_payment_guarantee, mortgage_subsidy, vacancy_tax, reserve_requirement, export_conversion, digital_currency,
    drug_policy, cannabis_legal, organized_crime_focus, border_control, anticorruption, private_healthcare, tuition_fees, alcohol_control, engineering_focus, cyber_defense);

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct BankRule { pub prices: f64, pub work: f64, pub growth: f64, pub month: f64, pub far: f64, pub led: Led, pub usual_months: f64, pub work_seen: [f64; 2], pub growth_seen: [f64; 2], pub haste: f64, pub most: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Led { pub month: f64, pub far: f64 }
impl BankRule { pub fn pace(&self, gap: f64, led: bool) -> f64 { let (month, far) = if led { (self.led.month, self.led.far) } else { (self.month, self.far) }; (month + self.haste * (gap.abs() - far).max(0.0)).min(self.most) } }
#[derive(Clone, Copy, serde::Deserialize)]
pub struct Debt { pub interest_cap: f64, pub seasoned: f64, pub held_rate: f64, pub neutral_least: f64, pub paid_whole: f64, pub paid_beyond: f64, pub dollar_yield: f64, pub turnover: f64, pub restructured: f64, pub real_part: f64, pub cash_target: f64, pub cash_low: f64, pub fund_build: f64, pub fund_return: f64, pub fund_draw: f64, pub buyers: [f64; 3], pub savers_most: f64, pub savers_sold: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Lenders { pub abroad: f64, pub home: f64, pub deficit: f64, pub growth: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Burden { pub from: f64, pub weight: f64, pub power: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Doubt { pub below: f64, pub weight: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Memory { pub months: f64, pub weight: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Yields { pub term: f64, pub usual: f64, pub follows: f64, pub reach: [f64; 2], pub own: Lenders, pub shared: Lenders, pub burden: Burden, pub trust: Doubt, pub default: Memory, pub least: f64, pub most: f64, pub base_least: f64, pub base_months: f64, pub pace: f64 }
#[derive(serde::Deserialize)]
struct Lockdown { open_shops: Vec<String> }
#[derive(serde::Deserialize)]
struct Forces { basket: Vec<(String, f64)>, lasting: Vec<String> }

impl Stat {
    pub fn new(d: &GameData) -> Self {
        let (ng, ni) = (d.goods.len(), d.industries.len());
        let g = |k: &str| d.good(k).i();
        let i = |k: &str| d.industry(k).i();
        let id = Ids {
            crude: g("crude_oil"), gas: g("natural_gas"), coal: g("coal"), uranium: g("uranium"), electricity: g("electricity"), motor: g("motor_fuels"), aviation: g("aviation_fuel"), nuclear: g("nuclear_fuel"),
            retail: g("retail"), hospitality: g("hospitality"), freight: g("freight"), housing: g("housing"), education: g("education"), healthcare: g("healthcare"), public: g("public_admin"), construction: g("construction"), machinery: g("machinery"),
            research: g("research"), alcohol: g("alcohol"), cigarettes: g("cigarettes"), cannabis: g("cannabis"), contraband: g("contraband"), counterfeits: g("counterfeits"), arms: g("illicit_arms"), small_arms: g("small_arms"),
            i_public: i("public_ind"), i_education: i("education_ind"), i_health: i("healthcare_ind"), i_real_estate: i("real_estate"), i_construction: i("construction_ind"), i_finance: i("finance_ind"), finance: g("finance"),
            power: [i("power_coal"), i("power_gas"), i("power_nuclear"), i("power_renewable")], precious: g("precious_metals"),
        };
        let cat = |x: usize| d.goods[x].category.as_str();
        let storable: Vec<bool> = d.goods.iter().map(|x| x.tonnes > 0.0).collect();
        let illegal: Vec<bool> = (0..ng).map(|x| cat(x) == "illegal").collect();
        let energy: Vec<bool> = (0..ng).map(|x| matches!(cat(x), "energy" | "energy_raw")).collect();
        let food: Vec<bool> = d.goods.iter().map(|x| matches!(x.id.as_str(), "cereals" | "rice" | "fruit_veg" | "fish" | "livestock" | "processed_food" | "meat_dairy" | "sugar_crops")).collect();
        let cover = (0..ng).map(|x| if !storable[x] { 0.0 } else if d.goods[x].durability < 0.8 { 0.35 } else if d.goods[x].durability < 0.95 { 1.5 } else {
            match cat(x) { "energy_raw" => 6.0, "energy" => 4.0, "ore" => 6.0, "agri" => 9.0, "material" => 4.0, "consumer" => 4.0, "military" => 8.0, "illegal" => 4.0, _ => 4.5 }
        }).collect();
        let keep = d.goods.iter().map(|x| x.durability.max(0.0).powf(0.25)).collect();
        let sigma = (0..ng).map(|x| match cat(x) { "energy_raw" => 5.0, "energy" => 4.0, "ore" => 5.0, "agri" => 3.5, "material" => 3.5, "consumer" => 2.8, "capital" => 2.4, "military" => 1.5, "illegal" => 2.0, _ => 1.6 }).collect();
        let crit = (0..ng).map(|x| if !storable[x] && x != id.electricity || d.goods[x].id == "chip_equipment" { 0.35 } else if d.goods[x].id == "machinery" || cat(x) == "capital" && !matches!(d.goods[x].id.as_str(), "semiconductors" | "advanced_chips") { 0.5 } else { 1.0 }).collect();
        let sec: Vec<Sec> = d.industries.iter().enumerate().map(|(k, x)| match x.sector.as_str() {
            "agri" => Sec::Agr, "mining" => Sec::Mining, "heavy" | "light" | "high" | "military" => Sec::Manuf, "utility" => Sec::Utility, "illegal" => Sec::Illegal,
            _ if k == id.i_construction => Sec::Constr, _ => Sec::Service,
        }).collect();
        let mut basket = vec![[0.0; 3]; ng];
        let mut need = vec![0.0; ng];
        for (k, a, b, c, n) in BASKET { basket[g(k)] = [*a, *b, *c]; need[g(k)] = *n; }
        let margin = (0..ng).map(|x| if !storable[x] || illegal[x] { 0.0 } else if x == id.motor { 0.2 } else if x == id.gas || x == id.coal { 0.08 } else if food[x] { 0.6 } else if cat(x) == "consumer" || cat(x) == "capital" { 0.8 } else { 0.4 }).collect();
        let pick = |v: &[(&str, f64)]| { let s: f64 = v.iter().map(|x| x.1).sum(); v.iter().map(|(k, x)| (g(k), x / s)).collect::<Vec<_>>() };
        let general = pick(&[("machinery", 33.0), ("electrical_equipment", 9.0), ("software", 18.0), ("computers", 9.0), ("telecom_equipment", 3.0), ("trucks_buses", 7.0), ("instruments", 5.0), ("robots", 4.0), ("furniture", 3.0), ("research", 7.0), ("business_services", 2.0)]);
        let equip = d.industries.iter().map(|x| match x.id.as_str() {
            "power_renewable" => pick(&[("renewables_equipment", 65.0), ("electrical_equipment", 30.0), ("machinery", 5.0)]),
            "power_coal" | "power_gas" | "power_nuclear" => pick(&[("machinery", 55.0), ("electrical_equipment", 38.0), ("instruments", 7.0)]),
            "freight_ind" => pick(&[("trucks_buses", 45.0), ("ships", 20.0), ("trains", 15.0), ("machinery", 10.0), ("software", 10.0)]),
            "passenger_ind" => pick(&[("trucks_buses", 20.0), ("trains", 25.0), ("aircraft", 45.0), ("software", 10.0)]),
            "fishing" => pick(&[("ships", 80.0), ("machinery", 20.0)]),
            "telecom_ind" => pick(&[("telecom_equipment", 60.0), ("computers", 20.0), ("software", 20.0)]),
            "software_ind" | "finance_ind" | "business_ind" | "media_ind" => pick(&[("computers", 30.0), ("software", 50.0), ("furniture", 8.0), ("telecom_equipment", 5.0), ("cars", 7.0)]),
            "healthcare_ind" => pick(&[("medical_equipment", 60.0), ("computers", 10.0), ("software", 12.0), ("furniture", 8.0), ("machinery", 10.0)]),
            "education_ind" | "public_ind" | "research_ind" => pick(&[("computers", 25.0), ("software", 30.0), ("instruments", 15.0), ("furniture", 15.0), ("cars", 15.0)]),
            "chip_ind" | "advanced_chip_ind" => pick(&[("chip_equipment", 80.0), ("machinery", 8.0), ("instruments", 8.0), ("robots", 4.0)]),
            "real_estate" => pick(&[("appliances", 15.0), ("furniture", 15.0), ("electrical_equipment", 10.0), ("business_services", 60.0)]),
            _ => general.clone(),
        }).collect();
        let build_share = d.industries.iter().enumerate().map(|(k, x)| match (sec[k], x.id.as_str()) { (_, "real_estate") => 0.9, (_, "water_ind") => 0.7, (Sec::Utility, _) => 0.35, (Sec::Mining, _) => 0.45, (Sec::Agr, _) => 0.35, (Sec::Manuf, _) => 0.28, (_, "hospitality_ind" | "retail_ind" | "education_ind" | "public_ind") => 0.55, _ => 0.2 }).collect();
        let forces = d.table(|d| crate::tables::read::<Forces>(d, "army"));
        let army = pick(&forces.basket.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>());
        let mut makers = vec![vec![]; ng];
        for (k, x) in d.industries.iter().enumerate() { for (o, y) in x.outputs.iter().enumerate() { makers[y.0.i()].push((k, o)); } }
        let grp = |v: &[(GroupKind, f64)]| { let mut a = [0.0; 10]; v.iter().for_each(|(k, x)| a[k.i()] = *x); a };
        use GroupKind::*;
        let pay_to = d.industries.iter().enumerate().map(|(k, x)| match (sec[k], x.sector.as_str()) {
            (Sec::Agr, _) => [grp(&[(Farmers, 1.0)]), grp(&[(Farmers, 0.9), (Workers, 0.1)]), grp(&[(Farmers, 0.4), (Professionals, 0.6)])],
            (Sec::Mining | Sec::Manuf | Sec::Utility | Sec::Constr, _) => [grp(&[(Workers, 1.0)]), grp(&[(Workers, 0.85), (MiddleClass, 0.15)]), grp(&[(Professionals, 0.6), (MiddleClass, 0.4)])],
            (Sec::Illegal, _) => [grp(&[(Jobless, 0.55), (Farmers, 0.25), (ServiceWorkers, 0.2)]), grp(&[(Jobless, 0.4), (Workers, 0.3), (ServiceWorkers, 0.3)]), grp(&[(Entrepreneurs, 0.5), (Professionals, 0.5)])],
            (_, "public") => [grp(&[(PublicServants, 0.8), (ServiceWorkers, 0.2)]), grp(&[(PublicServants, 0.95), (MiddleClass, 0.05)]), grp(&[(PublicServants, 0.75), (Professionals, 0.25)])],
            _ => [grp(&[(ServiceWorkers, 1.0)]), grp(&[(ServiceWorkers, 0.72), (MiddleClass, 0.28)]), grp(&[(Professionals, 0.55), (MiddleClass, 0.45)])],
        }).collect();
        let owners = grp(&[(Entrepreneurs, 0.5), (MiddleClass, 0.16), (Professionals, 0.12), (ServiceWorkers, 0.1), (Workers, 0.06), (Retirees, 0.06)]);
        let mut own_to = [owners; 7];
        own_to[Sec::Agr as usize] = grp(&[(Farmers, 0.92), (Entrepreneurs, 0.08)]);
        own_to[Sec::Illegal as usize] = grp(&[(Entrepreneurs, 0.4), (Jobless, 0.4), (Farmers, 0.2)]);
        let dep = d.industries.iter().map(|x| match x.id.as_str() { "real_estate" => 0.02, "software_ind" | "business_ind" | "media_ind" | "finance_ind" | "telecom_ind" => 0.13, "power_nuclear" | "water_ind" => 0.03, "public_ind" | "education_ind" | "power_renewable" => 0.045, _ => 0.08 }).collect();
        let inputs = d.industries.iter().map(|x| x.inputs.iter().map(|(g, a)| (g.i(), *a)).collect()).collect();
        let sky = d.industries.iter().map(|x| match x.id.as_str() { "grain_farming" | "rice_farming" | "horticulture" | "cash_crops" => 1, "livestock_farming" => 2, "power_coal" | "power_gas" => 3, "power_nuclear" => 4, "power_renewable" => 5, _ => 0 }).collect();
        let contact = d.industries.iter().map(|x| matches!(x.id.as_str(), "hospitality_ind" | "passenger_ind" | "media_ind" | "retail_ind")).collect();
        let public = d.industries.iter().enumerate().filter(|(_, i)| i.sector == "public").map(|(n, _)| n).collect();
        Stat {
            laws: crate::laws::Table::load(d), cash: Cash::load(d), rivalry: d.extra("economy/rivalry.json").and_then(|v| v["markup"].as_f64()).expect("data/economy/rivalry.json"), tails: ni_core::tail::Tails::load(d), programmes: crate::programmes::Programmes::load(d), public,
            inputs, sky, contact, vital: { let shops = d.table(|d| crate::tables::read::<Lockdown>(d, "lockdown")); d.goods.iter().map(|x| shops.open_shops.contains(&x.id)).collect() }, roaming: d.goods.iter().map(|x| matches!(x.id.as_str(), "hospitality" | "passenger_transport")).collect(),
            staple: vec![g("cereals"), g("rice")],
            ng, ni, p: Pol::new(d), storable, illegal, energy, food, cover, keep, sigma, crit, sec, basket, need, margin, build: vec![(id.construction, 0.93), (id.machinery, 0.03), (g("business_services"), 0.04)], equip, build_share, army, lasting: d.goods.iter().map(|x| forces.lasting.contains(&x.id)).collect(), debt: *d.table(|d| crate::tables::read::<Debt>(d, "debt")), yields: *d.table(|d| crate::tables::read::<Yields>(d, "yields")), bank: *d.table(|d| crate::tables::read::<BankRule>(d, "bank")), makers, pay_to, own_to, dep,
            wells: ["oil_extraction", "gas_extraction"].iter().map(|k| d.industry(k).i()).collect(),
            lag: d.industries.iter().map(|x| match x.id.as_str() { "advanced_chip_ind" => 42.0, "chip_ind" => 36.0, "chip_tools_ind" => 24.0, _ => 8.0 }).collect(),
            flex: (0..ng).map(|x| match cat(x) { "energy_raw" | "energy" => 0.13, "agri" => 0.15, "ore" => 0.3, "material" => 0.4, "capital" => match d.goods[x].id.as_str() { "semiconductors" | "advanced_chips" => 0.3, "chip_equipment" => 1.5, _ => 0.8 }, "military" => 1.5, _ => 1.0 }).collect(),
            fly: d.goods.iter().map(|x| if x.tonnes > 0.0 { (1e6 / x.tonnes / 1e5).log10().clamp(0.0, 1.0) } else { 0.0 }).collect(),
            spare: { let k = crate::calib::gas_margin(d); d.industries.iter().map(|x| k * (1.0 - x.labor - x.inputs.iter().map(|v| v.1).sum::<f64>()).max(0.0)).collect() }, feed: d.industries.iter().map(|x| x.id == "fertilizer_plants").collect(), trad: d.goods.iter().map(|x| x.tradability).collect(), tonnes: d.goods.iter().map(|x| if x.id == "crude_oil" { crate::calib::tonnes_crude(d) } else { x.tonnes }).collect(), kcal: d.goods.iter().map(|x| x.tonnes * match x.id.as_str() { "cereals" => 3.3, "rice" => 3.6, "processed_food" => 2.8, "meat_dairy" => 1.3, "livestock" => 1.5, "fish" => 0.9, "fruit_veg" => 0.5, "sugar_crops" => 0.4, _ => 0.0 }).collect(), id,
        }
    }
    pub fn carbon(&self, g: usize) -> f64 { if g == self.id.coal { 1.0 } else if g == self.id.gas { 0.4 } else if g == self.id.motor || g == self.id.aviation { 0.25 } else { 0.0 } }
    pub fn cargo(&self, g: usize) -> Option<Cargo> {
        if g == self.id.gas { Some(Cargo::PipeGas) } else if g == self.id.electricity { Some(Cargo::Power) } else if g == self.id.crude || g == self.id.motor || g == self.id.aviation { Some(Cargo::Liquid) } else if self.storable[g] { Some(Cargo::General) } else { None }
    }
    pub fn invest(&self, i: usize, mut f: impl FnMut(usize, f64)) {
        let b = self.build_share[i];
        for (g, x) in &self.build { f(*g, x * b); }
        for (g, x) in &self.equip[i] { f(*g, x * (1.0 - b)); }
    }
    pub fn recipe(&self, d: &GameData, i: usize, intensity: &[f64], gasless: f64) -> Vec<(usize, f64)> {
        let n = &d.industries[i];
        let mut v: Vec<(usize, f64)> = n.inputs.iter().map(|(g, a)| (g.i(), if g.i() == self.id.gas { if self.feed[i] { *a } else { self.coef(*a, g.i(), intensity).min(a + self.spare[i]) } } else { self.coef(*a, g.i(), intensity) } * if g.i() == self.id.gas && i != self.id.power[1] { 1.0 - gasless } else { 1.0 })).collect();
        let total: f64 = v.iter().map(|x| x.1).sum::<f64>() + n.labor;
        let more: f64 = v.iter().zip(&n.inputs).map(|(x, y)| (x.1 - y.1).max(0.0)).sum();
        if total > 0.94 && more > 0.0 {
            let k = (1.0 - (total - 0.94) / more).max(0.0);
            for (x, y) in v.iter_mut().zip(&n.inputs) { if x.1 > y.1 { x.1 = y.1 + (x.1 - y.1) * k; } }
        }
        v
    }
    #[inline]
    pub fn coef(&self, a: f64, g: usize, intensity: &[f64]) -> f64 { if intensity[g] <= 0.0 { 0.0 } else if g == self.id.gas && intensity[g] < 1.0 { a * intensity[g] } else if self.energy[g] && g != self.id.coal { a + (intensity[g] - 1.0) * a.min(0.07) } else { a * intensity[g] } }
}
