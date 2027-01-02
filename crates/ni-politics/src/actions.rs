use crate::{agenda, goals, government, laws, moves, parliament::{self, Offer, Sponsor}, power, powers::president, speech, tenure};
use ni_core::prelude::*;

pub const OFFERS: [&str; 4] = ["law", "office", "region", "bill"];
pub const TOPICS: [&str; 4] = ["reform", "unity", "threat", "apology"];
pub const DOMAINS: [&str; 13] = ["tax", "trade", "welfare", "labor", "spending", "industry", "finance", "rights", "society", "education", "health", "security", "system"];
const PILLARS: [&str; 5] = ["army", "services", "elites", "clergy", "apparatus"];

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    let party = || ParamKind::Entity { kinds: vec!["party".into()] };
    let person = || ParamKind::Entity { kinds: vec!["person".into()] };
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let id = || num(0.0, 4e9, "id");
    let offices: Vec<&str> = Office::ALL.iter().filter(|o| !matches!(o, Office::HeadOfState | Office::HeadOfGovernment | Office::OppositionLeader)).map(|o| o.id()).collect();
    vec![
        action("politics.bill", "law", false, vec![param("title", ParamKind::Text), optional("text", ParamKind::Text), param("ops", ParamKind::Law), optional("urgent", ParamKind::Bool)]),
        action("politics.decree", "law", false, vec![param("title", ParamKind::Text), optional("text", ParamKind::Text), param("ops", ParamKind::Law)]),
        action("politics.negotiate", "law", false, vec![param("bill", id()), param("party", party()), param("offer", choice(&OFFERS)), optional("ops", ParamKind::Law), optional("office", choice(&offices)), optional("region", ParamKind::Region), optional("money", num(0.0, 1e9, "money")), optional("other", id())]),
        action("politics.position", "law", false, vec![param("bill", id()), param("stance", choice(&["support", "neutral", "oppose"]))]),
        action("politics.amend", "law", false, vec![param("bill", id()), param("ops", ParamKind::Law)]),
        action("politics.withdraw", "law", false, vec![param("bill", id())]),
        action("politics.repeal", "law", false, vec![param("law", id())]),
        action("politics.early_election", "power", false, vec![]),
        action("politics.promise", "law", true, vec![param("person", ParamKind::Entity { kinds: vec!["person".into()] }), param("ops", ParamKind::Law)]),
        action("politics.confidence_vote", "power", false, vec![]),
        action("politics.appoint", "power", false, vec![param("office", choice(&offices)), param("person", person())]),
        action("politics.dismiss", "power", false, vec![param("office", choice(&offices))]),
        action("politics.coalition", "power", false, vec![param("party", party()), param("join", ParamKind::Bool)]),
        action("politics.address", "power", false, vec![param("topic", choice(&TOPICS)), optional("ops", ParamKind::Law), optional("econ", num(-1.0, 1.0, "direction")), optional("social", num(-1.0, 1.0, "direction")), optional("auth", num(-1.0, 1.0, "direction")), optional("foreign", num(-1.0, 1.0, "direction"))]),
        action("politics.goal", "power", false, vec![param("figure", choice(&goals::FIGURES)), param("value", num(-0.5, 2.0, "share")), optional("months", num(1.0, 60.0, "months"))]),
        action("politics.adopt", "power", false, vec![param("party", party()), param("ops", ParamKind::Law)]),
        action("politics.drop_goal", "power", false, vec![param("goal", id())]),
        action("politics.emergency", "power", false, vec![param("months", num(0.0, 12.0, "months"))]),
        action("politics.delegate", "power", false, vec![param("domain", choice(&DOMAINS)), param("on", ParamKind::Bool)]),
        action("politics.favor", "power", false, vec![param("pillar", choice(&PILLARS)), param("budget", num(0.0002, 0.02, "gdp"))]),
        action("politics.purge", "power", false, vec![param("pillar", choice(&PILLARS))]),
        action("politics.rig", "power", true, vec![param("scale", num(0.02, 0.4, "share"))]),
    ]
}

pub fn parse_ops(w: &World, data: &GameData, c: CountryId, v: &Value) -> Result<Vec<LawOp>, String> {
    let ops = written(w, data, c, v)?;
    ni_core::treaty::allowed(w, data, c, &ops)?;
    Ok(ops)
}
fn written(w: &World, data: &GameData, c: CountryId, v: &Value) -> Result<Vec<LawOp>, String> {
    let ops = match v {
        Value::Array(a) => a.iter().map(|x| serde_json::from_value::<LawOp>(x.clone()).or_else(|_| laws::parse_op(x))).collect::<Result<Vec<_>, _>>()?,
        Value::String(s) => speech::draft_from_text(w, data, c, s).0,
        _ => vec![],
    };
    if ops.is_empty() { return Err("the bill contains no change that can be made".into()); }
    ni_core::laws::form(w, data, c, &ops)
}
fn law_ops(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Vec<LawOp>, String> {
    let v = cmd.params.get("ops").filter(|x| !x.is_null()).or(cmd.params.get("text")).cloned().unwrap_or(Value::Null);
    if cmd.source == Source::Editor { written(w, ctx.data, cmd.actor, &v) } else { parse_ops(w, ctx.data, cmd.actor, &v) }
}
fn party_of(w: &World, cmd: &Command) -> Result<u8, String> {
    match cmd.entity("party")? { EntityRef::Party(c, i) if c == cmd.actor && (i as usize) < w.country(c).politics.parties.len() => Ok(i), _ => Err("this party is not from this country".into()) }
}
pub fn bill_of<'a>(w: &'a World, cmd: &Command, k: &str) -> Result<&'a Bill, String> {
    let id = cmd.num(k)? as u32;
    w.country(cmd.actor).politics.bills.iter().find(|b| b.id == id && b.stage == BillStage::Debate).ok_or("there is no such bill under way".into())
}
fn law_of<'a>(w: &'a World, cmd: &Command) -> Result<&'a Law, String> {
    let id = cmd.num("law")? as u32;
    w.country(cmd.actor).politics.laws.iter().find(|l| l.cause.0 == id && !l.repealed).ok_or("there is no such law in force".into())
}
pub fn filled(o: Office) -> bool { !matches!(o, Office::HeadOfState | Office::HeadOfGovernment | Office::OppositionLeader) }
fn office_of(cmd: &Command) -> Result<Office, String> { Office::parse(cmd.str("office")?).filter(|o| filled(*o)).ok_or("the government does not fill this office".into()) }
fn pillar_of(w: &World, cmd: &Command) -> Result<usize, String> {
    let s = cmd.str("pillar")?;
    let i = power::parse_pillar(s).ok_or("unknown pillar")?;
    if i == 3 && w.country(cmd.actor).politics.fourth != s { return Err("this pillar does not matter in this country".into()); }
    Ok(i)
}
pub fn region_of(w: &World, ctx: &Ctx, cmd: &Command) -> Result<RegionId, String> {
    let r = match cmd.str("region") {
        Ok(s) => ctx.data.find_region(s).or(match s.parse() { Ok(EntityRef::Region(r)) => Some(r), _ => None }),
        Err(_) => cmd.num("region").ok().map(|x| RegionId(x as u16)),
    }.filter(|r| r.i() < w.region_loc.len()).ok_or("unknown region")?;
    if w.region_loc[r.i()].0 != cmd.actor { return Err("this region does not belong to the country".into()); }
    Ok(r)
}
pub fn offer_of(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Offer, String> {
    Ok(match cmd.str("offer")? {
        "law" => Offer::Law(parse_ops(w, ctx.data, cmd.actor, cmd.params.get("ops").unwrap_or(&Value::Null))?),
        "office" => Offer::Office(office_of(cmd)?),
        "region" => { let m = cmd.num("money")?; if m <= 0.0 { return Err("enter an amount".into()); } Offer::Region(region_of(w, ctx, cmd)?, m) }
        "bill" => { let b = bill_of(w, cmd, "other")?; if b.government >= 1.0 { return Err("this is a government bill, not this party's".into()); } Offer::Bill(b.id) }
        _ => return Err("unknown type of offer".into()),
    })
}

pub fn sides(p: &mut Preview, exposures: &[Exposure]) {
    for x in exposures.iter().filter(|x| x.magnitude.abs() > 0.02) {
        let v = if x.magnitude > 0.0 { &mut p.winners } else { &mut p.losers };
        if v.len() < 12 { v.push((x.target, x.magnitude, x.key.clone())); }
    }
}
pub fn warn(p: &mut Preview, k: &str) { p.warnings.push(format!("warn.politics.{k}")); }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let (co, date, data) = (w.country(c), w.date, ctx.data);
    let pol = &co.politics;
    let mut p = Preview::default();
    let busy = || if pol.forming.is_some() { Err("an outgoing government can only administer".to_string()) } else { Ok(()) };
    match cmd.action.trim_start_matches("politics.") {
        "bill" => {
            cmd.str("title")?;
            let ops = law_ops(w, ctx, cmd)?;
            busy()?;
            if pol.seats_total == 0 || pol.parties.iter().all(|q| q.seats == 0) { return Err("parliament is dissolved; only decrees remain".into()); }
            if pol.tenure.rolled && laws::fiscal(co, data, &ops) > 1e-5 { return Err("without a budget no law may raise spending".into()); }
            let ex = ctx.exposure(w, c, &ops);
            let f = parliament::forecast(w, data, c, &ops, Sponsor::GOVERNMENT, &[], &ex);
            p.cost.capital = (agenda::bill_cost(co, data, &ops) * if cmd.flag("urgent") { 1.6 } else { 1.0 }).round();
            p.success = Some(f.chance(data, pol.seats_total));
            sides(&mut p, &ex);
            p.effects.insert("budget".into(), -laws::fiscal(co, data, &ops) * co.econ.m.gdp);
            p.effects.insert("votes_yes".into(), f.yes as f64);
            p.effects.insert("votes_needed".into(), f.needed as f64);
            if parliament::constitutional(co, data, &ops) { warn(&mut p, "constitutional"); }
            if f.veto { warn(&mut p, "veto"); }
            if f.upper.as_ref().is_some_and(|u| !u.passes() && (u.final_word || f.yes < u.overturn)) { warn(&mut p, "upper"); }
            if crate::powers::court::risk(co, data, w.date, &ops, false).is_some() { warn(&mut p, "court_risk"); }
            if laws::size(co, data, &ops) > 0.45 { warn(&mut p, "radical"); }
            if laws::decree_cost(co, data, date, &ops).is_some_and(|x| x <= 0.0) { warn(&mut p, "decree_possible"); }
        }
        "decree" => {
            cmd.str("title")?;
            let ops = law_ops(w, ctx, cmd)?;
            let edited = cmd.source == Source::Editor;
            if !edited { busy()?; }
            let cost = if edited { 0.0 } else { laws::decree_cost(co, data, date, &ops).ok_or("this requires a law")? };
            sides(&mut p, &ctx.exposure(w, c, &ops));
            p.cost.capital = laws::decree_capital(co, data, &ops);
            p.effects.insert("legitimacy".into(), -cost);
            p.effects.insert("budget".into(), -laws::fiscal(co, data, &ops) * co.econ.m.gdp);
            if cost > 0.0 { warn(&mut p, "bypass"); }
            if crate::powers::court::risk(co, data, w.date, &ops, cost > 0.0).is_some() { warn(&mut p, if cost > 0.0 { "court_decree" } else { "court_risk" }); }
            if laws::size(co, data, &ops) > 0.45 { warn(&mut p, "radical"); }
        }
        "negotiate" => {
            let (b, party) = (bill_of(w, cmd, "bill")?, party_of(w, cmd)?);
            if pol.parties[party as usize].seats == 0 { return Err("this party has no seats".into()); }
            if b.support.iter().any(|x| x.0 == party) { return Err("there is already a deal with this party on this".into()); }
            let offer = offer_of(w, ctx, cmd)?;
            let ex = ctx.exposure(w, c, &b.ops);
            let (value, need) = parliament::appraise(w, data, c, b, party, &offer, &ex);
            p.cost.capital = 3.0;
            if let Offer::Region(_, m) = offer { p.cost.money = m; }
            p.success = Some(if value >= need { 1.0 } else { 0.0 });
            p.effects.insert("offer_value".into(), value);
            p.effects.insert("offer_needed".into(), need);
            if value < need { warn(&mut p, "offer_low"); }
            if need == 0.0 { warn(&mut p, "already_for"); }
        }
        "position" => { let b = bill_of(w, cmd, "bill")?; if b.government >= 1.0 { return Err("the government cannot change its mind on its own bill; it can withdraw it".into()); } cmd.str("stance")?; p.cost.capital = 2.0; }
        "amend" => {
            let b = bill_of(w, cmd, "bill")?;
            if b.government >= 1.0 { return Err("the government cannot change its mind on its own bill; it can withdraw it".into()); }
            if b.path.step != Step::Lower { return Err("the bill has already been voted on".into()); }
            crate::amend::agrees(w, ctx, c, b, &law_ops(w, ctx, cmd)?)?;
            p.cost.capital = crate::amend::price(data);
        }
        "withdraw" => { if bill_of(w, cmd, "bill")?.government < 1.0 { return Err("only your own bill can be withdrawn".into()); } p.cost.capital = 1.0; }
        "repeal" => {
            let l = law_of(w, cmd)?;
            if l.previous.is_empty() { return Err("this law cannot simply be reversed".into()); }
            let ops = ni_core::laws::validate(w, data, c, &l.previous)?;
            busy()?;
            let ex = ctx.exposure(w, c, &ops);
            p.cost.capital = (agenda::bill_cost(co, data, &ops) * 0.8).round();
            p.success = Some(if laws::decree_cost(co, data, date, &ops).is_some_and(|x| x <= 0.0) { 1.0 } else { parliament::forecast(w, data, c, &ops, Sponsor::GOVERNMENT, &[], &ex).chance(data, pol.seats_total) });
            sides(&mut p, &ex);
        }
        "promise" => {
            let who = cmd.person(w, "person")?;
            if !w.person(who).active() { return Err("this person cannot be reached".into()); }
            if pol.leader() == who { return Err("you run this government yourself".into()); }
            let ops = law_ops(w, ctx, cmd)?;
            if ops.iter().all(|o| parliament::in_force(w.country(c), data, o)) { return Err("what you promise is already the law".into()); }
            if pol.pledges.iter().filter(|x| x.who == Some(who) && x.kept.is_none()).count() >= government::Vow::of(data).open { return Err("this person is still waiting for your earlier promises".into()); }
        }
        "early_election" => {
            if !pol.regime.needs_majority() { return Err("this system has no early elections at the government's request".into()); }
            if pol.emergency.is_some_and(|e| e >= date) { return Err("there are no elections under a state of emergency".into()); }
            if pol.next_election.is_some_and(|n| n.months_since(date) <= 3) { return Err("an election is just around the corner anyway".into()); }
            tenure::dissolves(w, data, c)?;
            p.cost.capital = 12.0;
            let polls: f64 = pol.government.coalition.iter().map(|i| pol.parties[*i as usize].polls).sum();
            p.effects.insert("coalition_polls".into(), polls);
            if polls < 0.45 { warn(&mut p, "polls_bad"); }
        }
        "confidence_vote" => {
            if !pol.regime.needs_majority() { return Err("the government does not depend on a confidence vote".into()); }
            busy()?;
            if pol.tenure.motion.is_some() { return Err("a motion of no confidence is already before parliament".into()); }
            let t = tenure::tally(w, data, c, MotionKind::Trust, None);
            p.cost.capital = 4.0;
            p.success = Some(if t.falls { 0.0 } else { 1.0 });
            p.effects.insert("votes_yes".into(), t.support as f64);
            p.effects.insert("votes_needed".into(), t.against as f64 + 1.0);
            if t.falls { warn(&mut p, "government_falls"); }
        }
        "appoint" => {
            let (o, who) = (office_of(cmd)?, cmd.person(w, "person")?);
            busy()?;
            let x = w.person(who);
            if x.country != c || !x.active() { return Err("this person cannot be appointed".into()); }
            if pol.holder(o) == Some(who) { return Err("this person already holds this office".into()); }
            if x.opinion_of(EntityRef::Country(c)) < -0.35 { return Err("this person refuses to work for this government".into()); }
            p.cost.capital = (6.0 + if o == Office::CentralBankGovernor { 12.0 * co.policy(data.policy("cb_independence")) } else { 0.0 }).round();
            p.required = vec![who];
            let own = Viewer { country: Some(c), omniscient: false };
            p.effects.insert("competence".into(), w.shown_ability(own, who, o) - pol.holder(o).filter(|h| h.i() < w.people.len()).map_or(0.4, |h| w.shown_ability(own, h, o)));
            if pol.portfolio.iter().any(|t| t.0 == o && Some(t.1) != x.party) { warn(&mut p, "coalition_office"); }
            if x.traits.loyalty < 0.35 { warn(&mut p, "disloyal"); }
            if let Some(s) = president::objection(w, ctx.data, c, o, who) { p.success = Some(0.0); p.effects.insert("consent".into(), s); warn(&mut p, "nominee_blocked"); }
        }
        "dismiss" => {
            let o = office_of(cmd)?;
            let h = pol.holder(o).ok_or("this office is vacant")?;
            p.cost.capital = (5.0 + if o == Office::CentralBankGovernor { 12.0 * co.policy(data.policy("cb_independence")) } else { 0.0 }).round();
            p.losers.push((EntityRef::Person(h), -0.6, "why.dismissed".into()));
            if matches!(o, Office::ArmyChief | Office::IntelligenceChief) { warn(&mut p, "pillar_angry"); }
            if pol.portfolio.iter().any(|t| t.0 == o && Some(t.1) != government::lead(pol)) { warn(&mut p, "coalition_office"); }
        }
        "coalition" => {
            let i = party_of(w, cmd)?;
            busy()?;
            let q = &pol.parties[i as usize];
            if cmd.flag("join") {
                if pol.governing(i) { return Err("this party is already in government".into()); }
                if q.banned || q.seats == 0 { return Err("this party has no seats".into()); }
                let will = agenda::join_will(w, data, c, i);
                p.cost.capital = 10.0;
                p.success = Some(if will > 0.0 { 1.0 } else { 0.0 });
                p.effects.insert("will".into(), will);
                if will <= 0.0 { warn(&mut p, "party_refuses"); }
            } else {
                if !pol.governing(i) { return Err("this party is not in government".into()); }
                if government::lead(pol) == Some(i) { return Err("the largest governing party cannot leave".into()); }
                p.cost.capital = 5.0;
                if pol.regime.needs_majority() && pol.coalition_seats() - q.seats < government::majority(pol) { warn(&mut p, "majority_lost"); }
            }
        }
        "address" => {
            let t = cmd.str("topic")?;
            if !TOPICS.contains(&t) { return Err("unknown topic".into()); }
            p.cost.capital = 5.0;
            let since = pol.last_address.map_or(99, |d| date.months_since(d));
            p.effects.insert("attention".into(), (since as f64 / 12.0).min(1.0));
            if since < 6 { warn(&mut p, "too_often"); }
            let vows = vows(w, ctx, cmd)?;
            if !vows.is_empty() {
                p.effects.insert("promises".into(), vows.len() as f64);
                let open = pol.pledges.iter().filter(|x| x.to.is_none() && x.who.is_none() && x.kept.is_none()).count();
                let most = government::Vow::nation(data).open;
                if open + vows.len() > most { return Err(format!("the nation is still waiting for {open} of your promises; it takes {most} at once")); }
            }
            if !leanings(cmd).is_empty() {
                if government::lead(pol).is_none() { return Err("there is no governing party whose line could move".into()); }
                if !moves::programme_free(pol, date) { warn(&mut p, "line_set"); }
            }
        }
        "goal" => { goals::set(w, ctx, cmd)?; p.effects.insert("promises".into(), 1.0); }
        "adopt" => {
            goals::adopt(w, data, c, party_of(w, cmd)?, law_ops(w, ctx, cmd)?)?;
            p.effects.insert("promises".into(), 1.0);
        }
        "drop_goal" => {
            let (_, x) = goals::open(pol, cmd)?;
            if x.to.is_some() { warn(&mut p, "partner_sore"); } else { p.effects.insert("legitimacy".into(), government::stake(false) * match &x.what { PledgeKind::Figure { weight, .. } => *weight, _ => 1.0 }); warn(&mut p, "word_broken"); }
        }
        "emergency" => {
            let m = cmd.num("months")?;
            let on = pol.emergency.is_some_and(|e| e >= date);
            if m < 1.0 { if !on { return Err("there is no state of emergency".into()); } p.cost.capital = 1.0; }
            else {
                let need = crate::power::need_for_emergency(w, c);
                p.cost.capital = (8.0 + 22.0 * (1.0 - need) * if pol.regime.democratic() { 1.0 } else { 0.4 }).round();
                p.effects.insert("legitimacy".into(), -0.12 * (1.0 - need) * if pol.regime.democratic() { 1.0 } else { 0.5 });
                if need < 0.4 { warn(&mut p, "no_reason"); }
                warn(&mut p, "elections_wait");
            }
        }
        "delegate" => {
            let d = cmd.str("domain")?;
            if !DOMAINS.contains(&d) { return Err("unknown field".into()); }
            let o = agenda::office_for(d);
            p.effects.insert("competence".into(), government::competence(w, data, c, o));
            p.required = pol.holder(o).into_iter().collect();
        }
        "favor" => {
            let i = pillar_of(w, cmd)?;
            let b = cmd.num("budget")?.clamp(0.0, 0.02);
            p.cost = Cost { capital: 3.0, money: b * co.econ.m.gdp, covert: 0.0 };
            p.effects.insert("loyalty".into(), favor_gain(pol, i, b));
        }
        "purge" => {
            let i = pillar_of(w, cmd)?;
            let grounds = pol.plot.as_ref().is_some_and(|x| x.pillar as usize == i && x.exposure >= 0.45);
            p.cost.capital = if pol.regime.democratic() { 28.0 } else { 16.0 } * if grounds { 0.5 } else { 1.0 };
            p.effects.insert("power".into(), -0.35);
            if !grounds { warn(&mut p, "no_reason"); }
            warn(&mut p, "pillar_angry");
        }
        "rig" => {
            let vote = [pol.next_election, pol.presidency.as_ref().map(|x| x.next)].into_iter().flatten().filter(|d| *d >= date).min();
            if vote.is_none_or(|v| v.months_since(date) > 6) { return Err("the next election is still too far away".into()); }
            let s = cmd.num("scale")?.clamp(0.02, 0.4);
            p.cost = Cost { capital: 6.0, money: s * 0.001 * co.econ.m.gdp, covert: 2.0 + 10.0 * s };
            p.required = [Office::Interior, Office::IntelligenceChief].iter().filter_map(|o| pol.holder(*o)).collect();
            warn(&mut p, "fraud");
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}
fn favor_gain(p: &Politics, i: usize, budget: f64) -> f64 { let had = p.anchors.get(&format!("favor/{i}")).copied().unwrap_or(0.0); (0.24 * (budget / 0.004).sqrt().min(1.6) * (1.0 - had * 2.0).max(0.2)).min(0.35) }
fn done(w: &mut World, c: CountryId, key: &str, a: Args) -> Outcome {
    let cause = w.cause(Some(c), "cause.politics", args! {"country" => EntityRef::Country(c)}, false);
    Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null }
}
fn vacate(w: &mut World, x: PersonId) { if x.i() < w.people.len() { w.person_mut(x).office = None; } }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let (date, data) = (w.date, ctx.data);
    let home = EntityRef::Country(c);
    let k = government::weight(w.country(c));
    let lang = w.settings.lang.clone();
    Ok(match cmd.action.trim_start_matches("politics.") {
        "bill" => {
            let ops = law_ops(w, ctx, cmd)?;
            let (title, text) = (cmd.str("title")?.to_string(), cmd.str("text").unwrap_or("").to_string());
            let missing: Vec<String> = cmd.params.get("unsupported").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let urgent = cmd.flag("urgent");
            let size = laws::size(w.country(c), data, &ops);
            let id = parliament::introduce(w, ctx.data, c, title.clone(), text, ops, missing, home, 1.0, urgent);
            let p = &mut w.country_mut(c).politics;
            if urgent && p.regime.democratic() { for i in 0..p.parties.len() { if !p.governing(i as u8) { p.parties[i].relation = (p.parties[i].relation - 0.04).max(-1.0); } } }
            w.emit(Event::new("politics.bill_government", (22.0 + 18.0 * size) * k).country(c).args(args! {"country" => home, "title" => title.clone()}));
            let mut o = done(w, c, "bill", args! {"title" => title});
            o.data = json!({"bill": id});
            o
        }
        "decree" => {
            let ops = law_ops(w, ctx, cmd)?;
            let edited = cmd.source == Source::Editor;
            let cost = if edited { 0.0 } else { laws::decree_cost(w.country(c), data, date, &ops).ok_or("this requires a law")? };
            let title = cmd.str("title")?.to_string();
            let ex = ctx.exposure(w, c, &ops);
            let law = ops.clone();
            let (cause, size) = parliament::enact(w, ctx, c, &title, ops, home, ex, !edited, cost);
            if !edited { crate::once::settle(w, ctx, c, &law, &title, cause); }
            w.emit(Event::new(if cost > 0.0 { "politics.decree_bypass" } else { "politics.decree" }, (18.0 + 42.0 * size + cost * 150.0).min(75.0) * k).country(c).cause(cause).args(args! {"country" => home, "title" => title.clone()}));
            Outcome { cause: Some(cause), key: "result.politics.decree".into(), args: args! {"title" => title}, data: json!({"law": cause}) }
        }
        "negotiate" => {
            let bill = bill_of(w, cmd, "bill")?.clone();
            let party = party_of(w, cmd)?;
            let offer = offer_of(w, ctx, cmd)?;
            let ex = ctx.exposure(w, c, &bill.ops);
            let (value, need) = parliament::appraise(w, data, c, &bill, party, &offer, &ex);
            let who = EntityRef::Party(c, party);
            if value < need { return Ok(done(w, c, "offer_refused", args! {"party" => who, "title" => bill.title})); }
            let mut kept = None;
            let what = match offer {
                Offer::Law(ops) => PledgeKind::Law { ops },
                Offer::Office(office) => {
                    let p = &mut w.country_mut(c).politics;
                    p.portfolio.retain(|x| x.0 != office);
                    p.portfolio.push((office, party));
                    let old = p.holder(office);
                    p.offices.retain(|x| x.0 != office);
                    if let Some(o) = old { vacate(w, o); }
                    government::staff(w, c);
                    kept = Some(true);
                    PledgeKind::Office { office }
                }
                Offer::Region(region, money) => {
                    let co = w.country_mut(c);
                    let to = co.regions.iter().find(|r| r.id == region).and_then(|r| r.econ.small_acc).ok_or("there is nobody in the region to pay")?;
                    let gov = co.econ.gov;
                    co.econ.ledger.pay(gov, to, money, Flow::Program);
                    kept = Some(true);
                    PledgeKind::Region { region, money }
                }
                Offer::Bill(b) => PledgeKind::Bill { bill: b },
            };
            let p = &mut w.country_mut(c).politics;
            if let PledgeKind::Bill { bill } = &what { if let Some(b) = p.bills.iter_mut().find(|b| b.id == *bill) { b.government = 0.8; } }
            p.pledges.push(Pledge { to: Some(party), who: None, what, made: date, due: date.plus(12), kept });
            if let Some(b) = p.bills.iter_mut().find(|b| b.id == bill.id) { b.support.push((party, (need + 0.16).min(1.6))); }
            p.parties[party as usize].relation = (p.parties[party as usize].relation + 0.06).min(1.0);
            w.emit(Event::new("politics.deal", 30.0 * k).country(c).entity(who).args(args! {"country" => home, "party" => who, "title" => bill.title.clone()}));
            done(w, c, "offer_accepted", args! {"party" => who, "title" => bill.title})
        }
        "position" => {
            let bill = bill_of(w, cmd, "bill")?;
            let (id, title, from) = (bill.id, bill.title.clone(), bill.proposer);
            let v = match cmd.str("stance")? { "support" => 0.8, "oppose" => -0.8, _ => 0.0 };
            let p = &mut w.country_mut(c).politics;
            if let Some(b) = p.bills.iter_mut().find(|b| b.id == id) { b.government = v; }
            if let EntityRef::Party(_, i) = from { if let Some(q) = p.parties.get_mut(i as usize) { q.relation = (q.relation + v * 0.08).clamp(-1.0, 1.0); } }
            done(w, c, "position", args! {"title" => title})
        }
        "amend" => {
            let (id, title) = { let b = bill_of(w, cmd, "bill")?; (b.id, b.title.clone()) };
            let ops = law_ops(w, ctx, cmd)?;
            crate::amend::change(w, ctx, c, id, ops);
            done(w, c, "amend", args! {"title" => title})
        }
        "withdraw" => {
            let bill = bill_of(w, cmd, "bill")?;
            let (id, title) = (bill.id, bill.title.clone());
            if let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) { b.stage = BillStage::Withdrawn; }
            done(w, c, "withdraw", args! {"title" => title})
        }
        "repeal" => {
            let l = law_of(w, cmd)?.clone();
            let ops = ni_core::laws::validate(w, data, c, &l.previous)?;
            let title = data.text(&lang, "law.title.repeal").replace("{title}", &l.title);
            if laws::decree_cost(w.country(c), data, date, &ops).is_some_and(|x| x <= 0.0) {
                let ex = ctx.exposure(w, c, &ops);
                let law = ops.clone();
                let (cause, _) = parliament::enact(w, ctx, c, &title, ops, home, ex, true, 0.0);
                crate::once::settle(w, ctx, c, &law, &title, cause);
                w.emit(Event::new("politics.decree", 24.0 * k).country(c).cause(cause).args(args! {"country" => home, "title" => title.clone()}));
                Outcome { cause: Some(cause), key: "result.politics.decree".into(), args: args! {"title" => title}, data: json!({"law": cause}) }
            } else {
                let id = parliament::introduce(w, ctx.data, c, title.clone(), String::new(), ops, vec![], home, 1.0, false);
                let mut o = done(w, c, "bill", args! {"title" => title});
                o.data = json!({"bill": id});
                o
            }
        }
        "promise" => {
            let who = cmd.person(w, "person")?;
            let ops = law_ops(w, ctx, cmd)?;
            let what = laws::describe_ops_for(w, data, Some(c), &lang, &ops).join(" ");
            let party = crate::standing::answers_to(w, data, c, who, &ops);
            let (to, months) = (party.map(|x| x.0), party.map_or(government::Vow::of(data).months, |x| x.1));
            w.country_mut(c).politics.pledges.push(Pledge { to, who: Some(who), what: PledgeKind::Law { ops }, made: date, due: date.plus(months), kept: None });
            match to {
                Some(i) => done(w, c, "promise_partner", args! {"who" => EntityRef::Person(who), "party" => EntityRef::Party(c, i), "what" => what, "n" => months}),
                None => done(w, c, "promise", args! {"who" => EntityRef::Person(who), "what" => what}),
            }
        }
        "early_election" => {
            if tenure::rules(data, w.country(c)).dissolve == "lost" && w.country(c).politics.forming.is_none() { tenure::resolve(w, ctx, c, &Motion { kind: MotionKind::Trust, by: None, since: date, due: date, next: vec![], hopeless: true }); }
            tenure::call_vote(w, c, 2);
            let p = &mut w.country_mut(c).politics;
            p.legitimacy = (p.legitimacy - 0.015).max(0.0);
            let leader = government::leader_name(w, c);
            w.emit(Event::new("politics.early_election", 58.0 * k).country(c).args(args! {"country" => home, "leader" => leader}));
            done(w, c, "early_election", args! {})
        }
        "confidence_vote" => {
            let x = tenure::resolve(w, ctx, c, &Motion { kind: MotionKind::Trust, by: None, since: date, due: date, next: vec![], hopeless: false });
            done(w, c, if x.fell { "confidence_lost" } else { "confidence_won" }, args! {"yes" => x.support, "needed" => x.against + 1})
        }
        "appoint" => {
            let (o, who) = (office_of(cmd)?, cmd.person(w, "person")?);
            let old = w.country(c).politics.holder(o);
            let office = format!("#office.{}", o.id());
            if president::objection(w, ctx.data, c, o, who).is_some() {
                president::quarrel(w, c, 0.06);
                w.country_mut(c).politics.powers.refused.push((who, o, date));
                w.emit(Event::new("politics.nominee_blocked", 38.0 * k).country(c).entity(EntityRef::Person(who)).args(args! {"country" => home, "who" => EntityRef::Person(who), "office" => office.clone()}));
                return Ok(done(w, c, "nominee_blocked", args! {"who" => EntityRef::Person(who), "office" => office}));
            }
            let mut out = done(w, c, "appoint", args! {"who" => EntityRef::Person(who), "office" => office.clone()});
            let cause = out.cause.unwrap_or_default();
            if let Some(x) = old { vacate(w, x); w.impact(EntityRef::Person(x), -0.5, 0.0, cause); }
            let p = &mut w.country_mut(c).politics;
            p.offices.retain(|x| x.0 != o && x.1 != who);
            p.offices.push((o, who));
            p.left.retain(|x| *x != who);
            if let Some(x) = old.filter(|x| *x != who && !p.left.contains(x)) { p.left.push(x); }
            w.person_mut(who).office = Some(o);
            w.impact(EntityRef::Person(who), 0.5, 0.0, cause);
            let party = w.person(who).party;
            slight(&mut w.country_mut(c).politics, o, party);
            w.emit(Event::new("politics.appointment", 32.0 * k).country(c).entity(EntityRef::Person(who)).cause(cause).args(args! {"country" => home, "who" => EntityRef::Person(who), "office" => office}));
            out.data = json!({"office": o.id()});
            out
        }
        "dismiss" => {
            let o = office_of(cmd)?;
            let h = w.country(c).politics.holder(o).ok_or("this office is vacant")?;
            let office = format!("#office.{}", o.id());
            let out = done(w, c, "dismiss", args! {"who" => EntityRef::Person(h), "office" => office.clone()});
            vacate(w, h);
            w.impact(EntityRef::Person(h), -0.6, 0.0, out.cause.unwrap_or_default());
            let p = &mut w.country_mut(c).politics;
            p.offices.retain(|x| x.0 != o);
            match o { Office::ArmyChief => p.pillars[0] = (p.pillars[0] - 0.05).max(0.0), Office::IntelligenceChief => p.pillars[1] = (p.pillars[1] - 0.05).max(0.0), _ => {} }
            slight(p, o, None);
            w.emit(Event::new("politics.dismissal", 34.0 * k).country(c).entity(EntityRef::Person(h)).args(args! {"country" => home, "who" => EntityRef::Person(h), "office" => office}));
            government::staff_except(w, c, h);
            out
        }
        "coalition" => {
            let i = party_of(w, cmd)?;
            let who = EntityRef::Party(c, i);
            let join = cmd.flag("join");
            if join && agenda::join_will(w, data, c, i) <= 0.0 { return Ok(done(w, c, "party_refuses", args! {"party" => who})); }
            if join { tenure::enter(w, c, i); return Ok(done(w, c, "party_joins", args! {"party" => who})); }
            let p = &mut w.country_mut(c).politics;
            p.government.coalition.retain(|x| *x != i);
            p.parties[i as usize].relation = -0.4;
            p.tenure.books.remove(&i);
            government::share_portfolio(p);
            government::clear_out(w, c, |_, x| x == i);
            government::staff(w, c);
            let leader = government::leader_name(w, c);
            w.emit(Event::new("politics.coalition_exit", 55.0 * k).country(c).entity(who).args(args! {"country" => home, "party" => who, "leader" => leader, "reason" => "#why.tenure.expelled"}));
            done(w, c, "party_out", args! {"party" => who})
        }
        "address" => {
            let topic = format!("#address.{}", cmd.str("topic")?);
            let vows = vows(w, ctx, cmd)?;
            address(w, c, cmd.str("topic")?);
            let due = date.plus(government::Vow::nation(data).months);
            for op in vows { w.country_mut(c).politics.pledges.push(Pledge { to: None, who: None, what: PledgeKind::Law { ops: vec![op] }, made: date, due, kept: None }); }
            if let Some(i) = government::lead(&w.country(c).politics).filter(|_| moves::programme_free(&w.country(c).politics, date)) {
                let part = government::Vow::nation(data).line;
                for (a, d) in leanings(cmd) { moves::turn_programme(w, c, i as usize, a, part * d); }
            }
            let leader = government::leader_name(w, c);
            w.emit(Event::new("politics.address", 34.0 * k).country(c).args(args! {"country" => home, "leader" => leader, "topic" => topic.clone()}));
            done(w, c, "address", args! {"topic" => topic})
        }
        "goal" | "adopt" => {
            let x = if cmd.action == "politics.goal" { goals::set(w, ctx, cmd)? } else { goals::adopt(w, data, c, party_of(w, cmd)?, law_ops(w, ctx, cmd)?)? };
            let (what, to) = (government::pledge_text(w, data, &lang, c, &x.what), x.to);
            w.country_mut(c).politics.pledges.push(x);
            match to { Some(i) => done(w, c, "adopt_partner", args! {"party" => EntityRef::Party(c, i), "what" => what}), None => done(w, c, "goal", args! {"what" => what}) }
        }
        "drop_goal" => {
            let (k, x) = goals::open(&w.country(c).politics, cmd)?;
            let (to, what) = (x.to, x.what.clone());
            let text = government::pledge_text(w, data, &lang, c, &what);
            w.country_mut(c).politics.pledges[k].kept = Some(false);
            government::settle(w, ctx, c, vec![(to, None, false, what)]);
            done(w, c, "drop_goal", args! {"what" => text})
        }
        "emergency" => {
            let m = cmd.num("months")?.round() as i32;
            if m < 1 { w.country_mut(c).politics.emergency = None; w.emit(Event::new("politics.emergency_over", 42.0 * k).country(c).args(args! {"country" => home})); return Ok(done(w, c, "emergency_off", args! {})); }
            let out = done(w, c, "emergency", args! {"months" => m});
            crate::power::declare(w, c, m, out.cause.unwrap_or_default());
            out
        }
        "delegate" => {
            let d = cmd.str("domain")?.to_string();
            let on = cmd.flag("on");
            if let Some(f) = field_of(agenda::office_for(&d)) { let b = &mut w.country_mut(c).politics.cabinet; b.known = true; b.reins.insert(f.into(), if on { Rein::Run } else { Rein::Mine }); }
            done(w, c, if on { "delegate" } else { "undelegate" }, args! {"domain" => format!("#domain.{d}")})
        }
        "favor" => {
            let i = pillar_of(w, cmd)?;
            let b = cmd.num("budget")?.clamp(0.0, 0.02);
            let co = w.country_mut(c);
            let gain = favor_gain(&co.politics, i, b);
            let cap = co.regions.iter().position(|r| r.id == co.capital).unwrap_or(0);
            let to = if i < 2 || co.politics.fourth == "apparatus" && i == 3 { Some(co.regions[cap].groups[GroupKind::PublicServants.i()].acc) } else { co.regions[cap].econ.small_acc };
            let (gov, money) = (co.econ.gov, b * co.econ.m.gdp);
            if let Some(to) = to { co.econ.ledger.pay(gov, to, money, if i < 2 { Flow::PublicWages } else { Flow::Subsidy }); }
            *co.politics.anchors.entry(format!("favor/{i}")).or_insert(0.0) += gain;
            let name = format!("#{}", power::pillar_key(&co.politics, i));
            w.emit(Event::new("politics.favor", 26.0 * k).country(c).args(args! {"country" => home, "pillar" => name.clone()}));
            done(w, c, "favor", args! {"pillar" => name})
        }
        "purge" => {
            let i = pillar_of(w, cmd)?;
            let p = &w.country(c).politics;
            let name = format!("#{}", power::pillar_key(p, i));
            let hit = p.plot.as_ref().is_some_and(|x| x.pillar as usize == i);
            if hit { power::foil(w, c, "plot_foiled"); }
            let p = &mut w.country_mut(c).politics;
            p.pillar_power[i] *= 0.65;
            let (own, rest) = if hit { (0.05, -0.01) } else { (-0.1, -0.04) };
            for j in 0..4 { p.pillars[j] = (p.pillars[j] + if j == i { own } else { rest }).clamp(0.0, 1.0); }
            if p.regime.democratic() && !hit { p.legitimacy = (p.legitimacy - 0.05).max(0.0); }
            let office = match i { 0 => Some(Office::ArmyChief), 1 => Some(Office::IntelligenceChief), _ => None };
            let old = office.and_then(|o| p.holder(o));
            let out = done(w, c, "purge", args! {"pillar" => name.clone()});
            if let Some(h) = old { vacate(w, h); w.country_mut(c).politics.offices.retain(|x| x.1 != h); w.impact(EntityRef::Person(h), -0.7, 0.0, out.cause.unwrap_or_default()); government::staff_except(w, c, h); }
            w.emit(Event::new("politics.purge", 58.0 * k).country(c).args(args! {"country" => home, "pillar" => name}));
            out
        }
        "rig" => {
            let s = cmd.num("scale")?.clamp(0.02, 0.4);
            let co = w.country_mut(c);
            let cap = co.regions.iter().position(|r| r.id == co.capital).unwrap_or(0);
            let (gov, to, money) = (co.econ.gov, co.regions[cap].groups[GroupKind::PublicServants.i()].acc, s * 0.001 * co.econ.m.gdp);
            co.econ.ledger.pay(gov, to, money, Flow::Bribe);
            co.politics.anchors.insert("rig".into(), s);
            let cause = w.cause(Some(c), "cause.rig", args! {"country" => home}, true);
            Outcome::ok("result.politics.rig", cause)
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    })
}
fn slight(p: &mut Politics, o: Office, new: Option<u8>) {
    let l = government::lead(p);
    if let Some(i) = p.portfolio.iter().find(|x| x.0 == o).map(|x| x.1).filter(|i| Some(*i) != new && Some(*i) != l) { if let Some(q) = p.parties.get_mut(i as usize) { q.relation = (q.relation - 0.15).max(-1.0); } }
}

fn vows(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Vec<LawOp>, String> {
    if cmd.params.get("ops").is_none_or(|v| v.is_null() || v.as_array().is_some_and(Vec::is_empty)) { return Ok(vec![]); }
    let co = w.country(cmd.actor);
    Ok(law_ops(w, ctx, cmd)?.into_iter().filter(|o| !parliament::in_force(co, ctx.data, o)).collect())
}
fn leanings(cmd: &Command) -> Vec<(usize, f64)> { moves::AXES.iter().enumerate().map(|(a, k)| (a, cmd.opt_num(k, 0.0).clamp(-1.0, 1.0))).filter(|x| x.1.abs() > 0.05).collect() }
fn address(w: &mut World, c: CountryId, topic: &str) {
    let date = w.date;
    let leader = government::valid(w, c, Some(w.country(c).politics.government.leader));
    let charm = leader.map_or(0.5, |p| { let t = &w.person(p).traits; 0.35 * t.cunning + 0.35 * t.empathy + 0.3 * w.person(p).influence });
    let threatened = crate::power::at_war(w, c);
    let co = w.country(c);
    let rest = co.politics.last_address.map_or(1.0, |d| (date.months_since(d) as f64 / 12.0).min(1.0));
    let trust = 0.4 + 0.6 * co.society.trust;
    let (fit, mood, unrest, rad) = match topic {
        "reform" => (if date.months_since(co.politics.government.since) < 24 { 1.0 } else { 0.7 }, 1.0, 0.3, 0.3),
        "unity" => (0.4 + 0.6 * (1.0 - co.politics.stability), 0.7, 1.0, 1.0),
        "threat" => (if threatened { 1.2 } else { 0.35 }, 1.0, 0.6, -0.3),
        _ => (0.4 + co.services.pressure.scandal, 0.8, 0.5, 0.8),
    };
    let force = 0.06 * charm * trust * rest * fit;
    let cause = w.cause(Some(c), "cause.address", args! {"country" => EntityRef::Country(c), "topic" => format!("#address.{topic}")}, false);
    let co = w.country_mut(c);
    co.politics.last_address = Some(date);
    co.politics.legitimacy = (co.politics.legitimacy + force * 0.35).min(1.0);
    co.politics.revolt = (co.politics.revolt - force * unrest * 1.5).max(0.0);
    co.explain.add("legitimacy", "why.address", force * 0.35, Some(cause));
    for g in &mut co.politics.grievances { *g = (*g - force * rad).max(0.0); }
    for g in 0..10u8 { w.impact(EntityRef::Group(c, g), force * mood * 4.0, 0.0, cause); }
}
