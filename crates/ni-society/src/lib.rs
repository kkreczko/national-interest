#![recursion_limit = "256"]
pub mod body;
mod calls;
pub mod care;
mod card;
pub mod cohorts;
mod demography;
mod folk;
mod migrate;
mod mortality;
pub mod faith;
mod figures;
pub mod homefront;
pub mod hunger;
pub mod hospital;
mod ills;
pub mod pact;
pub mod plague;
pub mod prison;
pub mod roads;
pub mod schools;
pub mod amnesty;
pub mod remedy;
pub mod scourge;
pub mod refuge;
mod opinion;
mod stat;
mod territory;
mod towns;
mod unrest;
pub use opinion::Heard;

use ni_core::{prelude::*, rayon::prelude::*};

pub struct SocietySystem;

pub(crate) struct P { ix: std::collections::BTreeMap<&'static str, PolicyId>, abortion: f64 }
const USED: [&str; 51] = ["decentralization", "speed_limits", "drink_driving", "road_policing", "vehicle_standards", "spend_education", "spend_health", "spend_police", "spend_housing", "spend_culture", "tuition_fees", "education_compulsory", "engineering_focus", "vocational_focus", "private_healthcare", "public_health", "retirement_age", "pension_level",
    "unemployment_benefit", "child_benefit", "social_assistance", "minimum_wage", "press_freedom", "state_media", "propaganda", "assembly_rights", "surveillance", "internet_control", "police_powers", "sentencing", "drug_policy", "organized_crime_focus", "anticorruption",
    "immigration", "integration_programs", "border_control", "gender_equality", "abortion_access", "union_rights", "gun_rights", "alcohol_control", "environment_regulation", "judicial_independence", "conscription", "working_week", "same_sex_rights", "religion_state", "minority_rights", "spend_intelligence", "public_wages", "party_restrictions"];
impl P {
    fn new(d: &GameData) -> Self { P { ix: USED.iter().map(|k| (*k, d.policy(k))).collect(), abortion: abortion(d) } }
    pub fn get(&self, c: &Country, k: &str) -> f64 { c.policies[self.ix[k].i()] }
}
pub(crate) fn abortion(d: &GameData) -> f64 { *d.table(|d| d.extra("society/births.json").and_then(|v| v["abortion"].as_f64()).expect("data/society/births.json")) }
pub(crate) fn program(c: &Country, kind: &str) -> (f64, Option<CauseId>) {
    c.measures.iter().filter_map(|m| match &m.op { LawOp::Program { kind: k, budget, .. } if k == kind => Some((*budget, m.cause)), _ => None }).fold((0.0, None), |a, (b, k)| (a.0 + b, a.1.or(Some(k))))
}
pub fn stance(data: &GameData, policies: &[f64]) -> Views {
    let (mut s, mut n) = ([0.0; 4], [0.0f64; 4]);
    for (p, v) in data.policies.iter().zip(policies) {
        let span = (p.max - p.default).max(p.default - p.min).max(1e-9);
        for a in 0..4 { s[a] += p.axes[a] * (v - p.default) / span; n[a] += p.axes[a].abs() * p.axes[a].abs(); }
    }
    std::array::from_fn(|a| (s[a] / n[a].sqrt().max(1e-9) * 0.55).clamp(-1.0, 1.0))
}

fn in_war(w: &World) -> Vec<bool> { w.slots().map(|c| w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)))).collect() }

impl System for SocietySystem {
    fn id(&self) -> &'static str { "society" }
    fn init(&self, w: &mut World, ctx: &Ctx) {
        let culture = ctx.data.extra("society/culture.json").unwrap_or_default();
        let p = P::new(ctx.data);
        let calm = Sway::default();
        let (fights, home) = (home_fights(w), home_rules(ctx.data));
        for c in &mut w.countries {
            let d = &ctx.data.countries[c.id.i()];
            let base: Views = serde_json::from_value(culture[&c.iso3].clone()).unwrap_or_else(|_| {
                let rich = ((d.ind("gdp_pc_ppp").max(500.0) / 15000.0).ln() * 0.25).clamp(-0.4, 0.5);
                [0.0, 0.3 - rich * 0.6, 0.4 - 0.5 * d.ind("voice"), 0.1]
            });
            opinion::init(c, base, stance(ctx.data, &c.policies));
            demography::init(c, ctx.data, &p, w.date);
            towns::keep(c, ctx.data, &p, w.date);
            demography::anchor(c, ctx.data, &p, prison_rules(ctx.data), folk_rules(ctx.data));
            let press = p.get(c, "press_freedom");
            let lift = homefront::lift(c, &fights[c.id.i()], press, home);
            opinion::month(c, ctx, &p, &[], &calm, c.regions.iter().any(|r| r.damage > 0.2), lift);
        }
        migrate::init(w, ctx.data, &p);
        faith::init(w, ctx.data, &p);
        plague::init(w, ctx.data);
        cohorts::init(w, ctx.data);
        refuge::init(w, ctx.data);
        let at_war = in_war(w);
        refuge::lodge(w, ctx.data, &at_war);
    }
    fn opening(&self, w: &mut World, ctx: &Ctx) {
        let (p, now) = (P::new(ctx.data), w.date);
        faith::leaders(w);
        for c in w.countries.iter_mut().filter(|c| !c.society.folk.ready()) { folk::init(c, ctx.data, &p, now); }
        let at_war = in_war(w);
        let help = pact::help(w);
        let sky = &w.climate;
        w.countries.par_iter_mut().for_each(|c| {
            let i = c.id.i();
            demography::month(c, ctx.data, &p, prison_rules(ctx.data), now);
            let germs = scourge::germs(c);
            if !c.society.ills.ready { ills::month(c, ctx, &p, now, at_war[i], germs, sky, &help[i]); }
            let (occupied, revolt) = (c.regions.iter().any(|r| r.occupied_by.is_some()), c.politics.revolt > 0.75);
            cohorts::month(c, ctx.data, now, at_war[i], occupied, revolt);
        });
        migrate::month(w, ctx.data, &p);
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        let p = P::new(ctx.data);
        let mut hits: Vec<Vec<opinion::Hit>> = vec![vec![]; w.countries.len()];
        for i in &w.impacts { if let EntityRef::Group(c, g) = i.target { hits[c.i()].push(opinion::Hit { group: g as usize, value: i.magnitude, cause: i.cause, source: opinion::source(w, i.cause) }); } }
        let at_war = in_war(w);
        faith::leaders(w);
        let now = w.date;
        for c in w.countries.iter_mut().filter(|c| !c.society.folk.ready()) { folk::init(c, ctx.data, &p, now); }
        plague::month(w, ctx, &p);
        let occupied: Vec<bool> = w.countries.iter().map(|c| c.regions.iter().any(|r| r.occupied_by.is_some())).collect();
        let revolt: Vec<bool> = w.countries.iter().map(|c| c.politics.revolt > 0.75).collect();
        let calm = Sway::default();
        let around = scourge::around(w);
        let ended = scourge::ended(w);
        pact::month(w);
        let gifts = pact::gifts(w);
        let help = pact::help(w);
        let fights = home_fights(w);
        let home = home_rules(ctx.data);
        let (info, sky) = (&w.info, &w.climate);
        let events: Vec<Vec<Event>> = w.countries.par_iter_mut().map(|c| {
            let i = c.id.i();
            let sway = info.sway(c.id).unwrap_or(&calm);
            demography::month(c, ctx.data, &p, prison_rules(ctx.data), now);
            unrest::lessons(c);
            let mut out = faith::month(c, ctx, &p, now, at_war[i], sway.all(Feel::Tension));
            out.extend(scourge::month(c, ctx, &around, now, gifts[i], &ended));
            let germs = scourge::germs(c);
            out.extend(roads::month(c, ctx, &p, now));
            out.extend(hospital::month(c, ctx, &p, now, sky));
            out.extend(ills::month(c, ctx, &p, now, at_war[i], germs, sky, &help[i]));
            out.extend(prison::month(c, ctx, &p, now));
            cohorts::month(c, ctx.data, now, at_war[i], occupied[i], revolt[i]);
            let press = p.get(c, "press_freedom");
            let lift = homefront::lift(c, &fights[i], press, home);
            opinion::month(c, ctx, &p, &hits[i], sway, at_war[i], lift);
            out.extend(unrest::month(c, ctx, &p, sway));
            out
        }).collect();
        migrate::month(w, ctx.data, &p);
        hospital::flight(w, ctx.data, &p);
        refuge::month(w, ctx, &p, &at_war);
        faith::abroad(w, ctx.data, &p);
        cohorts::abroad(w);
        for e in events.into_iter().flatten() { w.emit(e); }
        scourge::world(w);
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(w, ctx, change); }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> {
        let topics = ["health", "tolerance", "tradition", "patriotism", "openness", "enterprise", "solidarity", "order", "liberty"];
        let mut all = vec![
            action("society.campaign", "society", false, vec![param("topic", ParamKind::Choice { options: topics.map(String::from).to_vec() }), param("budget", ParamKind::Number { min: 0.0001, max: 0.005, unit: "gdp".into() })]),
            action("society.relief", "society", false, vec![param("region", ParamKind::Region), param("budget", ParamKind::Number { min: 0.0001, max: 0.02, unit: "gdp".into() })]),
            action("society.calm", "security", false, vec![param("region", ParamKind::Region), param("method", ParamKind::Choice { options: ["dialogue", "police", "force"].map(String::from).to_vec() })]),
        ];
        all.extend(faith::defs());
        all.extend(plague::defs());
        all.extend(care::defs());
        all.extend(refuge::defs());
        all.extend(amnesty::defs());
        all
    }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { match cmd.action.as_str() { x if care::ACTIONS.contains(&x) => care::preview(w, ctx, cmd), amnesty::ACTION => amnesty::preview(w, ctx.data, cmd), "society.clergy" | "society.sponsor" => faith::preview(w, ctx, cmd), "society.health_policy" | "society.vaccines" => plague::preview(w, ctx, cmd), "society.refugees" => refuge::preview(w, ctx, cmd), _ => unrest::preview(w, ctx, cmd) } }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { match cmd.action.as_str() { x if care::ACTIONS.contains(&x) => care::apply(w, ctx, cmd), amnesty::ACTION => amnesty::apply(w, ctx.data, cmd), "society.clergy" | "society.sponsor" => faith::apply(w, ctx, cmd), "society.health_policy" | "society.vaccines" => plague::apply(w, ctx, cmd), "society.refugees" => refuge::apply(w, ctx, cmd), _ => unrest::apply(w, ctx, cmd) } }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { calls::calls(w, ctx, actor) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> {
        let mut all = unrest::candidates(w, actor);
        all.extend(faith::candidates(w, ctx, actor));
        all.extend(plague::candidates(w, ctx, actor));
        all.extend(care::candidates(w, actor));
        all.extend(amnesty::candidates(w, ctx.data, actor));
        all.extend(refuge::candidates(w, ctx, actor));
        all
    }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { amnesty::card(w, ctx.data, ask).or_else(|| hospital::card(w, ctx.data, ask)).or_else(|| roads::card(w, ask)).or_else(|| card::card(w, ctx, ask)).or_else(|| figures::card(w, ctx, ask)) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { opinion::exposure(w, ctx, actor, ops) }
    fn query(&self, w: &World, ctx: &Ctx, v: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
        let c = params["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| params["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16))).or(v.country);
        Some(match (method, c) {
            ("overview", Some(c)) => Ok(opinion::overview(w, ctx, w.country(c))),
            ("population", Some(c)) => Ok(folk::overview(w, ctx, w.country(c))),
            ("faith", Some(c)) => Ok(faith::overview(w, ctx, w.country(c), v)),
            ("health", Some(c)) => Ok(plague::overview(w, ctx, w.country(c), v)),
            ("generations", Some(c)) => Ok(cohorts::overview(w.late(), ctx, w.late().country(c))),
            ("roads", Some(c)) => Ok(roads::view(w.country(c))),
            ("hospitals", Some(c)) => Ok(hospital::view(w, ctx.data, w.country(c))),
            ("prisons", Some(c)) => Ok(amnesty::view(w, ctx.data, w.country(c))),
            ("refuge", Some(c)) => Ok(refuge::overview(w, ctx, w.country(c))),
            ("overview" | "population" | "faith" | "health" | "generations" | "prisons" | "hospitals" | "roads" | "refuge", None) => Err("choose a country".into()),
            _ => return None,
        })
    }
}
