use crate::{diplomacy::*, pacts::broken, power::*, war};
use ni_core::prelude::*;

#[derive(serde::Deserialize)]
struct Rules { cut: f64, unsure: f64, after: f64 }
fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/brain.json").expect("nations/brain.json")).expect("nations/brain.json")) }

pub fn month(w: &mut World, ctx: &Ctx) {
    let ids: Vec<CountryId> = w.country_ids().collect();
    for me in ids {
        if (w.date.0 + me.0 as i32) % 6 != 0 && !w.country(me).ai.plan.is_empty() { continue; }
        let c = w.country(me);
        let fear = w.country_ids().map(|x| w.diplomacy.threat(me, x)).fold(0.0, f64::max);
        let fighting = wars_of(w, me).next().is_some();
        let m = &c.econ.m;
        let crisis = (0.4 - c.politics.approval).max(0.0) * 1.5 + (0.45 - c.politics.stability).max(0.0) * 1.5 + c.politics.coup_risk;
        let slump = (0.01 - m.growth).max(0.0) * 6.0 + (m.inflation - 0.06).max(0.0) * 3.0 + (m.unemployment - 0.09).max(0.0) * 3.0;
        let hawk = aggression(w, me) * c.ai.goals.get("power").copied().unwrap_or(0.3);
        let plan = [("plan.war", if fighting { 1.0 } else { 0.0 }), ("plan.survive", crisis), ("plan.repair", slump), ("plan.secure", fear * 0.9), ("plan.expand", hawk * 0.9), ("plan.grow", 0.25)];
        let best = plan.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or("plan.grow", |x| x.0);
        let election = c.politics.next_election.map_or(99, |d| d.months_since(w.date));
        let survival = if c.politics.regime.democratic() { 0.6 + 0.35 * (1.0 - election as f64 / 18.0).clamp(0.0, 1.0) } else { 0.75 + 0.5 * c.politics.coup_risk };
        let posture = w.country_ids().filter(|x| *x != me).map(|x| (x, w.diplomacy.score(me, x) / 100.0 - w.diplomacy.threat(me, x))).filter(|x| x.1.abs() > 0.45).collect();
        let g = &mut w.country_mut(me).ai;
        g.plan = best.into();
        g.posture = posture;
        g.goals.insert("security".into(), 0.4 + 0.7 * fear + if fighting { 0.3 } else { 0.0 });
        g.goals.insert("survival".into(), survival);
        g.goals.insert("growth".into(), 0.65 + 0.4 * slump.min(1.0));
    }
    let _ = ctx;
}
pub fn appeal(w: &World, ctx: &Ctx, me: CountryId, o: &Offer) -> f64 {
    match &o.what {
        OfferKind::Treaty { treaty, scope, .. } => sum(&terms(w, ctx.data, me, o.from, *treaty, *scope)),
        OfferKind::Contract { good, price, sell, .. } => contract_value(w, me, o.from, *good, *price, !sell) + sum(&shown(w, me, o.from, false)),
        OfferKind::Peace { war, terms, reparations, held } => if w.wars[*war as usize].until.is_none() { sum(&shown(w, me, o.from, false)) + sum(&war::verdict(w, ctx.data, *war as usize, me, terms, war::Bill { share: *reparations, held: *held })) } else { -1.0 },
        OfferKind::CallToArms { war } => if w.wars[*war as usize].until.is_none() { -sum(&war::apart(w, ctx.data, &neighbors(w), *war as usize, me, o.from, "white")) } else { -1.0 },
        OfferKind::Truce => sum(&crate::reprisal::truce(w, ctx.data, me, o.from)),
        OfferKind::Land { .. } | OfferKind::Union { .. } => crate::territory::acts::value(w, ctx, me, o),
    }
}
fn key(c: &Candidate) -> String {
    if let ("nations.demand", Some(to), Some(what)) = (c.action.as_str(), c.params["country"].as_str(), c.params["demand"].as_str()) { return format!("{}:{to},{what}", c.action); }
    let p: Vec<String> = c.params.as_object().into_iter().flatten().filter(|(k, v)| v.is_string() && *k != "_reason").map(|(_, v)| v.as_str().unwrap_or("").to_string()).collect();
    format!("{}:{}", c.action, p.join(","))
}

pub fn leaning(w: &World, me: CountryId, x: &War, friend: CountryId, foe: CountryId) -> f64 { (w.diplomacy.score(me, friend) - w.diplomacy.score(me, foe)) / 200.0 - if x.attackers[0] == friend { 0.3 } else { 0.0 } }
pub fn sides_with(w: &World, me: CountryId, x: &War, friend: CountryId, foe: CountryId) -> bool { leaning(w, me, x, friend, foe) > 0.25 && w.diplomacy.score(me, friend) > if x.attackers[0] == friend { 40.0 } else { 10.0 } }
fn last_war(w: &World, of: CountryId) -> Option<(&War, CountryId)> {
    let foe = |x: &War| if x.attackers[0] == of { Some(x.defenders[0]) } else if x.defenders[0] == of { Some(x.attackers[0]) } else { None };
    w.wars.iter().filter_map(|x| Some((x, foe(x)?))).filter(|(x, f)| x.until.is_some() && w.country(*f).alive()).max_by_key(|(x, _)| x.until)
}
pub fn pledges(w: &mut World, d: &GameData) {
    let (today, kept) = (w.date, rules(d).after);
    let changed: Vec<(usize, Date, f64)> = w.diplomacy.treaties.iter().enumerate().filter_map(|(i, t)| {
        let (from, to, _) = t.support()?;
        if answers_himself(w, from) { return None; }
        let fights: Vec<(&War, CountryId)> = w.wars.iter().filter(|x| x.until.is_none()).filter_map(|x| if x.attackers[0] == to { Some((x, x.defenders[0])) } else if x.defenders[0] == to { Some((x, x.attackers[0])) } else { None }).collect();
        if fights.iter().any(|(x, foe)| leaning(w, from, x, to, *foe) < 0.0) { return Some((i, today, 1.0)); }
        if t.until.is_none_or(|u| u > today) { return None; }
        if !fights.is_empty() { return fights.iter().any(|(x, foe)| sides_with(w, from, x, to, *foe)).then(|| (i, today.plus(12), 1.0)); }
        last_war(w, to).filter(|(x, foe)| x.until.is_some_and(|u| u >= t.since) && sides_with(w, from, x, to, *foe)).map(|_| (i, today.plus(12), kept))
    }).collect();
    for (i, until, part) in changed {
        let t = &mut w.diplomacy.treaties[i];
        t.until = Some(until);
        if let Some(p) = &mut t.pays { p.share *= part; }
    }
}

pub struct Purse { pub capital: f64, pub covert: f64, pub most: usize }
pub const ROUTINE: &str = "economy.arms_order";
pub struct Strategist;
impl Brain for Strategist {
    fn choose(&self, w: &World, ctx: &Ctx, me: CountryId, mut options: Vec<Candidate>) -> Vec<Command> {
        let c = w.country(me);
        if w.minds.took(me, "") || w.minds.holds(me, w.date) && !pressed(w, me) { options.retain(|o| o.action == ROUTINE); }
        if !c.full() && !pressed(w, me) && (w.date.0 + me.0 as i32) % 3 != 0 { return vec![]; }
        pick(w, ctx, me, options, Purse { capital: c.politics.capital, covert: c.services.points, most: 2 }).into_iter().map(|x| x.0).collect()
    }
}
pub fn pressed(w: &World, me: CountryId) -> bool { wars_of(w, me).next().is_some() || w.diplomacy.threats.iter().any(|t| !t.resolved && (t.to == me || t.from == me)) || w.diplomacy.grudges.iter().any(|g| g.grave && g.on == me && g.until.is_none() && g.answer.is_empty()) }
pub fn effort(c: &Country, capital: f64) -> f64 { 0.35 * capital / (c.politics.capital + 15.0) }
pub fn worth(c: &Country, o: &Candidate) -> f64 { ni_core::calls::worth(c, &o.value) }
pub fn pick(w: &World, ctx: &Ctx, me: CountryId, options: Vec<Candidate>, purse: Purse) -> Vec<(Command, Candidate)> {
    let c = w.country(me);
    let (rule, urgent) = (rules(ctx.data), pressed(w, me));
    let mut rng = ctx.rng("nations.brain", me.0 as u64);
    let mut other = ctx.rng("nations.land", me.0 as u64);
    let gdp = c.econ.m.gdp.max(1e-6);
    let strapped = ((c.econ.m.debt / gdp - 0.6).max(0.0) + (0.95 - c.econ.x.funding).max(0.0) * 3.0).min(3.0);
    let mut teams = ni_people::crew::free(w, ctx.data, me);
    let mut scored: Vec<(f64, Cost, Candidate)> = options.into_iter().filter_map(|o| {
        let alone = ni_people::crew::alone(ctx.data, &o.action);
        if alone && teams == 0 { return None; }
        let k = key(&o);
        if !alone && c.ai.recent.iter().any(|r| r.1 == k && w.date.months_since(r.0) < 9) { return None; }
        let worth = worth(c, &o);
        if worth <= 0.02 { return None; }
        let sys = ctx.systems.iter().find(|s| o.action.split('.').next() == Some(s.id()))?;
        let p = sys.preview(w, ctx, &Command::new(me, Source::Algorithm, &o.action, o.params.clone())).ok()?;
        let mut bill = p.cost;
        if let Some(year) = p.effects.get("yearly_cost") { bill.money = bill.money.min(*year); }
        let cost = effort(c, bill.capital) + bill.money / gdp * (8.0 + 10.0 * strapped) + 0.15 * bill.covert / (c.services.points + 5.0);
        let score = worth * p.success.map_or(1.0, |s| 0.15 + 0.85 * s) - cost + rule.unsure * if crate::territory::acts::rare(&o) { other.normal() } else { rng.normal() };
        (score > rule.cut).then_some((score, bill, o))
    }).collect();
    let reply = |o: &Candidate| o.action == "nations.trade_answer";
    scored.sort_by(|a, b| reply(&b.2).cmp(&reply(&a.2)).then(b.0.total_cmp(&a.0)));
    let (mut capital, mut covert, mut money) = (purse.capital, purse.covert, gdp * if urgent { 0.01 } else { 0.004 });
    let most = if urgent { purse.most * 2 } else { purse.most };
    let mut out: Vec<(Command, Candidate)> = vec![];
    let mut own = 0;
    for (_, cost, o) in scored {
        let alone = ni_people::crew::alone(ctx.data, &o.action);
        if alone && teams == 0 { continue; }
        let apart = alone || matches!(o.action.as_str(), "economy.arms_order" | "nations.demand" | "nations.trade_answer") || crate::answers::owns(&o.action);
        if !apart && own >= most { continue; }
        if cost.capital > capital || cost.covert > covert || cost.money > money { continue; }
        if !alone && out.iter().any(|x| x.0.action == o.action) { continue; }
        capital -= cost.capital;
        covert -= cost.covert;
        money -= cost.money;
        teams -= usize::from(alone);
        own += usize::from(!apart);
        out.push((Command::new(me, Source::Algorithm, &o.action, o.params.clone()), o));
    }
    out
}

pub fn remember(w: &mut World, ctx: &Ctx, cmd: &Command) {
    let k = key(&Candidate { action: cmd.action.clone(), params: cmd.params.clone(), value: Default::default(), key: String::new(), args: Default::default() });
    let (date, lang) = (w.date, w.settings.lang.clone());
    let mut line = ctx.data.text(&lang, &format!("action.{}", cmd.action)).to_string();
    for p in ["country", "demand", "terms", "kind", "scope", "level"] {
        if let Ok(s) = cmd.str(p) {
            let s = match ctx.data.find_country(s) { Some(c) => w.name(ctx.data, cref(c), &lang), None => ctx.data.text(&lang, &format!("{}.{s}", match p { "terms" => "peace", "kind" if crate::orgs::owns(&cmd.action) => "resolution", "kind" => "treaty", "level" => "mobilization", x => x })).to_string() };
            line += &format!(" · {s}");
        }
    }
    if let Some(r) = cmd.params["_reason"].as_str() { line += &format!(" ({r})"); }
    let a = &mut w.country_mut(cmd.actor).ai;
    a.recent.push((date, k));
    a.log.push((date, line));
    if a.log.len() > 60 { a.log.drain(..a.log.len() - 60); }
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let c = w.country(me);
    let d = &w.diplomacy;
    let mut out = vec![];
    let iso = |x: CountryId| w.country(x).iso3.clone();
    let mut add = |action: &str, params: Value, key: &str, x: Option<CountryId>, v: &[(&str, f64)]| {
        let mut a = args! {};
        if let Some(x) = x { a.insert("country".into(), json!(cref(x))); }
        if let Some(r) = params["region"].as_str().and_then(|r| r.parse::<EntityRef>().ok()) { a.insert("region".into(), json!(r)); }
        if let Some(q) = params["demand"].as_str() { a.insert("demand".into(), json!(format!("#demand.{q}"))); }
        out.push(Candidate { action: format!("nations.{action}"), params, key: format!("option.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    };
    let hawk = aggression(w, me);
    let field = crate::menace::Field::new(w, ctx.data);
    let near = &field.near;
    for t in d.threats.iter().filter(|t| !t.resolved) {
        if t.to == me {
            if by_model(w, me) { continue; }
            let v = would_comply(w, ctx.data, &field, t);
            add("answer", json!({"threat": t.id, "accept": true}), "comply", Some(t.from), &[("security", 0.5 + v), ("prestige", -0.4), ("survival", v)]);
            if t.made == w.date.plus(-1) { add("answer", json!({"threat": t.id, "accept": false}), "defy", Some(t.from), &[("prestige", 0.25 - v)]); }
        } else if t.from == me && w.date >= t.deadline.plus(-1) {
            let v = crate::demands::resolve(w, ctx.data, &field, t);
            add("follow_through", json!({"threat": t.id, "act": true}), "carry_out", Some(t.to), &[("security", v)]);
            add("follow_through", json!({"threat": t.id, "act": false}), "back_down", Some(t.to), &[("security", -v)]);
        }
    }
    let fresh = |u: &&Unmasked| w.date.months_since(u.date) < 4 && u.by != me;
    let meddlers: std::collections::BTreeSet<CountryId> = w.info.unmasked.iter().filter(fresh).filter(|u| u.against == me || allied(w, me, u.against)).map(|u| u.by).filter(|x| w.country(*x).alive() && !broken(w, me, *x)).collect();
    for by in meddlers {
        let mine: Vec<&Unmasked> = w.info.unmasked.iter().filter(fresh).filter(|u| u.against == me && u.by == by).collect();
        let own = if mine.is_empty() { 0.0 } else { crate::designs::grievance(w, ctx.data, me, by) };
        let g = own.max(crate::designs::solidarity(w, ctx.data, me, by));
        if g <= 0.0 { continue; }
        let hands = if mine.is_empty() { g } else { mine.iter().map(|u| u.hands).fold(0.0, f64::max).min(g) };
        if hands > 0.0 { add("diplomatic_ties", json!({"country": iso(by), "step": "expel"}), "expel_meddler", Some(by), &crate::answers::values(w, ctx.data, me, by, RetortKind::Expelled, g, hands)); }
        if g > crate::designs::rules(ctx.data).grave && embargoed(w, me, by) == 0 && d.score(me, by) < 10.0 { add("sanction", json!({"country": iso(by), "scope": "technology"}), "sanction_meddler", Some(by), &[("security", crate::embargo::rules(ctx.data).answer * g), ("growth", -crate::embargo::rules(ctx.data).price * crate::bond::tie(w, ctx.data, me, by))]); }
    }
    for o in d.offers.iter().filter(|o| o.to == me && answers_himself(w, me)) {
        let v = appeal(w, ctx, me, o);
        add("reply", json!({"offer": o.id, "accept": v > 0.0}), if v > 0.0 { "accept_offer" } else { "decline_offer" }, Some(o.from), &[("security", 0.3 + v.abs().min(0.5))]);
    }
    for (i, x) in w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()) {
        let (a, b) = (x.attackers[0], x.defenders[0]);
        if a == me || b == me {
            let foe = if a == me { b } else { a };
            for terms in ["status_quo", "white", "demand", "puppet"] {
                if terms == "demand" && x.ask.is_none() { continue; }
                if terms == "puppet" && (a != me || x.score < 60.0 || x.goal == "regions" || c.politics.regime.democratic()) { continue; }
                let take = war::Bill { share: 0.0, held: Kept::Take };
                let take = crate::bond::spoils(w, ctx.data, me, foe, Kept::Take) > 0.0 && sum(&war::verdict(w, ctx.data, i, foe, terms, take)) > 0.0;
                let held = if take { Kept::Take } else { Kept::Return };
                let v = sum(&war::peace_value(w, ctx.data, i, me, terms, crate::bond::spoils(w, ctx.data, me, foe, held)));
                if v > 0.0 { add("peace", if take { json!({"country": iso(foe), "terms": terms, "held": held.id()}) } else { json!({"country": iso(foe), "terms": terms}) }, &format!("peace_{terms}"), Some(foe), &[("security", 0.3 + v), ("survival", 0.2 + v), ("growth", 0.2)]); }
            }
            let s = usize::from(b == me);
            let losing = if a == me { -x.score } else { x.score } / 100.0;
            let gap = 1.0 - c.military.personnel / (c.military.regular * [1.0, 1.4, 2.6][c.military.mobilization.min(2) as usize]).max(1.0);
            let (full, men) = c.forces.units.iter().fold((0.0, 0.0), |q, u| (q.0 + u.full, q.1 + u.men));
            let thin = if full > 0.0 { (0.8 - men / full).max(0.0) } else { gap.max(0.0) };
            if c.military.mobilization < 2 && (losing > 0.15 || thin > 0.1) { add("mobilize", json!({"level": if c.military.mobilization == 0 { "partial" } else { "full" }}), "mobilize", None, &[("security", 0.25 + 0.6 * losing.max(0.0) + thin), ("survival", -0.1 - 0.3 * x.exhaustion[s]), ("growth", -0.15)]); }
        } else if x.attackers.contains(&me) || x.defenders.contains(&me) {
            let (lead, foe) = if x.attackers.contains(&me) { (a, b) } else { (b, a) };
            for terms in ["status_quo", "white"] {
                let v = sum(&war::apart(w, ctx.data, near, i, me, lead, terms));
                if v > 0.0 { add("peace", json!({"country": iso(foe), "terms": terms}), &format!("peace_{terms}"), Some(foe), &[("security", 0.3 + v), ("survival", 0.2 + v), ("growth", 0.2)]); }
            }
        } else {
            for (friend, foe) in [(b, a), (a, b)] {
                let stake = leaning(w, me, x, friend, foe);
                if sides_with(w, me, x, friend, foe) {
                    let need = 1.0 - w.country(friend).military.supplies;
                    let t = d.threat(me, foe);
                    if c.military.equipment > 1500.0 && c.ai.recent.iter().all(|r| r.1 != format!("no_aid:{}", friend.0)) {
                        add("arms", json!({"country": iso(friend), "share": 0.02}), "arms", Some(friend), &[("security", 0.25 * stake + 0.5 * t + 0.2 * need), ("ideology", 0.35 * stake), ("wealth", -0.05)]);
                        if !supports(w, me, friend) { add("aid", json!({"country": iso(friend), "share": 0.0004}), "aid", Some(friend), &[("security", 0.3 * stake + 0.4 * t), ("ideology", 0.35 * stake)]); }
                    }
                    if x.attackers[0] == foe && embargoed(w, me, foe) == 0 { add("sanction", json!({"country": iso(foe), "scope": "technology"}), "sanction", Some(foe), &{ let k = crate::embargo::rules(ctx.data); [("ideology", k.side[0] * stake), ("security", k.side[1] * stake), ("growth", -k.price * crate::bond::tie(w, ctx.data, me, foe))] }); }
                }
            }
        }
    }
    let fighting = wars_of(w, me).next().is_some();
    if !fighting && c.military.mobilization > 0 && !d.threats.iter().any(|t| t.from == me && !t.resolved && t.raised) { add("mobilize", json!({"level": "peace"}), "demobilize", None, &[("growth", 0.25), ("survival", 0.15)]); }
    let mut others: Vec<(f64, CountryId)> = w.country_ids().filter(|x| *x != me).map(|x| (d.score(me, x).abs() / 100.0 + 3.0 * trade_share(w, me, x) + d.threat(me, x) + crate::demands::quarrel(w, ctx.data, me, x) + if near[me.i()].contains(&x) { 0.3 } else { 0.0 }, x)).collect();
    others.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mine = strength(c);
    let first = if c.full() { 24 } else { 8 };
    for x in others.into_iter().enumerate().filter(|(i, (_, x))| *i < first || crate::demands::patron(w, me, *x)).map(|(_, (_, x))| x) {
        let (s, t, trade) = (d.score(me, x), d.threat(me, x), trade_share(w, me, x));
        let shared = common_threat(w, me, x);
        let other = w.country(x);
        if at_war(w, me, x) { continue; }
        if s > 20.0 && !d.treaty(me, x, TreatyKind::FreeTrade) && !d.treaty(me, x, TreatyKind::CustomsUnion) && crate::blocs::trades_alone(w, me, x) && crate::deals::between(w, me, x).is_none() && crate::diplomacy::sum(&crate::diplomacy::willing(w, me, x, TreatyKind::FreeTrade)) > 0.0 { add("treaty", json!({"country": iso(x), "kind": "free_trade"}), "free_trade", Some(x), &[("growth", 0.12 + 0.8 * trade.min(0.4))]); }
        if s > 30.0 && !allied(w, me, x) && shared > FEAR && !neutral(w, near, me) { add("treaty", json!({"country": iso(x), "kind": "defense_pact"}), "defense_pact", Some(x), &[("security", 0.7 * shared * cover(w, near, me, x) - 0.7 * drawn(w, near, me, x))]); }
        if t > 0.35 && s > -60.0 && !d.treaty(me, x, TreatyKind::NonAggression) && !allied(w, me, x) { add("treaty", json!({"country": iso(x), "kind": "non_aggression"}), "non_aggression", Some(x), &[("security", 0.35 * t)]); }
        if crate::orgs::own_sanctions(w, me, x) > 0 && s > -25.0 && !d.sanctions.iter().any(|z| z.by == me && z.on == x && !matches!(z.grounds, Grounds::Own)) { add("lift_sanctions", json!({"country": iso(x)}), "lift_sanctions", Some(x), &[("growth", 0.1 + 1.5 * trade_share(w, x, me)), ("ideology", s / 100.0)]); }
        if t > 0.4 && c.military.mobilization == 0 && other.military.mobilization > 0 { add("mobilize", json!({"level": "partial"}), "mobilize", None, &[("security", 0.5 * t), ("growth", -0.2), ("survival", -0.1)]); }
        let (told, arm) = (crate::warn::alarm(w, me, x), crate::warn::rules(ctx.data).arm);
        if told > arm && c.military.mobilization == 0 && !(t > 0.4 && other.military.mobilization > 0) { add("mobilize", json!({"level": "partial"}), "mobilize_warned", Some(x), &[("security", 0.5 * told), ("growth", -0.2), ("survival", -0.1)]); }
        if t > 0.3 && c.military.readiness < 0.75 { add("exercise", json!({"country": iso(x), "share": 0.0004}), "exercise", Some(x), &[("security", 0.35 * t), ("power", 0.1)]); }
        if (s < -20.0 || s < 10.0 && crate::demands::quarrel(w, ctx.data, me, x) > 0.0 || crate::demands::patron(w, me, x)) && let Some(a) = crate::demands::asks(w, ctx.data, &field, me, x) {
            let mut p = json!({"country": iso(x), "demand": a.demand, "means": a.means, "months": 3});
            if a.show { p["show"] = json!(true); }
            for (k, v) in a.extra.as_object().into_iter().flatten() { p[k] = v.clone(); }
            add("demand", p, &if a.show { "demand_shown".into() } else { format!("demand_{}", a.demand) }, Some(x), &a.value(c));
        }
        if s < -35.0 && !fighting {
            let ratio = mine * reach(w, near, me, x) / known_strength(w, ctx.data, me, x).max(1e-6);
            let shield = ni_military::nuclear::fear(w, me, x) > 0.3;
            let greed = hawk * c.ai.goals.get("power").copied().unwrap_or(0.3);
            if near[me.i()].contains(&x) && !shield && ratio > 3.0 && s < -65.0 && greed > 0.3 && c.politics.stability > 0.45 {
                add("war", json!({"country": iso(x), "goal": "regions"}), "war", Some(x), &[("power", 0.9 * greed + 0.1 * (ratio - 3.0).min(2.0)), ("prestige", 0.2), ("growth", -0.5), ("survival", -0.25), ("security", -0.2)]);
            }
            if t > 0.55 && c.military.nukes == 0 && ni_military::nuclear::obstacle(c).is_none() && !umbrella(w, me) && (hawk > 0.45 || c.military.nuke_program > 0.0) { add("nuclear_program", json!({"share": 0.003}), "nuclear_program", None, &[("security", 0.5 * t), ("power", 0.3), ("growth", -0.25)]); }
        }
    }
    out.extend(crate::proof::candidates(w, ctx, me));
    for b in BLOCS {
        if c.in_bloc(b) || d.accessions.iter().any(|a| a.country == me && a.bloc == b) { continue; }
        let members: Vec<CountryId> = w.countries.iter().filter(|m| m.in_bloc(b)).map(|m| m.id).collect();
        let warm = members.iter().map(|m| d.score(me, *m)).sum::<f64>() / members.len().max(1) as f64;
        let fear = w.country_ids().map(|x| d.threat(me, x)).fold(0.0, f64::max);
        if warm > 15.0 && crate::blocs::would_ask(w, ctx, near, me, b) { out.push(Candidate { action: "nations.bloc".into(), params: json!({"bloc": b, "step": "apply"}), key: "option.bloc_apply".into(), args: args! {"bloc" => b}, value: [("growth", if b == "EU" { 0.4 } else { 0.1 }), ("security", if b == "NATO" { 0.2 + fear } else { 0.1 }), ("ideology", warm / 200.0)].map(|(k, v)| (k.to_string(), v)).into() }); }
    }
    if c.full() {
        let asked = |g: usize| w.trade.world_price.get(g).copied().unwrap_or(1.0) * 1.08;
        let held = |x: CountryId, g: GoodId| w.trade.contracts.iter().any(|k| k.good == g && k.to == me && k.from == x);
        let spare = w.trade.needs.get(me.i()).into_iter().flatten().filter_map(|n| { let (x, part) = n.next?; (d.score(me, x) > -10.0 && embargoed(w, me, x) == 0 && !held(x, n.good)).then(|| (ni_economy::needs::doubt(w, ctx.data, me, n.from) * crate::bond::saved(w, ctx.data, me, n), x, n.good, part as f64 * c.econ.x.dem[n.good.i()])) }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((worth, x, g, weekly)) = spare.filter(|s| s.0 > 0.0) {
            let good = &ctx.data.goods[g.i()].id;
            let price = asked(g.i());
            out.push(Candidate { action: "nations.contract".into(), params: json!({"country": iso(x), "good": good, "side": "buy", "weekly": weekly, "price": price, "months": 24}), key: "option.second_supplier".into(), args: args! {"country" => cref(x), "good" => format!("#good.{good}")}, value: [("security".to_string(), worth)].into() });
        }
        let mut short: Vec<(f64, usize)> = c.econ.x.fill.iter().enumerate().filter(|(g, f)| **f < 0.93 && c.econ.demand.get(*g).is_some_and(|x| *x > 0.0) && !["drugs", "illegal", "illicit"].contains(&ctx.data.goods[*g].category.as_str())).map(|(g, f)| ((1.0 - f) * c.econ.demand[g].sqrt(), g)).collect();
        short.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, g) in short.into_iter().take(2) {
            let seller = w.countries.iter().filter(|x| x.id != me && d.score(me, x.id) > -10.0 && embargoed(w, me, x.id) == 0 && x.econ.exports.get(g).copied().unwrap_or(0.0) > 0.0).max_by(|a, b| a.econ.exports[g].total_cmp(&b.econ.exports[g]));
            let Some(x) = seller else { continue };
            let weekly = ((1.0 - c.econ.x.fill[g]) * c.econ.demand[g]).min(x.econ.exports[g] * 0.3);
            let price = asked(g);
            out.push(Candidate { action: "nations.contract".into(), params: json!({"country": x.iso3, "good": ctx.data.goods[g].id, "side": "buy", "weekly": weekly, "price": price, "months": 24}), key: "option.contract".into(), args: args! {"country" => cref(x.id), "good" => format!("#good.{}", ctx.data.goods[g].id)}, value: [("growth", 0.3 * (1.0 - c.econ.x.fill[g]) + 0.1), ("stability", 0.2 * (1.0 - c.econ.x.fill[g]))].map(|(k, v)| (k.to_string(), v)).into() });
        }
    }
    out
}
