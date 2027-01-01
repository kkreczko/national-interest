use super::format::{Beside, Lesson, Span, Task, Unit, case, month, shelf};
use crate::{game::{Game, Meta, Mode, Player, Shared, control, usual}, lab, probe};
use ni_core::prelude::*;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

const LINKS: usize = 6;

pub struct Desk {
    pub lesson: Lesson, pub at: usize, pub packed: Vec<u8>, pub since: Date, pub began: Date,
    pub chosen: Option<String>, pub deeds: Vec<lab::Step>, pub ran: bool, pub result: Option<String>,
    pub early: (String, Option<lab::Report>), pub closed: BTreeMap<String, String>,
    pub track: BTreeMap<String, Vec<f64>>, pub noted: bool,
}

impl Desk {
    fn task(&self) -> Task { let mut t = self.lesson.tasks[self.at].clone(); t.choices.retain(|c| !self.closed.contains_key(&c.id)); t }
}

fn folder(s: &Shared) -> PathBuf { s.saves.with_file_name("lessons") }
fn keys(l: &Lesson) -> Vec<String> { let mut v: Vec<String> = l.tasks.iter().flat_map(|t| t.figures.iter().map(|f| f.key.clone())).collect(); v.sort(); v.dedup(); v }
fn holder(l: &Lesson, d: &GameData) -> Result<CountryId, String> { d.find_country(&l.country).ok_or(format!("unknown country {}", l.country)) }
fn figures(e: &Engine, c: CountryId, want: &[String]) -> BTreeMap<String, f64> {
    let own: BTreeMap<String, f64> = ni_core::engine::metrics(e.world.country(c)).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let rest: Vec<String> = want.iter().filter(|k| !own.contains_key(*k)).cloned().collect();
    let mut out = probe::pick(e, c, &rest);
    for k in want { if let Some(v) = own.get(k) { out.insert(k.clone(), *v); } }
    out
}

pub fn prepare(l: &Lesson, data: Arc<GameData>, lang: &str, mut tell: impl FnMut(&Engine, u32, u32)) -> Result<Engine, String> {
    let (systems, brain) = crate::chosen(&l.awake)?;
    let mut e = Engine::new(data, systems, brain, l.seed, lang);
    let home = Some(l.country.clone());
    for m in 0..=l.warm {
        for s in l.setup.iter().filter(|s| s.after == m) { lab::perform(&mut e, &lab::Step { country: s.country.clone().or(home.clone()), ..s.clone() }).map_err(|x| format!("the world of the lesson could not be prepared: {}: {x}", s.action))?; }
        if m < l.warm { tell(&e, m, l.warm); e.step_month(&[]); }
    }
    let c = holder(l, &e.data)?;
    let hand = control(&e.data, c, &Controller::Player { player: 0 });
    e.execute(hand)?;
    e.execute(usual(c))?;
    Ok(e)
}
pub fn closed(l: &Lesson, e: &Engine, t: &Task) -> BTreeMap<String, String> {
    let Some(me) = e.data.find_country(&l.country) else { return BTreeMap::new() };
    t.choices.iter().filter_map(|c| { let s = c.step(&l.country, "lesson")?; e.preview(&Command::new(me, Source::Editor, &s.action, s.params)).err().map(|x| (c.id.clone(), x)) }).collect()
}
pub fn plan(l: &Lesson, d: &GameData, t: &Task, chosen: Option<&str>, mine: &[lab::Step], lang: &str, name: String) -> lab::Plan {
    let say = |key: &str| l.say(d, key)[lang].as_str().unwrap_or_default().to_string();
    let holiday = json!({"title": d.text(lang, "lesson.placebo"), "ops": [{"op": "declaration", "matter": "holiday", "label": "holiday", "on": true}]});
    let still = t.choices.iter().find(|c| c.action.is_none() && Some(c.id.as_str()) == chosen).map_or(d.text(lang, "lesson.nothing").to_string(), |c| format!("{}: {}", d.text(lang, "lesson.mine"), say(&format!("task.{}.{}.name", t.id, c.id))));
    let mut branches = vec![
        lab::Branch { name: still, ..Default::default() },
        lab::Branch { name: d.text(lang, "lesson.placebo").into(), placebo: true, steps: vec![lab::Step { action: "politics.decree".into(), params: holiday, after: 0, country: Some(l.country.clone()) }], ..Default::default() },
    ];
    if !mine.is_empty() { branches.push(lab::Branch { name: d.text(lang, "lesson.mine").into(), steps: mine.to_vec(), ..Default::default() }); }
    for c in t.choices.iter().filter(|c| mine.is_empty() || Some(c.id.as_str()) != chosen) {
        let name = say(&format!("task.{}.{}.name", t.id, c.id));
        if let Some(s) = c.step(&l.country, &name).filter(|_| branches.len() < LINKS) { branches.push(lab::Branch { name, steps: vec![s], ..Default::default() }); }
    }
    let years = t.months / 12;
    lab::Plan { name, years, runs: t.runs, countries: vec![l.country.clone()], branches, start: Some(l.start), seed: Some(l.seed), watch: t.figures.iter().map(|f| f.key.clone()).filter(|k| k.contains('.')).collect(), awake: l.awake.clone(), months: None }
}
pub fn beside(d: &GameData, own: &Lesson, b: &Beside) -> Result<Vec<Value>, String> {
    let case = case(d, &b.case)?;
    b.lines.iter().map(|l| {
        let s = case.series.iter().find(|s| s.id == l.series).ok_or(format!("unknown series {} of {}", l.series, b.case))?;
        let (from, start) = (month(&l.from).ok_or("this is not a month")?, month(&s.from).ok_or("this is not a month")?);
        let points: Vec<(i32, f64)> = s.values.iter().enumerate().filter_map(|(i, v)| v.map(|v| (start + (i as u32 * s.every) as i32 - from, v))).filter(|(m, _)| (0..=b.months as i32).contains(m)).collect();
        let base = points.first().map_or(1.0, |x| x.1);
        let scaled: Vec<(i32, f64)> = points.iter().map(|(m, v)| (*m, if s.unit == Unit::Rate { *v } else { *v / base })).collect();
        Ok(json!({"figure": l.figure, "series": l.series, "name": if l.label.is_empty() { words(d, &format!("history.{}.{}", b.case, l.series)) } else { own.say(d, &format!("line.{}", l.label)) }, "named": !l.label.is_empty(), "from": l.from, "unit": s.unit, "points": scaled, "source": s.source, "address": s.address, "code": s.code, "fetched": s.fetched}))
    }).collect()
}
fn words(d: &GameData, key: &str) -> Value { json!({"pl": d.text("pl", key), "en": d.text("en", key)}) }

pub fn list(s: &Shared) -> Value {
    json!(shelf(&s.data, Some(&folder(s))).iter().map(|l| json!({"id": l.id, "name": l.say(&s.data, "name"), "about": l.say(&s.data, "about"), "minutes": l.minutes, "start": l.start, "country": l.country, "tasks": l.tasks.len(), "problem": l.check(&s.data).err()})).collect::<Vec<_>>())
}
pub fn open(s: &Arc<Shared>, p: &Value) -> Result<Value, String> {
    if s.busy() { return Err("the turn is being calculated".into()); }
    let id = p["id"].as_str().ok_or("missing “id”")?;
    let lang = p["lang"].as_str().filter(|l| ["pl", "en"].contains(l)).unwrap_or("en");
    let l = shelf(&s.data, Some(&folder(s))).into_iter().find(|l| l.id == id).ok_or(format!("there is no lesson “{id}”"))?;
    l.check(&s.data)?;
    let data = s.era(l.start)?;
    lab::cancel(s);
    let (c, want) = (holder(&l, &data)?, keys(&l));
    let mut track: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut note = |e: &Engine| for (k, v) in figures(e, c, &want) { track.entry(k).or_default().push(v); };
    let e = prepare(&l, data.clone(), lang, |e, done, total| { note(e); s.push("lesson", json!({"preparing": true, "done": done + 1, "total": total})); })?;
    note(&e);
    let name = l.say(&s.data, "name")[lang].as_str().unwrap_or(id).to_string();
    let meta = Meta { walls: Default::default(), answers: vec![], born: born(), name, mode: Mode::Editor, lang: lang.into(), start: l.start, players: vec![Player { id: 0, name: "Player".into(), country: Some(c), turn_months: 1, interrupt: f64::INFINITY, ready: false, online: true }], programme: None, scenario: None, tally: None };
    let date = e.world.date;
    let packed = Engine::pack(&e.raw()?)?;
    let closed = closed(&l, &e, &l.tasks[0]);
    let warm = l.warm;
    s.install(Game { engine: e, meta });
    *desk(s) = Some(Desk { lesson: l, at: 0, packed, since: date, began: Date(date.0 - warm as i32), chosen: None, deeds: vec![], ran: false, result: None, early: Default::default(), closed, track, noted: false });
    ahead(s);
    s.with(|g| Ok(s.status(g)))
}
fn born() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn desk(s: &Shared) -> std::sync::MutexGuard<'_, Option<Desk>> { s.lesson.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn heard(s: &Shared, c: &Command) {
    if let Some(d) = desk(s).as_mut().filter(|d| !d.ran) { d.deeds.push(lab::Step { action: c.action.clone(), params: c.params.clone(), after: 0, country: s.data.countries.get(c.actor.i()).map(|x| x.iso3.clone()) }); }
}
pub fn finished(s: &Shared) {
    let id = { let mut x = desk(s); let Some(d) = x.as_mut().filter(|d| d.ran && !d.noted && d.at + 1 >= d.lesson.tasks.len()) else { return }; d.noted = true; d.lesson.id.clone() };
    s.recorded(|x| { let l = x.lessons.entry(id).or_default(); if l.times == 0 { l.at = crate::annals::now(); } l.times += 1; });
}
pub fn is_open(s: &Shared) -> bool { desk(s).is_some() }
pub fn month_passed(s: &Shared) -> bool {
    let mut desk = desk(s);
    let Some(d) = desk.as_mut() else { return false };
    let want = keys(&d.lesson);
    let now = s.with(|g| Ok(figures(&g.engine, holder(&d.lesson, &g.engine.data)?, &want))).unwrap_or_default();
    for (k, v) in now { d.track.entry(k).or_default().push(v); }
    true
}
pub fn run(s: &Arc<Shared>, p: &Value) -> Result<Value, String> {
    let (plan, packed, since, data, months) = {
        let mut x = desk(s);
        let d = x.as_mut().ok_or("no lesson is open")?;
        if d.ran { return Err("this task has already been played".into()); }
        let t = d.task();
        let id = p["choice"].as_str().unwrap_or_default();
        let c = t.choices.iter().find(|c| c.id == id).ok_or("there is no such choice")?;
        if c.action.is_some() && d.deeds.is_empty() { return Err("carry out the decision first".into()); }
        let (lang, data) = s.with(|g| Ok((g.meta.lang.clone(), g.engine.data.clone())))?;
        let name = format!("lesson {} {} {}", born(), d.at + 1, d.lesson.say(&s.data, "name")[&lang].as_str().unwrap_or(&d.lesson.id)).chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect::<String>().trim().to_string();
        d.chosen = Some(id.into());
        d.result = Some(name.clone());
        (plan(&d.lesson, &s.data, &t, Some(id), &d.deeds, &lang, name), d.packed.clone(), d.since, data, t.months)
    };
    s.with_idle(|g| { g.meta.players.iter_mut().for_each(|p| p.turn_months = months); Ok(()) })?;
    if let Some(d) = desk(s).as_mut() { d.ran = true; }
    let shared = s.clone();
    std::thread::spawn(move || {
        while lab::status(&shared)["running"] == true { std::thread::sleep(std::time::Duration::from_millis(50)); }
        let Some(early) = desk(&shared).as_mut().filter(|d| d.result.as_ref() == Some(&plan.name)).map(|d| d.early.1.take()) else { return };
        let work = move |plan: &lab::Plan, wait: lab::Wait, tell: lab::Tell| match &early {
            Some(early) => finish(plan, early, |rest| lab::execute(data.clone(), &packed, since, rest, wait, tell)),
            None => lab::execute(data.clone(), &packed, since, plan, wait, tell),
        };
        if let Err(e) = lab::launch(&shared, plan, work) { shared.push("lab", json!({"running": false, "error": e})); }
    });
    s.end_turn(0)
}
fn ahead(s: &Arc<Shared>) {
    let ready = {
        let mut x = desk(s);
        let Some(d) = x.as_mut() else { return };
        let Ok((lang, data)) = s.with(|g| Ok((g.meta.lang.clone(), g.engine.data.clone()))) else { return };
        let name = format!("early {} {}", born(), d.at);
        d.early = (name.clone(), None);
        (plan(&d.lesson, &s.data, &d.task(), None, &[], &lang, name), d.packed.clone(), d.since, data)
    };
    let (plan, packed, since, data) = ready;
    let shared = s.clone();
    let _ = lab::launch(s, plan, move |plan, wait, tell| {
        let r = lab::execute(data.clone(), &packed, since, plan, wait, tell)?;
        let empty = lab::Report { runs: vec![], ..r.clone() };
        if let Some(d) = desk(&shared).as_mut().filter(|d| !r.cancelled && d.early.0 == plan.name) { d.early.1 = Some(r); }
        Ok(empty)
    });
}
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| alike(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| alike(v, w)),
        _ => a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| (x - y).abs() < 1e-12),
    }
}
pub fn finish(full: &lab::Plan, early: &lab::Report, execute: impl FnOnce(&lab::Plan) -> Result<lab::Report, String>) -> Result<lab::Report, String> {
    let same = |a: &lab::Branch, b: &lab::Branch| a.placebo == b.placebo && a.steps.len() == b.steps.len() && a.steps.iter().zip(&b.steps).all(|(x, y)| x.action == y.action && x.after == y.after && x.country == y.country && alike(&x.params, &y.params));
    let found: Vec<Option<usize>> = full.branches.iter().map(|b| early.plan.branches.iter().position(|x| same(b, x))).collect();
    let rest: Vec<usize> = (0..found.len()).filter(|i| found[*i].is_none()).collect();
    let mut r = lab::Report { plan: full.clone(), ..early.clone() };
    r.runs = found.iter().enumerate().filter_map(|(i, f)| f.map(|f| (i, f))).flat_map(|(i, f)| early.runs.iter().filter(move |x| x.branch == f).map(move |x| lab::Run { branch: i, ..x.clone() })).collect();
    if !rest.is_empty() {
        let more = execute(&lab::Plan { branches: rest.iter().map(|i| full.branches[*i].clone()).collect(), ..full.clone() })?;
        r.cancelled |= more.cancelled;
        r.runs.extend(more.runs.into_iter().map(|x| lab::Run { branch: rest[x.branch], ..x }));
    }
    Ok(r)
}
pub fn next(s: &Arc<Shared>) -> Result<Value, String> {
    let (l, at) = { let x = desk(s); let d = x.as_ref().ok_or("no lesson is open")?; if !d.ran || d.at + 1 >= d.lesson.tasks.len() { return Err("there is no further task".into()); } (d.lesson.clone(), d.at + 1) };
    let (packed, date, closed) = s.with_idle(|g| Ok((Engine::pack(&g.engine.raw()?)?, g.engine.world.date, closed(&l, &g.engine, &l.tasks[at]))))?;
    let mut x = desk(s);
    let d = x.as_mut().ok_or("no lesson is open")?;
    d.at = at;
    d.closed = closed;
    d.packed = packed;
    d.since = date;
    d.chosen = None;
    d.deeds.clear();
    d.ran = false;
    d.result = None;
    drop(x);
    ahead(s);
    Ok(json!({}))
}
pub fn free(s: &Shared) -> Result<Value, String> {
    if desk(s).is_none() { return Err("no lesson is open".into()); }
    let (raw, data, meta) = s.with_idle(|g| Ok((Engine::pack(&g.engine.raw()?)?, g.engine.data.clone(), g.meta.clone())))?;
    lab::cancel(s);
    let engine = Engine::load(data, crate::systems(), crate::brain(), &raw)?;
    let mode = if meta.players.iter().any(|p| p.country.is_some_and(|c| engine.world.country(c).full())) { Mode::Play } else { Mode::Observer };
    let players = meta.players.iter().map(|p| Player { turn_months: 3, interrupt: 60.0, ..p.clone() }).collect();
    let tally = Some(crate::tally::Tally::begin(&engine, meta.players.first().and_then(|p| p.country)));
    s.install(Game { engine, meta: Meta { mode, players, tally, ..meta } });
    *desk(s) = None;
    s.with(|g| Ok(s.status(g)))
}
pub fn leave(s: &Shared) -> Value { if desk(s).take().is_some() { lab::cancel(s); } json!({}) }

pub fn state(s: &Shared) -> Result<Value, String> {
    let x = desk(s);
    let Some(d) = x.as_ref() else { return Ok(Value::Null) };
    let (l, data) = (&d.lesson, &*s.data);
    let t = &l.tasks[d.at];
    let say = |k: &str| l.say(data, k);
    let task = |k: &str| say(&format!("task.{}.{k}", t.id));
    let choices: Vec<Value> = t.choices.iter().map(|c| json!({"id": c.id, "name": task(&format!("{}.name", c.id)), "about": task(&format!("{}.about", c.id)), "action": c.action, "fixed": c.fixed, "given": c.given, "closed": d.closed.get(&c.id)})).collect();
    let shown: Vec<Value> = t.figures.iter().map(|f| json!({"key": f.key, "unit": f.unit, "topic": f.topic, "by": f.by, "log": f.log, "name": words(data, &format!("lesson.figure.{}", f.key))})).collect();
    let limit = |i: u32| say(&format!("limit.{i}"));
    let debate = |i: u32| json!({"title": say(&format!("debate.{i}.title")), "one": say(&format!("debate.{i}.one")), "other": say(&format!("debate.{i}.other"))});
    Ok(json!({
        "id": l.id, "name": say("name"), "about": say("about"), "country": l.country, "at": d.at, "total": l.tasks.len(), "began": d.began.0, "since": d.since.0,
        "task": {"id": t.id, "title": task("title"), "text": task("text"), "after": task("after"), "months": t.months, "choices": choices, "figures": shown, "path": t.path, "limits": t.limits.iter().map(|i| limit(*i)).collect::<Vec<_>>(), "debates": t.debates.iter().map(|i| debate(*i)).collect::<Vec<_>>()},
        "limits": (1..=l.limits).map(limit).collect::<Vec<_>>(), "debates": (1..=l.debates).map(debate).collect::<Vec<_>>(), "sandbox": (1..=l.sandbox).map(|i| say(&format!("sandbox.{i}"))).collect::<Vec<_>>(),
        "beside": t.beside.as_ref().map(|b| beside(data, l, b)).transpose()?, "case": t.beside.as_ref().map(|b| json!({"id": b.case, "name": words(data, &format!("history.{}.name", b.case)), "months": b.months})),
        "chosen": d.chosen, "acted": !d.deeds.is_empty(), "ran": d.ran, "track": d.track,
    }))
}
pub fn result(s: &Shared) -> Result<Value, String> {
    let (name, home, t) = { let x = desk(s); let d = x.as_ref().ok_or("no lesson is open")?; (d.result.clone().ok_or("this task has not been played yet")?, d.lesson.country.clone(), d.lesson.tasks[d.at].clone()) };
    Ok(told(&lab::load(s, &name)?, &home, &t))
}
pub fn told(r: &lab::Report, home: &str, t: &Task) -> Value {
    let sum = lab::summary(r);
    let lines: BTreeMap<&str, Value> = t.figures.iter().map(|f| {
        let by = if f.by == Span::End { "end" } else { "average" };
        let rows: Vec<Value> = (0..r.plan.branches.len()).map(|b| {
            let e = &sum["table"][home][&f.key][b]["effect"];
            json!({"curve": sum["curves"][home][&f.key][b]["mean"], "spread": sum["curves"][home][&f.key][b]["spread"], "effect": e[by], "points": e["points"]})
        }).collect();
        (f.key.as_str(), json!(rows))
    }).collect();
    json!({"branches": r.plan.branches.iter().map(|b| json!({"name": b.name, "placebo": b.placebo})).collect::<Vec<_>>(), "runs": r.plan.runs, "months": r.months, "start": r.start, "cancelled": r.cancelled, "name": r.plan.name, "figures": lines, "refused": r.runs.iter().flat_map(|x| x.refused.clone()).collect::<Vec<_>>()})
}
pub fn handle(s: &Arc<Shared>, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "lesson.list" => Ok(list(s)),
        "lesson.open" => open(s, p),
        "lesson.state" => state(s),
        "lesson.run" => run(s, p),
        "lesson.result" => result(s),
        "lesson.next" => next(s),
        "lesson.free" => free(s),
        "lesson.leave" => Ok(leave(s)),
        m => Err(format!("unknown method {m}")),
    }
}
