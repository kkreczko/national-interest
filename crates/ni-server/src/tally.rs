use crate::game::{Game, Mode};
use ni_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SERIES: u32 = 1;
const LONGEST: usize = 600;

pub const SECTIONS: [(&str, &[&str]); 8] = [
    ("time", &["time", "turns", "ruled", "opposition"]),
    ("law", &["own_words", "bills", "bills_passed", "bills_rejected", "bills_amended", "bills_vetoed", "vetoes_overridden", "laws_struck", "decrees", "decrees_struck"]),
    ("cabinet", &["cabinets_formed", "cabinets_fallen", "partners_joined", "partners_left", "elections_won", "elections_lost", "appointed", "dismissed", "resigned", "decided"]),
    ("people", &["talks", "words", "bribes_offered", "bribes_taken", "bribes_refused", "bribes_reported", "operations", "operations_done", "operations_failed", "operations_exposed"]),
    ("world", &["treaties_signed", "treaties_broken", "treaties_betrayed", "treaties_expired", "ultimatums_sent", "ultimatums_obeyed", "bluffs_called", "ultimatums_received", "ultimatums_yielded"]),
    ("war", &["wars_begun", "wars_suffered", "wars_joined", "wars_won", "wars_lost", "wars_settled", "dead_ours", "dead_theirs", "dead_civilians"]),
    ("trouble", &["crises", "disasters", "coups", "revolutions"]),
    ("tools", &["interventions", "experiments"]),
];
pub const SHARED: [&str; 5] = ["bills", "decrees", "appointed", "dismissed", "operations"];
pub const RECORDS: [(&str, &str, bool); 8] = [("longest_rule", "months", true), ("highest_approval", "percent", true), ("lowest_approval", "percent", false), ("deepest_slump", "percent", false), ("longest_boom", "months", true), ("largest_majority", "percent", true), ("richest_end", "dollars", true), ("poorest_end", "dollars", false)];
pub const FIRSTS: [&str; 23] = ["own_words", "bills_passed", "bills_vetoed", "laws_struck", "decrees", "decrees_struck", "cabinets_formed", "cabinets_fallen", "elections_won", "elections_lost", "bribes_offered", "bribes_taken", "operations", "operations_exposed", "treaties_signed", "ultimatums_sent", "ultimatums_received", "wars_begun", "wars_suffered", "wars_won", "wars_lost", "crises", "coups"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moment { pub date: Date, #[serde(default, skip_serializing_if = "Option::is_none")] pub at: Option<u64> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Peak { pub value: f64, pub date: Date }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fight { pub side: usize, pub base: [f64; 3], pub dead: [f64; 3], pub end: String }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tally {
    pub country: Option<CountryId>, pub since: Date, pub late: bool, pub away: bool, pub party: Option<u8>,
    pub events: usize, pub orders: usize, pub deed: u32, pub operations: usize, pub months: usize,
    pub run: u32, pub boom: u32, pub wealth: f64,
    pub counts: BTreeMap<String, f64>, pub ministers: BTreeMap<String, f64>,
    pub firsts: BTreeMap<String, Moment>, pub peaks: BTreeMap<String, Peak>,
    pub wars: BTreeMap<usize, Fight>,
}

fn side(x: &War, c: CountryId) -> Option<usize> { if x.attackers.contains(&c) { Some(0) } else if x.defenders.contains(&c) { Some(1) } else { None } }
fn entity(e: &Event, k: &str) -> Option<EntityRef> { e.args.get(k).and_then(|v| serde_json::from_value(v.clone()).ok()) }
fn is(e: &Event, k: &str, c: CountryId) -> bool { entity(e, k) == Some(EntityRef::Country(c)) }
fn operation(action: &str) -> bool { action.strip_prefix("people.").is_some_and(|k| ni_people::ops::KINDS.contains(&k)) }
fn shared(action: &str) -> Option<&'static str> {
    Some(match action { "politics.bill" => "bills", "politics.decree" => "decrees", "politics.appoint" => "appointed", "politics.dismiss" => "dismissed", x if operation(x) => "operations", _ => return None })
}

impl Tally {
    pub fn begin(e: &Engine, country: Option<CountryId>) -> Self {
        let w = &e.world;
        let mut t = Tally { country, since: w.date, events: w.events.len(), orders: e.log.len(), operations: w.ops.len(), ..Default::default() };
        if let Some(c) = country { let c = w.country(c); t.months = c.history.get("approval").map_or(0, Vec::len); t.deed = c.politics.cabinet.next; t.party = c.politics.tenure.mine; }
        t.enlist(w, true);
        t
    }
    fn recover(e: &Engine, country: Option<CountryId>) -> Self {
        let w = &e.world;
        let mut t = Self::begin(e, country);
        t.late = true;
        let Some(c) = country else { return t };
        let first = e.log.iter().position(|x| x.1.action == "editor.control" && x.1.params["country"] == json!(e.data.countries[c.i()].iso3));
        t.orders = first.unwrap_or(0);
        t.since = first.map_or(w.settings.start, |i| e.log[i].0);
        t.events = w.events.partition_point(|x| x.date < t.since);
        t.operations = w.ops.iter().position(|o| o.started >= t.since).unwrap_or(w.ops.len());
        t.months = (t.since.0 - w.settings.start.0).max(0) as usize + 1;
        t.deed = w.country(c).politics.cabinet.deeds.first().map_or(t.deed, |d| d.id);
        t.wars.clear();
        t.party = None;
        t
    }
    pub fn of(g: &Game, extra: &BTreeMap<String, f64>) -> Self {
        let me = g.meta.players.first().and_then(|p| p.country);
        let mut t = g.meta.tally.clone().unwrap_or_else(|| Self::recover(&g.engine, me));
        t.absorb(&g.engine, me, extra, None);
        t
    }
    pub fn months(&self) -> f64 { self.get("ruled") }
    pub fn get(&self, k: &str) -> f64 { self.counts.get(k).copied().unwrap_or(0.0) }
    pub fn add(&mut self, k: &str, n: f64, date: Date, now: Option<u64>) {
        if n <= 0.0 { return; }
        *self.counts.entry(k.into()).or_default() += n;
        self.firsts.entry(k.into()).or_insert(Moment { date, at: now });
    }
    fn peak(&mut self, k: &str, value: f64, date: Date) {
        let up = RECORDS.iter().find(|x| x.0 == k).is_none_or(|x| x.2);
        if self.peaks.get(k).is_none_or(|p| if up { value > p.value } else { value < p.value }) { self.peaks.insert(k.into(), Peak { value, date }); }
    }

    pub fn absorb(&mut self, e: &Engine, me: Option<CountryId>, extra: &BTreeMap<String, f64>, now: Option<u64>) {
        let w = &e.world;
        for (k, n) in extra { self.add(k, *n, w.date, now); }
        for (date, x) in &e.log[self.orders.min(e.log.len())..] { self.order(x, me, *date, now); }
        self.orders = e.log.len();
        if me != self.country { self.moved(w, me); }
        let Some(c) = me else { self.events = w.events.len(); return };
        let co = w.country(c);
        let held = co.played();
        let acting = held && !self.away;
        for x in &w.events[self.events.min(w.events.len())..] { if x.countries.contains(&c) { self.event(w, x, c, acting, now); } }
        self.enlist(w, false);
        self.finish(w, c, now);
        self.events = w.events.len();
        for o in &w.ops[self.operations.min(w.ops.len())..] { if o.actor == c && acting { self.add("operations", 1.0, o.started, now); } }
        self.operations = w.ops.len();
        let b = &co.politics.cabinet;
        let first = self.deed;
        for d in b.deeds.iter().filter(|d| d.id >= first && d.by != "leader") {
            *self.ministers.entry("decided".into()).or_default() += 1.0;
            self.add("decided", 1.0, d.date, now);
            if let Some(k) = shared(&d.action) { *self.ministers.entry(k.into()).or_default() += 1.0; }
        }
        self.deed = self.deed.max(b.next);
        self.talked(w, c, now);
        self.sample(w, co, held, now);
        self.away = !held;
        self.party = co.politics.tenure.mine;
    }
    fn moved(&mut self, w: &World, me: Option<CountryId>) {
        self.country = me;
        self.wars.retain(|_, x| !x.end.is_empty());
        self.party = None;
        if let Some(c) = me { let c = w.country(c); self.months = c.history.get("approval").map_or(0, Vec::len); self.deed = c.politics.cabinet.next; self.enlist(w, true); }
    }
    fn order(&mut self, x: &Command, me: Option<CountryId>, date: Date, now: Option<u64>) {
        if x.source == Source::Editor && x.action.starts_with("god.") { self.add("interventions", 1.0, date, now); }
        if x.source != Source::Player || Some(x.actor) != me { return; }
        match x.action.as_str() {
            "politics.bill" | "politics.decree" if x.params["text"].as_str().is_some_and(|t| !t.trim().is_empty()) => self.add("own_words", 1.0, date, now),
            "cabinet.decide" | "cabinet.answer" => self.add("decided", 1.0, date, now),
            "people.take_offer" => self.add("bribes_taken", 1.0, date, now),
            "people.refuse_offer" => self.add("bribes_refused", 1.0, date, now),
            _ => {}
        }
    }
    fn event(&mut self, w: &World, e: &Event, c: CountryId, acting: bool, now: Option<u64>) {
        let home = e.countries.first() == Some(&c);
        let own = home && acting;
        let k = match e.key.as_str() {
            "politics.bill_government" if own => "bills",
            "politics.decree" | "politics.decree_bypass" if own => "decrees",
            "politics.appointment" if own => "appointed",
            "politics.dismissal" if own => "dismissed",
            "politics.law_passed" if home => "bills_passed",
            "politics.veto_overridden" if home => { self.add("vetoes_overridden", 1.0, e.date, now); "bills_passed" }
            "politics.law_rejected" | "politics.law_blocked" if home => "bills_rejected",
            "politics.law_vetoed" | "politics.veto_accepted" if home => "bills_vetoed",
            "politics.bill_amended" if own => "bills_amended",
            "politics.court_struck" if home => if w.country(c).politics.laws.iter().any(|l| Some(l.cause) == e.cause && l.decree) { "decrees_struck" } else { "laws_struck" },
            "politics.government_new" if home => "cabinets_formed",
            "politics.government_fall" if home => "cabinets_fallen",
            "politics.coalition_join" if own => "partners_joined",
            "politics.coalition_exit" if own => "partners_left",
            "politics.election" | "politics.election_president" if home => {
                let won = entity(e, if e.key == "politics.election" { "winner" } else { "party" });
                match (won, self.party) { (Some(EntityRef::Party(_, i)), Some(m)) => if i == m { "elections_won" } else { "elections_lost" }, _ => return }
            }
            "cabinet.resigned" if own => "resigned",
            "people.resigned" | "people.resigned_personal" if own && e.args.get("office").and_then(Value::as_str).is_some_and(|o| o != "#post.none") => "resigned",
            "people.interest_offer" if own => "bribes_offered",
            "people.interest_reported" if own => "bribes_reported",
            "people.op_success" if own => "operations_done",
            "people.op_failure" if own => "operations_failed",
            "people.op_exposed" | "people.op_intercepted" | "people.plan_leaked" | "people.plan_intercepted" if acting && e.entities.first() == Some(&EntityRef::Country(c)) => "operations_exposed",
            "treaty_signed" | "treaty_in_force" if acting => "treaties_signed",
            "treaty_broken" => if is(e, "a", c) { if !acting { return; } "treaties_broken" } else { "treaties_betrayed" },
            "treaty_expired" => "treaties_expired",
            "ultimatum" => if is(e, "from", c) { if !acting { return; } "ultimatums_sent" } else { "ultimatums_received" },
            "threat_obeyed" => if is(e, "from", c) { "ultimatums_obeyed" } else { "ultimatums_yielded" },
            "bluff_called" if is(e, "from", c) => "bluffs_called",
            "war_declared" => if is(e, "from", c) { if !acting { return; } "wars_begun" } else { "wars_suffered" },
            "war_joined" if is(e, "country", c) => "wars_joined",
            "politics.coup" if home => "coups",
            "politics.revolution" if home => "revolutions",
            x if home && x.starts_with("crisis.") && x.ends_with(".start") => "crises",
            x if home && x.starts_with("climate.start.") => "disasters",
            _ => return,
        };
        self.add(k, 1.0, e.date, now);
    }
    fn enlist(&mut self, w: &World, fresh: bool) {
        let Some(c) = self.country else { return };
        for (i, x) in w.wars.iter().enumerate() {
            let known = self.wars.contains_key(&i);
            if !known && x.until.is_some_and(|u| fresh || u < self.since) { continue; }
            let Some(s) = side(x, c) else { continue };
            let now = [x.losses[s], x.losses[1 - s], x.civilian];
            let before = fresh || x.since < self.since;
            let f = self.wars.entry(i).or_insert_with(|| Fight { side: s, base: if before { now } else { [0.0; 3] }, ..Default::default() });
            for k in 0..3 { f.dead[k] = (now[k] - f.base[k]).max(0.0); }
        }
    }
    fn finish(&mut self, w: &World, c: CountryId, now: Option<u64>) {
        let ended: Vec<usize> = self.wars.iter().filter(|x| x.1.end.is_empty()).map(|x| *x.0).filter(|i| w.wars.get(*i).is_some_and(|x| x.until.is_some() || side(x, c).is_none())).collect();
        for i in ended {
            let x = &w.wars[i];
            let s = self.wars[&i].side;
            let carried = side(x, c).is_none() && w.wars.iter().enumerate().any(|(n, y)| n > i && y.until.is_none() && y.since == x.since && side(y, c).is_some());
            let winner = w.events[self.events.min(w.events.len())..].iter().rev().filter(|e| e.key == "peace" && Some(e.date) == x.until).find(|e| ["a", "b"].iter().all(|k| matches!(entity(e, k), Some(EntityRef::Country(y)) if side(x, y).is_some()))).and_then(|e| w.causes.get(e.cause?.i())?.actor).and_then(|y| side(x, y));
            let end = if carried { "carried" } else if side(x, c).is_none() || matches!(x.outcome.as_deref(), None | Some("white" | "status_quo")) { "wars_settled" } else { match winner { Some(y) if y == s => "wars_won", Some(_) => "wars_lost", None => "wars_settled" } };
            if let Some(f) = self.wars.get_mut(&i) { f.end = end.into(); }
            if end != "carried" { self.add(end, 1.0, x.until.unwrap_or(w.date), now); }
        }
        for (k, name) in ["dead_ours", "dead_theirs", "dead_civilians"].into_iter().enumerate() {
            let n: f64 = self.wars.values().map(|f| f.dead[k]).sum::<f64>();
            let n = n.round();
            self.reach(name, n, w.date, now);
        }
    }
    fn reach(&mut self, k: &str, n: f64, date: Date, now: Option<u64>) { let more = n - self.get(k); self.add(k, more, date, now); }
    fn talked(&mut self, w: &World, c: CountryId, now: Option<u64>) {
        let (mut talks, mut words) = (0, 0);
        for t in w.talks.iter().filter(|t| t.country == c) {
            let said: usize = t.lines.iter().filter(|l| l.player && l.date >= self.since).map(|l| l.text.split_whitespace().count()).sum();
            if said > 0 { talks += 1; words += said; }
        }
        self.reach("talks", talks as f64, w.date, now);
        self.reach("words", words as f64, w.date, now);
    }
    fn sample(&mut self, w: &World, co: &Country, held: bool, now: Option<u64>) {
        let past = |k: &str| co.history.get(k).map(Vec::as_slice).unwrap_or_default();
        let (approval, growth) = (past("approval"), past("growth"));
        for i in self.months..approval.len() {
            let date = w.settings.start.plus(i as i32);
            if !held { self.run = 0; self.boom = 0; self.add("opposition", 1.0, date, now); continue; }
            self.add("ruled", 1.0, date, now);
            self.run += 1;
            self.peak("longest_rule", f64::from(self.run), date);
            self.peak("highest_approval", f64::from(approval[i]), date);
            self.peak("lowest_approval", f64::from(approval[i]), date);
            let Some(g) = growth.get(i) else { continue };
            if *g < 0.0 { self.peak("deepest_slump", f64::from(*g), date); }
            self.boom = if *g > 0.0 { self.boom + 1 } else { 0 };
            if self.boom > 0 { self.peak("longest_boom", f64::from(self.boom), date); }
        }
        self.months = self.months.max(approval.len());
        if !held { return; }
        let p = &co.politics;
        if p.regime.democratic() && p.seats_total > 0 { self.peak("largest_majority", f64::from(p.coalition_seats()) / f64::from(p.seats_total), w.date); }
        self.wealth = co.econ.m.gdp / co.econ.m.fx.max(1e-9) / co.population().max(1e-9) * 1000.0;
    }
}

pub fn series(g: &Game, t: &Tally) -> Value {
    let Some(c) = t.country else { return Value::Null };
    let w = &g.engine.world;
    let from = (t.since.0 - w.settings.start.0).max(0) as usize;
    let read = |k: &str| -> Vec<f64> { w.country(c).history.get(k).map(|v| v.iter().skip(from).map(|x| f64::from(*x)).collect()).unwrap_or_default() };
    packed(t.since, &[("approval", read("approval")), ("growth", read("growth"))])
}
pub fn packed(start: Date, list: &[(&str, Vec<f64>)]) -> Value {
    let most = list.iter().map(|x| x.1.len()).max().unwrap_or(0);
    let step = most.div_ceil(LONGEST).max(1);
    let thin = |v: &Vec<f64>| -> Vec<f64> { v.chunks(step).map(|x| (x.iter().sum::<f64>() / x.len() as f64 * 1e4).round() / 1e4).collect() };
    json!({"version": SERIES, "start": start, "step": step, "lines": list.iter().map(|(k, v)| (k.to_string(), json!(thin(v)))).collect::<serde_json::Map<_, _>>()})
}

fn unit(k: &str) -> &'static str { match k { "time" => "hours", "ruled" | "opposition" => "months", _ => "number" } }
pub fn row(d: &GameData, lang: &str, k: &str, counts: &BTreeMap<String, f64>, ministers: &BTreeMap<String, f64>) -> Value {
    let raw = counts.get(k).copied().unwrap_or(0.0);
    let mut v = json!({"id": k, "name": d.text(lang, &format!("tally.{k}")), "about": d.text(lang, &format!("concept.tally.{k}.about")), "unit": unit(k), "value": if k == "time" { raw / 3600.0 } else { raw }});
    if k == "decided" || SHARED.contains(&k) { let m = ministers.get(k).copied().unwrap_or(0.0).min(raw); v["by_hand"] = json!(raw - m); v["by_ministers"] = json!(m); }
    v
}
pub fn sections(d: &GameData, lang: &str, counts: &BTreeMap<String, f64>, ministers: &BTreeMap<String, f64>) -> Value {
    json!(SECTIONS.iter().map(|(id, rows)| json!({"id": id, "name": d.text(lang, &format!("annals.{id}")), "rows": rows.iter().map(|k| row(d, lang, k, counts, ministers)).collect::<Vec<_>>()})).collect::<Vec<_>>())
}
pub fn record(d: &GameData, lang: &str, k: &str, p: Peak) -> Value {
    json!({"id": k, "name": d.text(lang, &format!("tally.{k}")), "about": d.text(lang, &format!("concept.tally.{k}.about")), "unit": RECORDS.iter().find(|x| x.0 == k).map_or("number", |x| x.1), "value": p.value, "date": p.date})
}
fn peaks(t: &Tally, now: Date) -> Vec<(&'static str, Peak)> {
    RECORDS.iter().filter(|x| !x.0.ends_with("_end")).filter_map(|x| t.peaks.get(x.0).map(|p| (x.0, *p))).chain((t.wealth > 0.0).then_some(("richest_end", Peak { value: t.wealth, date: now }))).collect()
}

pub fn view(g: &Game, extra: &BTreeMap<String, f64>) -> Value {
    let (d, lang, t) = (&*g.engine.data, g.meta.lang.as_str(), Tally::of(g, extra));
    let now = g.engine.world.date;
    let records: Vec<Value> = peaks(&t, now).into_iter().map(|(k, p)| { let mut v = record(d, lang, k, p); if k == "richest_end" { v["id"] = json!("wealth_now"); v["name"] = json!(d.text(lang, "tally.wealth_now")); v["about"] = json!(d.text(lang, "concept.tally.wealth_now.about")); } v }).collect();
    let firsts: Vec<Value> = FIRSTS.iter().filter_map(|k| t.firsts.get(*k).map(|m| json!({"id": k, "name": d.text(lang, &format!("tally.{k}")), "date": m.date, "at": m.at}))).collect();
    json!({"country": t.country, "mode": g.meta.mode, "since": t.since, "date": now, "late": t.late, "sections": sections(d, lang, &t.counts, &t.ministers), "records": records, "firsts": firsts, "series": series(g, &t)})
}

pub fn card(g: &Game, id: &str, c: CountryId, lang: &str) -> Option<(Card, &'static str)> {
    if g.meta.mode != Mode::Play && g.meta.players.first().and_then(|p| p.country) != Some(c) { return None; }
    let t = Tally::of(g, &BTreeMap::new());
    if t.country != Some(c) { return None; }
    let now = g.engine.world.date;
    if let Some((_, unit, _)) = RECORDS.iter().find(|x| x.0 == id) {
        let p = if id.ends_with("_end") { Peak { value: t.wealth, date: now } } else { *t.peaks.get(id)? };
        return Some((Card::of(p.value).told("#annals.set_on", month(&g.engine.data, lang, p.date), ""), unit));
    }
    if id == "wealth_now" { return Some((Card::of(t.wealth), "dollars")); }
    let n = t.get(id);
    let mut x = Card::of(if id == "time" { n / 3600.0 } else { n });
    if id == "decided" || SHARED.contains(&id) { let m = t.ministers.get(id).copied().unwrap_or(0.0).min(n); x = x.part("#annals.by_hand", n - m, "").part("#annals.by_ministers", m, ""); }
    if let Some(m) = t.firsts.get(id) { x = x.told("#annals.first_time", month(&g.engine.data, lang, m.date), ""); }
    Some((x, unit(id)))
}
fn month(d: &GameData, lang: &str, x: Date) -> String { d.text(lang, "annals.month").replace("{m}", &format!("{:02}", x.month())).replace("{y}", &x.year().to_string()) }
