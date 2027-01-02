use crate::{args, data::GameData, genesis, ids::*, model::*, rng, system::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub trait Brain: Send + Sync {
    fn choose(&self, w: &World, ctx: &Ctx, actor: CountryId, options: Vec<Candidate>) -> Vec<Command>;
    fn governs(&self, _: &Country) -> bool { false }
}
pub struct Idle;
impl Brain for Idle { fn choose(&self, _: &World, _: &Ctx, _: CountryId, _: Vec<Candidate>) -> Vec<Command> { vec![] } }

const FALLBACK: &str = "engine.fallback";
const VERDICT: &str = "engine.verdict";
pub const SAVE_VERSION: u32 = 1;
#[derive(Serialize, Deserialize)]
pub struct Save { pub version: u32, #[serde(default)] pub regions: Vec<String>, pub world: World, pub log: Vec<(Date, Command)> }

pub struct Engine {
    pub data: Arc<GameData>,
    pub world: World,
    systems: Arc<Vec<Box<dyn System>>>,
    brain: Arc<dyn Brain>,
    actions: Arc<BTreeMap<String, (usize, ActionDef)>>,
    pub log: Vec<(Date, Command)>,
    pub paranoid: bool,
    decided: bool,
    spent: BTreeMap<String, f64>,
}

pub fn metrics(c: &Country) -> Vec<(&'static str, f64)> {
    let m = &c.econ.m;
    vec![("gdp", m.gdp), ("gdp_real", m.gdp_real), ("growth", m.growth), ("inflation", m.inflation), ("cpi", m.cpi), ("unemployment", m.unemployment), ("wage", m.wage),
        ("policy_rate", m.policy_rate), ("bond_yield", m.bond_yield), ("fx", m.fx), ("exports", m.exports), ("imports", m.imports), ("revenue", m.revenue), ("spending", m.spending), ("debt", m.debt),
        ("reserves", m.reserves), ("stock_index", m.stock_index), ("gini", m.gini), ("shadow_share", m.shadow_share), ("population", c.population()), ("mood", c.society.mood), ("trust", c.society.trust),
        ("health", c.society.health), ("education", c.society.education), ("crime", c.society.crime), ("approval", c.politics.approval), ("stability", c.politics.stability), ("legitimacy", c.politics.legitimacy),
        ("coup_risk", c.politics.coup_risk), ("capital", c.politics.capital), ("unrest", { let n = c.regions.len().max(1) as f64; c.regions.iter().map(|r| r.unrest).sum::<f64>() / n })]
}

fn meant(d: &Decision, b: &Bill) -> Vec<crate::prelude::LawOp> { d.chosen.iter().find_map(|c| serde_json::from_value(c.params["ops"].clone()).ok()).unwrap_or_else(|| b.ops.clone()) }
impl Engine {
    pub fn new(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, seed: u64, lang: &str) -> Self {
        let world = genesis::new_world(&data, seed, lang);
        let mut e = Self::assemble(data, systems, brain, world, vec![]);
        for s in e.systems.iter() { s.init(&mut e.world, &Ctx { data: &e.data, seed, tick: 0, systems: &e.systems }); }
        e.world.impacts.clear();
        e.record_history();
        e
    }
    fn assemble(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, world: World, log: Vec<(Date, Command)>) -> Self {
        let mut actions = BTreeMap::new();
        for (i, s) in systems.iter().enumerate() {
            for a in s.actions(&data) { let id = a.id.clone(); assert!(actions.insert(id.clone(), (i, a)).is_none(), "action {id} registered twice"); }
        }
        Engine { data, world, systems: Arc::new(systems), brain: Arc::from(brain), actions: Arc::new(actions), log, paranoid: false, decided: false, spent: BTreeMap::new() }
    }
    pub fn fork(&self) -> Self {
        Engine { data: self.data.clone(), world: self.world.clone(), systems: self.systems.clone(), brain: self.brain.clone(), actions: self.actions.clone(), log: self.log.clone(), paranoid: self.paranoid, decided: self.decided, spent: self.spent.clone() }
    }
    pub fn tick(&self) -> u64 { self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64 }
    pub fn ctx(&self) -> Ctx<'_> { Ctx { data: &self.data, seed: self.world.seed, tick: self.tick(), systems: &self.systems } }

    pub fn actions(&self) -> impl Iterator<Item = &ActionDef> { self.actions.values().map(|x| &x.1) }
    fn system_for(&self, cmd: &Command) -> Result<usize, String> { self.actions.get(&cmd.action).map(|x| x.0).ok_or(format!("unknown action {}", cmd.action)) }

    pub fn preview(&self, cmd: &Command) -> Result<Preview, String> {
        if let Some(r) = self.editor_preview(cmd) { return r; }
        let i = self.system_for(cmd)?;
        if self.actions[&cmd.action].1.editor && cmd.source != Source::Editor { return Err("this action is available only in the editor".into()); }
        if cmd.actor.i() >= self.world.countries.len() { return Err("unknown country".into()); }
        if !self.world.country(cmd.actor).alive() { return Err("this state no longer exists".into()); }
        self.systems[i].preview(&self.world, &self.ctx(), cmd)
    }
    pub fn execute(&mut self, cmd: Command) -> Result<Outcome, String> {
        let p = self.preview(&cmd)?;
        if let Some(r) = self.editor_apply(&cmd) {
            if r.is_ok() {
                self.world.settings.edited |= !Self::OPEN_ACTIONS.contains(&cmd.action.as_str());
                let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
                for s in self.systems.iter() { s.on_command(&mut self.world, &ctx, &cmd); }
                self.log.push((self.world.date, cmd));
                if self.world.opening.is_some() { self.open(); }
            }
            return r;
        }
        let free = matches!(cmd.source, Source::Editor | Source::System);
        if !free {
            let c = self.world.country(cmd.actor);
            if c.politics.capital < p.cost.capital { return Err(format!("not enough political capital: {:.0} needed, {:.0} available", p.cost.capital, c.politics.capital)); }
            if c.services.points < p.cost.covert { return Err(format!("not enough covert points: {:.0} needed, {:.0} available", p.cost.covert, c.services.points)); }
        }
        let i = self.system_for(&cmd)?;
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        let from = self.world.told();
        let out = self.systems[i].apply(&mut self.world, &ctx, &cmd)?;
        for s in self.systems.iter() { s.on_command(&mut self.world, &ctx, &cmd); }
        self.world.credit(&cmd.params, from);
        if !free {
            let c = self.world.country_mut(cmd.actor);
            c.politics.capital -= p.cost.capital;
            c.services.points -= p.cost.covert;
        }
        let edit = cmd.source == Source::Editor;
        if edit { self.world.settings.edited = true; }
        if cmd.source != Source::Algorithm { self.log.push((self.world.date, cmd)); }
        if edit && self.world.opening.is_some() { self.open(); }
        Ok(out)
    }

    pub fn open(&mut self) {
        self.world.opening = None;
        if !self.world.fresh() { return; }
        let mut w = self.world.clone();
        for s in self.systems.iter() { s.opening(&mut w, &self.ctx()); }
        self.world.opening = Some(Arc::new(w));
    }
    pub fn step_week(&mut self) {
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        for s in self.systems.iter() { let t = std::time::Instant::now(); s.week(&mut self.world, &ctx); *self.spent.entry(format!("{} week", s.id())).or_default() += t.elapsed().as_secs_f64() * 1000.0; if self.paranoid { self.check().unwrap_or_else(|e| panic!("{} {:?}: {e}", s.id(), self.world.date)); } }
        self.world.week += 1;
    }
    fn decide(&mut self) {
        use rayon::prelude::*;
        let actors: Vec<CountryId> = self.world.countries.iter().filter(|c| c.alive() && (!c.played() || self.brain.governs(c))).map(|c| c.id).collect();
        let plans: Vec<Vec<Command>> = actors.par_iter().map(|a| self.brain.choose(&self.world, &self.ctx(), *a, self.candidates(*a))).collect();
        for cmd in plans.into_iter().flatten() { let _ = self.execute(cmd); }
        self.world.minds.taken.clear();
    }
    pub fn would(&self, actor: CountryId, options: Vec<Candidate>) -> Vec<Command> { self.brain.choose(&self.world, &self.ctx(), actor, options) }
    pub fn file(&mut self, d: Decision) {
        self.log.push((self.world.date, Command::new(d.country, Source::System, VERDICT, json!(d))));
        self.keep(d);
    }
    fn keep(&mut self, d: Decision) {
        let (every, kept) = (d.hold.unwrap_or_else(|| self.world.settings.minds.every(&self.data, d.kind)), MindRules::of(&self.data).kept);
        let club = (d.kind == MindKind::Club && d.by == Decider::Model).then(|| self.whip(&d)).flatten();
        let own = (d.kind == MindKind::Person && d.by == Decider::Model).then(|| d.clone());
        if let Some((war, x)) = d.field.strip_prefix("war.").and_then(|n| n.parse::<u32>().ok()).and_then(|n| Some((n, self.world.wars.get(n as usize)?))) { self.world.minds.tolls.insert(war, (d.date, x.losses)); }
        self.world.minds.file(d, every, kept);
        if let Some(d) = own { self.post(&d); }
        if let Some(mut x) = club {
            x.decision = self.world.minds.next - 1;
            self.world.minds.clubs.retain(|y| (y.country, y.bill, y.party) != (x.country, x.bill, x.party));
            self.world.minds.clubs.push(x);
        }
    }
    fn post(&mut self, d: &Decision) {
        let decision = self.world.minds.next - 1;
        let stood = || d.chosen.iter().filter(|c| c.refused.is_none());
        let (Some((what, id)), EntityRef::Person(person)) = (d.field.split_once('.'), d.actor) else { return };
        match what {
            "bill" => {
                let signs = |v: &[Choice]| v.iter().find(|c| c.action == SIGN && c.refused.is_none()).and_then(|c| c.params["sign"].as_bool());
                let (Some(own), Ok(bill)) = (signs(&d.chosen), id.parse::<u32>()) else { return };
                let Some(b) = self.world.country(d.country).politics.bills.iter().find(|b| b.id == bill) else { return };
                let Ok(ops) = crate::laws::validate(&self.world, &self.data, d.country, &meant(d, b)) else { return };
                self.world.minds.pens.retain(|y| (y.country, y.bill) != (d.country, bill));
                self.world.minds.pens.push(Pen { country: d.country, bill, person, ops, signs: own, turned: signs(&d.rules) != Some(own), decision, used: false });
            }
            "war" => {
                let new: Vec<Directive> = stood().filter(|c| c.action == ORDER).filter_map(|c| Some(Directive { sector: c.params["sector"].as_u64()? as u32, side: c.params["side"].as_u64()? as u8, posture: serde_json::from_value(c.params["posture"].clone()).ok()?, decision })).collect();
                self.world.minds.orders.retain(|o| !new.iter().any(|n| (n.sector, n.side) == (o.sector, o.side)));
                self.world.minds.orders.extend(new);
            }
            "act" => {
                let act = stood().find(|c| c.action == ACT).and_then(|c| c.params["act"].as_str()).map(String::from);
                let until = self.world.date.plus(MindRules::of(&self.data).person.stand);
                self.world.minds.stands.insert(person, Resolve { act, until, decision });
            }
            _ => {}
        }
    }
    fn whip(&self, d: &Decision) -> Option<Club> {
        let (bill, party) = d.field.split_once('.')?;
        let (bill, party) = (bill.parse().ok()?, party.parse().ok()?);
        let line = |v: &[Choice]| v.iter().find(|c| c.action == WHIP && c.refused.is_none()).and_then(|c| serde_json::from_value::<Whip>(c.params["line"].clone()).ok());
        let own = line(&d.chosen)?;
        let b = self.world.country(d.country).politics.bills.iter().find(|b| b.id == bill)?;
        let ops = crate::laws::validate(&self.world, &self.data, d.country, &meant(d, b)).ok()?;
        Some(Club { country: d.country, bill, party, ops, line: own, turned: line(&d.rules) != Some(own), decision: 0, used: false })
    }
    pub fn candidates(&self, actor: CountryId) -> Vec<Candidate> { self.systems.iter().flat_map(|s| s.candidates(&self.world, &self.ctx(), actor)).collect() }
    pub fn step(&mut self, _idle: &[CountryId]) -> bool {
        if !self.decided {
            let t = std::time::Instant::now();
            self.decide();
            *self.spent.entry("decisions".into()).or_default() += t.elapsed().as_secs_f64() * 1000.0;
            self.decided = true;
            return false;
        }
        if self.world.week < WEEKS_PER_MONTH { self.step_week(); return false; }
        let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64 + self.world.week as u64, systems: &self.systems };
        for s in self.systems.iter() { let t = std::time::Instant::now(); s.month(&mut self.world, &ctx); *self.spent.entry(format!("{} month", s.id())).or_default() += t.elapsed().as_secs_f64() * 1000.0; if self.paranoid { self.check().unwrap_or_else(|e| panic!("{} {:?}: {e}", s.id(), self.world.date)); } }
        if self.world.date.month() == 12 { for s in self.systems.iter() { s.year(&mut self.world, &ctx); } }
        if self.paranoid { self.check().unwrap_or_else(|e| panic!("{e}")); }
        for c in &mut self.world.countries { c.econ.ledger.close_month(); c.explain.close_month(); crate::why::close(c, self.world.date); }
        self.world.minds.lapse();
        self.record_history();
        self.world.week = 0;
        self.world.date = self.world.date.plus(1);
        self.world.opening = None;
        self.decided = false;
        self.redraw();
        true
    }
    fn redraw(&mut self) {
        while let Some(i) = self.world.territory.queue.iter().position(|h| h.due <= self.world.date) {
            let h = self.world.territory.queue.remove(i);
            let Some(change) = crate::territory::carry(&mut self.world, &mut self.data, h) else { continue };
            let t = std::time::Instant::now();
            let ctx = Ctx { data: &self.data, seed: self.world.seed, tick: self.world.date.0 as u64 * WEEKS_PER_MONTH as u64, systems: &self.systems };
            for s in self.systems.iter() { s.territory(&mut self.world, &ctx, &change); }
            *self.spent.entry("borders".into()).or_default() += t.elapsed().as_secs_f64() * 1000.0;
            if self.paranoid { self.world.borders().and_then(|()| self.check()).unwrap_or_else(|e| panic!("{e}")); }
        }
    }
    pub fn step_month(&mut self, idle: &[CountryId]) { while !self.step(idle) {} }
    pub fn spent(&self) -> &BTreeMap<String, f64> { &self.spent }
    pub fn at_rest(&self) -> bool { !self.decided && self.world.week == 0 }
    pub fn redo(&mut self, cmd: &Command) -> Result<(), String> {
        match cmd.action.as_str() {
            FALLBACK => Ok(()),
            VERDICT => { self.keep(serde_json::from_value(cmd.params.clone()).map_err(|x| x.to_string())?); Ok(()) }
            _ => self.execute(cmd.clone()).map(|_| ()),
        }
    }
    pub fn replay(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, seed: u64, lang: &str, log: &[(Date, Command)], until: Date) -> Result<Self, String> {
        let mut e = Self::new(data, systems, brain, seed, lang);
        let mut it = log.iter().peekable();
        while e.world.date < until {
            while let Some((_, cmd)) = it.next_if(|(d, _)| *d == e.world.date) {
                e.redo(cmd).map_err(|x| format!("replay {}: {x}", cmd.action))?;
            }
            e.step_month(&[]);
        }
        Ok(e)
    }
    fn record_history(&mut self) {
        for c in &mut self.world.countries { for (k, v) in metrics(c) { c.history.entry(k.to_string()).or_default().push(v as f32); } }
    }
    pub fn check(&self) -> Result<(), String> {
        for c in &self.world.countries {
            c.econ.ledger.check().map_err(|e| format!("{} {:?}: {e}", c.iso3, self.world.date))?;
            for (k, v) in metrics(c) { if !v.is_finite() { return Err(format!("{} {k} = {v}", c.iso3)); } }
            if let Some(k) = c.policies.iter().position(|x| !x.is_finite()) { return Err(format!("{} policy {} = {}", c.iso3, self.data.policies[k].id, c.policies[k])); }
            if c.alive() && (c.econ.m.gdp <= 0.0 || c.econ.m.gdp_real <= 0.0) { return Err(format!("{} GDP {} real {}", c.iso3, c.econ.m.gdp, c.econ.m.gdp_real)); }
            let state = [("stability", c.politics.stability), ("legitimacy", c.politics.legitimacy), ("approval", c.politics.approval), ("trust", c.society.trust), ("health", c.society.health), ("education", c.society.education)];
            if let Some((k, v)) = state.iter().find(|x| !x.1.is_finite()) { return Err(format!("{} {k} = {v}", c.iso3)); }
            for r in &c.regions {
                let state = [("damage", r.damage), ("unrest", r.unrest), ("output", r.econ.gdp_y), ("housing", r.econ.housing)];
                if let Some((k, v)) = state.iter().find(|x| !x.1.is_finite()) { return Err(format!("{} region {} {k} = {v}", c.iso3, r.id.0)); }
                if let Some(k) = r.groups.iter().position(|g| ![g.size, g.mood, g.approval, g.radicalism, g.fear].iter().all(|x| x.is_finite())) { return Err(format!("{} region {} group {k}: mood {} approval {} radicalism {} fear {} size {}", c.iso3, r.id.0, r.groups[k].mood, r.groups[k].approval, r.groups[k].radicalism, r.groups[k].fear, r.groups[k].size)); }
            }
            for r in &c.regions { if let Some(x) = r.pop.ages.iter().flatten().find(|x| !x.is_finite() || **x < -1e-9) { return Err(format!("{} region {} age group of {x} thousand", c.iso3, r.id.0)); } }
            for r in &c.regions { if !r.pop.total().is_finite() || r.pop.faith.share.iter().any(|x| !x.is_finite()) { return Err(format!("{} region {} population {} faiths {:?}", c.iso3, r.id.0, r.pop.total(), r.pop.faith.share)); } }
            for r in &c.regions { if let Some(g) = r.econ.stock.iter().position(|x| !x.is_finite() || *x < -1e-6) { return Err(format!("{} region {} stock {} = {}", c.iso3, r.id.0, self.data.goods[g].id, r.econ.stock[g])); } }
        }
        Ok(())
    }
    pub fn query(&self, viewer: Viewer, method: &str, params: &Value) -> Result<Value, String> {
        let (sys, m) = method.split_once('.').ok_or("the method must have the form module.name")?;
        self.systems.iter().filter(|s| s.id() == sys).find_map(|s| s.query(&self.world, &self.ctx(), viewer, m, params)).unwrap_or_else(|| Err(format!("unknown method {method}")))
    }

    pub const EDITOR_ACTIONS: [&'static str; 6] = ["editor.set", "editor.money", "editor.control", "editor.border", "editor.settle", "editor.minds"];
    const OPEN_ACTIONS: [&'static str; 2] = ["editor.control", "editor.minds"];
    fn editor_preview(&self, cmd: &Command) -> Option<Result<Preview, String>> {
        if !Self::EDITOR_ACTIONS.contains(&cmd.action.as_str()) { return None; }
        Some(if cmd.source == Source::Editor || Self::OPEN_ACTIONS.contains(&cmd.action.as_str()) { Ok(Preview::default()) } else { Err("only in editor mode".into()) })
    }
    fn editor_apply(&mut self, cmd: &Command) -> Option<Result<Outcome, String>> {
        let run = |e: &mut Self| -> Result<Outcome, String> {
            match cmd.action.as_str() {
                "editor.set" => e.set_path(cmd.str("path")?, cmd.params.get("value").cloned().unwrap_or(Value::Null))?,
                "editor.money" => {
                    let c = cmd.country(&e.data, "country")?;
                    let (acc, amt) = (crate::ledger::Acc(cmd.num("account")? as u32), cmd.num("amount")?);
                    let econ = &mut e.world.country_mut(c).econ;
                    let l = &mut econ.ledger;
                    econ.x.books.run.decree -= if amt >= 0.0 { l.issue(acc, amt, crate::ledger::Flow::Other) } else { -l.retire(acc, -amt, crate::ledger::Flow::Other) };
                }
                "editor.minds" => {
                    e.world.settings.minds = serde_json::from_value(cmd.params["settings"].clone()).map_err(|x| x.to_string())?;
                    e.world.minds.release();
                    return Ok(Outcome { cause: None, key: "result.editor".into(), args: args! {}, data: Value::Null });
                }
                "editor.settle" => {
                    let now = e.world.date;
                    for h in &mut e.world.territory.queue { h.due = now; }
                    e.redraw();
                }
                "editor.border" => {
                    let list: Vec<RegionId> = cmd.params["regions"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(|k| e.data.find_region(k).or(match k.parse() { Ok(EntityRef::Region(r)) if r.i() < e.data.regions.len() => Some(r), _ => None }).ok_or(format!("unknown region {k}"))).collect::<Result<_, _>>()?;
                    let from = list.first().map(|r| e.world.owner(*r)).ok_or("name the regions")?;
                    let to = if cmd.params.get("country").is_some_and(|v| !v.is_null()) { Some(cmd.country(&e.data, "country")?) } else { None };
                    if to == Some(from) || to.is_none() && list.len() >= e.world.country(from).regions.len() { return Err("the border cannot be moved like this".into()); }
                    let cause = e.world.cause(None, "cause.editor", args! {}, true);
                    let (id, due) = (e.world.territory.id(), e.world.date);
                    let pick = |k: &str| cmd.str(k).ok().map(str::to_string);
                    e.world.territory.queue.push(Handover { id, kind: pick("kind").and_then(|k| Passing::parse(&k)).unwrap_or(if to.is_none() { Passing::Secession } else { Passing::Cession }), basis: pick("basis").and_then(|k| Basis::parse(&k)).unwrap_or(Basis::Treaty), from, to, state: pick("state"), regions: list, by: None, debt: cmd.opt_num("debt", 1.0), coin: pick("coin").and_then(|k| Coin::parse(&k)).unwrap_or_default(), army: cmd.opt_num("army", 1.0), regime: None, support: cmd.opt_num("support", 0.6), price: 0.0, due, cause });
                }
                _ => {
                    let c = cmd.country(&e.data, "country")?;
                    e.world.country_mut(c).controller = serde_json::from_value(cmd.params["controller"].clone()).map_err(|x| x.to_string())?;
                }
            }
            let cause = e.world.cause(None, "cause.editor", args! {}, true);
            Ok(Outcome::ok("result.editor", cause))
        };
        if !Self::EDITOR_ACTIONS.contains(&cmd.action.as_str()) { return None; }
        Some(run(self))
    }
    fn set_path(&mut self, path: &str, value: Value) -> Result<(), String> {
        if path.contains("ledger") || path.ends_with("/acc") { return Err("balances are changed with editor.money".into()); }
        let parts: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
        fn edit<T: Serialize + serde::de::DeserializeOwned>(t: &mut T, rest: &[&str], value: Value) -> Result<(), String> {
            let mut v = serde_json::to_value(&*t).map_err(|e| e.to_string())?;
            let slot = v.pointer_mut(&format!("/{}", rest.join("/"))).ok_or("no such field")?;
            *slot = value;
            *t = serde_json::from_value(v).map_err(|e| format!("wrong value: {e}"))?;
            Ok(())
        }
        let ix = |s: Option<&&str>, n: usize| s.and_then(|x| x.parse::<usize>().ok()).filter(|i| *i < n).ok_or("wrong index".to_string());
        match parts.first() {
            Some(&"countries") => {
                let i = ix(parts.get(1), self.world.countries.len())?;
                let c = &mut self.world.countries[i];
                match (parts.get(2), parts.len()) {
                    (Some(&"regions"), n) if n > 4 => { let r = ix(parts.get(3), c.regions.len())?; edit(&mut c.regions[r], &parts[4..], value) }
                    (Some(&"firms"), n) if n > 4 => { let r = ix(parts.get(3), c.firms.len())?; edit(&mut c.firms[r], &parts[4..], value) }
                    (Some(&"politics"), n) if n > 3 => edit(&mut c.politics, &parts[3..], value),
                    (Some(&"society"), n) if n > 3 => edit(&mut c.society, &parts[3..], value),
                    (Some(&"military"), n) if n > 3 => edit(&mut c.military, &parts[3..], value),
                    (Some(&"services"), n) if n > 3 => edit(&mut c.services, &parts[3..], value),
                    (Some(&"policies"), 4) => { let p = ix(parts.get(3), c.policies.len())?; c.policies[p] = value.as_f64().ok_or("expected a number")?; Ok(()) }
                    (Some(&"econ"), n) if n > 4 && parts[3] == "m" => edit(&mut c.econ.m, &parts[4..], value),
                    _ => Err("this field cannot be edited".into()),
                }
            }
            Some(&"people") if parts.len() > 2 => { let i = ix(parts.get(1), self.world.people.len())?; edit(&mut self.world.people[i], &parts[2..], value) }
            Some(&"diplomacy") if parts.len() > 1 => edit(&mut self.world.diplomacy, &parts[1..], value),
            Some(&"crypto") if parts.len() > 1 => edit(&mut self.world.crypto, &parts[1..], value),
            Some(&"network") if parts.len() > 1 => edit(&mut self.world.network, &parts[1..], value),
            _ => Err("this field cannot be edited".into()),
        }
    }

    pub fn save(&self) -> Result<Vec<u8>, String> { Self::pack(&self.raw()?) }
    pub fn pack(raw: &[u8]) -> Result<Vec<u8>, String> { zstd::encode_all(raw, 3).map_err(|e| e.to_string()) }
    pub fn raw(&self) -> Result<Vec<u8>, String> {
        #[derive(Serialize)]
        struct SaveRef<'a> { version: u32, regions: Vec<&'a str>, world: &'a World, log: &'a [(Date, Command)] }
        rmp_serde::to_vec_named(&SaveRef { version: SAVE_VERSION, regions: self.data.regions.iter().map(|r| r.id.as_str()).collect(), world: &self.world, log: &self.log }).map_err(|e| e.to_string())
    }
    pub fn load(data: Arc<GameData>, systems: Vec<Box<dyn System>>, brain: Box<dyn Brain>, bytes: &[u8]) -> Result<Self, String> {
        let raw = zstd::decode_all(bytes).map_err(|e| format!("damaged save: {e}"))?;
        let mut s: Save = rmp_serde::from_slice(&raw).map_err(|e| format!("damaged save: {e}"))?;
        if s.version != SAVE_VERSION { return Err(format!("the save has version {}, the game supports {SAVE_VERSION}", s.version)); }
        let mut data = data;
        crate::territory::restore(&s.world, &mut data);
        let same = if s.regions.is_empty() { s.world.region_loc.len() == data.regions.len() } else { s.regions.iter().eq(data.regions.iter().map(|r| &r.id)) };
        if !same { return Err("this game was saved on another map of the world, with other regions, and cannot be played on this one; open it in the version of the game it was saved in or begin a new game".into()); }
        if s.world.countries.len() != data.countries.len() || s.world.region_loc.len() != data.regions.len() { return Err("the save was made with a different version of the world data".into()); }
        s.world.ties.reindex();
        for e in s.world.events.iter_mut().filter(|e| matches!(e.key.as_str(), "sanctions" | "sanctions_lifted")) { let part = if e.key == "sanctions" { "why" } else { "end" }; e.args.entry("why".into()).or_insert_with(|| json!(format!("#sanction.{part}.own"))); }
        for c in &mut s.world.countries {
            if !c.bureaus.ready { c.bureaus = Bureaus::seed(&data, &data.countries[c.id.i()]); }
            for p in data.policies.iter().skip(c.policies.len()) {
                c.policies.push(p.default);
                c.econ.x.policy_prev.push(p.default);
                c.econ.x.policy_cause.push(None);
            }
        }
        Ok(Self::assemble(data, systems, brain, s.world, s.log))
    }
    pub fn fingerprint(&self) -> u64 {
        let raw = rmp_serde::to_vec(&self.world).unwrap_or_default();
        raw.chunks(8).fold(0, |h, c| rng::mix(h ^ c.iter().fold(0u64, |a, b| (a << 8) | *b as u64)))
    }
    pub fn status(&self) -> Value { json!({"year": self.world.date.year(), "month": self.world.date.month(), "edited": self.world.settings.edited, "seed": self.world.seed, "borders": self.world.territory.stamp}) }
}
