//! Społeczeństwo: demografia, wykształcenie, zdrowie, poglądy, poparcie, protesty, migracje.
mod demography;
mod opinion;
mod unrest;

use ni_core::{prelude::*, rayon::prelude::*};

pub struct SocietySystem;

/// Wskaźniki polityk czytane w tym module, wyszukane raz na krok.
pub(crate) struct P { ix: std::collections::BTreeMap<&'static str, PolicyId> }
const USED: [&str; 41] = ["spend_education", "spend_health", "spend_police", "spend_housing", "spend_culture", "tuition_fees", "education_compulsory", "engineering_focus", "vocational_focus", "private_healthcare", "public_health", "retirement_age", "pension_level",
    "unemployment_benefit", "child_benefit", "social_assistance", "minimum_wage", "press_freedom", "state_media", "propaganda", "assembly_rights", "surveillance", "internet_control", "police_powers", "sentencing", "drug_policy", "organized_crime_focus", "anticorruption",
    "immigration", "integration_programs", "border_control", "gender_equality", "abortion_access", "union_rights", "gun_rights", "alcohol_control", "environment_regulation", "judicial_independence", "conscription", "working_week", "same_sex_rights"];
impl P {
    fn new(d: &GameData) -> Self { P { ix: USED.iter().map(|k| (*k, d.policy(k))).collect() } }
    pub fn get(&self, c: &Country, k: &str) -> f64 { c.policies[self.ix[k].i()] }
}
/// Udział programów danego rodzaju w PKB i ich przyczyna.
pub(crate) fn program(c: &Country, kind: &str) -> (f64, Option<CauseId>) {
    c.measures.iter().filter_map(|m| match &m.op { LawOp::Program { kind: k, budget, .. } if k == kind => Some((*budget, m.cause)), _ => None }).fold((0.0, None), |a, (b, k)| (a.0 + b, a.1.or(Some(k))))
}
/// Gdzie na osiach poglądów leży polityka państwa: odchylenia od wartości domyślnych ważone osiami.
pub fn stance(data: &GameData, policies: &[f64]) -> Views {
    let (mut s, mut n) = ([0.0; 4], [0.0f64; 4]);
    for (p, v) in data.policies.iter().zip(policies) {
        let span = (p.max - p.default).max(p.default - p.min).max(1e-9);
        for a in 0..4 { s[a] += p.axes[a] * (v - p.default) / span; n[a] += p.axes[a].abs() * p.axes[a].abs(); }
    }
    // Zmiana kilku ważnych polityk już wyraźnie przesuwa państwo.
    std::array::from_fn(|a| (s[a] / n[a].sqrt().max(1e-9) * 0.55).clamp(-1.0, 1.0))
}

impl System for SocietySystem {
    fn id(&self) -> &'static str { "society" }
    fn init(&self, w: &mut World, ctx: &Ctx) {
        let culture = ctx.data.extra("society/culture.json").unwrap_or_default();
        let p = P::new(ctx.data);
        for c in &mut w.countries {
            let d = &ctx.data.countries[c.id.i()];
            let base: Views = serde_json::from_value(culture[&c.iso3].clone()).unwrap_or_else(|_| {
                // Państwa bez opisu: bogatsze bardziej postępowe, mniej wolne bardziej autorytarne.
                let rich = ((d.ind("gdp_pc_ppp").max(500.0) / 15000.0).ln() * 0.25).clamp(-0.4, 0.5);
                [0.0, 0.3 - rich * 0.6, 0.4 - 0.5 * d.ind("voice"), 0.1]
            });
            opinion::init(c, base, stance(ctx.data, &c.policies));
            demography::init(c, d, &p);
        }
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        let p = P::new(ctx.data);
        // Skutki wymierzone wprost w grupy społeczne; ludzi i firmy obsługuje `ni-people`.
        let mut hits: Vec<Vec<(usize, f64, CauseId)>> = vec![vec![]; w.countries.len()];
        for i in &w.impacts { if let EntityRef::Group(c, g) = i.target { hits[c.i()].push((g as usize, i.magnitude, i.cause)); } }
        let at_war: Vec<bool> = w.country_ids().map(|c| w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)))).collect();
        let events: Vec<Vec<Event>> = w.countries.par_iter_mut().map(|c| {
            let i = c.id.i();
            demography::month(c, &p);
            opinion::month(c, ctx, &p, &hits[i], at_war[i]);
            unrest::month(c, ctx, &p)
        }).collect();
        demography::migrate(w, &p);
        for e in events.into_iter().flatten() { w.emit(e); }
    }
    fn actions(&self) -> Vec<ActionDef> {
        let topics = ["health", "tolerance", "tradition", "patriotism", "openness", "enterprise", "solidarity", "order", "liberty"];
        vec![
            action("society.campaign", "society", false, vec![param("topic", ParamKind::Choice { options: topics.map(String::from).to_vec() }), param("budget", ParamKind::Number { min: 0.0001, max: 0.005, unit: "gdp".into() })]),
            action("society.relief", "society", false, vec![param("region", ParamKind::Region), param("budget", ParamKind::Number { min: 0.0001, max: 0.02, unit: "gdp".into() })]),
            action("society.calm", "security", false, vec![param("region", ParamKind::Region), param("method", ParamKind::Choice { options: ["dialogue", "police", "force"].map(String::from).to_vec() })]),
        ]
    }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { unrest::preview(w, ctx, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { unrest::apply(w, ctx, cmd) }
    fn candidates(&self, w: &World, _: &Ctx, actor: CountryId) -> Vec<Candidate> { unrest::candidates(w, actor) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { opinion::exposure(w, ctx, actor, ops) }
    fn query(&self, w: &World, ctx: &Ctx, _: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
        // Badania społeczne są jawne; dane o cudzych społeczeństwach pochodzą z tych samych sondaży.
        let c = params["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| params["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)));
        Some(match (method, c) {
            ("overview", Some(c)) => Ok(opinion::overview(w, ctx, w.country(c))),
            ("population", Some(c)) => Ok(demography::overview(w.country(c))),
            ("overview" | "population", None) => Err("podaj państwo".into()),
            _ => return None,
        })
    }
}
