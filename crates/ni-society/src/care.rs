use crate::{body, pact, plague, scourge};
use ni_core::prelude::*;
use EntityRef as E;

pub const ACTIONS: [&str; 4] = ["society.health_care", "society.disease_campaign", "society.health_pact", "society.steal_research"];
const HOW: [&str; 5] = ["join", "leave", "strengthen", "weaken", "fund"];
const TASTE: [(usize, f64, usize, &str); 7] = [(0, 0.20, 8, "why.screening"), (1, 0.15, 3, "why.vaccination"), (2, 0.20, 9, "why.mind_care"), (3, 0.12, 7, "why.medical_schools"), (4, 0.30, 5, "why.medical_pay"), (5, -0.12, 1, "why.antibiotics"), (6, 0.45, 9, "why.food_support")];

pub fn defs() -> Vec<ActionDef> {
    let level = || ParamKind::Number { min: 0.0, max: 1.0, unit: "level".into() };
    vec![
        action(ACTIONS[0], "society", false, CARE.iter().map(|k| optional(k, level())).collect()),
        action(ACTIONS[1], "society", false, vec![param("disease", ParamKind::Choice { options: KNOWN.map(String::from).to_vec() }), param("budget", ParamKind::Number { min: 0.0, max: 0.005, unit: "gdp".into() }), optional("country", ParamKind::Country)]),
        action(ACTIONS[2], "diplomacy", false, vec![param("method", ParamKind::Choice { options: HOW.map(String::from).to_vec() }), optional("budget", ParamKind::Number { min: 0.0, max: 0.003, unit: "gdp".into() })]),
        action(ACTIONS[3], "security", true, vec![param("country", ParamKind::Country)]),
    ]
}
fn wanted(c: &Country, cmd: &Command) -> [f64; 7] { let mut v = c.society.ills.body.tools; for (x, k) in v.iter_mut().zip(CARE) { if let Ok(n) = cmd.num(k) && n.is_finite() { *x = n.clamp(0.0, 1.0); } } v }
fn target(ctx: &Ctx, cmd: &Command) -> Result<CountryId, String> { match cmd.entity("country") { Ok(E::Country(c)) => Ok(c), _ => ctx.data.find_country(cmd.str("country")?).ok_or("unknown country".into()) } }
fn which(cmd: &Command) -> Result<usize, String> { let k = cmd.str("disease")?; KNOWN.iter().position(|x| *x == k).ok_or("unknown disease".into()) }
fn helped(ctx: &Ctx, cmd: &Command) -> CountryId { target(ctx, cmd).unwrap_or(cmd.actor) }
fn hidden_lead(w: &World, me: CountryId, to: CountryId) -> Option<(usize, f64)> {
    w.plagues.list.iter().enumerate().filter(|(_, g)| g.over.is_none() && g.known.is_some() && g.vaccine.is_none()).map(|(i, g)| { let at = |c: CountryId| g.progress.get(&c).copied().unwrap_or(0.0); (i, at(to) - at(me)) }).filter(|x| x.1 > 0.02).max_by(|a, b| a.1.total_cmp(&b.1))
}
fn chance(w: &World, me: CountryId, to: CountryId) -> f64 { (0.35 + 0.35 * w.country(me).services.intel.get(to.i()).copied().unwrap_or(0.0) as f64).clamp(0.15, 0.8) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let gdp = c.econ.m.gdp;
    let mut p = Preview::default();
    match cmd.action.as_str() {
        "society.health_care" => {
            let b = &c.society.ills.body;
            if !b.ready { return Err("the health system is still being counted, try next month".into()); }
            let new = wanted(c, cmd);
            for (i, (x, y)) in new.iter().zip(b.tools).enumerate() {
                let up = x - y;
                p.cost.money += body::cost(i) * up * gdp;
                p.cost.capital += 4.0 * up.abs() + if up < -0.02 { 3.0 * -up } else { 0.0 };
                if up.abs() < 0.02 { continue; }
                let (_, like, group, why) = TASTE[i];
                let who = E::Group(cmd.actor, group as u8);
                if like * up > 0.0 { p.winners.push((who, like * up, why.into())); } else { p.losers.push((who, like * up, why.into())); }
            }
            p.cost.money = p.cost.money.max(0.0);
            if new[3] > b.tools[3] + 0.1 { p.warnings.push("warn.medical_schools".into()); }
            if new[0] > b.tools[0] + 0.1 { p.warnings.push("warn.slow_health".into()); }
        }
        "society.disease_campaign" => {
            let d = which(cmd)?;
            let budget = cmd.num("budget")?.clamp(0.0, 0.005);
            if budget <= 0.0 { return Err("a campaign needs money".into()); }
            let to = helped(ctx, cmd);
            let o = w.country(to);
            if !o.alive() { return Err("this country no longer exists".into()); }
            let Some(s) = o.society.ills.known.get(d) else { return Err("the health system is still being counted, try next month".into()) };
            if s.cases <= 0.0 && s.cover > 0.97 { return Err("there is nobody left to help with this disease".into()); }
            p.cost = Cost { capital: 2.0, money: budget * gdp, covert: 0.0 };
            let need = scourge::price(d) * o.population() / 1000.0;
            p.effects.insert("metric.campaign".into(), 1.0 - (-budget * gdp / c.econ.m.fx.max(1e-9) / need.max(1e-9)).exp());
            if to != cmd.actor { p.winners.push((E::Country(to), 0.3, "why.disease_aid".into())); }
        }
        "society.health_pact" => {
            let a = &w.plagues.accord;
            let inside = a.members.contains(&cmd.actor);
            match cmd.str("method")? {
                "join" if inside => return Err("we already belong to the world health accord".into()),
                "leave" | "strengthen" | "weaken" | "fund" if !inside => return Err("we do not belong to the world health accord".into()),
                "join" => p.cost.capital = 5.0,
                "leave" => { p.cost.capital = 8.0; p.losers.push((E::Group(cmd.actor, 4), -0.2, "why.pact_left".into())); p.warnings.push("warn.pact_leave".into()); }
                "strengthen" => { p.cost.capital = 8.0; p.warnings.push("warn.pact_teeth".into()); }
                "weaken" => p.cost.capital = 4.0,
                "fund" => p.cost = Cost { capital: 3.0, money: cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.003) * gdp, covert: 0.0 },
                _ => return Err("unknown method".into()),
            }
        }
        _ => {
            let to = target(ctx, cmd)?;
            if to == cmd.actor { return Err("choose another country".into()); }
            if hidden_lead(w, cmd.actor, to).is_none() { return Err("their laboratories are not ahead of ours".into()); }
            p.cost = Cost { capital: 2.0, money: 0.0, covert: 12.0 };
            p.effects.insert("metric.chance".into(), chance(w, cmd.actor, to));
            p.warnings.push("warn.steal_research".into());
        }
    }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let view = preview(w, ctx, cmd)?;
    let (me, now) = (E::Country(cmd.actor), w.date);
    match cmd.action.as_str() {
        "society.health_care" => {
            let (old, new) = (w.country(cmd.actor).society.ills.body.tools, wanted(w.country(cmd.actor), cmd));
            let up = new.iter().sum::<f64>() >= old.iter().sum::<f64>();
            let key = if up { "more" } else { "less" };
            let cause = w.cause(Some(cmd.actor), &format!("cause.health_care_{key}"), args! {"country" => me}, false);
            w.country_mut(cmd.actor).society.ills.body.tools = new;
            for (e, m, _) in view.winners.iter().chain(&view.losers) { w.impact(*e, *m * 0.4, 0.0, cause); }
            w.emit(Event::new(&format!("care.{key}"), 28.0).country(cmd.actor).entity(me).cause(cause).args(args! {"country" => me}));
            Ok(Outcome::ok("result.health_care", cause))
        }
        "society.disease_campaign" => {
            let (d, to) = (which(cmd)?, helped(ctx, cmd));
            let cause = w.cause(Some(cmd.actor), "cause.disease_campaign", args! {"country" => E::Country(to), "disease" => format!("#disease.{}", KNOWN[d])}, false);
            let fx = w.country(cmd.actor).econ.m.fx.max(1e-9);
            let usd = view.cost.money / fx;
            let paid = if to == cmd.actor { crate::unrest::pay_media(w.country_mut(cmd.actor), view.cost.money) / fx } else { pact::hand(w, cmd.actor, to, usd) };
            w.country_mut(cmd.actor).econ.x.enter("disease_campaign", -paid * fx, if to == cmd.actor { Flow::Program } else { Flow::ForeignAid });
            scourge::campaign(w, to, d, paid, now.plus(12));
            if to != cmd.actor { let r = w.diplomacy.rel_mut(cmd.actor, to); r.score = (r.score + 4.0).min(100.0); r.base = (r.base + 1.5).min(100.0); }
            let mut e = Event::new("disease.campaign", 30.0).country(cmd.actor).entity(E::Country(to)).cause(cause).args(args! {"country" => E::Country(to), "from" => me, "disease" => format!("#disease.{}", KNOWN[d])});
            if to != cmd.actor { e = e.country(to); }
            w.emit(e);
            Ok(Outcome::ok("result.disease_campaign", cause))
        }
        "society.health_pact" => {
            let how = cmd.str("method")?.to_string();
            let cause = w.cause(Some(cmd.actor), &format!("cause.pact_{how}"), args! {"country" => me}, false);
            pact::act(w, cmd.actor, &how, cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.003));
            for (e, m, _) in view.winners.iter().chain(&view.losers) { w.impact(*e, *m * 0.4, 0.0, cause); }
            Ok(Outcome::ok(&format!("result.pact_{how}"), cause))
        }
        _ => {
            let to = target(ctx, cmd)?;
            let (i, lead) = hidden_lead(w, cmd.actor, to).ok_or("their laboratories are not ahead of ours")?;
            let mut rng = ctx.rng("plague.steal", cmd.actor.0 as u64 * 1000 + to.0 as u64);
            let odds = chance(w, cmd.actor, to);
            let (won, seen) = (rng.chance(odds), rng.chance(0.55 - 0.45 * odds));
            let name = w.plagues.list[i].name.clone();
            if won { *w.plagues.list[i].progress.entry(cmd.actor).or_default() += 0.7 * lead; }
            let cause = w.cause(Some(cmd.actor), "cause.steal_research", args! {"country" => E::Country(to), "plague" => name.clone()}, !seen);
            if seen {
                let r = w.diplomacy.rel_mut(cmd.actor, to);
                r.score = (r.score - 12.0).max(-100.0);
                r.base = (r.base - 4.0).max(-100.0);
                w.emit(Event::new("plague.theft", 54.0).country(to).country(cmd.actor).entity(me).cause(cause).args(args! {"country" => me, "to" => E::Country(to), "plague" => name}));
            }
            Ok(Outcome::ok(if won { "result.steal_research_ok" } else { "result.steal_research_failed" }, cause))
        }
    }
}

pub fn nation(c: &Country) -> f64 { let p = &c.politics; p.government.coalition.first().and_then(|i| p.parties.get(*i as usize)).map_or(p.center, |q| q.views)[3] }
fn dead(c: &Country, d: usize) -> f64 { c.society.ills.known.get(d).map_or(0.0, |s| s.dead) / c.population().max(1e-9) * 1000.0 }
pub fn candidates(w: &World, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let b = &c.society.ills.body;
    let mut out = vec![];
    if !b.ready || b.load.len() < 10 { return out; }
    let turn = json!((w.date.0 / 12).to_string());
    let make = |params: Value, action: &str, key: &str, v: &[(&str, f64)]| Candidate { action: action.into(), params, key: key.into(), args: args! {}, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    let debt = (c.econ.m.debt / c.econ.m.gdp.max(1e-9)).min(3.0);
    let tight = 0.05 + 0.12 * (debt - 0.6).max(0.0) + 0.2 * f64::from(c.econ.x.funding > 0.0 && c.econ.x.funding < 0.9);
    let open = if c.politics.regime.democratic() { 1.0 } else { 0.55 };
    let shots = c.society.ills.known.get(scourge::MEASLES).map_or(0.95, |s| s.cover);
    let urge = [0.35 * (b.now[2] - 1.1).max(0.0) + 0.12 * (b.dead[1] / c.population().max(1e-9) * 1000.0 - 1.5).max(0.0) * open, 3.0 * (0.93 - shots).max(0.0), 0.55 * (b.now[7] - 1.12).max(0.0) + 0.02 * (b.suicides / c.population().max(1e-9) * 1e5 - 14.0).max(0.0) * open, 0.8 * (b.now[5] - 1.05).max(0.0) + 0.8 * (c.society.hospitals.vacant(0) - 0.1).clamp(0.0, 0.5), 0.7 * (0.97 - b.medics).max(0.0) + 0.6 * c.society.hospitals.strike + 0.5 * (1.0 - c.society.hospitals.pay / c.society.hospitals.hope.max(0.05)).max(0.0), 1.5 * (c.society.ills.resistance - c.society.ills.resistance0).max(0.0), 7.0 * crate::hunger::excess(c)];
    let keys = ["option.care_screening", "option.care_vaccination", "option.care_mind", "option.care_training", "option.care_pay", "option.care_antibiotics", "option.care_food"];
    for i in 0..7 {
        if urge[i] < 0.06 || b.tools[i] > 0.9 { continue; }
        let step = (b.tools[i] + 0.25).min(1.0);
        out.push(make(json!({CARE[i]: step, "_turn": turn}), "society.health_care", keys[i], &[("stability", 0.5 * urge[i].min(1.0)), ("survival", 0.6 * urge[i].min(1.0) * open), ("growth", 0.12 * urge[i].min(1.0)), ("wealth", -tight * (0.3 + 60.0 * body::cost(i)))]));
    }
    if tight > 0.24 {
        let i = (0..7).filter(|i| b.tools[*i] > 0.3 && urge[*i] < 0.05).max_by(|a, x| (body::cost(*a) * b.tools[*a]).total_cmp(&(body::cost(*x) * b.tools[*x])));
        if let Some(i) = i { out.push(make(json!({CARE[i]: b.tools[i] - 0.2, "_turn": turn}), "society.health_care", "option.care_cut", &[("wealth", 0.5 * tight), ("stability", -0.05), ("survival", -0.06 * open)])); }
    }
    let worst = (0..KNOWN.len()).filter(|d| c.society.ills.known.get(*d).is_some_and(|s| s.until <= w.date)).map(|d| (d, dead(c, d))).max_by(|a, x| a.1.total_cmp(&x.1));
    if let Some((d, x)) = worst && x > 0.05 {
        let usd = c.econ.m.gdp / c.econ.m.fx.max(1e-9);
        let budget = (scourge::price(d) * c.population() / 1000.0 / usd.max(1e-9)).min(0.002);
        out.push(make(json!({"disease": KNOWN[d], "budget": budget, "_turn": turn}), "society.disease_campaign", "option.disease_campaign", &[("stability", 0.4 * x.min(1.0)), ("survival", 0.3 * x.min(1.0)), ("growth", 0.1), ("wealth", -tight - 60.0 * budget)]));
    }
    out.extend(pact_candidates(w, c, &make));
    out
}
fn pact_candidates(w: &World, c: &Country, make: &dyn Fn(Value, &str, &str, &[(&str, f64)]) -> Candidate) -> Vec<Candidate> {
    let a = &w.plagues.accord;
    if a.raised <= 0.0 || !c.full() { return vec![]; }
    let mut out = vec![];
    let turn = json!((w.date.0 / 24).to_string());
    let v = -nation(c);
    let needy = pact::needy(c);
    let scare = w.plagues.list.iter().filter(|g| g.known.is_some_and(|d| w.date.months_since(d) < 60)).map(|g| (g.dead / 3000.0).min(1.0)).fold(0.0, f64::max);
    let inside = a.members.contains(&c.id);
    if !inside { out.push(make(json!({"method": "join", "_turn": turn}), "society.health_pact", "option.pact_join", &[("prestige", 0.15), ("security", 0.2 * scare + 0.05), ("ideology", 0.25 * v), ("wealth", 0.3 * needy)])); return out; }
    if v < -0.35 { out.push(make(json!({"method": "leave", "_turn": turn}), "society.health_pact", "option.pact_leave", &[("ideology", -0.35 * v - 0.05), ("prestige", -0.15), ("security", -0.12 - 0.3 * scare), ("wealth", 0.03 - 0.3 * needy)])); }
    if scare > 0.15 && a.wish.get(&c.id).copied().unwrap_or(0.0) < 0.6 { out.push(make(json!({"method": "strengthen", "_turn": turn}), "society.health_pact", "option.pact_strengthen", &[("security", 0.35 * scare), ("ideology", 0.25 * v), ("prestige", 0.05), ("wealth", 0.15 * needy)])); }
    if v < -0.15 && a.wish.get(&c.id).copied().unwrap_or(0.0) > -0.2 && a.teeth > 0.2 { out.push(make(json!({"method": "weaken", "_turn": turn}), "society.health_pact", "option.pact_weaken", &[("ideology", -0.3 * v), ("security", -0.15 * scare), ("power", 0.05)])); }
    if needy <= 0.0 && scare > 0.1 && !a.give.contains_key(&c.id) { out.push(make(json!({"method": "fund", "budget": 0.0004, "_turn": turn}), "society.health_pact", "option.pact_fund", &[("security", 0.25 * scare), ("prestige", 0.2), ("ideology", 0.15 * v), ("wealth", -0.08)])); }
    out
}

pub fn view(w: &World, ctx: &Ctx, c: &Country, v: Viewer) -> Value {
    let b = &c.society.ills.body;
    let lang = &w.settings.lang;
    if !b.ready || b.load.len() < 10 { return Value::Null; }
    let people = c.population().max(1e-9);
    let causes: Vec<Value> = (0..9).map(|q| {
        let mut why: Vec<(usize, f64)> = b.why.get(q).map_or(vec![], |x| x.iter().copied().enumerate().filter(|x| x.1.abs() > 0.004).collect());
        why.sort_by(|a, x| x.1.abs().total_cmp(&a.1.abs()));
        json!({"cause": CAUSES[q], "dead": b.dead[q], "per_100k": b.dead[q] / people * 1e5, "change": b.risk[q] - 1.0, "years_lost": b.load.iter().enumerate().map(|(g, l)| l[q] * c.regions.iter().map(|r| r.groups[g].size).sum::<f64>()).sum::<f64>() / people * 1000.0, "why": why.into_iter().take(4).map(|(r, x)| json!([RISKS[r], x.exp() - 1.0])).collect::<Vec<_>>()})
    }).collect();
    let groups: Vec<Value> = (0..10).map(|g| json!({"group": g, "kind": GroupKind::ALL[g].id(), "name": ctx.data.text(lang, &format!("group.{}", GroupKind::ALL[g].id())), "load": b.load[g].iter().sum::<f64>() * 1000.0, "worst": CAUSES[(0..8).max_by(|x, y| { let far = |q: usize| b.load[g][q] / (0..10).map(|o| b.load[o][q]).sum::<f64>().max(1e-9) * b.load[g][q].sqrt(); far(*x).total_cmp(&far(*y)) }).unwrap_or(0)], "mind": b.mind[g], "hungry": b.hungry[g]})).collect();
    let known: Vec<Value> = c.society.ills.known.iter().enumerate().map(|(d, s)| json!({"disease": KNOWN[d], "cases": s.cases, "cases_start": s.usual, "dead": s.dead, "dead_start": s.dead0 * people / 1000.0, "cover": s.cover, "outbreak": s.since, "campaign": if s.until > w.date { s.effort } else { 0.0 }, "gone": s.gone, "world_gone": w.plagues.gone.get(KNOWN[d])})).collect();
    json!({"life": b.life, "life_start": b.life0, "life_calm": b.calm, "healthy": b.healthy, "causes": causes, "groups": groups, "suicides": b.suicides, "suicide_rate": b.suicides / people * 1e5, "mind": b.mind, "mind_mean": b.mind.iter().enumerate().map(|(g, m)| m * c.regions.iter().map(|r| r.groups[g].size).sum::<f64>()).sum::<f64>() / c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9), "known": known,
        "exposure": RISKS.iter().zip(b.now).map(|(k, x)| json!([k, x])).collect::<Vec<_>>(), "tools": CARE.iter().enumerate().map(|(i, k)| json!({"id": k, "level": b.tools[i], "start": b.tools0[i], "cost": body::cost(i)})).collect::<Vec<_>>(), "paid": b.paid, "medics": b.medics, "trainees": b.trainees, "unfit": b.unfit, "sick": b.sick, "fitness": body::fitness(c),
        "smoke": b.fact("smoke") * b.now[0], "alcohol": b.fact("alcohol") * b.now[1], "diabetes": b.fact("diabetes") * b.now[2], "air": b.fact("pm25") * b.now[3], "food": {"kcal": b.eaten, "kcal_start": b.fact("kcal"), "hungry": b.lacking, "relief": b.relief * b.fact("kcal"), "hungry_start": b.lacking0, "dead": b.starved, "dead_all": b.starved_all, "famine": b.famine},
        "pact": pact::view(w, c, lang, ctx.data), "makers": if v.sees(c.id) { crate::remedy::makers(w)[c.id.i()] } else { 0.0 }, "ready": plague::ready(c)})
}
