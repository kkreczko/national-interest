use crate::rules::{Rules, rules};
use crate::{attitude::*, files::table::{self, Thing}, intel, leak, make::*, ops::*};
use ni_core::prelude::*;
use EntityRef as E;

pub fn actions() -> Vec<ActionDef> {
    let who = || param("person", ParamKind::Entity { kinds: vec!["person".into()] });
    let demands = ParamKind::Choice { options: DEALS.map(String::from).to_vec() };
    vec![
        action("people.talk", "people", false, vec![who(), param("text", ParamKind::Text)]),
        action("people.deal", "people", true, vec![who(), param("demand", demands), optional("amount", ParamKind::number("money")), optional("matter", ParamKind::Text), optional("against", ParamKind::Bool)]),
        action("people.confirm", "people", true, vec![param("talk", ParamKind::index("index")), param("index", ParamKind::number("index")), optional("reject", ParamKind::Bool)]),
        action("people.close_talk", "people", true, vec![param("talk", ParamKind::index("index"))]),
    ]
}
pub const DEALS: [&str; 5] = ["support", "silence", "information", "resign", "vote"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intent { Vote, Threat, Insult, Resign, Silence, Information, Agent, File, Treaty, Support, Praise, Opinion, Greet, Other }
impl Intent {
    fn id(self) -> &'static str { match self { Intent::Vote => "vote", Intent::Threat => "threat", Intent::Insult => "insult", Intent::Resign => "resign", Intent::Silence => "silence", Intent::Information => "information", Intent::Agent => "agent", Intent::File => "file", Intent::Treaty => "treaty", Intent::Support => "support", Intent::Praise => "praise", Intent::Opinion => "opinion", Intent::Greet => "greet", Intent::Other => "other" } }
}
pub fn intent(text: &str) -> Intent {
    let t = format!(" {} ", text.to_lowercase());
    let has = |v: &[&str]| v.iter().any(|x| t.contains(x));
    if has(&["zabij", "zabić", "zniszczę cię", "zniszczymy", "pożałuje", "spalę", "spalimy", "połam", "palce", "obetn", "coś się stanie", "wiemy, gdzie", "wiem, gdzie mieszk", "twojej rodzin", "pana rodzin", "kill you", "regret", "burn your", "break your", "fingers", "destroy you", "something might happen", "know where you live", "your family"]) { return Intent::Threat; }
    if has(&["idiot", "kretyn", "debil", "kłamc", "kłamie", "zdrajc", "tchórz", "złodziej", "żałosn", "moron", "liar", "traitor", "coward", "thief", "pathetic", "corrupt pig"]) { return Intent::Insult; }
    if has(&["podaj się do dymisji", "poda się pan", "poda się pani", "dymisj", "ustąp", "odejdź ze stanowiska", "zrezygnuj", "resign", "step down"]) { return Intent::Resign; }
    if has(&["nie publikuj", "wstrzyma", "zachowa pan milczenie", "milcz", "dyskrec", "nie mów o tym", "między nami", "don't publish", "do not publish", "hold the story", "keep quiet", "stay silent", "between us", "discreet"]) { return Intent::Silence; }
    if has(&["pracuj dla nas", "pracować dla nas", "współpracować z naszym wywiad", "work for us", "spy for us", "our agent", "naszym agentem"]) { return Intent::Agent; }
    if has(&[" akta", " aktami", " aktach", "teczk", "kompromat", "haka na", "haki na", "dowody", "dowodów", "dowodami", " dowód ", "dossier", "evidence", "file on", "files on", "the file"]) { return Intent::File; }
    if has(&["sojusz", "pakt", "traktat", "umow", "handl", "alliance", "treaty", "pact", "trade deal", "agreement"]) { return Intent::Treaty; }
    if has(&["co wiesz", "co pan wie", "co pani wie", "powiedz mi, kto", "informacj", "kto stoi za", "kto spiskuje", "what do you know", "tell me who", "information", "who is behind", "who is plotting"]) { return Intent::Information; }
    if has(&["zagłosuj", "głosuj", "głos za", "głos przeciw", "głosowan", "podpisz", "podpisa", "ustaw", "projekt", "wyrok", "orzecz", "vote", "sign the", "bill", "ruling", "verdict"]) { return Intent::Vote; }
    if has(&["popar", "poprz", "wsparci", "wesprz", "zagłosuj", "głos za", "pomoż", "pomóż", "pomoc", "support", "vote for", "back us", "back me", "help us", "help me"]) { return Intent::Support; }
    if has(&["dziękuj", "gratul", "podziwiam", "świetn", "znakomit", "doskonał", "cenię", "thank", "congratulat", "admire", "excellent", "great work", "impress"]) { return Intent::Praise; }
    if has(&["co sądzi", "co myśli", "opini", "zdanie", "dlaczego", "czemu", "jak oceni", "what do you think", "your view", "your opinion", "why "]) { return Intent::Opinion; }
    if has(&["dzień dobry", "witam", "witaj", "cześć", "dobry wieczór", "hello", " hi ", "good morning", "good evening", "greetings"]) { return Intent::Greet; }
    Intent::Other
}
fn amount(text: &str) -> f64 {
    let t = text.to_lowercase().replace(',', ".");
    let words: Vec<&str> = t.split_whitespace().collect();
    (0..words.len()).filter_map(|i| {
        let n: f64 = words[i].trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
        let next = words.get(i + 1).copied().unwrap_or("");
        let k = if next.starts_with("mld") || next.starts_with("miliard") || next.starts_with("billion") { 1000.0 } else if next.starts_with("ml") || next.starts_with("milion") || next.starts_with("million") { 1.0 } else if next.starts_with("tys") || next.starts_with("thousand") { 0.001 } else { return None };
        Some(n * k)
    }).fold(0.0, f64::max)
}

pub fn matters(w: &World, a: CountryId, p: PersonId) -> Vec<(String, String)> {
    let x = w.person(p);
    if x.country != a { return vec![]; }
    let po = &w.country(a).politics;
    let signs = po.presidency.as_ref().is_some_and(|q| q.person == Some(p) && q.veto_override > 0.0);
    let regions = po.powers.house.as_ref().is_some_and(|h| h.basis == HouseBasis::Regions);
    let votes = |s: Step| signs || x.roles.contains(&Role::Mp) && s == Step::Lower || (x.roles.contains(&Role::Senator) || regions && x.roles.contains(&Role::Governor)) && matches!(s, Step::Lower | Step::Upper);
    let mut v: Vec<(String, String)> = po.bills.iter().rev().filter(|b| b.stage == BillStage::Debate && votes(b.path.step)).map(|b| (format!("bill:{}", b.id), b.title.clone())).collect();
    if let Some(k) = &po.powers.court { if k.judges.iter().any(|j| j.person == Some(p)) { v.extend(k.cases.iter().filter(|c| c.state == CaseState::Pending).map(|c| (format!("case:{}", c.id), c.title.clone()))); } }
    v
}
pub(crate) fn stand(w: &World, ctx: &Ctx, a: CountryId, p: PersonId, matter: &str) -> Result<f64, String> {
    let s = system(ctx, "politics.stand").ok_or("no politics module")?;
    let v = s.query(w, ctx, Viewer { country: Some(a), omniscient: true }, "stand", &json!({"country": E::Country(a), "person": E::Person(p), "matter": matter})).ok_or("unknown matter")??;
    Ok(v["score"].as_f64().unwrap_or(0.0))
}
pub(crate) fn resist(w: &World, ctx: &Ctx, a: CountryId, p: PersonId, matter: &str, against: bool) -> Result<f64, String> {
    let s = stand(w, ctx, a, p, matter)?;
    Ok((if against { s } else { -s }).max(0.0))
}
pub(crate) fn outrage(t: &Traits, matter: &str, pay: f64, rs: &'static Rules) -> bool { let rule = &rs.talk; matter.starts_with("case:") && t.integrity + rule.outrage_courage * t.courage > if pay > 0.0 { rule.outrage[0] } else { rule.outrage[1] } }

fn deal_need(w: &World, a: CountryId, p: PersonId, t: &Traits, demand: &str, rs: &'static Rules) -> f64 {
    let rule = &rs.talk;
    let x = w.person(p);
    let lead = w.country(a).politics.leader();
    let cost = rule.cost.get(demand).copied().unwrap_or(rule.cost["support"]);
    cost - rule.need[0] * x.opinion_of(E::Country(a)) - rule.need[1] * x.opinion_of(E::Person(lead)) - rule.need[2] * (t.ambition - rule.need[3]) - rule.need[4] * x.fear + if x.country != a { rule.need[5] * t.loyalty } else { 0.0 }
}
fn purse(w: &World, p: PersonId, rs: &'static Rules) -> f64 { let rule = &rs.talk; rule.purse[0] * w.person(p).wealth + rule.purse[1] * income_unit(w, w.person(p).country) }
fn vote_need(w: &World, a: CountryId, p: PersonId, t: &Traits, gap: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.talk;
    let x = w.person(p);
    rule.vote_need[0] + gap * (rule.vote_need[1] + rule.vote_need[2] * t.integrity) - rule.vote_need[3] * x.opinion_of(E::Country(a)).max(rule.vote_need[4]) - rule.vote_need[5] * x.fear - rule.vote_need[6] * t.ambition
}
pub fn vote_margin(w: &World, a: CountryId, p: PersonId, t: &Traits, gap: f64, amount: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.talk;
    let there = fx(w, a, w.person(p).country, amount);
    let pay = if amount > 0.0 { rule.pay[0] * (1.0 + there / purse(w, p, rs)).ln() * (rule.pay[1] + t.greed) - rule.pay[2] * t.integrity * t.integrity } else { 0.0 };
    pay - vote_need(w, a, p, t, gap, rs)
}
pub fn deal_margin(w: &World, a: CountryId, p: PersonId, t: &Traits, demand: &str, amount: f64, rs: &'static Rules) -> f64 {
    let rule = &rs.talk;
    let there = fx(w, a, w.person(p).country, amount);
    let pay = if amount > 0.0 { rule.pay[0] * (1.0 + there / purse(w, p, rs)).ln() * (rule.pay[1] + t.greed) - rule.pay[2] * t.integrity * t.integrity } else { 0.0 };
    pay - deal_need(w, a, p, t, demand, rs)
}
fn price(w: &World, a: CountryId, p: PersonId, demand: &str, rs: &'static Rules) -> Option<f64> {
    let rule = &rs.talk;
    let t = &w.person(p).traits;
    if t.integrity > rule.unbought { return None; }
    let need = deal_need(w, a, p, t, demand, rs) + rule.pay[2] * t.integrity * t.integrity;
    let x = (need / (rule.pay[0] * (rule.pay[1] + t.greed))).exp() - 1.0;
    (x > 0.0 && x < rule.price_most).then(|| fx(w, w.person(p).country, a, x * purse(w, p, rs) * rule.price_over))
}

fn current(w: &World, a: CountryId, p: PersonId) -> Option<usize> { w.talks.iter().rposition(|t| t.country == a && t.with == p && !t.closed) }
fn talk_id(w: &World, cmd: &Command) -> Result<usize, String> { let i = cmd.num("talk")? as usize; w.talks.get(i).filter(|t| t.country == cmd.actor).map(|_| i).ok_or("there is no such conversation".into()) }
fn system<'a>(ctx: &Ctx<'a>, action: &str) -> Option<&'a dyn System> { let id = action.split('.').next()?; ctx.systems.iter().find(|s| s.id() == id).map(|s| s.as_ref()) }

fn may_commit(ctx: &Ctx, action: &str) -> bool {
    let own = |a: &str| crate::all_actions(ctx.data).iter().any(|x| x.id == a && !x.editor);
    match action.split('.').next() {
        Some("people") => !matches!(action, "people.talk" | "people.confirm" | "people.close_talk") && own(action),
        Some("politics" | "nations") => system(ctx, action).is_some_and(|s| s.actions(ctx.data).iter().any(|x| x.id == action && !x.editor)),
        _ => false,
    }
}
fn inner_preview(w: &World, ctx: &Ctx, c: &Command) -> Result<Preview, String> {
    if c.action.starts_with("people.") { crate::preview(w, ctx, c) } else { system(ctx, &c.action).ok_or_else(|| format!("unknown action {}", c.action))?.preview(w, ctx, c) }
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let rs = rules(ctx.data);
    let rule = &rs.talk;
    match cmd.action.as_str() {
        "people.talk" => {
            let p = cmd.person(w, "person")?;
            let x = w.person(p);
            if !matches!(x.status, LifeStatus::Active | LifeStatus::Retired) && !(x.status == LifeStatus::Arrested && x.country == cmd.actor) { return Err("this person cannot be talked to right now".into()); }
            if w.country(cmd.actor).politics.leader() == p { return Err("you run this government yourself".into()); }
            let text = cmd.str("text")?.trim();
            if text.is_empty() { return Err("nothing was said".into()); }
            if text.chars().count() > rule.letters_most { return Err("the message is too long".into()); }
            table::check(w, ctx.data, cmd)?;
            if intent(text) == Intent::Threat { allowed_text(w, Some(p), text)?; }
            Ok(Preview::default())
        }
        "people.deal" => {
            let p = cmd.person(w, "person")?;
            if !w.person(p).active() { return Err("this person cannot be reached".into()); }
            if w.country(cmd.actor).politics.leader() == p { return Err("you run this government yourself".into()); }
            let demand = cmd.str("demand")?;
            if !DEALS.contains(&demand) { return Err(format!("unknown request {demand}")); }
            let pay = cmd.opt_num("amount", 0.0).max(0.0);
            if pay > w.country(cmd.actor).econ.m.gdp.max(1.0) * rule.pay_most { return Err("this is beyond the operational fund".into()); }
            let v = Viewer { country: Some(cmd.actor), omniscient: false };
            let seen = seen_traits(w, v, p, rs);
            let margin = if demand == "vote" {
                let m = cmd.str("matter")?;
                let gap = resist(w, ctx, cmd.actor, p, m, cmd.flag("against"))?;
                if w.country(cmd.actor).politics.bills.iter().any(|b| m == format!("bill:{}", b.id) && b.promises.iter().any(|q| q.0 == p)) { return Err("this person has already made a promise on this matter".into()); }
                vote_margin(w, cmd.actor, p, &seen, gap, pay, rs)
            } else { deal_margin(w, cmd.actor, p, &seen, demand, pay, rs) };
            let mut out = Preview { success: Some(chance(margin + rule.deal_shown, rs)), ..Default::default() };
            if demand == "vote" && cmd.str("matter")?.starts_with("case:") { out.warnings.push("warn.people.judge_may_talk".into()); }
            out.cost = if pay > 0.0 { Cost { money: pay, covert: rule.deal_cost[0], capital: 0.0 } } else { Cost { capital: rule.deal_cost[1], ..Default::default() } };
            Ok(out)
        }
        "people.confirm" => {
            let t = &w.talks[talk_id(w, cmd)?];
            let c = t.pending.get(cmd.num("index")? as usize).ok_or("there is no such finding")?;
            if cmd.flag("reject") { return Ok(Preview::default()); }
            inner_preview(w, ctx, &Command { source: cmd.source, ..c.clone() })
        }
        _ => { talk_id(w, cmd)?; Ok(Preview::default()) }
    }
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.talk;
    let a = cmd.actor;
    let date = w.date;
    match cmd.action.as_str() {
        "people.talk" => {
            let p = cmd.person(w, "person")?;
            let text = cmd.str("text")?.trim().to_string();
            let i = current(w, a, p).unwrap_or_else(|| { w.talks.push(Conversation { id: w.talks.len() as u32, country: a, with: p, lines: vec![], pending: vec![], closed: false }); w.talks.len() - 1 });
            let laid = table::of(cmd);
            let given = cmd.str("reply").ok().filter(|s| !s.trim().is_empty()).map(String::from);
            let (reply, mut attitude, items, offered) = match given {
                Some(r) => (r, cmd.opt_num("attitude", 0.0), cmd.params.get("pending").and_then(Value::as_array).cloned().unwrap_or_default(), cmd.opt_num("offered", 0.0)),
                None => {
                    let (r, k, items) = answer(w, ctx, a, p, i, &text, &laid, &cmd.params["figures"]);
                    let asked = matches!(intent(&text), Intent::Resign | Intent::Silence | Intent::Information | Intent::Support | Intent::Vote);
                    let pay = if asked && items.is_empty() { amount(&text) / w.country(a).currency.per_usd.max(1e-9) } else { 0.0 };
                    let spoken = cmd.params.get("pending").and_then(Value::as_array).cloned().unwrap_or_default();
                    let items = if spoken.is_empty() { items } else { spoken.into_iter().chain(items.into_iter().filter(|x| x["action"] != "people.threaten")).collect() };
                    (r, k, items, pay)
                }
            };
            attitude = attitude.clamp(rule.talk_least, rule.talk_day);
            let parts: Vec<Said> = cmd.params.get("parts").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let mut fresh = vec![];
            for it in items.into_iter().take(rule.offers_most) {
                let Some(act) = it.get("action").and_then(Value::as_str).filter(|x| may_commit(ctx, x)) else { continue };
                let mut params = it.get("params").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
                if act.starts_with("people.") && params.get("person").is_none() { params["person"] = json!(E::Person(p)); }
                if let Some(s) = it.get("summary").filter(|s| s.is_string()) { params["summary"] = s.clone(); }
                let c = Command::new(a, Source::Player, act, params);
                if inner_preview(w, ctx, &c).is_ok() { fresh.push(c); }
            }
            let added = fresh.len();
            let t = &mut w.talks[i];
            t.lines.push(Line { player: true, text, date, parts: vec![], laid: laid.iter().map(Thing::id).collect() });
            t.lines.push(Line { player: false, text: reply.clone(), date, parts, laid: vec![] });
            if t.lines.len() > rule.lines_most { t.lines.drain(..t.lines.len() - rule.lines_most); }
            t.pending.extend(fresh);
            let id = t.id;
            if attitude.abs() > rule.talk_noticed {
                let x = w.person_mut(p);
                let today: f64 = x.memories.iter().filter(|m| m.key == "memory.talk" && m.about == E::Country(a) && m.date == date).map(|m| m.weight.abs()).sum();
                let gain = attitude * (1.0 - today / rule.talk_day).max(0.0);
                remember(x, Memory::new(date, E::Country(a), gain, "memory.talk"), rs);
                refresh(w, p, rs);
            }
            table::settle(w, ctx.data, a, p, &laid);
            let offer = if offered > 0.0 { offer_heard(w, a, p, offered, rs) } else { Value::Null };
            Ok(Outcome { cause: None, key: "result.people.talk".into(), args: args! {"who" => E::Person(p)}, data: json!({"talk": id, "reply": reply, "pending": added, "offer": offer}) })
        }
        "people.deal" => {
            let p = cmd.person(w, "person")?;
            let demand = cmd.str("demand")?.to_string();
            let pay = cmd.opt_num("amount", 0.0).max(0.0);
            let matter = cmd.str("matter").unwrap_or("").to_string();
            let against = cmd.flag("against");
            if demand == "vote" && outrage(&w.person(p).traits, &matter, pay, rs) { return Ok(exposed(w, a, p, &matter, rs)); }
            let gap = if demand == "vote" { resist(w, ctx, a, p, &matter, against)? } else { 0.0 };
            let m = if demand == "vote" { vote_margin(w, a, p, &w.person(p).traits, gap, pay, rs) } else { deal_margin(w, a, p, &w.person(p).traits, &demand, pay, rs) };
            if m < if cmd.params.get("summary").is_some() { rule.summary_margin } else { 0.0 } { return Err(format!("{} does not accept these terms", w.person(p).called(&w.settings.lang))); }
            let cause = w.cause(Some(a), "cause.people.deal", args! {"who" => E::Person(p), "kind" => format!("#demand.people.{demand}")}, true);
            let home = w.person(p).country;
            if pay > 0.0 {
                let got = give(w, a, home, pay, GroupKind::MiddleClass, Flow::Bribe);
                crate::interest::purse::bribe(w, ctx.data, p, got);
                tie_between(w, E::Person(p), E::Country(a), TieKind::Funds, rule.deal_tie, true, vec![a]);
            }
            let mut note = Value::Null;
            match demand.as_str() {
                "information" => { let n = intel::tell(w, a, p, rs); crate::files::told(w, ctx.data, a, p); note = json!(if n > 0 { "opres.told" } else { "opres.told_nothing" }); }
                "silence" => for c in &mut w.countries { for o in &mut c.media { for q in &mut o.inquiries { if q.journalist == p || q.source == Some(p) { q.killed = true; } } } },
                "resign" => resign(w, p, Some(cause), true, rs),
                "vote" => promise(w, a, p, &matter, against, gap + rule.promise_over),
                _ => {}
            }
            remember(w.person_mut(p), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), if demand == "support" { rule.feel_deal[0] + rule.feel_deal[1] * m.clamp(0.0, rule.feel_deal[2]) } else { rule.feel_deal[3] }, "memory.deal") }, rs);
            refresh(w, p, rs);
            Ok(Outcome { args: args! {"who" => E::Person(p)}, data: json!({"note": note}), ..Outcome::ok("result.people.deal", cause) })
        }
        "people.confirm" => {
            let i = talk_id(w, cmd)?;
            let c = w.talks[i].pending.remove(cmd.num("index")? as usize);
            if cmd.flag("reject") { if c.action == "people.take_offer" { let _ = crate::interest::offers::refuse(w, ctx, c.num("offer")? as u32, false); } return Ok(Outcome { key: "result.people.rejected".into(), ..Default::default() }); }
            let c = Command { source: cmd.source, ..c };
            if c.action.starts_with("people.") { crate::apply(w, ctx, &c) } else { system(ctx, &c.action).ok_or("unknown action")?.apply(w, ctx, &c) }
        }
        _ => { let i = talk_id(w, cmd)?; w.talks[i].closed = true; w.talks[i].pending.clear(); Ok(Outcome { key: "result.people.close_talk".into(), ..Default::default() }) }
    }
}

fn offer_heard(w: &mut World, a: CountryId, p: PersonId, amount: f64, rs: &'static Rules) -> Value {
    let rule = &rs.talk;
    let date = w.date;
    let me = E::Person(p);
    if w.ops.iter().any(|o| o.kind == "bribe" && o.actor == a && o.target == me && o.started == date && o.params["spoken"] == true) { return Value::Null; }
    let traits = w.person(p).traits;
    let taken = bribe_margin(w, a, p, &traits, amount, rs) > 0.0;
    let cause = w.cause(Some(a), "cause.people.bribe", args! {"target" => me}, true);
    let id = OpId(w.ops.len() as u32);
    w.ops.push(Operation {
        id, kind: "bribe".into(), actor: a, target: me, params: json!({"person": me, "amount": amount, "spoken": true}), insiders: vec![Insider { person: p, since: date, version: 0 }], status: OpStatus::Failed, started: date, progress: 1.0, budget: amount,
        cause, detected_by: vec![], leak: None, versions: vec![], published: None, intercepted: None, case: Default::default(),
    });
    if !taken {
        remember(w.person_mut(p), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.feel_bribe[0] - rule.feel_bribe[1] * traits.integrity, "memory.bribe_offer") }, rs);
        refresh(w, p, rs);
    }
    json!({"op": id, "insulted": !taken})
}

pub(crate) fn promise(w: &mut World, a: CountryId, p: PersonId, matter: &str, against: bool, size: f64) {
    let v = if against { -size } else { size };
    let po = &mut w.country_mut(a).politics;
    match Matter::parse(matter) {
        Some(Matter::Bill(id)) => if let Some(b) = po.bills.iter_mut().find(|b| b.id == id) { b.promises.push((p, v)); },
        Some(Matter::Case(id)) => if let Some(c) = po.powers.court.as_mut().and_then(|k| k.cases.iter_mut().find(|c| c.id == id)) { c.promises.push((p, -v)); },
        None => {}
    }
}
fn exposed(w: &mut World, a: CountryId, p: PersonId, matter: &str, rs: &'static Rules) -> Outcome {
    let rule = &rs.talk;
    let (date, me) = (w.date, E::Person(p));
    let cause = w.cause(Some(a), "cause.people.court_pressure", args! {"who" => me}, false);
    let po = &mut w.country_mut(a).politics;
    if let (Some(Matter::Case(id)), Some(k)) = (Matter::parse(matter), po.powers.court.as_mut()) { if let Some(c) = k.cases.iter_mut().find(|c| c.id == id) { c.pressure += 1.0; } }
    po.legitimacy = (po.legitimacy - rule.judge_legitimacy).max(0.0);
    let x = w.person_mut(p);
    x.influence = (x.influence + rule.judge_influence).min(1.0);
    remember(x, Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), -rule.feel_pressed, "memory.court_pressure") }, rs);
    refresh(w, p, rs);
    for g in 0..10u8 { w.impact(E::Group(a, g), -rule.judge_groups, 0.0, cause); }
    w.emit(Event::new("politics.judge_speaks", rule.loud_judge).country(a).entity(me).cause(cause).args(args! {"country" => E::Country(a), "who" => me}));
    Outcome { args: args! {"who" => me}, ..Outcome::ok("result.people.exposed", cause) }
}

fn treaty_option(ctx: &Ctx, text: &str) -> Option<String> {
    let t = text.to_lowercase();
    let defs = system(ctx, "nations.treaty")?.actions(ctx.data);
    let def = defs.iter().find(|x| x.id == "nations.treaty")?;
    let options = def.params.iter().find_map(|p| if let ("kind", ParamKind::Choice { options }) = (p.id.as_str(), &p.kind) { Some(options) } else { None })?;
    let want: &[&str] = if t.contains("sojusz") || t.contains("alliance") { &["alliance"] } else if t.contains("obron") || t.contains("defen") { &["defense", "defence"] } else if t.contains("nieagres") || t.contains("aggress") { &["aggression"] } else { &["trade"] };
    options.iter().find(|o| want.iter().any(|k| o.contains(k))).cloned()
}
pub(crate) fn speaks_for_state(w: &World, p: PersonId) -> bool { let x = w.person(p); w.country(x.country).politics.leader() == p || matches!(x.office, Some(Office::HeadOfState | Office::HeadOfGovernment | Office::Foreign)) }

fn answer(w: &World, ctx: &Ctx, a: CountryId, p: PersonId, talk: usize, text: &str, laid: &[Thing], figures: &Value) -> (String, f64, Vec<Value>) {
    let rs = rules(ctx.data);
    let rule = &rs.talk;
    let lang = w.settings.lang.as_str();
    let d = ctx.data;
    let x = w.person(p);
    let t = &x.traits;
    let mut rng = ctx.rng("people.talk", (p.0 as u64) << 16 | w.talks[talk].lines.len() as u64);
    let feel = x.opinion_of(E::Country(a));
    let mut kind = intent(text);
    let rate = w.country(a).currency.per_usd.max(1e-9);
    let n = rng.below(rule.answers);
    let mood = if feel > rule.tone[0] { "warm" } else if feel > rule.tone[1] { "cool" } else { "hostile" };
    let mut args = args! {"me" => E::Person(p), "country" => E::Country(a), "goal" => format!("#goal.{}", x.goal), "leader" => E::Person(w.country(a).politics.leader())};
    let item = |act: &str, params: Value, key: &str| json!({"action": act, "params": params, "summary": w.render(d, lang, key, &args! {"who" => E::Person(p)})});
    let me = E::Person(p);
    let mut pending = vec![];
    let mut change = 0.0;
    let votes = matters(w, a, p);
    let matter = laid.iter().filter(|x| matches!(x, Thing::Bill(_))).map(Thing::id).find(|x| votes.iter().any(|m| m.0 == *x));
    let mut seen: Vec<Thing> = laid.iter().filter(|x| matter.as_ref() != Some(&x.id())).cloned().collect();
    if kind == Intent::File && seen.is_empty() {
        let before: Vec<Thing> = w.talks[talk].lines.iter().flat_map(|l| &l.laid).filter_map(|s| Thing::parse(s)).collect();
        seen.extend(table::named(w, d, a, text, &before));
        if seen.is_empty() { if crate::files::all(w, d, a).is_empty() { kind = Intent::Other; } else { return (w.render(d, lang, &format!("talk.file.which.{n}"), &args), 0.0, vec![]); } }
    }
    let hot = matches!(kind, Intent::Threat | Intent::Insult);
    let mut said = vec![];
    for y in seen.iter().filter(|y| !hot || **y == Thing::File(me)) {
        let Some(z) = table::answer(w, ctx, a, p, y, text, figures.get(y.id())) else { continue };
        change += z.change;
        if let Some((key, prm)) = z.give { let file = prm["file"].as_str().and_then(|s| s.parse::<E>().ok()).unwrap_or(me); pending.push(json!({"action": "people.give_file", "params": prm, "summary": w.render(d, lang, &key, &args! {"who" => file, "to" => E::Country(x.country)})})); }
        said.push(w.render(d, lang, &format!("{}.{n}", z.key), &z.args));
    }
    if matter.is_some() { kind = Intent::Vote; } else if !said.is_empty() { return (said.join(" "), change, pending); }
    let key = match kind {
        Intent::Threat => {
            let sev = menace(if text.to_lowercase().contains("rodzin") || text.to_lowercase().contains("family") { "relative" } else { "person" }, text, rs);
            let scared = threat_margin(sev, if x.country == a { rule.threat_heard[0] } else { rule.threat_heard[1] }, t, "support", rs) > 0.0;
            change = rule.said_threat;
            pending.push(item("people.threaten", json!({"person": me, "text": text, "against": "person", "demand": "support"}), "pending.people.threaten"));
            format!("talk.threat.{}.{n}", if scared { "scared" } else { "defiant" })
        }
        Intent::Resign | Intent::Silence | Intent::Information | Intent::Support => {
            let demand = match kind { Intent::Resign => "resign", Intent::Silence => "silence", Intent::Information => "information", _ => "support" };
            let pay = amount(text) / rate;
            let m = deal_margin(w, a, p, t, demand, pay, rs);
            let how = if m > 0.0 {
                let mut prm = json!({"person": me, "demand": demand});
                if pay > 0.0 { prm["amount"] = json!(pay); }
                pending.push(item("people.deal", prm, &format!("pending.people.{demand}")));
                change = rule.said_ask;
                "agree"
            } else if let Some(c) = price(w, a, p, demand, rs) {
                let c = round_money(c);
                args.insert("n".into(), json!(money(c)));
                pending.push(item("people.deal", json!({"person": me, "demand": demand, "amount": c}), &format!("pending.people.{demand}")));
                "price"
            } else { if pay > 0.0 && t.integrity > rule.said_money_from { change = rule.said_money; } "refuse" };
            format!("talk.{}.{how}.{n}", kind.id())
        }
        Intent::Vote if !matters(w, a, p).is_empty() => {
            let list: Vec<_> = votes.iter().filter(|m| matter.as_ref().is_none_or(|x| *x == m.0)).cloned().collect();
            let t2 = text.to_lowercase();
            let hit = |title: &str| title.to_lowercase().split_whitespace().filter(|z| z.chars().count() > 3 && t2.contains(&z.chars().take(5).collect::<String>())).count();
            let (m, title) = list.iter().enumerate().max_by_key(|(i, x)| (hit(&x.1), std::cmp::Reverse(*i))).map(|x| x.1.clone()).unwrap_or_default();
            let against = ["przeciw", "against", "odrzuc", "reject", "zawetuj", "veto"].iter().any(|k| t2.contains(k));
            args.insert("title".into(), json!(title));
            let pay = amount(text) / rate;
            let base = json!({"person": me, "demand": "vote", "matter": m, "against": against});
            let how = match resist(w, ctx, a, p, &m, against) {
                Err(_) => "refuse",
                Ok(_) if outrage(t, &m, pay, rs) => { change = rule.said_case; "court" }
                Ok(gap) if vote_margin(w, a, p, t, gap, pay, rs) > 0.0 => { let mut prm = base; if pay > 0.0 { prm["amount"] = json!(pay); } pending.push(item("people.deal", prm, "pending.people.vote")); change = rule.said_agreed; if gap <= 0.0 { "already" } else { "agree" } }
                Ok(gap) => {
                    let need = vote_need(w, a, p, t, gap, rs) + rule.pay[2] * t.integrity * t.integrity;
                    let k = (need / (rule.pay[0] * (rule.pay[1] + t.greed))).exp() - 1.0;
                    if t.integrity < rule.vote_unbought && k < rule.vote_price_most { let c = round_money(fx(w, x.country, a, k * purse(w, p, rs) * rule.price_over)); args.insert("n".into(), json!(money(c))); let mut prm = base; prm["amount"] = json!(c); pending.push(item("people.deal", prm, "pending.people.vote")); "price" } else { "refuse" }
                }
            };
            format!("talk.vote.{how}.{n}")
        }
        Intent::Agent => {
            let pay = amount(text) / rate;
            let ok = x.country != a && recruit_margin(w, a, p, t, pay, rs) > 0.0;
            if ok { pending.push(item("people.recruit", json!({"person": me, "budget": pay}), "pending.people.recruit")); } else { change = rule.said_spy; }
            format!("talk.agent.{}.{n}", if ok { "agree" } else { "refuse" })
        }
        Intent::Treaty if x.country != a && speaks_for_state(w, p) => {
            let cmd = treaty_option(ctx, text).map(|k| Command::new(a, Source::Player, "nations.treaty", json!({"country": E::Country(x.country), "kind": k})));
            let ok = cmd.as_ref().and_then(|c| inner_preview(w, ctx, c).ok()).is_some_and(|q| q.success.is_none_or(|s| s > rule.treaty_from));
            if let (true, Some(c)) = (ok, cmd) { pending.push(item("nations.treaty", c.params, "pending.nations.treaty")); }
            format!("talk.treaty.{}.{n}", if ok { "agree" } else { "refuse" })
        }
        Intent::Praise => { change = rule.said_praise[0] * (rule.said_praise[1] - t.cunning); format!("talk.praise.{mood}.{n}") }
        Intent::Insult => { change = rule.said_insult[0] - rule.said_insult[1] * t.aggression; format!("talk.insult.{mood}.{n}") }
        k => format!("talk.{}.{mood}.{n}", if matches!(k, Intent::Treaty | Intent::Vote | Intent::File) { "other" } else { k.id() }),
    };
    let mut out = w.render(d, lang, &key, &args);
    if matches!(kind, Intent::Opinion | Intent::Support | Intent::Other) {
        if let Some(c) = grudge(w, x, a, feel, rs).and_then(|c| w.causes.get(c.i())) {
            let mut b = c.args.clone();
            b.insert("a_why".into(), json!(format!("#{}", c.key)));
            out = format!("{out} {}", w.render(d, lang, &format!("talk.tail.{}.{n}", if feel >= 0.0 { "good" } else { "bad" }), &b));
        }
    }
    if !said.is_empty() { out = format!("{} {out}", said.join(" ")); }
    (out, change, pending)
}
fn grudge(w: &World, x: &Person, a: CountryId, feel: f64, rs: &'static Rules) -> Option<CauseId> {
    let rule = &rs.talk;
    x.memories.iter().filter(|m| m.about == E::Country(a) && (m.weight > 0.0) == (feel >= 0.0) && m.weight.abs() > rule.grudge_least).filter_map(|m| m.cause.map(|c| (c, strength(m, w.date, rs).abs()))).filter(|(c, _)| w.causes.get(c.i()).is_some_and(|c| !c.secret && !c.key.starts_with("cause.people.scandal"))).max_by(|p, q| p.1.total_cmp(&q.1)).map(|x| x.0)
}
fn round_money(x: f64) -> f64 { let k = 10f64.powf(x.max(1e-6).log10().floor() - 1.0); (x / k).ceil() * k }
pub fn money(millions: f64) -> String { format!("¤{millions}¤") }

pub fn talk_actions(w: &World, ctx: &Ctx, actor: CountryId, p: PersonId, files: &[E]) -> Value {
    let lang = w.settings.lang.as_str();
    let x = w.person(p);
    let me = E::Person(p);
    let mut v: Vec<(String, Value)> = vec![];
    if w.country(actor).politics.leader() != p {
        v.push(("people.deal".into(), json!({"person": me, "demand": &DEALS[..4], "amount": "number, millions of the player's currency, optional"})));
        let m = matters(w, actor, p);
        if !m.is_empty() { v.push(("people.deal".into(), json!({"person": me, "demand": "vote", "matter": m.iter().map(|x| format!("{} = {}", x.0, x.1)).collect::<Vec<_>>(), "against": "bool: true to vote against", "amount": "number, millions of the player's currency, optional"}))); }
    }
    if x.country != actor {
        v.push(("people.recruit".into(), json!({"person": me, "budget": "number, millions of the player's currency"})));
        if x.roles.contains(&Role::Officer) { v.push(("people.turn_officer".into(), json!({"person": me, "budget": "number, millions of the player's currency"}))); }
    }
    for f in files {
        let Some(mut prm) = table::handing(w, actor, p, *f, "support") else { continue };
        if inner_preview(w, ctx, &Command::new(actor, Source::Player, "people.give_file", prm.clone())).is_err() { continue; }
        if prm["demand"].is_string() { prm["demand"] = json!(crate::ops::DEMANDS); }
        v.push(("people.give_file".into(), prm));
    }
    let nations = system(ctx, "nations.treaty").map(|s| s.actions(ctx.data)).unwrap_or_default();
    if x.country != actor && speaks_for_state(w, p) {
        let there = E::Country(x.country);
        for id in ["nations.treaty", "nations.contract", "nations.lift_sanctions", "nations.aid", "nations.peace"] {
            let Some(def) = nations.iter().find(|a| a.id == id) else { continue };
            if id == "nations.peace" && !at_war(w, actor, x.country) { continue; }
            let mut prm = json!({"country": there});
            for q in def.params.iter().filter(|q| q.id != "country") { prm[&q.id] = describe(&q.kind, q.optional); }
            if id == "nations.treaty" {
                let open: Vec<&str> = prm["kind"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|k| inner_preview(w, ctx, &Command::new(actor, Source::Player, id, json!({"country": there, "kind": k}))).is_ok()).collect();
                if open.is_empty() { continue; }
                prm["kind"] = json!(open);
            }
            v.push((id.into(), prm));
        }
    }
    if x.country == actor {
        let politics = system(ctx, "politics.bill").map(|s| s.actions(ctx.data)).unwrap_or_default();
        for def in politics.iter().filter(|a| !a.editor && a.params.iter().any(|q| q.id == "person" || q.id == "party")).take(4) {
            let mut prm = json!({});
            for q in &def.params { prm[&q.id] = match (q.id.as_str(), x.party) { ("person", _) => json!(me), ("party", Some(i)) => json!(E::Party(actor, i)), _ => describe(&q.kind, q.optional) }; }
            v.push((def.id.clone(), prm));
        }
    }
    json!(v.into_iter().map(|(a, prm)| json!({"description": ctx.data.text(lang, &format!("action.{a}.desc")), "action": a, "params": prm})).collect::<Vec<_>>())
}
fn describe(k: &ParamKind, optional: bool) -> Value {
    let s = match k { ParamKind::Choice { options } => return json!(options), ParamKind::Number { min, max, unit } => format!("number {min}..{max} ({unit})"), ParamKind::Bool => "bool".into(), ParamKind::Country => "ISO3".into(), ParamKind::Good => "good id".into(), ParamKind::Region => "region id".into(), _ => "text".into() };
    json!(if optional { format!("{s}, optional") } else { s })
}

pub fn persona(w: &World, ctx: &Ctx, viewer: Viewer, p: PersonId) -> Value {
    let rs = rules(ctx.data);
    let rule = &rs.talk;
    let d = ctx.data;
    let lang = w.settings.lang.as_str();
    let x = w.person(p);
    let me = E::Person(p);
    let own = E::Country(x.country);
    let text = |k: &str| d.text(lang, k).to_string();
    let name = |e: E| w.name(d, e, lang);
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let all = Viewer { country: None, omniscient: true };
    let thinks = |about: E| -> Vec<String> { reasons_about(w, all, p, about, rs).iter().filter(|r| r.value.abs() > rule.thought_least && r.known).take(rule.thoughts).map(|r| format!("{} ({:+.2})", w.render(d, lang, &r.key, &r.args), r.value)).collect() };
    let level = |v: f64| if v > rule.level_words[0] { "very high" } else if v > rule.level_words[1] { "high" } else if v > rule.level_words[2] { "average" } else if v > rule.level_words[3] { "low" } else { "very low" };
    let t = &x.traits;
    let axis = |v: f64, lo: &str, hi: &str| if v.abs() < rule.axis_words[0] { "centre".to_string() } else { format!("{}{}", if v.abs() > rule.axis_words[1] { "strongly " } else { "" }, if v < 0.0 { lo } else { hi }) };
    let ties: Vec<String> = { let mut v: Vec<&Tie> = w.ties.of(me).filter(|t| !matches!((t.kind, t.to), (TieKind::Leverage, E::Country(_)))).collect(); v.sort_by(|a, b| b.strength.abs().total_cmp(&a.strength.abs())); v.iter().take(rule.ties_told).map(|t| format!("{}: {}{}", text(&format!("tie.{}", tie_id(t.kind))), name(t.to), if t.hidden { " [secret]" } else { "" })).collect() };
    let plans: Vec<Value> = w.ops.iter().filter(|o| matches!(o.status, OpStatus::Preparing | OpStatus::Running) || w.date.months_since(o.started) < rule.ops_told).filter_map(|o| o.insiders.iter().find(|i| i.person == p).map(|i| json!({"kind": text(&format!("op.{}", o.kind)), "target": name(o.target), "told": o.versions.get(i.version as usize), "disapproval": round(leak::opposition(w, o, p, rs)), "public": o.published.is_some()}))).collect();
    let news: Vec<String> = w.events.iter().rev().take_while(|e| w.date.months_since(e.date) <= rule.news_back).filter(|e| e.visibility == Visibility::Public && (e.entities.contains(&me) || e.countries.contains(&x.country) && e.importance > rule.news_told[0] || e.importance > rule.news_told[1])).take(rule.news_most).map(|e| w.render(d, lang, &format!("event.{}.title", e.key), &e.args)).collect();
    let co = w.country(x.country);
    let talk_country = viewer.country.map(E::Country).unwrap_or(own);
    let mut out = json!({
        "name": x.called(lang), "gender": if x.female { "female" } else { "male" }, "age": x.age(w.date), "country": name(own),
        "position": x.office.map(|o| text(&format!("office.{}", o.id()))).unwrap_or_else(|| text(&role_key(x))),
        "party": x.party.map(|i| name(E::Party(x.country, i))), "in_government": x.party.is_some_and(|i| co.politics.governing(i)) || x.office.is_some_and(|o| o != Office::OppositionLeader),
        "works_for": x.employer.map(name), "status": x.status, "influence": round(x.influence),
        "character": {"ambition": level(t.ambition), "courage": level(t.courage), "greed": level(t.greed), "integrity": level(t.integrity), "loyalty": level(t.loyalty), "cunning": level(t.cunning), "empathy": level(t.empathy), "aggression": level(t.aggression), "competence": level(x.calling())},
        "views": {"economy": axis(x.views[0], "left-wing", "free-market"), "society": axis(x.views[1], "progressive", "conservative"), "state": axis(x.views[2], "liberal", "authoritarian"), "foreign": axis(x.views[3], "internationalist", "nationalist")},
        "wants": text(&format!("goal.{}", x.goal)),
        "fears": {"general_fear": level(x.fear), "stress": level(x.stress), "hides": x.secrets.iter().filter(|s| !s.public && !s.fake).map(|s| w.render(d, lang, &format!("secret.{}", s.key), &s.args)).collect::<Vec<_>>()},
        "family": x.family.iter().filter(|r| r.alive).map(|r| json!({"name": spelled(&r.name, lang), "relation": text(&format!("relation.{}", r.relation)), "adult": r.adult})).collect::<Vec<_>>(),
        "ties": ties, "attitude_to_own_government": round(x.opinion_of(own)), "true_feeling_about_own_government": round(feeling(w, p, rs)), "why": thinks(own),
        "secret_plans_known": plans, "recent_news": news,
        "situation": {"approval": round(co.politics.approval), "stability": round(co.politics.stability), "inflation": round(co.econ.m.inflation), "unemployment": round(co.econ.m.unemployment), "regime": co.politics.regime},
    });
    if !x.vitals.ills.is_empty() || x.vitals.away.is_some() { out["health"] = json!({"illnesses": x.vitals.ills.iter().map(|i| text(&format!("illness.{}", i.kind))).collect::<Vec<_>>(), "unable_to_work": x.vitals.away.is_some(), "kept_secret": x.vitals.hush}); }
    let crisis = viewer.country.into_iter().chain([x.country]).filter_map(|c| w.country(c).politics.crisis.open.as_ref()).find(|k| k.cast.values().any(|q| *q == p));
    if let Some(k) = crisis {
        out["crisis_right_now"] = json!({"what": text(&format!("crisis.{}.title", k.kind)), "stage": text(&format!("crisis.{}.{}", k.kind, k.phase)), "own_role": k.cast.iter().find(|r| *r.1 == p).map(|r| text(&format!("crisis.role.{}", r.0))), "hours_left": (k.due - k.hour).round(), "tension": level(k.gauges.get("tension").copied().unwrap_or(0.5)), "latest_reports": k.feed.iter().rev().filter(|f| f.kind != "secret").take(4).map(|f| w.render(d, lang, &f.key, &f.args)).collect::<Vec<_>>()});
    }
    if let Some(c) = viewer.country {
        out["talks_to"] = json!({"leader": w.people.get(w.country(c).politics.leader().i()).map(|p| p.called(lang)), "country": name(E::Country(c)), "own_government": c == x.country, "attitude": round(x.opinion_of(talk_country)), "relations_between_countries": round(w.diplomacy.score(x.country, c))});
        if c != x.country { out["why_attitude_to_interlocutor"] = json!(thinks(talk_country)); }
        let hold: Vec<String> = w.ties.of(me).filter(|t| t.to == talk_country && matches!(t.kind, TieKind::Leverage | TieKind::Funds)).map(|t| text(&format!("tie.{}", tie_id(t.kind)))).collect();
        out["interlocutor_controls_by"] = json!(hold);
        let votes: Vec<String> = matters(w, c, p).iter().take(rule.votes_told).map(|m| format!("{} ({}): {}", m.0, m.1, stand(w, ctx, c, p, &m.0).map_or("undecided".into(), |s| format!("{} ({s:+.2})", if s > 0.0 { "for the government" } else { "against" })))).collect();
        if !votes.is_empty() { out["own_votes_ahead"] = json!(votes); }
        out["private_terms"] = json!(["support", "silence", "information", "resign"].map(|k| { let m = deal_margin(w, c, p, t, k, 0.0, rs); (k, if m > 0.0 { "yes".to_string() } else if let Some(x) = price(w, c, p, k, rs) { format!("for about {}", money(round_money(x))) } else { "no".to_string() }) }).into_iter().collect::<std::collections::BTreeMap<_, _>>());
    }
    out
}

pub fn suggestions(w: &World, ctx: &Ctx, a: CountryId, p: PersonId) -> Vec<Value> {
    let x = w.person(p);
    let mut keys = vec!["opinion"];
    if x.country == a || x.party.is_some() || speaks_for_state(w, p) { keys.push("support"); }
    if matches!(x.roles[0], Role::Journalist | Role::Editor) { keys.push("silence"); }
    if matches!(x.roles[0], Role::Spy | Role::Officer | Role::Criminal | Role::Minister | Role::Journalist) { keys.push("information"); }
    if x.country != a { keys.push(if speaks_for_state(w, p) { "treaty" } else { "agent" }); }
    if x.office.is_some() && x.country == a { keys.push("resign"); }
    if !matters(w, a, p).is_empty() { keys.insert(0, "vote"); }
    keys.push("threat");
    keys.into_iter().map(|k| json!({"id": k, "text": w.render(ctx.data, &w.settings.lang, &format!("suggest.people.{k}"), &args! {"who" => E::Person(p), "country" => E::Country(x.country), "title" => matters(w, a, p).first().map_or(String::new(), |m| m.1.clone())})})).collect()
}
