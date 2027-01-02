use crate::{government::{self, Attempt, Deal, Fault, Phase}, laws, query::Q, tenure::{self, Round, Wish}};
use EntityRef as E;
use ni_core::prelude::*;
use std::collections::BTreeMap;

const IDS: [&str; 2] = ["politics.form_cabinet", "politics.return_task"];
const NOBODY: &str = "nobody is forming a government now";
pub fn owns(a: &str) -> bool { IDS.contains(&a) }
pub fn defs() -> Vec<ActionDef> {
    vec![
        action(IDS[0], "power", false, vec![param("parties", ParamKind::Law), optional("laws", ParamKind::Law)]),
        action(IDS[1], "power", false, vec![]),
    ]
}

pub fn task(p: &Politics) -> Option<u8> { government::asked(p).into_iter().find(|i| !p.tenure.passed.contains(i)) }
fn has_task(co: &Country) -> bool { let p = &co.politics; co.human() && p.forming.is_some() && task(p).is_some() }
pub fn held(w: &World, c: CountryId) -> Option<Attempt> {
    let co = w.country(c);
    co.politics.tenure.bid.as_ref().filter(|b| b.date == w.date && has_task(co) && b.set.first() == task(&co.politics).as_ref()).map(|b| Attempt { set: b.set.clone(), refused: b.refused.clone() })
}

fn named(c: CountryId, v: &Value) -> Result<usize, String> { match (v.as_f64(), v.as_str().map(str::parse)) { (Some(i), _) => Ok(i as usize), (_, Some(Ok(E::Party(k, i)))) if k == c => Ok(i as usize), _ => Err("unknown party".into()) } }
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| alike(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, x)| y.get(k).is_some_and(|y| alike(x, y))),
        _ => match (a.as_f64(), b.as_f64()) { (Some(x), Some(y)) => x as f32 == y as f32, _ => a == b },
    }
}

struct Table<'a> { p: &'a Politics, k: &'a tenure::Weights, r: &'a tenure::Rules, wishes: Vec<Vec<Wish>>, months: i32 }
type Vows = BTreeMap<u8, Vec<usize>>;
struct Verdict { deal: Option<Deal>, help: Vec<(u8, u32)>, refused: Vec<No>, fault: Option<&'static str> }
impl<'a> Table<'a> {
    fn new(w: &'a World, data: &'a GameData, c: CountryId, months: i32) -> Self { let co = w.country(c); Table { p: &co.politics, k: &tenure::book(data).w, r: tenure::rules(data, co), wishes: tenure::wishes(w, data, c), months } }
    fn open(w: &'a World, data: &'a GameData, c: CountryId) -> Result<Self, String> {
        match government::phase(w, data, c) {
            Phase::Quiet => Err(NOBODY.into()),
            Phase::Vote => Err("the talks are over; voters go to the polls again".into()),
            Phase::Snap => Err("parliament is about to dissolve itself".into()),
            Phase::Early => Err("the talks begin next month".into()),
            Phase::Open(n) => Ok(Table::new(w, data, c, n)),
        }
    }
    fn round(&self) -> Round<'_> { tenure::round(self.p, self.k, &self.wishes, self.months) }
    fn best(&self) -> Option<Deal> { government::best_coalition(self.p, self.r, self.k, &self.round()) }
    fn order(&self, set: &[u8]) -> Vec<u8> { government::asked(self.p).into_iter().filter(|i| set.contains(i)).collect() }
    fn answer(&self, set: &[u8], i: u8) -> tenure::Answer { tenure::answer(self.p, self.k, &self.round(), set, i, &tenure::line(self.p, set)) }
    fn refusal(&self, set: &[u8], i: u8, vows: Option<&Vows>) -> Vec<No> {
        let y = self.answer(set, i);
        if let Some(x) = y.refusal { return vec![No::new(i, x.why, x.of)]; }
        let Some(given) = vows.map(|v| v.get(&i).cloned().unwrap_or_default()) else { return vec![] };
        self.pay(set, i, &given, &y.open, y.price)
    }
    fn pay(&self, set: &[u8], i: u8, given: &[usize], open: &[usize], price: usize) -> Vec<No> {
        let mut out: Vec<No> = given.iter().filter(|n| !open.contains(n)).flat_map(|n| set.iter().copied().filter(|j| !self.bears(*j, i, *n)).map(|j| No::new(j, "bear", Some(i)))).collect();
        if given.iter().filter(|n| open.contains(n)).count() < price { out.push(No::new(i, "price", None)); }
        out
    }
    fn open_to(&self, set: &[u8], i: u8) -> Vec<usize> { (0..self.wishes[i as usize].len()).filter(|n| set.iter().all(|j| self.bears(*j, i, *n))).collect() }
    fn usual(&self, set: &[u8], i: u8, price: u32) -> Vec<usize> {
        let open = self.open_to(set, i);
        let rest = (0..self.wishes[i as usize].len()).filter(|n| !open.contains(n));
        open.iter().copied().chain(rest).take(price as usize).collect()
    }
    fn outside(&self, set: &[u8], help: &[(u8, u32)], vows: Option<&Vows>) -> BTreeMap<u8, Vec<Vec<LawOp>>> {
        help.iter().map(|(i, price)| { let list = vows.and_then(|v| v.get(i).cloned()).unwrap_or_else(|| self.usual(set, *i, *price)); (*i, list.into_iter().map(|n| self.wishes[*i as usize][n].ops.clone()).collect()) }).collect()
    }
    fn bears(&self, j: u8, i: u8, n: usize) -> bool { let x = &self.wishes[i as usize][n].worth; j == i || -x[j as usize] <= x[i as usize] }
    fn leadership(&self, set: &[u8]) -> Option<No> {
        let list: Vec<tenure::Cost> = tenure::costs(self.p, self.k, set, set[0], &tenure::line(self.p, set)).into_iter().filter(|x| x.why != "claim").collect();
        if list.iter().map(|x| x.value).sum::<f64>() <= self.k.office + self.round().patience || self.best().is_some_and(|x| x.set == set) { return None; }
        list.into_iter().max_by(|a, b| a.value.total_cmp(&b.value)).map(|x| No::new(set[0], x.why, x.of))
    }
    fn holds_on(&self) -> bool { self.best().is_some_and(|x| Some(x.set[0]) == task(self.p)) }
    fn judge(&self, set: &[u8], vows: Option<&Vows>) -> Verdict {
        let mut refused: Vec<No> = vec![];
        for x in set.iter().skip(1).flat_map(|i| self.refusal(set, *i, vows)) { if !refused.contains(&x) { refused.push(x); } }
        if set.len() > 1 { refused.extend(self.leadership(set)); }
        let mut fault = None;
        let found = match government::weigh(self.p, self.r, self.k, &self.round(), set.to_vec(), set[0]) {
            Ok(x) => Some(x.1),
            Err(f) => {
                if f == Fault::Early && government::mixed(self.p, set) { refused.extend(set.iter().filter(|i| self.p.parties[**i as usize].outcast).map(|i| No::new(*i, "shunned", None))); }
                else { fault = match f { Fault::Fallen => Some("fallen"), Fault::Vote => Some("vote"), Fault::Early => Some("early"), Fault::Refused => None }; }
                None
            }
        };
        let help = found.as_ref().map_or(vec![], |x| x.help.clone());
        for (i, price) in &help {
            if let Some(given) = vows.and_then(|v| v.get(i)) { for x in self.pay(set, *i, given, &self.open_to(set, *i), *price as usize) { if !refused.contains(&x) { refused.push(x); } } }
        }
        let mut deal = found.filter(|_| refused.is_empty());
        if let (Some(x), Some(v)) = (&mut deal, vows) { x.laws = set.iter().skip(1).map(|i| (*i, v.get(i).cloned().unwrap_or_default())).collect(); }
        Verdict { deal, help, refused, fault }
    }
    fn parties(&self, c: CountryId, v: &Value) -> Result<Vec<u8>, String> {
        let me = task(self.p).ok_or(NOBODY)?;
        let mut set = vec![me];
        for x in v.as_array().ok_or("name the parties")? {
            let i = named(c, x)?;
            if !government::asked(self.p).iter().any(|j| *j as usize == i) { return Err("this party has no seats".into()); }
            set.push(i as u8);
        }
        Ok(self.order(&set))
    }
    fn vows(&self, c: CountryId, v: &Value) -> Result<Option<Vows>, String> {
        let Some(list) = v.as_array() else { return Ok(None) };
        let mut out = Vows::new();
        for x in list {
            let i = named(c, &x["party"])?;
            if x["ops"].is_null() && i < self.wishes.len() { out.entry(i as u8).or_default(); continue; }
            let n = self.wishes.get(i).and_then(|l| l.iter().position(|y| alike(&json!(y.ops), &x["ops"]))).ok_or("this party asks for no such law")?;
            let given = out.entry(i as u8).or_default();
            if !given.contains(&n) { given.push(n); }
        }
        let most = self.round().terms;
        if out.values().any(|l| l.len() > most as usize) { return Err(format!("too many laws promised to one party: at most {most} this month")); }
        Ok(Some(out))
    }
}

fn check(w: &World, c: CountryId) -> Result<(), String> { if w.country(c).human() { Ok(()) } else { Err("only a leader played by a human sets this".into()) } }
fn mine<'a>(w: &'a World, data: &'a GameData, c: CountryId) -> Result<Table<'a>, String> {
    check(w, c)?;
    if w.country(c).politics.forming.is_none() { return Err(NOBODY.into()); }
    if !has_task(w.country(c)) { return Err("every party has given the task back".into()); }
    Table::open(w, data, c)
}
fn bid(t: &Table, c: CountryId, cmd: &Command) -> Result<(Vec<u8>, Verdict), String> {
    let set = t.parties(c, &cmd.params["parties"])?;
    if government::fallen(t.p, &set) { return Err("this cabinet has just fallen".into()); }
    let vows = t.vows(c, &cmd.params["laws"])?;
    let v = t.judge(&set, vows.as_ref());
    Ok((set, v))
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let mut out = Preview::default();
    match cmd.action.as_str() {
        "politics.form_cabinet" => {
            let t = mine(w, ctx.data, c)?;
            let (set, v) = bid(&t, c, cmd)?;
            out.success = Some(f64::from(u8::from(v.deal.is_some())));
            for i in set.iter().skip(1).filter(|i| v.refused.iter().all(|r| r.party != **i)) { out.winners.push((E::Party(c, *i), t.k.office, "why.talks.pro.office".into())); }
            for r in &v.refused { out.losers.push((E::Party(c, r.party), -t.k.office, if r.of.is_some() { "why.talks.partners".into() } else { format!("why.talks.{}", r.why) })); }
        }
        "politics.return_task" => if mine(w, ctx.data, c)?.holds_on() { return Err("the leadership of this party can lead a cabinet itself and will not give the task back".into()); },
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(out)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    preview(w, ctx, cmd)?;
    let now = w.date;
    let cause = w.cause(Some(c), "cause.politics", args! {"country" => E::Country(c)}, false);
    let done = |key: &str, args: Args| Ok(Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args, data: Value::Null });
    match cmd.action.as_str() {
        "politics.form_cabinet" => {
            let t = mine(w, ctx.data, c)?;
            let (set, v) = bid(&t, c, cmd)?;
            let months = t.months;
            let seats: u32 = set.iter().map(|i| t.p.parties[*i as usize].seats).sum();
            let a = args! {"country" => E::Country(c), "seats" => seats, "total" => t.p.seats_total};
            if let Some(x) = v.deal {
                let list = x.laws.iter().map(|(i, n)| (*i, n.iter().map(|n| t.wishes[*i as usize][*n].ops.clone()).collect())).collect();
                let outside = t.outside(&set, &x.help, t.vows(c, &cmd.params["laws"])?.as_ref());
                government::conclude(w, ctx, c, months, x.set, list, &x.help, &outside, None);
                return done("cabinet_formed", a);
            }
            let why = if v.refused.is_empty() { json!(format!("#why.talks.{}", v.fault.unwrap_or("early"))) } else { json!(government::refusals(c, &v.refused)) };
            w.country_mut(c).politics.tenure.bid = Some(Bid { date: now, set, refused: v.refused, fault: v.fault.map(String::from) });
            done("cabinet_refused", args! {"country" => E::Country(c), "refused" => why})
        }
        _ => {
            let me = task(&w.country(c).politics).ok_or(NOBODY)?;
            let t = &mut w.country_mut(c).politics.tenure;
            t.passed.push(me);
            t.bid = None;
            let f = government::weight(w.country(c));
            let next = task(&w.country(c).politics).map_or(json!("#politics.nobody"), |i| json!(E::Party(c, i)));
            let a = args! {"country" => E::Country(c), "party" => E::Party(c, me), "next" => next};
            w.emit(Event::new("politics.task_returned", 52.0 * f).country(c).entity(E::Party(c, me)).args(a.clone()));
            done("task_returned", a)
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    if !co.human() || co.politics.forming != Some(w.date) || !has_task(co) || !matches!(government::phase(w, ctx.data, c), Phase::Early | Phase::Open(_)) { return; }
    let p = &co.politics;
    let Some(me) = task(p) else { return };
    let a = args! {"country" => E::Country(c), "party" => E::Party(c, me), "seats" => p.parties[me as usize].seats, "need" => government::majority(p)};
    let f = government::weight(co);
    w.emit(Event::new("politics.task_given", 62.0 * f).country(c).entity(E::Party(c, me)).args(a));
}

pub fn calls(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Call> {
    let co = w.country(c);
    let p = &co.politics;
    if !co.human() || p.forming.is_none() { return vec![]; }
    let Ok(t) = Table::open(w, ctx.data, c) else { return vec![] };
    let Some(me) = task(p) else { return vec![] };
    let q = &p.parties[me as usize];
    let a = args! {"country" => E::Country(c), "party" => E::Party(c, me), "seats" => q.seats, "need" => government::majority(p)};
    let mut k = Call::new(format!("task:{}:{me}", w.date.0), "coalition", "call.task", a, w.date, w.date).room("cabinet", json!({"tab": "talks"})).lapses("lapse.task").because("call.why.task_seats", args! {"n" => q.seats, "need" => government::majority(p)});
    if t.r.talks > 0 { k = k.because("call.why.task_months", args! {"n" => t.months, "limit" => t.r.talks}); }
    k = k.stake("call.stake.task", args! {"n" => government::majority(p).saturating_sub(q.seats)});
    (k.sole, k.grave, k.asks, k.who) = (true, true, Some(E::Party(c, me)), government::valid(w, c, q.leader));
    vec![k.reply(Answer::quiet("leave", "reply.task.leave")).reply(Answer::new("back", "reply.task.back", IDS[1], json!({})))]
}

pub fn view(q: &Q, params: &Value) -> Result<Value, String> {
    let (w, data, c) = (q.w, q.ctx.data, q.c);
    let co = w.country(c);
    let p = &co.politics;
    if !tenure::runs(p) { return Ok(Value::Null); }
    let r = tenure::rules(data, co);
    let phase = government::phase(w, data, c);
    let name = match phase { Phase::Quiet => "quiet", Phase::Vote => "vote", Phase::Snap => "snap", Phase::Early => "early", Phase::Open(_) => "open" };
    let mut out = json!({"phase": name, "next_election": p.next_election, "need": government::majority(p), "seats_total": p.seats_total, "limit": r.talks, "role": "watch"});
    let Phase::Open(months) = phase else { return Ok(out) };
    let t = Table::new(w, data, c, months);
    let round = t.round();
    let Some(first) = task(p) else { return Ok(out) };
    let leads = q.sees && has_task(co);
    let best = t.best();
    let role = if leads { "task" } else { "watch" };
    let last = p.tenure.bid.as_ref().filter(|b| leads && b.date == w.date);
    let set = if leads && params["parties"].is_array() { t.parties(c, &params["parties"])? } else if let Some(b) = last { t.order(&b.set) } else { vec![first] };
    let asks = t.vows(c, &params["laws"]);
    let (vows, trouble) = match asks { Ok(v) => (v, None), Err(e) => (None, Some(e)) };
    let word = |n: &No| { let k = q.t(&format!("why.talks.{}", n.why)); match n.of { Some(i) => k.replace("{of}", q.party(i)["name"].as_str().unwrap_or_default()), None => k } };
    let no = |list: &[No]| list.iter().map(|n| json!({"party": q.party(n.party), "text": word(n)})).collect::<Vec<_>>();
    let law = |i: u8, n: usize| json!({"party": E::Party(c, i), "ops": t.wishes[i as usize][n].ops});
    let wish = |set: &[u8], i: u8, open: &[usize], usual: &[usize]| json!(t.wishes[i as usize].iter().enumerate().map(|(n, x)| json!({"ops": x.ops, "text": laws::describe_ops_for(w, data, Some(c), q.lang, &x.ops), "open": open.contains(&n), "usual": usual.contains(&n), "against": set.iter().filter(|j| !t.bears(**j, i, n)).map(|j| q.party(*j)).collect::<Vec<_>>()})).collect::<Vec<_>>());
    let rows: Vec<Value> = p.parties.iter().enumerate().filter(|x| x.1.seats > 0 && !x.1.banned).map(|(i, x)| {
        let i = i as u8;
        let mut v = json!({"party": q.party(i), "seats": x.seats, "polls": x.polls, "shunned": x.outcast, "chosen": set.contains(&i), "leads": set[0] == i, "asked": government::asked(p).contains(&i)});
        if set[0] == i || !government::asked(p).contains(&i) || role != "task" && !set.contains(&i) { return v; }
        let mut with = set.clone();
        with.push(i);
        let with = t.order(&with);
        if with[0] != set[0] { return v; }
        let y = t.answer(&with, i);
        let mut why: Vec<Value> = vec![json!({"text": q.t("why.talks.pro.office"), "value": t.k.office})];
        for x in tenure::costs(p, t.k, &with, i, &tenure::line(p, &with)) {
            if x.value.abs() < 0.005 { continue; }
            why.push(json!({"text": word(&No::new(i, &if x.value > 0.0 { x.why.to_string() } else { format!("pro.{}", x.why) }, x.of)), "value": -x.value}));
        }
        if round.patience >= 0.005 { why.push(json!({"text": q.t("why.talks.pro.patience"), "value": round.patience})); }
        why.sort_by(|a, b| b["value"].as_f64().unwrap_or(0.0).abs().total_cmp(&a["value"].as_f64().unwrap_or(0.0).abs()));
        let shunned = government::mixed(p, &with) && x.outcast;
        let refusal = y.refusal.as_ref().map(|x| word(&No::new(i, x.why, x.of)));
        v["joins"] = json!(refusal.is_none());
        v["refusal"] = json!(refusal);
        v["apart"] = json!(shunned);
        v["price"] = json!(y.price);
        v["why"] = json!(why);
        v["laws"] = wish(&with, i, &y.open, &y.laws[..y.laws.len().min(round.terms as usize)]);
        v
    }).collect();
    let v = t.judge(&set, vows.as_ref());
    let more = json!({
        "months": months, "terms": round.terms, "role": role, "task": q.party(first), "chosen": set, "parties": rows, "trouble": trouble, "keeps": leads && best.as_ref().is_some_and(|x| x.set[0] == first),
        "seats": set.iter().map(|i| p.parties[*i as usize].seats).sum::<u32>(),
        "verdict": {"agreed": v.deal.is_some(), "refused": no(&v.refused), "fault": v.fault.map(|x| q.t(&format!("why.talks.{x}"))), "help": v.help.iter().map(|(i, n)| {
            let (open, usual) = (t.open_to(&set, *i), t.usual(&set, *i, *n));
            json!({"party": q.party(*i), "seats": p.parties[*i as usize].seats, "price": n, "choice": open.len() >= *n as usize, "laws": wish(&set, *i, &open, &usual)})
        }).collect::<Vec<_>>()},
        "advice": best.as_ref().filter(|x| leads && x.set[0] == first).map(|x| json!({"parties": x.set, "laws": x.laws.iter().flat_map(|(i, l)| l.iter().map(|n| law(*i, *n))).collect::<Vec<_>>()})),
        "others": best.as_ref().filter(|x| leads && x.set[0] != first).map(|x| x.set.iter().map(|i| q.party(*i)).collect::<Vec<_>>()),
        "last": last.map(|b| json!({"parties": b.set.iter().map(|i| q.party(*i)).collect::<Vec<_>>(), "refused": no(&b.refused), "fault": b.fault.as_ref().map(|x| q.t(&format!("why.talks.{x}")))})),
    });
    if let (Some(a), Some(b)) = (out.as_object_mut(), more.as_object()) { a.extend(b.clone()); }
    Ok(out)
}
