use crate::{diplomacy::*, power::*, war};
use ni_core::prelude::*;

fn choice(v: &[&str]) -> ParamKind { ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() } }
pub fn list() -> Vec<ActionDef> {
    let who = || param("country", ParamKind::Country);
    let kinds: Vec<&str> = KINDS.iter().map(|k| kind_id(*k)).collect();
    let num = |min, max, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    vec![
        action("nations.treaty", "foreign", false, vec![who(), param("kind", choice(&kinds)), optional("scope", choice(&Sharing::ALL.map(Sharing::id))), optional("secret", ParamKind::Bool)]),
        action("nations.end_treaty", "foreign", false, vec![who(), param("kind", choice(&[&kinds[..], &["aid"]].concat()))]),
        action("nations.leave_talks", "foreign", false, vec![who()]),
        action("nations.contract", "foreign", false, vec![who(), param("good", ParamKind::Good), param("side", choice(&["buy", "sell"])), param("weekly", num(0.1, 100_000.0, "musd")), param("price", num(0.1, 10.0, "index")), param("months", num(6.0, 120.0, "months"))]),
        action("nations.sanction", "foreign", false, vec![who(), param("scope", choice(&SCOPES))]),
        action("nations.lift_sanctions", "foreign", false, vec![who()]),
        action("nations.aid", "foreign", false, vec![who(), param("share", num(0.0001, 0.02, "gdp")), optional("yearly", ParamKind::Bool)]),
        action("nations.arms", "defense", false, vec![who(), param("share", num(0.005, 0.3, "share"))]),
        action("nations.demand", "foreign", false, vec![who(), param("demand", choice(&DEMANDS)), param("means", choice(&MEANS)), param("months", num(1.0, 12.0, "months")), optional("show", ParamKind::Bool), optional("region", ParamKind::Region), optional("third", ParamKind::Country), optional("text", ParamKind::Text), optional("object", ParamKind::Text)]),
        action("nations.answer", "foreign", false, vec![param("threat", num(0.0, 1e9, "id")), param("accept", ParamKind::Bool)]),
        action("nations.follow_through", "foreign", false, vec![param("threat", num(0.0, 1e9, "id")), param("act", ParamKind::Bool)]),
        action("nations.reply", "foreign", false, vec![param("offer", num(0.0, 1e9, "id")), param("accept", ParamKind::Bool)]),
        action("nations.bloc", "foreign", false, vec![param("bloc", choice(&BLOCS)), param("step", choice(&["apply", "leave"]))]),
        action("nations.war", "defense", false, vec![who(), param("goal", choice(&["regions", "regime", "punish"])), optional("region", ParamKind::Region)]),
        action("nations.join_war", "defense", false, vec![who()]),
        action("nations.peace", "foreign", false, vec![who(), param("terms", choice(&["status_quo", "white", "demand", "cession", "puppet", "capitulation"])), optional("reparations", num(0.0, 0.2, "gdp")), optional("held", choice(&Kept::ALL))]),
        action("nations.mobilize", "defense", false, vec![param("level", choice(&["peace", "partial", "full"]))]),
        action("nations.exercise", "defense", false, vec![who(), param("share", num(0.0001, 0.005, "gdp"))]),
        action("nations.nuclear_program", "defense", true, vec![param("share", num(0.0005, 0.02, "gdp"))]),
        action("nations.nuclear_test", "defense", false, vec![]),
        action("nations.nuclear_strike", "defense", false, vec![param("region", ParamKind::Region), param("scale", choice(&["tactical", "counterforce", "strategic"]))]),
    ]
}
fn other(w: &World, ctx: &Ctx, cmd: &Command) -> Result<CountryId, String> { let _ = w; let c = cmd.country(ctx.data, "country")?; if c == cmd.actor { return Err("choose another country".into()); } Ok(c) }
fn region(w: &World, ctx: &Ctx, cmd: &Command) -> Result<RegionId, String> {
    let r = match cmd.entity("region") { Ok(EntityRef::Region(r)) => r, _ => ctx.data.find_region(cmd.str("region")?).ok_or("unknown region")? };
    if r.i() < w.region_loc.len() { Ok(r) } else { Err("unknown region".into()) }
}
fn threat(w: &World, cmd: &Command) -> Result<usize, String> { let id = cmd.num("threat")? as u32; w.diplomacy.threats.iter().position(|t| t.id == id && !t.resolved).ok_or("this threat has expired".into()) }
fn shared_war(w: &World, a: CountryId, b: CountryId) -> Result<usize, String> {
    let faced = |x: &War| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a));
    let leads = |x: &War| [a, b].iter().filter(|c| x.attackers[0] == **c || x.defenders[0] == **c).count();
    let i = (0..w.wars.len()).filter(|i| faced(&w.wars[*i])).max_by_key(|i| (leads(&w.wars[*i]), std::cmp::Reverse(*i))).ok_or("you are not fighting each other")?;
    if leads(&w.wars[i]) == 0 { return Err("a separate peace is made with the state leading the other side".into()); }
    Ok(i)
}
fn led(x: &War, c: CountryId) -> bool { x.attackers[0] == c || x.defenders[0] == c }
fn reasons(p: &mut Preview, who: CountryId, v: &[(&'static str, f64)]) { for (k, x) in v { let e = (cref(who), *x, k.to_string()); if *x > 0.0 { p.winners.push(e) } else { p.losers.push(e) } } }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let gdp = c.econ.m.gdp;
    let mut p = Preview::default();
    let cost = |capital: f64| Cost { capital, ..Default::default() };
    match cmd.action.as_str() {
        "nations.treaty" => {
            let t = other(w, ctx, cmd)?;
            let k = parse_kind(cmd.str("kind")?).ok_or("unknown type of treaty")?;
            if at_war(w, me, t) { return Err("peace first".into()); }
            if w.diplomacy.silent(me, t) { return Err("talks with this country are broken off".into()); }
            if crate::pacts::broken(w, me, t) { return Err("diplomatic ties must be restored first".into()); }
            let scope = crate::proof::asked(cmd, k)?;
            if w.diplomacy.treaty(me, t, k) && (scope.is_none() || crate::proof::bilateral(w, me, t).is_none_or(|x| Some(x) == scope)) { return Err("such a treaty is already in force".into()); }
            if matches!(k, TreatyKind::FreeTrade | TreatyKind::CustomsUnion) && !crate::blocs::trades_alone(w, me, t) { return Err("a member of a customs union has no trade treaties of its own".into()); }
            if crate::deals::covers(k) {
                if let Some(x) = crate::deals::between(w, me, t) { return Err(if x.refused.is_some() { "a legislature has refused this treaty; only a new government may ask again" } else { "talks on a trade treaty are already under way" }.into()); }
                p.warnings.push("warn.ratified".into());
            }
            let v = terms(w, ctx.data, t, me, k, scope);
            if k == TreatyKind::IntelSharing { for (key, x) in ni_people::files::share::terms(w, ctx.data, me, t, scope.unwrap_or(Sharing::Threats)) { let e = (cref(me), x, format!("{key}_ours")); if x > 0.0 { p.winners.push(e) } else if x < 0.0 { p.losers.push(e) } } }
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, t, &v);
            p.cost = cost(match k { TreatyKind::Alliance => 18.0, TreatyKind::DefensePact | TreatyKind::CustomsUnion => 14.0, TreatyKind::BasingRights => 12.0, _ => 6.0 });
        }
        "nations.end_treaty" => {
            let t = other(w, ctx, cmd)?;
            let k = in_force(cmd.str("kind")?).ok_or("unknown type of treaty")?;
            if !w.diplomacy.treaties.iter().any(|x| x.kind == k && x.members.len() == 2 && x.members.contains(&me) && x.members.contains(&t)) { return Err("there is no such bilateral treaty (a bloc can only be left)".into()); }
            p.cost = cost(8.0);
            p.warnings.push("warn.trust".into());
        }
        "nations.leave_talks" => crate::deals::leaves(w, me, other(w, ctx, cmd)?)?,
        "nations.contract" => {
            let t = other(w, ctx, cmd)?;
            if w.diplomacy.silent(me, t) { return Err("talks with this country are broken off".into()); }
            let g = ctx.data.find_good(cmd.str("good")?).ok_or("unknown good")?;
            let sell = cmd.str("side")? == "sell";
            let shown = shown(w, t, me, false);
            let v = contract_value(w, t, me, g, cmd.num("price")?, !sell) + sum(&shown);
            reasons(&mut p, t, &shown);
            if embargoed(w, me, t) + embargoed(w, t, me) > 0 { p.warnings.push("warn.embargo".into()); }
            if foreseen(w, cmd, t) { p.success = Some(chance(v)); }
            if cmd.num("weekly")? <= 0.0 { return Err("the amount must be positive".into()); }
            p.cost = cost(4.0);
        }
        "nations.sanction" => {
            let t = other(w, ctx, cmd)?;
            if !SCOPES.contains(&cmd.str("scope")?) { return Err("unknown scope".into()); }
            p.cost = cost(10.0);
            p.losers.push((cref(t), -(1.5 * trade_share(w, t, me)).min(1.0), "why.lost_trade".into()));
            p.losers.push((cref(me), -(0.8 * trade_share(w, me, t)).min(1.0), "why.lost_trade".into()));
            crate::bond::cut(w, ctx.data, me, t, cmd.str("scope")?, &mut p);
            if trade_share(w, me, t) > 0.05 { p.warnings.push("warn.own_trade".into()); }
        }
        "nations.lift_sanctions" => { let t = other(w, ctx, cmd)?; if crate::orgs::own_sanctions(w, me, t) == 0 { return Err("we have no sanctions on this country".into()); } p.cost = cost(7.0); }
        "nations.aid" => {
            other(w, ctx, cmd)?;
            let money = cmd.num("share")?.clamp(0.0, 0.02) * gdp;
            if cmd.flag("yearly") { p.cost.capital = 4.0; p.effects.insert("yearly_cost".into(), money); } else { p.cost = Cost { capital: 4.0, money, covert: 0.0 }; }
        }
        "nations.arms" => { let t = other(w, ctx, cmd)?; p.cost = cost(6.0); if let Some(x) = wars_of(w, t).next() { let foe = if x.attackers.contains(&t) { x.defenders[0] } else { x.attackers[0] }; p.losers.push((cref(foe), -0.4, "why.arms_enemy".into())); } p.warnings.push("warn.own_stock".into()); }
        "nations.demand" => {
            let t = other(w, ctx, cmd)?;
            let (d, m) = (cmd.str("demand")?, cmd.str("means")?);
            if !DEMANDS.contains(&d) || !MEANS.contains(&m) { return Err("unknown demand or threat".into()); }
            if d == "cede_region" { let r = region(w, ctx, cmd)?; if w.region_loc[r.i()].0 != t { return Err("this region does not belong to the addressee".into()); } if w.country(t).capital == r { return Err("nobody gives up a capital without a war".into()); } }
            if d == "return_object" && cmd.str("object").map_or(true, |s| s.trim().is_empty() || s.chars().count() > 80) { return Err("write what must be returned".into()); }
            if d == "yield_dispute" && crate::demands::dispute(w, me, t) <= 0.0 { return Err("there is no open dispute between us and this state".into()); }
            if d == "drop_recognition" && !crate::territory::recogniser(w, me, t, true) { return Err("this state recognises no land we claim as lost".into()); }
            if d == "end_atom" && crate::demands::program(w, me, t) <= 0.0 { return Err("we know of no nuclear weapon programme there".into()); }
            if d == "stop_support" { cmd.country(ctx.data, "third")?; }
            if m == "nuclear" && c.military.nukes == 0 && c.military.nuke_program < 0.2 { p.warnings.push("warn.no_nukes".into()); }
            if w.diplomacy.threats.iter().any(|x| !x.resolved && x.from == me && x.to == t) { return Err("we are still waiting for an answer to the previous ultimatum".into()); }
            let show = cmd.flag("show");
            if m == "evidence" && ni_people::files::proof::grip(w, ctx.data, me, t).is_none() { return Err("we hold nothing this state would fear to see published".into()); }
            if show && m != "war" { return Err("a show of force goes with a threat of war".into()); }
            if show && c.military.mobilization > 0 { return Err("the forces are already mobilised".into()); }
            let field = crate::menace::Field::new(w, ctx.data);
            let asked = params(ctx, cmd);
            let face = crate::demands::Face { shown: (m == "war").then_some(if show { crate::demands::rules(ctx.data).capital.show } else { 0.0 }), ..crate::demands::Face::now(w, me, t) };
            let b = belief(w, ctx.data, &field, me, t, m, crate::demands::gain(w, ctx.data, &field, me, t, d, &asked), &face);
            let pain = harm(w, ctx.data, &field.near, me, t, m);
            let fear = crate::demands::next(w, ctx.data, &field, me, t, d).map_or(0.0, |n| n.fear);
            let price = crate::demands::price_seen(w, ctx.data, &field, me, t, d, &asked, fear, &face);
            let press = crate::demands::press_seen(w, ctx.data, me, t, b.iter().product::<f64>() * pain);
            p.effects = [("belief_ability", b[0]), ("belief_will", b[1]), ("belief_deterrence", b[2]), ("harm", pain), ("price", price.value)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            if foreseen(w, cmd, t) {
                p.success = Some(crate::demands::odds(w, ctx.data, me, t, press, &price));
                p.effects.extend([("press", press), ("price_low", price.low), ("price_high", price.high)].map(|(k, v)| (k.to_string(), v)));
            }
            p.cost = cost(crate::demands::rules(ctx.data).capital.of(m, show));
            p.warnings.push("warn.bluff".into());
        }
        "nations.answer" => { let i = threat(w, cmd)?; if w.diplomacy.threats[i].to != me { return Err("this threat was not addressed to us".into()); } p.cost = cost(if cmd.flag("accept") && !by_model(w, me) { crate::demands::rules(ctx.data).capital.accept } else { 0.0 }); }
        "nations.follow_through" => { let i = threat(w, cmd)?; if w.diplomacy.threats[i].from != me { return Err("this is not our threat".into()); } if cmd.flag("act") { let t = &w.diplomacy.threats[i]; p.cost = cost(if t.action == "war" { (war::bill(w, me, t.to) - t.shown).max(0.0) } else { crate::demands::rules(ctx.data).capital.act }); } else { p.warnings.push("warn.credibility".into()); } }
        "nations.reply" => { let id = cmd.num("offer")? as u32; w.diplomacy.offers.iter().find(|o| o.id == id && o.to == me).ok_or("this offer has expired")?; p.cost = cost(if cmd.flag("accept") && answers_himself(w, me) { 3.0 } else { 0.0 }); }
        "nations.bloc" => {
            let b = cmd.str("bloc")?;
            if !BLOCS.contains(&b) && !w.diplomacy.founded.iter().any(|f| f.name == b) { return Err("unknown bloc".into()); }
            if cmd.str("step")? == "leave" { if !c.in_bloc(b) { return Err("we are not in this bloc".into()); } p.cost = cost(40.0); p.warnings.push("warn.leave_bloc".into()); }
            else {
                if c.in_bloc(b) { return Err("we are already in this bloc".into()); }
                if w.diplomacy.accessions.iter().any(|a| a.country == me && a.bloc == b) { return Err("talks are already under way".into()); }
                let v = bloc_terms(w, ctx, me, b);
                p.success = Some(v.iter().map(|x| x.1).fold(1.0, f64::min));
                if v.iter().any(|x| x.0 == "why.peoples_vote") { p.warnings.push("warn.bloc_vote".into()); }
                for (k, x) in v { p.effects.insert(k.into(), x); }
                p.cost = cost(20.0);
            }
        }
        "nations.war" => {
            let t = other(w, ctx, cmd)?;
            if at_war(w, me, t) { return Err("we are already at war".into()); }
            if allied(w, me, t) { return Err("this is our ally; the alliance must be broken first".into()); }
            let near = neighbors(w);
            let odds = strength(c) * reach(w, &near, me, t) / (known_strength(w, ctx.data, me, t) * 1.55).max(1e-6);
            p.success = Some(odds / (1.0 + odds));
            let friends = w.country_ids().filter(|x| *x != me && *x != t && allied(w, *x, t)).count();
            p.effects.insert("their_allies".into(), friends as f64);
            if friends > 0 { p.warnings.push("warn.their_allies".into()); }
            if umbrella(w, t) { p.warnings.push("warn.nuclear_umbrella".into()); }
            p.cost = cost(war::bill(w, me, t));
            if crate::orgs::war_price(w, t) >= 1.0 { p.warnings.push("warn.no_mandate".into()); }
            p.losers.push((cref(me), -0.4, "why.war_cost".into()));
            crate::bond::cut(w, ctx.data, me, t, "everything", &mut p);
        }
        "nations.join_war" => { let t = other(w, ctx, cmd)?; if wars_of(w, t).next().is_none() { return Err("this country is not at war".into()); } if wars_of(w, t).any(|x| x.attackers.contains(&me) || x.defenders.contains(&me)) { return Err("we are already in this war".into()); } p.cost = cost(if c.politics.regime.democratic() { 35.0 } else { 20.0 }); }
        "nations.peace" => {
            let t = other(w, ctx, cmd)?;
            let i = shared_war(w, me, t)?;
            let terms = cmd.str("terms")?;
            if !(led(&w.wars[i], me) && led(&w.wars[i], t)) && !matches!(terms, "status_quo" | "white") { return Err("a separate peace can only keep the front line or bring back the borders".into()); }
            if terms == "demand" && w.wars[i].ask.is_none() { return Err("this war is not fought over a demand".into()); }
            if terms == "cession" { let x = &w.wars[i]; if crate::territory::spoils(w, &x.attackers, &x.defenders).is_empty() && crate::territory::spoils(w, &x.defenders, &x.attackers).is_empty() { return Err("neither side holds land that could change hands".into()); } }
            let bill = bill(cmd, terms)?;
            if bill.held != Kept::Return && !(led(&w.wars[i], me) && led(&w.wars[i], t)) { return Err("what was held back is divided only in a peace between the leading states".into()); }
            if bill.held == Kept::Reparation && bill.share <= 0.0 { return Err("held income can count against reparations only if some are asked for".into()); }
            let v = peace_reasons(w, ctx.data, i, me, t, terms, bill);
            for (k, v) in [("held_theirs", ni_economy::held::total(w, me, t)), ("held_ours", ni_economy::held::total(w, t, me)), ("income_there", ni_economy::held::earned(w, me, t))] { if v >= 1.0 { p.effects.insert(k.into(), v.round()); } }
            if foreseen(w, cmd, t) { p.success = Some(chance(sum(&v))); }
            reasons(&mut p, t, &v);
            p.cost = cost(8.0);
        }
        "nations.mobilize" => { let l = level(cmd)?; if l == c.military.mobilization { return Err("this state is already in force".into()); } p.cost = cost(if l > c.military.mobilization { crate::demands::rules(ctx.data).capital.show * (l - c.military.mobilization) as f64 } else { 3.0 }); if l == 2 { p.warnings.push("warn.full_mobilization".into()); } }
        "nations.exercise" => { other(w, ctx, cmd)?; p.cost = Cost { capital: 3.0, money: cmd.num("share")?.clamp(0.0, 0.005) * gdp, covert: 0.0 }; }
        "nations.nuclear_program" => { if let Some(e) = ni_military::nuclear::obstacle(c) { return Err(e.into()); } p.cost = Cost { capital: 15.0, money: cmd.num("share")?.clamp(0.0, 0.02) * gdp, covert: 6.0 }; p.warnings.push("warn.proliferation".into()); }
        "nations.nuclear_test" => { if c.military.nukes == 0 { return Err("we have nothing to test".into()); } p.cost = cost(20.0); p.success = Some(c.military.nuke_reliability); p.warnings.push("warn.test_may_fail".into()); }
        "nations.nuclear_strike" => {
            let r = region(w, ctx, cmd)?;
            if w.region_loc[r.i()].0 == me { return Err("this is our region".into()); }
            if c.military.nukes == 0 { return Err("we have no nuclear weapons".into()); }
            p.success = Some(c.military.nuke_reliability);
            p.cost = cost(60.0);
            p.warnings.push("warn.nuclear_war".into());
            if umbrella(w, w.region_loc[r.i()].0) { p.warnings.push("warn.retaliation".into()); }
        }
        a => return Err(format!("unknown action {a}")),
    }
    Ok(p)
}
fn level(cmd: &Command) -> Result<u8, String> { match cmd.str("level")? { "peace" => Ok(0), "partial" => Ok(1), "full" => Ok(2), _ => Err("unknown state".into()) } }
fn helped(w: &mut World, t: CountryId, musd: f64) {
    let c = w.country_mut(t);
    c.forces.aided += musd * c.econ.m.fx;
}
fn bill(cmd: &Command, terms: &str) -> Result<war::Bill, String> {
    let held = match cmd.str("held") { Ok(s) => Kept::parse(s).ok_or("unknown way to divide what was held back")?, Err(_) => Kept::usual(terms) };
    Ok(war::Bill { share: cmd.opt_num("reparations", 0.0).clamp(0.0, 0.2), held })
}
fn peace_reasons(w: &World, d: &GameData, i: usize, me: CountryId, t: CountryId, terms: &str, bill: war::Bill) -> Vec<(&'static str, f64)> {
    let mut v = peace_terms(w, d, i, me, t, terms, bill);
    v.extend(shown(w, t, me, false));
    v
}
fn peace_terms(w: &World, d: &GameData, i: usize, me: CountryId, t: CountryId, terms: &str, bill: war::Bill) -> Vec<(&'static str, f64)> {
    if !led(&w.wars[i], me) { return war::released(w, d, i, t, me, terms); }
    if !led(&w.wars[i], t) { return war::verdict(w, d, i, t, terms, war::Bill::default()); }
    if terms == "capitulation" { let mut v = war::asked(w, d, i, t, "status_quo", war::Bill { share: 0.0, held: bill.held }); v.push(("why.surrender", -crate::peace::rules(d).surrender)); return v; }
    war::asked(w, d, i, t, terms, bill)
}
fn params(ctx: &Ctx, cmd: &Command) -> Value {
    let mut p = cmd.params.clone();
    if let (Some(k), Some(o)) = (cmd.str("region").ok().and_then(|k| ctx.data.find_region(k)), p.as_object_mut()) { o.insert("region".into(), json!(EntityRef::Region(k))); }
    p
}

pub fn posture(w: &mut World, me: CountryId, l: u8) -> CauseId {
    let old = w.country(me).military.mobilization;
    w.country_mut(me).military.mobilization = l;
    let cause = w.cause(Some(me), "cause.mobilization", args! {"country" => cref(me)}, false);
    if l > old { w.impact(cref(me), if l == 2 { -0.35 } else { -0.12 }, 0.0, cause); }
    w.emit(Event::new("mobilization", if l == 2 { 72.0 } else if l > old { 54.0 } else { 34.0 }).country(me).cause(cause).args(args! {"country" => cref(me), "level" => format!("#mobilization.{}", ["peace", "partial", "full"][l.min(2) as usize])}));
    cause
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let cost = preview(w, ctx, cmd)?.cost;
    let today = w.date;
    let done = |key: &str, cause: CauseId, a: Args| Ok(Outcome { args: a, ..Outcome::ok(key, cause) });
    let named = |t: CountryId| args! {"country" => cref(t)};
    match cmd.action.as_str() {
        "nations.treaty" => {
            let (t, k) = (other(w, ctx, cmd)?, parse_kind(cmd.str("kind")?).ok_or("unknown type of treaty")?);
            let scope = crate::proof::asked(cmd, k)?;
            let o = OfferKind::Treaty { treaty: k, secret: cmd.flag("secret"), scope };
            let mut out = propose(w, ctx, me, t, o, |w| sum(&terms(w, ctx.data, t, me, k, scope)))?;
            if let Some(x) = crate::deals::between(w, me, t).filter(|_| crate::deals::covers(k)) { out.key = "result.talks_open".into(); out.args.insert("months".into(), json!(x.work.ceil())); }
            Ok(out)
        }
        "nations.contract" => {
            let t = other(w, ctx, cmd)?;
            let good = ctx.data.find_good(cmd.str("good")?).ok_or("unknown good")?;
            let (sell, price) = (cmd.str("side")? == "sell", cmd.num("price")?.clamp(0.1, 10.0));
            let o = OfferKind::Contract { good, weekly: cmd.num("weekly")?.min(100_000.0), price, months: cmd.num("months")?.clamp(6.0, 120.0) as i32, sell };
            propose(w, ctx, me, t, o, |w| contract_value(w, t, me, good, price, !sell) + sum(&shown(w, t, me, false)))
        }
        "nations.peace" => {
            let t = other(w, ctx, cmd)?;
            let i = shared_war(w, me, t)?;
            let terms = cmd.str("terms")?.to_string();
            let bill = bill(cmd, &terms)?;
            let v = sum(&peace_reasons(w, ctx.data, i, me, t, &terms, bill));
            propose(w, ctx, me, t, OfferKind::Peace { war: i as u32, terms, reparations: bill.share, held: bill.held }, |_| v)
        }
        "nations.end_treaty" => {
            let (t, k) = (other(w, ctx, cmd)?, in_force(cmd.str("kind")?).ok_or("unknown type of treaty")?);
            w.diplomacy.treaties.retain(|x| !(x.kind == k && x.members.len() == 2 && x.members.contains(&me) && x.members.contains(&t)));
            shift(w, me, t, -20.0, 0.6);
            *w.diplomacy.trust_mut(t, me) *= 0.7;
            let cause = w.cause(Some(me), "cause.treaty_end", args! {"a" => cref(me), "b" => cref(t), "kind" => format!("#treaty.{}", kind_id(k))}, false);
            w.emit(Event::new("treaty_broken", 46.0).country(me).country(t).cause(cause).args(args! {"a" => cref(me), "b" => cref(t), "kind" => format!("#treaty.{}", kind_id(k))}));
            done("result.treaty_ended", cause, named(t))
        }
        "nations.leave_talks" => {
            let t = other(w, ctx, cmd)?;
            let cause = w.cause(Some(me), "cause.deal_left", args! {"from" => cref(me), "to" => cref(t)}, false);
            crate::deals::leave(w, ctx, me, t);
            done("result.deal_left", cause, named(t))
        }
        "nations.sanction" => {
            let t = other(w, ctx, cmd)?;
            let cause = w.cause(Some(me), "cause.sanctions", args! {"from" => cref(me), "to" => cref(t)}, false);
            let grounds = crate::embargo::grounds(w, ctx.data, me, t);
            sanction(w, ctx, me, t, cmd.str("scope")?, grounds, cause);
            done("result.sanctioned", cause, named(t))
        }
        "nations.lift_sanctions" => {
            let t = other(w, ctx, cmd)?;
            let k = w.country(t).iso3.clone();
            let un = crate::orgs::causes_on(w, t);
            w.country_mut(me).measures.retain(|m| un.contains(&m.cause) || !matches!(&m.op, LawOp::Embargo { country, .. } if *country == k));
            shift(w, me, t, 18.0, 0.5);
            let cause = w.cause(Some(me), "cause.sanctions_lifted", args! {"from" => cref(me), "to" => cref(t)}, false);
            w.emit(Event::new("sanctions_lifted", 48.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "why" => "#sanction.end.own"}));
            done("result.sanctions_lifted", cause, named(t))
        }
        "nations.aid" => {
            let t = other(w, ctx, cmd)?;
            if cmd.flag("yearly") {
                let share = cmd.num("share")?.clamp(0.0, 0.02);
                let weight = share * usd(w.country(me), w.country(me).econ.m.gdp) / usd(w.country(t), w.country(t).econ.m.gdp).max(1.0);
                let line = w.country(me).policies[ctx.data.policy("spend_foreign_aid").i()];
                let first = !supports(w, me, t);
                w.diplomacy.treaties.retain(|a| !(a.kind == TreatyKind::Aid && a.members.len() == 2 && a.members.contains(&me) && a.members.contains(&t)));
                w.diplomacy.treaties.push(Treaty { kind: TreatyKind::Aid, members: vec![me, t], since: today, until: Some(today.plus(12)), name: None, secret: false, pays: Some(Pays { share, line }), scope: None });
                if first { shift(w, me, t, (3.0 + 300.0 * weight).min(15.0), 0.5); }
                let cause = w.cause(Some(me), "cause.aid", args! {"from" => cref(me), "to" => cref(t)}, false);
                w.emit(Event::new("aid_yearly", 30.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "musd" => (share * usd(w.country(me), w.country(me).econ.m.gdp)).round()}));
                return done("result.aid_yearly", cause, named(t));
            }
            let sent = transfer(w, me, t, cost.money);
            helped(w, t, usd(w.country(me), sent));
            let weight = usd(w.country(me), sent) / (usd(w.country(t), w.country(t).econ.m.gdp)).max(1.0);
            shift(w, me, t, (3.0 + 300.0 * weight).min(15.0), 0.5);
            let held = w.diplomacy.treaties.iter_mut().find(|a| a.kind == TreatyKind::Aid && a.members.len() == 2 && a.members.contains(&me) && a.members.contains(&t));
            if let Some(a) = held { if a.pays.is_none() { a.until = a.until.map(|u| u.max(today.plus(12))); } } else { w.diplomacy.treaties.push(Treaty { kind: TreatyKind::Aid, members: vec![me, t], since: today, until: Some(today.plus(12)), name: None, secret: false, pays: None, scope: None }); }
            let cause = w.cause(Some(me), "cause.aid", args! {"from" => cref(me), "to" => cref(t)}, false);
            w.emit(Event::new("aid", 30.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "musd" => usd(w.country(me), sent).round()}));
            done("result.aid", cause, named(t))
        }
        "nations.arms" => {
            let t = other(w, ctx, cmd)?;
            let share = cmd.num("share")?.clamp(0.005, 0.3);
            let a = &mut w.country_mut(me).military;
            let sent = a.equipment * share;
            a.equipment -= sent;
            a.supplies = (a.supplies - share * 0.5).max(0.1);
            let b = &mut w.country_mut(t).military;
            b.supplies = (b.supplies + 0.6 * sent / b.equipment.max(1.0)).min(1.0);
            b.equipment += sent;
            helped(w, t, sent);
            shift(w, me, t, 8.0, 0.6);
            let foes: Vec<CountryId> = wars_of(w, t).flat_map(|x| if x.attackers.contains(&t) { x.defenders.clone() } else { x.attackers.clone() }).collect();
            for f in foes { shift(w, me, f, -10.0, 0.4); }
            let cause = w.cause(Some(me), "cause.arms", args! {"from" => cref(me), "to" => cref(t)}, false);
            w.emit(Event::new("arms_sent", 42.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "musd" => sent.round()}));
            done("result.arms", cause, named(t))
        }
        "nations.demand" => {
            let t = other(w, ctx, cmd)?;
            let (demand, means) = (cmd.str("demand")?.to_string(), cmd.str("means")?.to_string());
            let id = w.diplomacy.next_id;
            w.diplomacy.next_id += 1;
            let deadline = today.plus(cmd.num("months")?.clamp(1.0, 12.0) as i32);
            let nuclear = means == "nuclear";
            let mut asked = params(ctx, cmd);
            if demand == "tribute" { asked["share"] = json!(crate::demands::rules(ctx.data).levy); }
            let why = crate::demands::why(&crate::demands::stake(w, ctx.data, &crate::menace::Field::new(w, ctx.data), me, t, &demand, &asked));
            let first = why.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or("why.demand.none", |x| x.0.as_str()).to_string();
            w.diplomacy.threats.push(Threat { id, from: me, to: t, demand: demand.clone(), action: means.clone(), params: asked, made: today, deadline, nuclear, believed: 0.0, resolved: false, shown: if cmd.flag("show") { crate::demands::rules(ctx.data).capital.show } else { 0.0 }, raised: cmd.flag("show"), why, defied: false });
            if cmd.flag("show") { posture(w, me, 1); }
            let k = crate::demands::rules(ctx.data);
            shift(w, me, t, k.feeling.asked.of(&means), k.feeling.asked_lasts);
            if nuclear { for x in w.country_ids().collect::<Vec<_>>() { if x != me && x != t { shift(w, me, x, k.feeling.watching[0], k.feeling.watching[1]); } } }
            let cause = w.cause(Some(me), "cause.threat", args! {"from" => cref(me), "to" => cref(t), "demand" => format!("#demand.{demand}")}, false);
            w.emit(Event::new("ultimatum", if nuclear { k.news.nuclear } else if means == "war" { k.news.war } else { k.news.other }).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t), "demand" => format!("#demand.{demand}"), "means" => format!("#means.{means}"), "why" => format!("#{first}"), "threat" => id}));
            if let Some(g) = ni_people::files::proof::grip(w, ctx.data, me, t).filter(|_| means == "evidence") { let (key, a) = ni_people::files::proof::said(w, me, g.file, &g.stain); ni_people::ops::secret_event(w, t, key, k.news.other, a, &[cref(me), g.file]); }
            done("result.ultimatum", cause, named(t))
        }
        "nations.answer" => {
            let i = threat(w, cmd)?;
            let from = w.diplomacy.threats[i].from;
            if cmd.flag("accept") { comply(w, ctx.data, i); let cause = CauseId(w.causes.len() as u32 - 1); return done("result.complied", cause, named(from)); }
            let cause = w.cause(Some(me), "cause.defiance", args! {"from" => cref(me), "to" => cref(from)}, false);
            if by_model(w, me) { w.diplomacy.threats[i].defied = true; }
            let mut told = args! {"from" => cref(me), "to" => cref(from)};
            let said = cmd.str("_reason").ok().filter(|s| !s.is_empty()).map(String::from);
            if let Some(why) = &said { told.insert("why".into(), json!(why)); }
            w.emit(Event::new(if said.is_some() { "defiance_said" } else { "defiance" }, crate::demands::rules(ctx.data).news.defied).country(me).country(from).cause(cause).args(told));
            done("result.defied", cause, named(from))
        }
        "nations.follow_through" => {
            let i = threat(w, cmd)?;
            let t = w.diplomacy.threats[i].to;
            if cmd.flag("act") { let cause = carry_out(w, ctx, i, "everything")?; return done("result.carried_out", cause, named(t)); }
            back_down(w, ctx.data, i);
            done("result.backed_down", CauseId(w.causes.len() as u32 - 1), named(t))
        }
        "nations.reply" => {
            let id = cmd.num("offer")? as u32;
            let k = w.diplomacy.offers.iter().position(|o| o.id == id && o.to == me).ok_or("this offer has expired")?;
            let o = w.diplomacy.offers.remove(k);
            let cause = w.cause(Some(me), "cause.reply", args! {"from" => cref(me), "to" => cref(o.from)}, false);
            if cmd.flag("accept") { accept(w, ctx, &o); done("result.accepted", cause, named(o.from)) } else { if answers_himself(w, me) { refuse(w, &o); } else { snub(w, ctx, &o); } if answers_himself(w, o.from) { turned_down(w, &o, cmd.str("_reason").ok().filter(|s| !s.is_empty()).map(String::from), Some(cause)); } done("result.refused_by_us", cause, named(o.from)) }
        }
        "nations.bloc" => {
            let b = cmd.str("bloc")?.to_string();
            if cmd.str("step")? == "leave" { let cause = leave(w, me, &b); return done("result.bloc_left", cause, args! {"bloc" => b}); }
            if let Some(cause) = crate::blocs::vote(w, ctx.data, me, &b) { return done("result.bloc_vote_no", cause, args! {"bloc" => b}); }
            w.diplomacy.accessions.push(Accession { country: me, bloc: b.clone(), progress: 0.0, since: today });
            let cause = w.cause(Some(me), "cause.bloc_apply", args! {"country" => cref(me), "bloc" => b}, false);
            w.emit(Event::new("bloc_applied", 50.0).country(me).cause(cause).args(args! {"country" => cref(me), "bloc" => b}));
            done("result.bloc_applied", cause, args! {"bloc" => b})
        }
        "nations.war" => {
            let t = other(w, ctx, cmd)?;
            let targets = if cmd.str("region").is_ok() { vec![region(w, ctx, cmd)?] } else { vec![] };
            if targets.iter().any(|r| w.region_loc[r.i()].0 != t) { return Err("this region does not belong to that country".into()); }
            let cause = w.cause(Some(me), "cause.war", args! {"from" => cref(me), "to" => cref(t)}, false);
            war::declare(w, ctx, me, t, cmd.str("goal")?, targets, cause);
            crate::orgs::judge_war(w, me, t);
            done("result.war", cause, named(t))
        }
        "nations.join_war" => {
            let t = other(w, ctx, cmd)?;
            let i = w.wars.iter().position(|x| x.until.is_none() && (x.attackers.contains(&t) || x.defenders.contains(&t))).ok_or("this country is not at war")?;
            let cause = w.cause(Some(me), "cause.war", args! {"from" => cref(me), "to" => cref(t)}, false);
            war::join(w, i, me, t);
            crate::pacts::broke_vow(w, me, &[t]);
            done("result.war_joined", cause, named(t))
        }
        "nations.mobilize" => {
            let l = level(cmd)?;
            let key = cmd.str("level")?;
            if l > w.country(me).military.mobilization { for t in w.diplomacy.threats.iter_mut().filter(|t| !t.resolved && t.from == me) { t.shown += cost.capital; } }
            let cause = posture(w, me, l);
            done("result.mobilized", cause, args! {"level" => format!("#mobilization.{key}")})
        }
        "nations.exercise" => {
            let t = other(w, ctx, cmd)?;
            for x in w.diplomacy.threats.iter_mut().filter(|x| !x.resolved && x.from == me && x.to == t) { x.shown += cost.capital; }
            let c = w.country_mut(me);
            let power = (cost.money / c.econ.m.gdp.max(1e-9) / 0.0005).sqrt().min(2.5);
            let (gov, cap) = (c.econ.gov, c.regions.iter().position(|r| r.id == c.capital).unwrap_or(0));
            if let Some(a) = c.regions[cap].econ.small_acc { c.econ.ledger.pay(gov, a, cost.money, Flow::MilitarySpend); }
            c.military.readiness = (c.military.readiness + 0.05 * power).min(1.0);
            c.military.training = (c.military.training + 0.008 * power).min(0.95);
            shift(w, me, t, -5.0 * power, 0.3);
            let x = w.diplomacy.threat_mut(t, me);
            *x = (*x + 0.07 * power).min(1.0);
            w.diplomacy.resolve[me.i()] = (w.diplomacy.resolve[me.i()] + 0.02 * power).min(1.0);
            let cause = w.cause(Some(me), "cause.exercise", args! {"country" => cref(me)}, false);
            w.emit(Event::new("exercise", 36.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
            done("result.exercise", cause, named(t))
        }
        "nations.nuclear_program" => {
            let c = w.country_mut(me);
            let (gov, cap) = (c.econ.gov, c.regions.iter().position(|r| r.id == c.capital).unwrap_or(0));
            if let Some(a) = c.regions[cap].econ.small_acc { c.econ.ledger.pay(gov, a, cost.money, Flow::MilitarySpend); }
            let paid = usd(c, cost.money);
            let ready = ni_military::nuclear::enrich(c, paid);
            let cause = w.cause(Some(me), "cause.nuclear_program", args! {"country" => cref(me)}, true);
            let knows: Vec<CountryId> = w.country_ids().filter(|x| *x == me || intel(w, *x, me) > 0.5).collect();
            for k in knows.clone() { if w.diplomacy.score(k, me) < 30.0 { shift(w, k, me, -12.0, 0.6); } }
            w.emit(Event::new(if ready { "nuke_ready" } else { "nuke_progress" }, if ready { 90.0 } else { 58.0 }).country(me).cause(cause).args(args! {"country" => cref(me)}).secret(knows));
            done(if ready { "result.nuke_ready" } else { "result.nuke_progress" }, cause, args! {"percent" => (w.country(me).military.nuke_program * 100.0).min(100.0).round()})
        }
        "nations.nuclear_test" => {
            let good = ctx.rng("nations.test", me.0 as u64).chance(w.country(me).military.nuke_reliability);
            let m = &mut w.country_mut(me).military;
            m.nukes -= 1;
            if good { m.tested = Some(today); m.nuke_reliability = (m.nuke_reliability + 0.1).min(0.97); }
            for x in w.country_ids().collect::<Vec<_>>() { if x != me { shift(w, me, x, -14.0, 0.4); } }
            let cause = w.cause(Some(me), "cause.nuclear_test", args! {"country" => cref(me)}, false);
            w.emit(Event::new(if good { "nuke_test" } else { "nuke_test_failed" }, 86.0).country(me).cause(cause).args(args! {"country" => cref(me)}));
            if !good { w.diplomacy.resolve[me.i()] *= 0.5; }
            done(if good { "result.nuke_test" } else { "result.nuke_test_failed" }, cause, args! {})
        }
        "nations.nuclear_strike" => {
            let r = region(w, ctx, cmd)?;
            let cause = w.cause(Some(me), "cause.nuclear_strike", args! {"from" => cref(me), "region" => EntityRef::Region(r)}, false);
            let ok = war::strike(w, ctx, me, r, cmd.str("scale")?, cause)?;
            done(if ok { "result.nuke_strike" } else { "result.nuke_failed" }, cause, args! {})
        }
        a => Err(format!("unknown action {a}")),
    }
}
pub(crate) fn propose(w: &mut World, ctx: &Ctx, me: CountryId, t: CountryId, what: OfferKind, value: impl Fn(&World) -> f64) -> Result<Outcome, String> {
    if waiting(w, me, t, &what) { return Err("your earlier proposal still waits for an answer".into()); }
    let cause = w.cause(Some(me), "cause.proposal", args! {"from" => cref(me), "to" => cref(t)}, false);
    let a = args! {"country" => cref(t)};
    if answers_himself(w, t) || by_model(w, t) { offer(w, me, t, what); return Ok(Outcome { args: a, ..Outcome::ok("result.offer_sent", cause) }); }
    let yes = value(w) > 0.0;
    if yes { let until = w.date; accept(w, ctx, &Offer { id: 0, from: me, to: t, what, until }); } else { shift(w, me, t, -1.0, 0.2); }
    Ok(Outcome { args: a, data: json!({"accepted": yes}), ..Outcome::ok(if yes { "result.accepted" } else { "result.refused" }, cause) })
}
