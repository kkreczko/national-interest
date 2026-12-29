use ni_core::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

pub struct Watch { pub at: Vec<CountryId>, policies: Vec<&'static str>, institution: Option<&'static str>, last: BTreeMap<CountryId, Mark>, pub broken: BTreeMap<String, (i32, String)> }
#[derive(Clone)]
struct Mark { values: Vec<f64>, setup: Option<Setup>, frozen: bool, tool: f64, laws: Vec<CauseId> }

pub fn play(e: &mut Engine, at: &[&str], limits: &[&str]) {
    for k in at {
        let me = e.data.find_country(k).unwrap();
        let hand = ni_server::game::control(&e.data, me, &Controller::Player { player: 0 });
        e.execute(hand).unwrap();
        let mut set = |action: &str, params: Value| { e.execute(Command::new(me, Source::Player, action, params)).unwrap(); };
        set("cabinet.all", json!({"rein": "run"}));
        for lever in limits { set("cabinet.limit", json!({"lever": lever, "bound": "forbid"})); }
    }
}

pub fn quiet(e: &mut Engine, at: &[&str]) {
    for k in at { let c = e.data.find_country(k).unwrap(); for q in &mut e.world.country_mut(c).politics.parties { q.initiative = 0.0; } }
}

impl Watch {
    pub fn new(e: &Engine, at: &[&str], policies: &[&'static str], institution: Option<&'static str>) -> Watch {
        let mut w = Watch { at: at.iter().map(|k| e.data.find_country(k).unwrap()).collect(), policies: policies.to_vec(), institution, last: BTreeMap::new(), broken: BTreeMap::new() };
        for c in w.at.clone() { let m = w.mark(e, c); w.last.insert(c, m); }
        w
    }
    fn mark(&self, e: &Engine, c: CountryId) -> Mark {
        let co = e.world.country(c);
        Mark { values: self.policies.iter().map(|k| co.policy(e.data.policy(k))).collect(), setup: self.institution.map(|k| co.institutions.list[k].now), frozen: co.bureaus.freeze.is_some(), tool: co.society.ills.body.tools[4], laws: co.politics.laws.iter().map(|l| l.cause).collect() }
    }
    pub fn look(&mut self, e: &Engine, month: i32, phased: &BTreeMap<CountryId, Vec<String>>) {
        for c in self.at.clone() {
            let (old, new, co) = (self.last[&c].clone(), self.mark(e, c), e.world.country(c));
            let mine = |op: &LawOp| match op { LawOp::SetPolicy { policy, .. } => self.policies.contains(&policy.as_str()), LawOp::Institution { institution, .. } => self.institution == Some(institution.as_str()), _ => false };
            let mut why: Vec<String> = co.politics.laws.iter().filter(|l| !old.laws.contains(&l.cause) && l.ops.iter().any(mine)).map(|l| format!("{}{}", if l.decree { "decree: " } else { "law: " }, l.title)).collect();
            for (i, k) in self.policies.iter().enumerate() {
                if (new.values[i] - old.values[i]).abs() > 1e-9 && !phased[&c].iter().any(|x| x == k) { why.push(format!("{k} {:.4} to {:.4}", old.values[i], new.values[i])); }
            }
            if new.setup != old.setup { why.push(format!("institution {:?} to {:?}", old.setup, new.setup)); }
            if self.policies.contains(&"public_wages") && new.frozen != old.frozen { why.push("freeze of pay".into()); }
            if self.policies.contains(&"public_wages") && (new.tool - old.tool).abs() > 1e-9 { why.push(format!("medical pay {:.3} to {:.3}", old.tool, new.tool)); }
            if !why.is_empty() { self.broken.entry(e.data.countries[c.i()].iso3.clone()).or_insert((month, why.join("; "))); }
            self.last.insert(c, new);
        }
    }
    pub fn phased(&self, e: &Engine) -> BTreeMap<CountryId, Vec<String>> { self.at.iter().map(|c| (*c, { let co = e.world.country(*c); let steps = co.politics.delivery.list.iter().flat_map(|r| &r.steps).filter_map(|s| match s { RollStep::Policy { policy, .. } => Some(policy.clone()), _ => None }); co.institutions.phases.iter().map(|p| p.policy.clone()).chain(steps).collect() })).collect() }
    pub fn clean(&self, iso: &str, months: i32) -> i32 { self.broken.get(iso).map_or(months, |b| b.0 - 1) }
}

pub fn choose(at: &[&str], seeds: &[u64], least: i32, clean: impl Fn(usize, &str) -> (i32, String)) -> (BTreeMap<String, Vec<(usize, i32)>>, bool) {
    let mut out: BTreeMap<String, Vec<(usize, i32)>> = BTreeMap::new();
    let mut more = false;
    for k in at {
        let list = out.entry(k.to_string()).or_default();
        for (i, seed) in seeds.iter().enumerate() {
            if list.len() == 3 { break; }
            let (month, why) = clean(i, k);
            println!("{k} seed {seed}: clean for {month} months{}{}", if why.is_empty() { "" } else { "; then " }, why);
            if month >= least { list.push((i, month)); } else { println!("{k} seed {seed}: set aside"); }
        }
        more |= list.len() < 3;
    }
    (out, more)
}
