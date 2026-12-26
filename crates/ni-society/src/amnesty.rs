use crate::prison;
use ni_core::prelude::*;
use EntityRef as E;

pub const ACTION: &str = "society.amnesty";
const PARDON: f64 = 0.1;
const MOOD: [f64; 10] = [1.0, 1.0, 1.0, 1.1, 0.7, 1.0, 1.2, 0.5, 1.4, 0.6];
const GLAD: [f64; 10] = [0.8, 0.5, 0.8, 1.0, 1.6, 0.6, 0.8, 1.8, 0.4, 0.8];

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
pub fn guess(c: &Country, who: &str, share: f64, months: i32) -> Guess {
    let x = &c.society.prisons;
    let (held, wait) = x.touched(who, share, months);
    let freed: f64 = held.iter().chain(&wait).sum();
    let risky: f64 = (0..5).map(|k| (held[k] + wait[k]) * HARM[k]).sum();
    let crime = ((spared(x.dangerous()) - spared(x.dangerous() - risky)) * prison::temptation(c)).exp_m1();
    Guess { freed, part: freed / x.total().max(1e-9), crime, saved: 0.4 * x.price * freed * 1e-5, mood: -(1.2 * c.society.crime * crime + 0.05 * held[0] / x.held[0].max(1e-9)).min(0.25), glad: if x.held[4] > 0.5 { 0.05 * held[4] / x.held[4] } else { 0.0 } }
}
fn allowed(w: &World, c: &Country, g: &Guess) -> Result<(), String> {
    if !c.society.prisons.ready { return Err("the prisons are still being counted, try next month".into()); }
    if g.freed < 0.01 { return Err("there is nobody in prison to release this way".into()); }
    if c.politics.regime.democratic() {
        if g.part > PARDON + 1e-9 { return Err("a pardon may cover at most a tenth of the prisoners, a wider amnesty needs an act of parliament".into()); }
        if c.society.prisons.amnesty.is_some_and(|d| w.date.months_since(d) < 12) { return Err("a year must pass between pardons".into()); }
    }
    Ok(())
}
pub fn preview(w: &World, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let k = read(cmd)?;
    let g = guess(c, &k.who, k.share, k.months);
    allowed(w, c, &g)?;
    let mut p = Preview { cost: Cost { capital: 2.0 + 25.0 * g.part, money: 0.0, covert: 0.0 }, ..Default::default() };
    for i in 0..10 {
        let who = E::Group(c.id, i as u8);
        let (bad, good) = (g.mood * MOOD[i], g.glad * GLAD[i]);
        if bad < -0.002 { p.losers.push((who, bad, "why.crime".into())); }
        if good > 0.002 { p.winners.push((who, good, "why.political_prisoners".into())); }
    }
    p.effects = [("prisoners", -g.part), ("crime", g.crime), ("prison_cost", -g.saved)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    if g.crime > 0.1 { p.warnings.push("warn.amnesty_crime".into()); }
    if k.months == 0 && matches!(k.who.as_str(), "all" | "violent") { p.warnings.push("warn.amnesty_violent".into()); }
    Ok(p)
}
pub fn apply(w: &mut World, cmd: &Command) -> Result<Outcome, String> {
    let k = read(cmd)?;
    let me = cmd.actor;
    let g = guess(w.country(me), &k.who, k.share, k.months);
    allowed(w, w.country(me), &g)?;
    let people = w.country(me).population();
    let cause = w.cause(Some(me), "cause.amnesty", args! {"who" => format!("#freed.{}", k.who)}, false);
    let freed = ni_core::laws::amnesty(w, me, &k.who, k.share, k.months, cause);
    for i in 0..10 { w.impact(E::Group(me, i as u8), g.mood * MOOD[i] + g.glad * GLAD[i], 0.0, cause); }
    Ok(Outcome { cause: Some(cause), key: "result.amnesty".into(), args: args! {"freed" => (freed * people / 100.0).round()}, data: Value::Null })
}
pub fn candidates(w: &World, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let x = &c.society.prisons;
    if !x.ready || !c.full() { return vec![]; }
    let turn = json!((w.date.0 / 12).to_string());
    let open = c.politics.regime.democratic();
    let mut out = vec![];
    let mut offer = |who: &str, months: i32, share: f64, key: &str, v: &[(&str, f64)]| {
        let whole = guess(c, who, 1.0, months);
        let share = if open { share.min(0.999 * PARDON / whole.part.max(1e-9)) } else { share };
        let g = guess(c, who, share, months);
        if allowed(w, c, &g).is_err() { return; }
        let mut value: std::collections::BTreeMap<String, f64> = v.iter().map(|(k, z)| (k.to_string(), *z)).collect();
        *value.entry("survival".into()).or_default() += 1.5 * (g.mood + g.glad);
        *value.entry("stability".into()).or_default() -= 1.5 * g.crime;
        *value.entry("wealth".into()).or_default() += 40.0 * g.saved;
        out.push(Candidate { action: ACTION.into(), params: json!({"who": who, "share": share, "months": months, "_turn": turn}), key: key.into(), args: args! {}, value });
    };
    let tight = x.crowd() / x.at("crowd").max(1.0) - 1.0;
    if tight > 0.1 || x.strain > 0.75 { offer("all", 12, 1.0, "option.amnesty_crowded", &[("stability", 0.8 * tight.max(0.0) + 0.3 * (x.strain - 0.6).max(0.0))]); }
    if x.held[4] > 1.0 && c.society.mood < 0.45 { offer("political", 0, 1.0, "option.amnesty_political", &[("prestige", 0.1), ("power", -0.25), ("stability", 0.3 * (0.45 - c.society.mood))]); }
    out
}
pub fn view(w: &World, c: &Country) -> Value {
    let x = &c.society.prisons;
    if !x.ready { return Value::Null; }
    let heads = c.population() * 1000.0 / 1e5;
    let named = w.people.iter().filter(|p| p.country == c.id && p.status == LifeStatus::Arrested).count();
    let causes: Vec<Value> = (0..5).map(|k| json!({"id": HELD[k], "inmates": x.cause(k) * heads, "rate": x.cause(k), "remand": x.wait[k] * heads, "months": if k < 4 { x.term[k] } else { 0.0 }})).collect();
    let options: Vec<Value> = [("all", 0), ("all", 12), ("all", 24), ("drugs", 0), ("property", 0), ("political", 0), ("remand", 0)].iter().map(|(who, months)| { let g = guess(c, who, 1.0, *months); json!({"id": format!("{who}_{months}"), "who": who, "months": months, "freed": g.freed * heads, "share": g.part, "crime": g.crime, "by_law": c.politics.regime.democratic() && g.part > PARDON}) }).collect();
    let released = x.loose * heads;
    json!({"inmates": x.total() * heads, "rate": x.total(), "rate_start": x.at("total"), "capacity": x.room * heads, "crowding": x.crowd(), "crowding_start": x.at("crowd"), "remand": x.remand() / x.total().max(1e-9), "entered": x.entered * heads * 12.0, "left": x.left * heads * 12.0, "cost": x.due, "cost_gdp": x.due / c.econ.m.gdp.max(1e-9), "cost_head": x.due / (x.total() * heads).max(1e-9),
        "stay": x.held[..4].iter().sum::<f64>() / x.left.max(1e-9), "causes": causes, "reoffend": 1.0 - (1.0 - 0.0179 * prison::temptation(c)).max(0.0).powi(24), "released": released, "crime_effect": x.bite - 1.0, "strain": x.strain, "riot": x.riot, "riots": x.riots, "amnesty": x.amnesty, "named": named, "options": options, "pardon_limit": if c.politics.regime.democratic() { PARDON } else { 1.0 }})
}
pub fn card(w: &World, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let x = &c.society.prisons;
    if !x.ready { return None; }
    let heads = c.population() / 1e5;
    Some(match ask.concept {
        "prisoners" => Card::of(x.total()).fact("#card.inmates", x.total() * heads, "people", "").fact("#card.rate_start", x.at("total"), "number", "").fact("#card.entered_year", x.entered * heads * 12.0, "people", "").fact("#card.left_year", x.left * heads * 12.0, "people", "").parts((0..5).map(|k| CardPart::new(format!("#freed.{}", HELD[k]), x.cause(k)))),
        "prison_crowding" => Card::of(x.crowd()).fact("#card.places", x.room * heads, "people", "").fact("#card.crowding_start", x.at("crowd"), "percent0", "").fact("#card.riots", x.riots as f64, "number", "").fact("#card.strain", x.strain.min(1.0), "percent0", ""),
        "prison_cost" => Card::of(x.due / c.econ.m.gdp.max(1e-9)).fact("#card.cost_inmate", x.price, "number1", "").fact("#card.cost_extra", x.extra, "rate", ""),
        "prison_term" => Card::of(x.held[..4].iter().sum::<f64>() / x.left.max(1e-9)).fact("#card.term_violent", x.term[0], "months", "").fact("#card.term_other", x.term[1], "months", "").fact("#card.remand", x.stay, "months", ""),
        "reoffending" => Card::of(1.0 - (1.0 - 0.0179 * prison::temptation(c)).max(0.0).powi(24)).fact("#card.released", x.loose * heads, "people", "").fact("#card.back_year", x.back * heads * 12.0, "people", "").fact("#concept.unemployment", c.econ.m.unemployment, "percent", "unemployment"),
        _ => return None,
    })
}
