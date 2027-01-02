#![recursion_limit = "256"]
mod programmes;
pub mod act;
pub mod ahead;
pub mod bank;
pub mod books;
mod calls;
pub mod buildup;
pub mod fiscal;
pub mod held;
pub mod holdings;
pub mod housing;
pub mod calib;
mod card;
pub mod gas;
pub mod theft;
pub mod visits;
pub mod goods;
pub mod effects;
pub mod expo;
pub mod credit;
pub mod customs;
pub mod growth;
pub mod havoc;
pub mod arms;
pub mod army;
pub mod firms;
pub mod frontier;
pub mod init;
pub mod lanes;
pub mod ruin;
pub mod laws;
pub mod money;
pub mod month;
pub mod needs;
pub mod net;
pub mod own;
pub mod procedure;
pub mod shadow;
pub mod shares;
pub mod stat;
pub mod state;
pub mod supply;
pub mod tables;
pub mod territory;
pub mod trade;
pub mod upkeep;
pub mod view;
pub mod week;
pub mod works;
pub mod why;

use ni_core::prelude::*;
use stat::Stat;

pub struct Economy;

impl System for Economy {
    fn id(&self) -> &'static str { "economy" }
    fn init(&self, w: &mut World, ctx: &Ctx) { init::init(w, ctx); for c in &mut w.countries { books::open(c); } }
    fn opening(&self, w: &mut World, ctx: &Ctx) { month::opening(&Stat::new(ctx.data), w, ctx); }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        let st = Stat::new(ctx.data);
        month::weeks(&st, w, ctx, false);
        #[cfg(debug_assertions)]
        for c in &w.countries { if let Err(e) = week::check_goods(&st, c) { panic!("{e}"); } }
    }
    fn month(&self, w: &mut World, ctx: &Ctx) {
        month::month(&Stat::new(ctx.data), w, ctx);
        if watched() { if let Err(e) = sound(w) { panic!("economy: {e}"); } }
    }
    fn territory(&self, w: &mut World, ctx: &Ctx, change: &Change) { territory::change(&Stat::new(ctx.data), w, ctx, change); }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { act::defs() }
    fn preview(&self, w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> { act::preview(&Stat::new(ctx.data), ctx.data, w, cmd) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> { act::apply(&Stat::new(ctx.data), w, ctx, cmd) }
    fn exposure(&self, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> { expo::exposure(&Stat::new(ctx.data), w, ctx, actor, ops) }
    fn calls(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Call> { calls::calls(&Stat::new(ctx.data), w, ctx, actor) }
    fn candidates(&self, w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> { act::candidates(&Stat::new(ctx.data), w, ctx, actor) }
    fn card(&self, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { card::card(&Stat::new(ctx.data), w, ctx, ask) }
    fn query(&self, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> { view::query(&Stat::new(ctx.data), w, ctx, viewer, method, params) }
}

fn watched() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); cfg!(debug_assertions) || *ON.get_or_init(|| std::env::var("NI_SOUND").is_ok()) }

pub fn sound(w: &World) -> Result<(), String> {
    for c in &w.countries {
        let (m, x) = (&c.econ.m, &c.econ.x);
        let one = [("gdp", m.gdp), ("gdp_real", m.gdp_real), ("cpi", m.cpi), ("inflation", m.inflation), ("unemployment", m.unemployment), ("fx", m.fx), ("debt", m.debt), ("wage", m.wage), ("reserves", m.reserves), ("policy_rate", m.policy_rate), ("loan_rate", m.loan_rate), ("bond_yield", m.bond_yield), ("credit", x.credit), ("funding", x.funding), ("expected", x.expected), ("loans", c.econ.loans), ("gini", m.gini)];
        if let Some((k, v)) = one.iter().find(|v| !v.1.is_finite()) { return Err(format!("{}: {k} = {v}", c.iso3)); }
        for (k, v) in [("pd", &x.pd), ("price", &c.econ.price), ("landed", &x.landed), ("pool", &x.pool), ("dem", &x.dem), ("order", &x.order), ("cost", &x.cost), ("knowhow", &x.knowhow), ("mu", &x.mu), ("capex_plan", &x.capex_plan), ("gov_plan", &x.gov_plan)] {
            if let Some(n) = v.iter().position(|v| !v.is_finite()) { return Err(format!("{}: {k}[{n}] = {}", c.iso3, v[n])); }
        }
        let deep = [("plan_gdp", x.plan_gdp), ("plan_k", x.plan_k), ("funding", x.funding), ("expected", x.expected), ("cut", x.fiscal.cut), ("held", x.fiscal.held), ("fiscal", x.fiscal.now), ("limit", x.fiscal.limit), ("relief", x.fiscal.relief), ("tax_effort", x.tax_effort), ("programs", x.program_goods.iter().sum()), ("public_wages", x.pw0), ("tfp_index", x.tfp_index), ("tfp_trend", x.tfp_trend), ("neutral", x.neutral), ("ext_value", x.ext_value), ("printed", x.printed), ("spread", x.spread), ("union", x.union), ("tension", c.politics.stability)];
        if let Some((k, v)) = deep.iter().find(|v| !v.1.is_finite()) { return Err(format!("{}: {k} = {v}", c.iso3)); }
        for p in &c.econ.plants { if ![p.capacity, p.workers, p.tfp, p.building, p.utilization, p.profit].iter().all(|v| v.is_finite()) { return Err(format!("{}: plant {:?} in region {} has a non-finite value", c.iso3, p.industry, p.region)); } }
        for r in &c.regions { let e = &r.econ; let list = [("output", e.gdp_y), ("housing", e.housing), ("transport", e.transport), ("power", e.power), ("digital", e.digital), ("efficiency", e.eff), ("damage", r.damage), ("unrest", r.unrest), ("population", r.pop.total())]; if let Some((k, v)) = list.iter().find(|v| !v.1.is_finite()) { return Err(format!("{} {:?}: {k} = {v}", c.iso3, r.id)); } }
        for r in &c.regions { for (g, v) in r.econ.stock.iter().enumerate() { if !v.is_finite() { return Err(format!("{}: stock {g} in {:?} = {v}", c.iso3, r.id)); } } for (k, g) in r.groups.iter().enumerate() { if ![g.debt, g.income, g.spending, g.size].iter().all(|v| v.is_finite()) { return Err(format!("{}: group {k} in {:?} has a non-finite value", c.iso3, r.id)); } } }
        for f in &c.firms { if ![f.debt, f.share_price, f.profit_y, f.workers].iter().all(|v| v.is_finite()) { return Err(format!("{}: firm {:?} has a non-finite value", c.iso3, f.id)); } }
    }
    Ok(())
}
