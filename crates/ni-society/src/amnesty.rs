use crate::prison;
use ni_core::prelude::*;
use EntityRef as E;

pub const ACTION: &str = "society.amnesty";

pub fn defs() -> Vec<ActionDef> {
    vec![action(ACTION, "society", false, vec![param("who", ParamKind::Choice { options: FREED.map(String::from).to_vec() }), optional("share", ParamKind::Number { min: 0.0, max: 1.0, unit: "share".into() }), optional("months", ParamKind::Number { min: 0.0, max: 240.0, unit: "months".into() })])]
}
struct Wish { who: String, share: f64, months: i32 }
fn read(cmd: &Command) -> Result<Wish, String> {
    let who = cmd.str("who")?.to_string();
    if !FREED.contains(&who.as_str()) { return Err("unknown group of prisoners".into()); }
    let num = |k: &str, or: f64| cmd.num(k).ok().filter(|x| x.is_finite()).unwrap_or(or);
    Ok(Wish { who, share: num("share", 1.0).clamp(0.0, 1.0), months: num("months", 0.0).clamp(0.0, 480.0) as i32 })
}
pub struct Guess { pub freed: f64, pub part: f64, pub crime: f64, pub saved: f64, pub mood: f64, pub glad: f64 }
pub fn guess(c: &Country, r: &PrisonRules, who: &str, share: f64, months: i32) -> Guess {
    let x = &c.society.prisons;
    let (held, wait) = x.touched(r, who, share, months);
    let freed: f64 = held.iter().chain(&wait).sum();
    let crime = (r.jump(x, who, share, months) * prison::temptation(c, r)).exp_m1().min(r.crime_bound[1] / c.society.crime.max(1e-9) - 1.0);
    let (mood, glad) = r.feeling(x, c.society.crime * crime, &held);
    Guess { freed, part: freed / x.total().max(1e-9), crime, saved: r.keep * freed * 1e-5, mood, glad }
}
fn allowed(w: &World, c: &Country, r: &PrisonRules, g: &Guess) -> Result<(), String> {
    if !c.society.prisons.ready { return Err("the prisons are still being counted, try next month".into()); }
    if g.freed < r.freed_least { return Err("there is nobody in prison to release this way".into()); }
    if c.politics.regime.democratic() {
        if g.part > r.pardon_most + 1e-9 { return Err("a pardon may cover at most a tenth of the prisoners, a wider amnesty needs an act of parliament".into()); }
        if c.society.prisons.amnesty.is_some_and(|d| w.date.months_since(d) < r.pardon_pause) { return Err("a year must pass between pardons".into()); }
    }
    Ok(())
}
pub fn preview(w: &World, d: &GameData, cmd: &Command) -> Result<Preview, String> {
    let r = prison_rules(d);
    let c = w.country(cmd.actor);
    let k = read(cmd)?;
    let g = guess(c, r, &k.who, k.share, k.months);
    allowed(w, c, r, &g)?;
    let mut p = Preview { cost: Cost { capital: r.pardon_capital[0] + r.pardon_capital[1] * g.part, money: 0.0, covert: 0.0 }, ..Default::default() };
    for i in 0..10 {
        let who = E::Group(c.id, i as u8);
        let (bad, good) = (g.mood * r.fear_groups[i], g.glad * r.glad_groups[i]);
        if bad < -r.feeling_shown { p.losers.push((who, bad, "why.crime".into())); }
        if good > r.feeling_shown { p.winners.push((who, good, "why.political_prisoners".into())); }
    }
    p.effects = [("prisoners", -g.part), ("crime", g.crime), ("prison_cost", -g.saved)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    if g.crime > r.warn_crime { p.warnings.push("warn.amnesty_crime".into()); }
    if k.months == 0 && matches!(k.who.as_str(), "all" | "violent") { p.warnings.push("warn.amnesty_violent".into()); }
    Ok(p)
}
pub fn apply(w: &mut World, d: &GameData, cmd: &Command) -> Result<Outcome, String> {
    let r = prison_rules(d);
    let k = read(cmd)?;
    let me = cmd.actor;
    let g = guess(w.country(me), r, &k.who, k.share, k.months);
    allowed(w, w.country(me), r, &g)?;
    let people = w.country(me).population();
    let cause = w.cause(Some(me), "cause.amnesty", args! {"who" => format!("#freed.{}", k.who)}, false);
    let freed = ni_core::laws::amnesty(w, d, me, &k.who, k.share, k.months, cause);
    for i in 0..10 { w.impact(E::Group(me, i as u8), g.mood * r.fear_groups[i] + g.glad * r.glad_groups[i], 0.0, cause); }
    Ok(Outcome { cause: Some(cause), key: "result.amnesty".into(), args: args! {"freed" => (freed * people / 100.0).round()}, data: Value::Null })
}
pub fn candidates(w: &World, d: &GameData, actor: CountryId) -> Vec<Candidate> {
    let r = prison_rules(d);
    let c = w.country(actor);
    let x = &c.society.prisons;
    if !x.ready || !c.full() { return vec![]; }
    let turn = json!((w.date.0 / 12).to_string());
    let open = c.politics.regime.democratic();
    let mut out = vec![];
    let mut offer = |who: &str, months: i32, share: f64, key: &str, v: &[(&str, f64)]| {
        let whole = guess(c, r, who, 1.0, months);
        let share = if open { share.min(0.999 * r.pardon_most / whole.part.max(1e-9)) } else { share };
        let g = guess(c, r, who, share, months);
        if allowed(w, c, r, &g).is_err() { return; }
        let mut value: std::collections::BTreeMap<String, f64> = v.iter().map(|(k, z)| (k.to_string(), *z)).collect();
        *value.entry("survival".into()).or_default() += r.offer_worth[0] * (g.mood + g.glad);
        *value.entry("stability".into()).or_default() -= r.offer_worth[1] * g.crime;
        *value.entry("wealth".into()).or_default() += r.offer_worth[2] * g.saved;
        out.push(Candidate { action: ACTION.into(), params: json!({"who": who, "share": share, "months": months, "_turn": turn}), key: key.into(), args: args! {}, value });
    };
    let tight = x.crowd() / x.at("crowd").max(1.0) - 1.0;
    let s = r.offer_crowded;
    if tight > s[0] || x.strain > s[1] { offer("all", r.offer_months, 1.0, "option.amnesty_crowded", &[("stability", s[2] * tight.max(0.0) + s[3] * (x.strain - s[4]).max(0.0))]); }
    let s = r.offer_political;
    if x.held[4] > s[0] && c.society.mood < s[1] { offer("political", 0, 1.0, "option.amnesty_political", &[("prestige", s[2]), ("power", s[3]), ("stability", s[4] * (s[1] - c.society.mood))]); }
    out
}
pub fn view(w: &World, d: &GameData, c: &Country) -> Value {
    let r = prison_rules(d);
    let x = &c.society.prisons;
    if !x.ready { return Value::Null; }
    let heads = c.population() * 1000.0 / 1e5;
    let named = w.people.iter().filter(|p| p.country == c.id && p.status == LifeStatus::Arrested).count();
    let causes: Vec<Value> = (0..5).map(|k| json!({"id": HELD[k], "inmates": x.cause(k) * heads, "rate": x.cause(k), "remand": x.wait[k] * heads, "months": if k < 4 { x.term[k] } else { 0.0 }, "returns": if k < 4 { back_within(r, x.returning(r, k) * prison::temptation(c, r)) } else { 0.0 }})).collect();
    let options: Vec<Value> = [("all", 0), ("all", 12), ("all", 24), ("drugs", 0), ("property", 0), ("political", 0), ("remand", 0)].iter().map(|(who, months)| { let g = guess(c, r, who, 1.0, *months); json!({"id": format!("{who}_{months}"), "who": who, "months": months, "freed": g.freed * heads, "share": g.part, "crime": g.crime, "by_law": c.politics.regime.democratic() && g.part > r.pardon_most}) }).collect();
    let released = x.loose * heads;
    let known = |k: &str| !x.filled.iter().any(|f| f == k);
    let made: Vec<Value> = ["women", "young", "foreign", "short", "work"].iter().map(|k| json!({"id": k, "share": x.at(&format!("made.{k}")), "known": known(k)})).collect();
    let courts = json!({"backlog": x.backlog(), "backlog_start": x.at("backlog"), "judges": x.at("made.judges"), "decided": x.judged, "remand_months": x.stay, "remand_start": x.at("stay"), "known": known("backlog")});
    let staff = json!({"people": x.crew * heads, "needed": x.crew_needed() * heads, "per_inmate": x.crew / x.total().max(1e-9), "known": known("staff")});
    json!({"inmates": x.total() * heads, "rate": x.total(), "rate_start": x.at("total"), "capacity": x.room * heads, "crowding": x.crowd(), "crowding_start": x.at("crowd"), "remand": x.remand() / x.total().max(1e-9), "entered": x.entered * heads * 12.0, "left": x.left * heads * 12.0, "cost": x.due, "cost_gdp": x.due / c.econ.m.gdp.max(1e-9), "cost_head": x.due / (x.total() * heads).max(1e-9),
        "stay": x.held[..4].iter().sum::<f64>() / x.left.max(1e-9), "causes": causes, "causes_known": known("mix"), "reoffend": returning(c, r), "released": released, "crime_effect": x.bite - 1.0, "strain": x.strain, "riot": x.riot, "riots": x.riots, "amnesty": x.amnesty, "named": named, "options": options, "made": made, "courts": courts, "staff": staff, "deaths": x.died * heads * 12.0, "ruling": x.ruling, "rulings": x.rulings, "redress": x.redress * c.econ.m.gdp, "work": prison::work(x), "year": w.settings.start.year(), "pardon_limit": if c.politics.regime.democratic() { r.pardon_most } else { 1.0 }})
}
fn back_within(r: &PrisonRules, month: f64) -> f64 { 1.0 - (1.0 - month).max(0.0).powi(r.returns_months) }
fn returning(c: &Country, r: &PrisonRules) -> f64 {
    let x = &c.society.prisons;
    let all: f64 = x.out.iter().sum::<f64>().max(1e-9);
    back_within(r, (0..4).map(|k| x.returning(r, k) * x.out[k]).sum::<f64>() / all * prison::temptation(c, r))
}
pub fn card(w: &World, d: &GameData, ask: &CardAsk) -> Option<Card> {
    let r = prison_rules(d);
    let c = w.country(ask.country);
    let x = &c.society.prisons;
    if !x.ready { return None; }
    let heads = c.population() / 1e5;
    Some(match ask.concept {
        "prisoners" => Card::of(x.total()).fact("#card.inmates", x.total() * heads, "people", "").fact("#card.rate_start", x.at("total"), "number", "").fact("#card.entered_year", x.entered * heads * 12.0, "people", "").fact("#card.left_year", x.left * heads * 12.0, "people", "").parts((0..5).map(|k| CardPart::new(format!("#freed.{}", HELD[k]), x.cause(k)))),
        "inmates" => Card::of(x.total() * heads).fact("#concept.prisoners", x.total(), "number", "prisoners").fact("#card.entered_year", x.entered * heads * 12.0, "people", "").fact("#card.left_year", x.left * heads * 12.0, "people", ""),
        "prison_places" => Card::of(x.room * heads).fact("#concept.inmates", x.total() * heads, "people", "inmates").fact("#concept.prison_crowding", x.crowd(), "percent0", "prison_crowding"),
        "prison_crowding" => Card::of(x.crowd()).fact("#card.places", x.room * heads, "people", "").fact("#card.crowding_start", x.at("crowd"), "percent0", "").fact("#card.riots", x.riots as f64, "number", "").fact("#card.strain", x.strain.min(1.0), "percent0", ""),
        "prison_bill" => Card::of(x.due).fact("#concept.prison_cost", x.due / c.econ.m.gdp.max(1e-9), "rate", "prison_cost"),
        "prison_cost" => Card::of(x.due / c.econ.m.gdp.max(1e-9)).fact("#card.cost_inmate", x.cost(r) * 1e5 / x.total().max(1e-9), "number1", "").fact("#card.prison_staff", x.crew * heads, "people", "").fact("#card.cost_staff", r.staff_pay * x.crew * 1e-5 / x.cost(r).max(1e-12), "percent0", "").fact("#card.cost_extra", x.extra, "rate", ""),
        "prison_term" => Card::of(x.held[..4].iter().sum::<f64>() / x.left.max(1e-9)).fact("#card.term_violent", x.term[0], "months", "").fact("#card.term_other", x.term[1], "months", "").fact("#card.remand", x.stay, "months", "").fact("#card.backlog", x.backlog(), "months", ""),
        "court_backlog" => Card::of(x.backlog()).fact("#card.backlog_start", x.at("backlog"), "months", ""),
        "remand_wait" => Card::of(x.stay).fact("#card.wait_start", x.at("stay"), "months", "").fact("#card.held_waiting", x.remand() * heads, "people", ""),
        "reoffending" => Card::of(returning(c, r)).fact("#card.released", x.loose * heads, "people", "").fact("#card.back_year", x.back * heads * 12.0, "people", "").fact("#concept.unemployment", c.econ.m.unemployment, "percent", "unemployment"),
        "prison_cause" => { let k = HELD.iter().position(|h| *h == ask.item)?; let v = Card::of(x.cause(k) * heads); let v = match x.term.get(k) { Some(t) if *t > 0.0 => v.fact("#concept.prison_term", *t, "months", "prison_term"), _ => v }; v.fact("#card.remand", x.stay, "months", "prison_term") }
        _ => return None,
    })
}
