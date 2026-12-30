use crate::{amend, actions::{OFFERS, bill_of, offer_of, region_of, warn}, government, parliament::{self, Offer, Sponsor}, powers::{court, gate, president, rules::rules}};
use ni_core::prelude::*;

pub const IDS: [&str; 8] = ["sign_deal", "persuade", "soften", "nominate_judge", "pack_court", "verdict", "region_deal", "force_region"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("politics.")) }
pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|s| s.to_string()).collect() };
    let offices: Vec<&str> = Office::CABINET.iter().map(|o| o.id()).collect();
    vec![
        action("politics.sign_deal", "law", false, vec![param("bill", num(0.0, 1e9, "index")), param("offer", choice(&OFFERS)), optional("ops", ParamKind::Law), optional("office", choice(&offices)), optional("region", ParamKind::Region), optional("money", num(0.0, 1e9, "money")), optional("other", num(0.0, 1e9, "index"))]),
        action("politics.persuade", "law", false, vec![param("bill", num(0.0, 1e9, "index"))]),
        action("politics.soften", "law", false, vec![param("bill", num(0.0, 1e9, "index"))]),
        action("politics.nominate_judge", "power", false, vec![param("person", ParamKind::Entity { kinds: vec!["person".into()] })]),
        action("politics.pack_court", "power", false, vec![param("seats", num(1.0, 9.0, "count"))]),
        action("politics.verdict", "power", false, vec![param("case", num(0.0, 1e9, "index")), param("comply", ParamKind::Bool)]),
        action("politics.region_deal", "power", false, vec![param("region", ParamKind::Region), param("money", num(0.0, 1e9, "money"))]),
        action("politics.force_region", "power", false, vec![param("region", ParamKind::Region)]),
    ]
}
fn governor<'a>(w: &'a World, ctx: &Ctx, cmd: &Command) -> Result<&'a Governor, String> { let r = region_of(w, ctx, cmd)?; w.country(cmd.actor).politics.powers.governors.iter().find(|g| g.region == r).ok_or("this region has no government of its own".into()) }
fn needed(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Option<f64> { parliament::forecast(w, ctx.data, c, &b.ops, Sponsor::of(b), &b.support, &ctx.exposure(w, c, &b.ops)).president.map(|s| president::price(ctx.data, &s)) }
fn goodwill(co: &Country, data: &GameData, money: f64, r: RegionId) -> f64 {
    let set = &rules(data).desk;
    let share = co.regions.iter().find(|x| x.id == r).map_or(set.region_share, |x| x.pop.total() / co.population().max(1e-9));
    (money / (co.econ.m.gdp.max(1.0) * share * set.region_money[0]).max(1e-6)).min(set.region_money[1]).sqrt() * set.region_money[2]
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let set = &rules(ctx.data).desk;
    let co = w.country(c);
    let p = &co.politics;
    let mut out = Preview::default();
    match cmd.action.trim_start_matches("politics.") {
        "sign_deal" => {
            let b = bill_of(w, cmd, "bill")?;
            let need = needed(w, ctx, c, b).ok_or("the president does not sign laws in this country")?;
            let offer = offer_of(w, ctx, cmd)?;
            let value = president::appraise(w, ctx.data, c, &offer);
            out.cost.capital = set.deal_capital;
            if let Offer::Region(_, m) = offer { out.cost.money = m; }
            out.success = Some(if value >= need { 1.0 } else { 0.0 });
            out.effects.insert("offer_value".into(), value);
            out.effects.insert("offer_needed".into(), need);
            if value < need { warn(&mut out, "offer_low"); }
            if need == 0.0 { warn(&mut out, "already_for"); }
        }
        "persuade" => {
            let b = bill_of(w, cmd, "bill")?;
            if b.government <= 0.5 { return Err("this is not a bill of the government".into()); }
            let need = needed(w, ctx, c, b).ok_or("the president does not sign laws in this country")?;
            out.cost.capital = gate::favour(ctx.data, need);
            if out.cost.capital >= set.dearest { return Err("the president is too far from this bill to be talked round".into()); }
            out.success = Some(1.0);
            out.required = president::holder(w, c).into_iter().collect();
            if need == 0.0 { warn(&mut out, "already_for"); }
        }
        "soften" => {
            let b = bill_of(w, cmd, "bill")?;
            if b.government <= 0.5 { return Err("this is not a bill of the government".into()); }
            if b.path.step != Step::Signature || !b.path.waited { return Err("the head of state has not sent this bill back".into()); }
            let (_, kept) = amend::milder(w, ctx, c, b).ok_or("no milder version of this bill would be both passed and signed")?;
            out.success = Some(1.0);
            out.effects.insert("change_kept".into(), kept);
        }
        "nominate_judge" => {
            let k = p.powers.court.as_ref().ok_or("no court reviews laws in this country")?;
            if k.appoint == Appoint::Commission { return Err("judges are chosen here by an independent commission".into()); }
            if !k.judges.iter().any(|j| j.vacant.is_some()) { return Err("there is no vacancy on the court".into()); }
            let who = cmd.person(w, "person")?;
            let x = w.person(who);
            if x.country != c || !x.active() || k.judges.iter().any(|j| j.person == Some(who)) { return Err("this person cannot be appointed".into()); }
            if !matches!(x.roles[0], Role::Judge | Role::Cleric | Role::Scientist | Role::Politician | Role::Mp | Role::Senator) { return Err("this person is not fit to be a judge".into()); }
            let s = court::consent(w, ctx.data, c, who) - if x.roles[0] == Role::Judge || k.doctrine { 0.0 } else { set.judge_outsider };
            out.cost.capital = set.judge_capital;
            out.required = vec![who];
            out.success = Some(if s > rules(ctx.data).court.consent_least { 1.0 } else { 0.0 });
            out.effects.insert("consent".into(), s);
            if s <= rules(ctx.data).court.consent_least { warn(&mut out, "nominee_blocked"); }
            if x.traits.integrity < set.judge_pliant { warn(&mut out, "nominee_pliant"); }
        }
        "pack_court" => {
            let k = p.powers.court.as_ref().ok_or("no court reviews laws in this country")?;
            let n = cmd.num("seats")?.round().clamp(1.0, 9.0);
            if p.regime.democratic() && p.coalition_seats() < government::majority(p) { return Err("packing the court needs a majority in parliament".into()); }
            if p.regime.democratic() && p.presidency.as_ref().is_some_and(|x| x.veto_override > 0.0) && !president::own_camp(p) && president::trust(w, ctx.data, c) < set.pack_trust { return Err("the president will not sign a court-packing law".into()); }
            out.cost.capital = (set.pack_capital[0] + n * set.pack_capital[1] * k.authority).round();
            out.effects.insert("legitimacy".into(), -set.pack_legitimacy * n * k.authority);
            out.effects.insert("court_authority".into(), -(set.pack_authority[0] + set.pack_authority[1] * n));
            warn(&mut out, "court_packed");
        }
        "verdict" => {
            let id = cmd.num("case")? as u32;
            let k = p.powers.court.as_ref().and_then(|k| k.cases.iter().find(|x| x.id == id)).filter(|x| x.state == CaseState::Struck || x.state == CaseState::Defied && cmd.flag("comply")).ok_or("there is no such ruling")?;
            if cmd.flag("comply") { out.effects.insert("court_authority".into(), rules(ctx.data).court.obeyed); if k.state == CaseState::Defied { out.cost.capital = set.obey_capital; } } else {
                let (legit, mood) = court::defy_cost(co, ctx.data);
                out.cost.capital = set.defy_capital;
                out.effects.insert("legitimacy".into(), -legit);
                out.effects.insert("mood".into(), -mood);
                warn(&mut out, "defy_court");
            }
        }
        "region_deal" => {
            let g = governor(w, ctx, cmd)?;
            let m = cmd.num("money")?;
            if !(m > 0.0) { return Err("enter an amount".into()); }
            out.cost.capital = set.region_capital;
            out.cost.money = m;
            out.effects.insert("relation".into(), goodwill(co, ctx.data, m, g.region));
            if g.relation + goodwill(co, ctx.data, m, g.region) > set.region_yields && !g.refuses.is_empty() { warn(&mut out, "region_yields"); }
        }
        _ => {
            let g = governor(w, ctx, cmd)?;
            if g.refuses.is_empty() { return Err("this region applies all laws".into()); }
            let share = co.regions.iter().find(|x| x.id == g.region).map_or(set.region_share, |x| x.pop.total() / co.population().max(1e-9));
            out.cost.capital = (set.force_capital[0] + set.force_capital[1] * share.sqrt() * p.powers.federal).round();
            out.effects.insert("legitimacy".into(), -set.force_legitimacy * p.powers.federal);
            out.effects.insert("relation".into(), -set.force_relation);
            warn(&mut out, "region_forced");
        }
    }
    Ok(out)
}

fn done(w: &mut World, c: CountryId, key: &str, a: Args) -> Outcome { let cause = w.cause(Some(c), &format!("cause.politics.{key}"), a.clone(), false); Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null } }
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let home = EntityRef::Country(c);
    let set = &rules(ctx.data).desk;
    let (check, date) = (preview(w, ctx, cmd)?, w.date);
    let k = government::weight(w.country(c));
    Ok(match cmd.action.trim_start_matches("politics.") {
        "sign_deal" => {
            let bill = bill_of(w, cmd, "bill")?.clone();
            let who = president::holder(w, c).map_or(home, EntityRef::Person);
            if check.success == Some(0.0) { return Ok(done(w, c, "president_refused", args! {"who" => who, "title" => bill.title})); }
            let offer = offer_of(w, ctx, cmd)?;
            let need = needed(w, ctx, c, &bill).unwrap_or(0.0);
            let party = w.country(c).politics.presidency.as_ref().and_then(|x| x.party);
            let mut kept = None;
            let what = match offer {
                Offer::Law(ops) => PledgeKind::Law { ops },
                Offer::Office(office) => { if let Some(i) = party { let p = &mut w.country_mut(c).politics; p.portfolio.retain(|x| x.0 != office); p.portfolio.push((office, i)); let old = p.holder(office); p.offices.retain(|x| x.0 != office); if let Some(o) = old { w.person_mut(o).office = None; } government::staff(w, c); } kept = Some(true); PledgeKind::Office { office } }
                Offer::Region(region, money) => { spend(w, c, region, money)?; kept = Some(true); PledgeKind::Region { region, money } }
                Offer::Bill(b) => PledgeKind::Bill { bill: b },
            };
            let p = &mut w.country_mut(c).politics;
            if let PledgeKind::Bill { bill } = &what { if let Some(b) = p.bills.iter_mut().find(|b| b.id == *bill) { b.government = set.deal_backing; } }
            p.pledges.push(Pledge { to: party, who: None, what, made: date, due: date.plus(set.deal_months), kept });
            p.powers.feud = (p.powers.feud - set.deal_feud).max(0.0);
            if let Some(b) = p.bills.iter_mut().find(|b| b.id == bill.id) { b.support.push((PRESIDENT, need + set.deal_kept)); if b.path.step == Step::Signature { b.vote_on = date; } }
            w.emit(Event::new("politics.president_deal", set.loud_deal * k).country(c).entity(who).args(args! {"country" => home, "who" => who, "title" => bill.title.clone()}));
            done(w, c, "president_agreed", args! {"who" => who, "title" => bill.title})
        }
        "persuade" => {
            let bill = bill_of(w, cmd, "bill")?.clone();
            let who = president::holder(w, c).map_or(home, EntityRef::Person);
            let need = needed(w, ctx, c, &bill).unwrap_or(0.0);
            if let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == bill.id) { b.support.push((PRESIDENT, need + set.bought)); if b.path.step == Step::Signature { b.vote_on = date; b.path.waited = false; } }
            done(w, c, "president_agreed", args! {"who" => who, "title" => bill.title})
        }
        "soften" => {
            let bill = bill_of(w, cmd, "bill")?.clone();
            let (ops, kept) = amend::milder(w, ctx, c, &bill).ok_or("no milder version of this bill would be both passed and signed")?;
            amend::resubmit(w, ctx, c, bill.id, ops);
            done(w, c, "soften", args! {"title" => bill.title, "share" => (kept * 100.0).round()})
        }
        "nominate_judge" => {
            let who = cmd.person(w, "person")?;
            let me = EntityRef::Person(who);
            if check.success == Some(0.0) { w.emit(Event::new("politics.judge_blocked", set.loud_blocked * k).country(c).entity(me).args(args! {"country" => home, "who" => me})); return Ok(done(w, c, "judge_blocked", args! {"who" => me})); }
            court::seat(w, ctx.data, c, who)?;
            let x = w.person_mut(who);
            if x.roles[0] != Role::Judge && x.roles[0] != Role::Cleric { x.roles = vec![Role::Judge]; x.party = None; x.office = None; }
            done(w, c, "judge_named", args! {"who" => me})
        }
        "pack_court" => {
            let n = cmd.num("seats")?.round().clamp(1.0, 9.0) as u32;
            let independence = ctx.data.find_policy("judicial_independence");
            let co = w.country_mut(c);
            if let Some(i) = independence { co.policies[i.i()] = (co.policies[i.i()] - set.pack_independence * n as f64).max(0.0); }
            let p = &mut co.politics;
            p.legitimacy = (p.legitimacy + check.effects.get("legitimacy").copied().unwrap_or(0.0)).max(0.0);
            if let Some(t) = &mut p.powers.court { t.size += n; t.packed += n; t.authority = (t.authority - set.pack_authority[0] - set.pack_authority[1] * n as f64).max(rules(ctx.data).court.authority_least); for _ in 0..n { t.judges.push(Judge { vacant: Some(date), ..Default::default() }); } }
            for i in 0..p.parties.len() { if !p.governing(i as u8) { p.parties[i].relation = (p.parties[i].relation - set.pack_relation).max(-1.0); } }
            w.emit(Event::new("politics.court_packed", set.loud_packed * k).country(c).args(args! {"country" => home, "n" => n}));
            done(w, c, "court_packed", args! {"n" => n})
        }
        "verdict" => {
            let id = cmd.num("case")? as u32;
            let title = w.country(c).politics.powers.court.as_ref().and_then(|k| k.cases.iter().find(|x| x.id == id)).map_or(String::new(), |x| x.title.clone());
            let yes = cmd.flag("comply");
            let cause = if yes { court::comply(w, ctx, c, id)? } else { court::defy(w, ctx, c, id)? };
            Outcome { cause: Some(cause), key: if yes { "result.politics.court_obeyed" } else { "result.politics.court_defied" }.into(), args: args! {"title" => title}, data: Value::Null }
        }
        "region_deal" => {
            let r = governor(w, ctx, cmd)?.region;
            let m = cmd.num("money")?;
            let gain = goodwill(w.country(c), ctx.data, m, r);
            spend(w, c, r, m)?;
            let cause = w.cause(Some(c), "cause.politics.region_deal", args! {"region" => EntityRef::Region(r)}, false);
            let who = w.country(c).politics.powers.governors.iter().find(|g| g.region == r).and_then(|g| g.person);
            if let Some(g) = w.country_mut(c).politics.powers.governors.iter_mut().find(|g| g.region == r) { g.relation = (g.relation + gain).min(1.0); if g.relation > set.region_yields { g.refuses.clear(); } }
            if let Some(x) = who { w.person_mut(x).memories.push(Memory { cause: Some(cause), args: args! {"region" => EntityRef::Region(r)}, ..Memory::new(date, home, gain * set.region_memory, "memory.region_money") }); }
            Outcome { cause: Some(cause), key: "result.politics.region_deal".into(), args: args! {"region" => EntityRef::Region(r)}, data: Value::Null }
        }
        _ => {
            let r = governor(w, ctx, cmd)?.region;
            let who = w.country(c).politics.powers.governors.iter().find(|g| g.region == r).and_then(|g| g.person);
            let out = done(w, c, "region_forced", args! {"region" => EntityRef::Region(r)});
            let p = &mut w.country_mut(c).politics;
            p.legitimacy = (p.legitimacy + check.effects.get("legitimacy").copied().unwrap_or(0.0)).max(0.0);
            if let Some(g) = p.powers.governors.iter_mut().find(|g| g.region == r) { g.relation = (g.relation - set.force_relation).max(-1.0); g.forced = Some(date.plus(set.force_months)); }
            if let Some(x) = who { w.person_mut(x).memories.push(Memory { cause: out.cause, args: args! {"region" => EntityRef::Region(r)}, ..Memory::new(date, home, set.force_memory, "memory.region_forced") }); }
            w.emit(Event::new("politics.region_forced", set.loud_forced * k).country(c).entity(EntityRef::Region(r)).args(args! {"country" => home, "region" => EntityRef::Region(r)}));
            out
        }
    })
}
fn spend(w: &mut World, c: CountryId, region: RegionId, money: f64) -> Result<(), String> {
    let co = w.country_mut(c);
    let to = co.regions.iter().find(|r| r.id == region).and_then(|r| r.econ.small_acc).ok_or("there is nobody in the region to pay")?;
    let gov = co.econ.gov;
    co.econ.ledger.pay(gov, to, money, Flow::Program);
    Ok(())
}
pub fn stance(w: &World, ctx: &Ctx, c: CountryId, who: PersonId, m: Matter) -> Result<(f64, &'static str), String> {
    let p = &w.country(c).politics;
    let x = w.person(who);
    match m {
        Matter::Bill(id) => {
            let b = p.bills.iter().find(|b| b.id == id && b.stage == BillStage::Debate).ok_or("there is no such bill under way")?;
            let ex = ctx.exposure(w, c, &b.ops);
            let s = Sponsor::of(b);
            if president::holder(w, c) == Some(who) { if let Some(v) = parliament::forecast(w, ctx.data, c, &b.ops, s.clone(), &b.support, &ex).president { return Ok((v.score - president::signs_from(ctx.data), "president")); } }
            let role = if x.roles.contains(&Role::Mp) { "mp" } else if x.roles.contains(&Role::Senator) { "senator" } else if x.roles.contains(&Role::Governor) && p.powers.house.as_ref().is_some_and(|h| h.basis == HouseBasis::Regions) { "governor" } else { return Err("this person has no vote on this matter".into()); };
            let f = parliament::forecast(w, ctx.data, c, &b.ops, s.clone(), &b.support, &ex);
            let line = parliament::Line::of(w, ctx.data, c, &b.ops, x.party, &f.parties);
            Ok((parliament::voice(w, ctx.data, c, &b.ops, &s, &ex, x, &line).score, role))
        }
        Matter::Case(id) => {
            let k = p.powers.court.as_ref().ok_or("no court reviews laws in this country")?;
            let case = k.cases.iter().find(|x| x.id == id && x.state == CaseState::Pending).ok_or("the court is not hearing such a case")?;
            let j = k.judges.iter().find(|j| j.person == Some(who)).ok_or("this person does not sit on this case")?;
            let o = court::opinion(w, ctx.data, c, case, j).ok_or("this person does not sit on this case")?;
            Ok((-o.strikes, "judge"))
        }
    }
}
