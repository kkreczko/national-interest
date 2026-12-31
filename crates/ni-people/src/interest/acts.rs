use crate::rules::rules;
use super::{chest, deals, giving, leader, offers, play, purse, risk, shop, strength};
use crate::{make::{clamp01, income_unit, policy}, ops::{chance, seen_traits, public_event}};
use ni_core::prelude::*;
use EntityRef as E;

pub const WAYS: [&str; 5] = ["cash", "account", "shell", "crypto", "property"];
pub const GOODS: [&str; 26] = ["guard", "bunker", "double", "clinic", "passport", "refuge", "lawyers", "shells", "newspaper", "club", "foundation", "lobbyists", "post", "heir", "monument", "mausoleum", "memoir", "film", "residence", "yacht", "plane", "art", "style_gilded", "style_marble", "style_tent", "style_cell"];

pub fn actions() -> Vec<ActionDef> {
    let choice = |o: &[&str]| ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() };
    let num = ParamKind::number;
    let id = || ParamKind::index("index");
    let money = || num("private");
    let who = |k: &str| ParamKind::Entity { kinds: vec![k.into()] };
    vec![
        action("people.take_offer", "people", true, vec![param("offer", id()), optional("way", choice(&WAYS))]),
        action("people.refuse_offer", "people", true, vec![param("offer", id()), optional("report", ParamKind::Bool)]),
        action("people.renege", "people", true, vec![param("deal", id())]),
        action("people.pay", "people", true, vec![param("person", who("person")), param("purpose", choice(&giving::FOR[..6])), param("amount", money()), param("source", choice(&giving::SOURCES)), optional("matter", ParamKind::Text), optional("against", ParamKind::Bool), optional("via", who("person")), optional("about", who("person"))]),
        action("people.fund_campaign", "people", true, vec![param("amount", money()), param("party", who("party")), param("way", choice(&GiftWay::OWN.map(GiftWay::id))), optional("via", who("person")), optional("firm", who("firm"))]),
        action("people.kickbacks", "people", true, vec![param("share", num("share"))]),
        action("people.skim", "people", true, vec![param("firm", who("firm")), param("amount", money()), optional("way", choice(&WAYS))]),
        action("people.trade_shares", "people", true, vec![param("firm", who("firm")), param("amount", money()), optional("sell", ParamKind::Bool)]),
        action("people.stash", "people", true, vec![param("amount", money()), param("way", choice(&WAYS))]),
        action("people.donate", "people", false, vec![param("amount", money())]),
        action("people.declaration", "people", false, vec![param("honest", ParamKind::Bool)]),
        action("people.buy_private", "people", true, vec![param("good", choice(&GOODS)), optional("target", ParamKind::Entity { kinds: vec!["media".into(), "country".into(), "person".into()] })]),
        action("people.probe", "people", false, vec![param("person", who("person"))]),
        action("people.drop_probe", "people", true, vec![param("probe", id())]),
    ]
}
pub fn owns(a: &str) -> bool { matches!(a, "people.take_offer" | "people.refuse_offer" | "people.renege" | "people.pay" | "people.fund_campaign" | "people.kickbacks" | "people.skim" | "people.trade_shares" | "people.stash" | "people.donate" | "people.declaration" | "people.buy_private" | "people.probe" | "people.drop_probe") }

pub fn begun(w: &World) -> Result<(), String> { if w.interest.on() { Ok(()) } else { Err("private affairs open with the first month of the game".into()) } }
fn boss(w: &World, c: CountryId) -> Result<PersonId, String> { begun(w)?; leader(w, c).ok_or("this state has no leader who could pay".into()) }
fn firm(w: &World, cmd: &Command) -> Result<FirmId, String> { match cmd.entity("firm")? { E::Firm(f) if f.country() == cmd.actor && w.country(cmd.actor).firms.len() > f.idx() && !w.firm(f).bankrupt => Ok(f), _ => Err("choose a company from your own country".into()) } }
fn way<'a>(cmd: &'a Command) -> Result<&'a str, String> { let s = cmd.str("way").unwrap_or(""); if s.is_empty() || WAYS.contains(&s) { Ok(s) } else { Err("unknown way of keeping money".into()) } }
fn sum(cmd: &Command) -> Result<f64, String> { let x = cmd.num("amount")?; if x > 0.0 { Ok(x) } else { Err("give an amount".into()) } }
fn gift<'a>(w: &World, cmd: &'a Command) -> Result<giving::Gift<'a>, String> {
    let to = cmd.person(w, "person")?;
    let what = cmd.str("purpose")?;
    if !giving::FOR.contains(&what) { return Err("unknown purpose of the payment".into()); }
    if !w.person(to).active() { return Err("this person cannot be reached".into()); }
    if leader(w, cmd.actor) == Some(to) { return Err("you cannot bribe yourself".into()); }
    giving::fits(w, cmd.actor, to, what)?;
    let matter = cmd.str("matter").unwrap_or("").to_string();
    if matches!(what, "vote" | "verdict") && matter.is_empty() { return Err("say which bill or case it is about".into()); }
    let source = cmd.str("source").unwrap_or("purse");
    if !giving::SOURCES.contains(&source) { return Err("unknown source of the money".into()); }
    let some = |k: &str| cmd.person(w, k).ok().filter(|p| *p != to && w.person(*p).active());
    Ok(giving::Gift { to, what, matter, against: cmd.flag("against"), amount: sum(cmd)?, source, via: some("via").filter(|p| leader(w, cmd.actor) != Some(*p)), about: some("about") })
}
fn campaign(w: &World, cmd: &Command, me: PersonId) -> Result<chest::Give, String> {
    let c = cmd.actor;
    let party = match cmd.entity("party") { Ok(E::Party(x, i)) if x == c => i, Ok(_) => return Err("choose a party of your own country".into()), Err(_) => w.person(me).party.or(w.country(c).politics.government.coalition.first().copied()).ok_or("there is no party to give money to")? };
    let way = match cmd.str("way") { Ok(s) if !s.is_empty() => GiftWay::parse(s).ok_or("unknown way of giving money to a party")?, _ => GiftWay::Open };
    let head = chest::head(w, c, party, Some(me));
    let via = if way == GiftWay::Between { cmd.person(w, "via").ok().filter(|p| *p != me && Some(*p) != head && w.person(*p).active() && w.person(*p).country == c).or_else(|| chest::go_between(w, c, me, head)) } else { None };
    let firm = if way == GiftWay::Firm { firm(w, &Command { params: json!({"firm": cmd.params["firm"]}), ..cmd.clone() }).ok().or_else(|| chest::front(w, c, me)) } else { None };
    Ok(chest::Give { party, amount: sum(cmd)?, way, via, firm })
}
pub fn target(cmd: &Command) -> Option<E> { cmd.entity("target").ok() }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let rs = rules(ctx.data);
    let rule = &rs.interest_act;
    let c = cmd.actor;
    let me = boss(w, c)?;
    let mut p = Preview::default();
    let private = |p: &mut Preview, x: f64| { p.effects.insert("private_cost".into(), -x); };
    let afford = |x: f64| if purse::can_pay(w, me, rs) < x { Err("you do not have that much at hand".to_string()) } else { Ok(()) };
    match cmd.action.trim_start_matches("people.") {
        "take_offer" => {
            let o = offers::find(w, cmd.num("offer")? as u32).map(|i| &w.interest.offers[i]).filter(|o| o.country == c).ok_or("this offer is no longer open")?;
            way(cmd)?;
            if o.amount > 0.0 { private(&mut p, -o.amount); }
            p.required = vec![o.by];
            p.warnings.push(if o.what == "obey" { "warn.people.interest_obey" } else { "warn.people.interest_bound" }.into());
        }
        "refuse_offer" => { let o = offers::find(w, cmd.num("offer")? as u32).map(|i| &w.interest.offers[i]).filter(|o| o.country == c).ok_or("this offer is no longer open")?; if cmd.flag("report") { p.warnings.push("warn.people.interest_report".into()); } if o.what == "obey" { p.warnings.push("warn.people.interest_leak".into()); } }
        "renege" => { let id = cmd.num("deal")? as u32; w.interest.deals.iter().find(|d| d.id == id && d.taker == me && d.state == DealState::Pending).ok_or("there is no such deal to break")?; p.warnings.push("warn.people.interest_break".into()); }
        "pay" => {
            let g = gift(w, cmd)?;
            let seen = seen_traits(w, Viewer { country: Some(c), omniscient: false }, g.to, rs);
            p.success = Some(chance(giving::margin(w, ctx, c, g.to, &seen, g.what, &g.matter, g.against, g.amount)? + rule.again, rs));
            if g.source == "patron" { p.required = vec![giving::patron(w, c, me, g.amount, rs).ok_or("no patron is ready to pay this for you")?]; p.warnings.push("warn.people.interest_patron".into()); } else { afford(g.amount)?; private(&mut p, g.amount); }
            p.warnings.push(if g.via.is_some() { "warn.people.interest_via" } else if g.what == "verdict" { "warn.people.judge_may_talk" } else { "warn.people.interest_direct" }.into());
        }
        "fund_campaign" => {
            let g = campaign(w, cmd, me)?;
            let r = chest::check(w, ctx.data, c, me, &g)?;
            afford(g.amount)?;
            private(&mut p, g.amount);
            for b in &r.broken { p.warnings.push(format!("warn.people.campaign_{b}")); }
            p.warnings.push(format!("warn.people.campaign_way_{}", g.way.id()));
            if let Some(v) = g.via { p.required = vec![v]; }
        }
        "kickbacks" => { let x = cmd.num("share")?; if x > 0.0 { p.warnings.push("warn.people.interest_kickback".into()); let run: f64 = w.network.projects.iter().filter(|q| q.owner == c && !q.done && !q.cancelled).map(|q| q.cost / q.months.max(1) as f64).sum(); private(&mut p, -run * rs.forms.held("kickbacks", "share", x)); } }
        "skim" => { let f = firm(w, cmd)?; if !w.firm(f).owners.iter().any(|o| o.0 == E::Country(c) && o.1 > rule.state_share) { return Err("money can only be taken out of a state company".into()); } way(cmd)?; let x = sum(cmd)?; if x > offers::spare(w, c, f, rs) { return Err("the company cannot lose that much without everyone noticing".into()); } private(&mut p, -x); p.losers.push((E::Firm(f), rule.skim_shown, String::new())); p.warnings.push("warn.people.interest_skim".into()); }
        "trade_shares" => { let f = firm(w, cmd)?; let x = sum(cmd)?; if !cmd.flag("sell") { afford(x)?; private(&mut p, x); } else { private(&mut p, -x); } if play::news_on(w, ctx, c).is_some_and(|n| n.0 == f) || known_works(w, c, f) { p.warnings.push("warn.people.interest_insider".into()); } }
        "stash" => { let x = sum(cmd)?; afford(x)?; if way(cmd)?.is_empty() { return Err("unknown way of keeping money".into()); } p.warnings.push("warn.people.interest_stash".into()); }
        "donate" => { let x = sum(cmd)?; afford(x)?; private(&mut p, x); }
        "declaration" => { if cmd.flag("honest") && w.person(me).fortune.hidden() > income_unit(w, c) { p.warnings.push("warn.people.interest_confess".into()); } else if w.person(me).fortune.hidden() > income_unit(w, c) { p.warnings.push("warn.people.interest_lie".into()); } }
        "buy_private" => { let (_, g, cost) = shop::check(w, ctx.data, c, cmd.str("good")?, target(cmd))?; private(&mut p, cost); if g.show > rule.show { p.warnings.push("warn.people.interest_show".into()); } }
        "probe" => { let x = cmd.person(w, "person")?; if w.person(x).country != c || !w.person(x).active() || x == me { return Err("the prosecutors cannot open a case against this person".into()); } p.cost.capital = rule.probe[0] + rule.probe[1] * policy(w, ctx.data, c, "judicial_independence"); if policy(w, ctx.data, c, "judicial_independence") > rule.probe[2] { p.warnings.push("warn.people.interest_order".into()); } }
        "drop_probe" => { let id = cmd.num("probe")? as u32; w.interest.probes.iter().find(|q| q.id == id && q.country == c && q.stage.open()).ok_or("there is no such investigation")?; p.cost.capital = rule.drop[0] + rule.drop[1] * strength(w, ctx.data, c); p.warnings.push("warn.people.interest_obstruct".into()); }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}
fn known_works(w: &World, c: CountryId, f: FirmId) -> bool { w.interest.deals.iter().any(|d| d.country == c && d.firm == Some(f) && d.state == DealState::Pending && matches!(d.what.as_str(), "contract" | "law")) }

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rs = rules(ctx.data);
    let rule = &rs.interest_act;
    let c = cmd.actor;
    let me = boss(w, c)?;
    let said = |key: &str, args: Args| Outcome { key: key.into(), args, ..Default::default() };
    match cmd.action.trim_start_matches("people.") {
        "take_offer" => {
            let id = cmd.num("offer")? as u32;
            let o = offers::find(w, id).map(|i| w.interest.offers[i].clone()).filter(|o| o.country == c).ok_or("this offer is no longer open")?;
            let deal = offers::take(w, ctx, id, way(cmd)?)?;
            Ok(Outcome { data: json!({"deal": deal}), ..said(if o.what == "obey" { "result.people.obeyed" } else { "result.people.offer_taken" }, args! {"who" => E::Person(o.by)}) })
        }
        "refuse_offer" => { let id = cmd.num("offer")? as u32; let who = offers::find(w, id).map(|i| w.interest.offers[i].clone()).filter(|o| o.country == c).ok_or("this offer is no longer open")?.by; let report = cmd.flag("report"); offers::refuse(w, ctx, id, report)?; Ok(said(if report { "result.people.offer_reported" } else { "result.people.offer_refused" }, args! {"who" => E::Person(who)})) }
        "renege" => { let id = cmd.num("deal")? as u32; let i = w.interest.deals.iter().position(|d| d.id == id && d.taker == me && d.state == DealState::Pending).ok_or("there is no such deal to break")?; let who = w.interest.deals[i].by.map_or(w.interest.deals[i].payer, E::Person); deals::renege(w, ctx, i); Ok(said("result.people.reneged", args! {"who" => who})) }
        "pay" => { let g = gift(w, cmd)?; giving::give(w, ctx, c, g) }
        "fund_campaign" => { let g = campaign(w, cmd, me)?; chest::give(w, ctx, c, me, g) }
        "kickbacks" => { let x = rs.forms.held("kickbacks", "share", cmd.num("share")?); w.interest.lands[c.i()].kickback = x; Ok(said(if x > 0.0 { "result.people.kickbacks" } else { "result.people.kickbacks_off" }, args! {"n" => (x * 100.0).round()})) }
        "skim" => { let f = firm(w, cmd)?; let k = way(cmd)?; let got = offers::skim(w, ctx, c, me, f, sum(cmd)?, if k.is_empty() { "cash" } else { k }); if got <= 0.0 { return Err("this company has no money to take".into()); } Ok(said("result.people.skim", args! {"firm" => E::Firm(f), "amount" => crate::talk::money(deals::round2(got))})) }
        "trade_shares" => {
            let f = firm(w, cmd)?;
            let inside = play::news_on(w, ctx, c).is_some_and(|n| n.0 == f) || known_works(w, c, f);
            let x = play::trade(w, ctx, me, f, sum(cmd)? * if cmd.flag("sell") { -1.0 } else { 1.0 }, inside)?;
            Ok(said(if x > 0.0 { "result.people.bought_shares" } else { "result.people.sold_shares" }, args! {"firm" => E::Firm(f), "amount" => crate::talk::money(deals::round2(x.abs()))}))
        }
        "stash" => {
            let k = way(cmd)?;
            let to = purse::dirty_place(w, ctx.data, me, k);
            let x = w.person_mut(me);
            purse::absorb(x, rs);
            let got = purse::drain(&mut x.fortune, sum(cmd)?, false);
            purse::add(&mut x.fortune, Asset { value: got.sum * rule.wash, dirty: (got.dirty / got.sum.max(1e-9)) as f32, ..to });
            purse::settle(x);
            risk::note_wealth(w, me, play::broker(w, c, me).map(E::Person), rs);
            Ok(said("result.people.stash", args! {"way" => format!("#interest.way.{k}")}))
        }
        "donate" => {
            let x = sum(cmd)?;
            if purse::can_pay(w, me, rs) < x { return Err("you do not have that much at hand".into()); }
            let got = purse::spend(w, me, x, true, 9, rs).sum;
            let cause = w.cause(Some(c), "cause.people.interest_donate", args! {"who" => E::Person(me)}, false);
            let k = (rule.donate[0] * (1.0 + got / income_unit(w, c)).ln()).min(rule.donate[1]);
            for g in [GroupKind::Jobless, GroupKind::Retirees, GroupKind::Workers, GroupKind::ServiceWorkers] { w.impact(E::Group(c, g.i() as u8), k, 0.0, cause); }
            let l = &mut w.interest.lands[c.i()];
            l.clean = clamp01(l.clean + rule.donate[2] * k);
            public_event(w, &[c], "people.interest_donated", rule.loud_donated, args! {"who" => E::Person(me), "amount" => crate::talk::money(deals::round2(got))}, &[E::Person(me)], Some(cause));
            Ok(Outcome::ok("result.people.donate", cause))
        }
        "declaration" => { let key = risk::declare(w, ctx, c, me, cmd.flag("honest")); Ok(said(key, args! {})) }
        "buy_private" => shop::buy(w, ctx, c, cmd.str("good")?, target(cmd)),
        "probe" => {
            let x = cmd.person(w, "person")?;
            let fair = crate::ops::evidence(w, c, x, rs);
            let ind = policy(w, ctx.data, c, "judicial_independence");
            risk::open(w, ctx, c, x, "order", rule.order_evidence[0] + rule.order_evidence[1] * fair);
            let cause = w.cause(Some(c), "cause.people.interest_probe", args! {"who" => E::Person(x)}, false);
            deals::sour(w, x, me, rule.hunted, "memory.interest_hunted", rs);
            if fair < rule.abuse[0] && ind > rule.abuse[1] { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = clamp01(pr.scandal + rule.abuse[2] * ind); }
            public_event(w, &[c], "people.interest_ordered", rule.loud_ordered[0] + rule.loud_ordered[1] * w.person(x).influence, args! {"who" => E::Person(x), "country" => E::Country(c)}, &[E::Person(x)], Some(cause));
            Ok(Outcome { args: args! {"who" => E::Person(x)}, ..Outcome::ok("result.people.probe", cause) })
        }
        "drop_probe" => {
            let id = cmd.num("probe")? as u32;
            let i = w.interest.probes.iter().position(|q| q.id == id && q.country == c && q.stage.open()).ok_or("there is no such investigation")?;
            let ind = policy(w, ctx.data, c, "judicial_independence");
            let who = w.interest.probes[i].who;
            let now = w.date;
            if ind > rule.obstruct[0] {
                w.interest.probes[i].evidence += rule.obstruct[1];
                let pr = &mut w.country_mut(c).services.pressure;
                pr.scandal = clamp01(pr.scandal + rule.obstruct[2] * ind);
                public_event(w, &[c], "people.interest_obstructed", rule.loud_obstruct, args! {"who" => E::Person(who), "country" => E::Country(c)}, &[E::Person(who)], None);
                return Ok(said("result.people.drop_failed", args! {"who" => E::Person(who)}));
            }
            let q = &mut w.interest.probes[i];
            q.stage = ProbeStage::Dropped;
            q.moved = now;
            let po = &mut w.country_mut(c).politics;
            po.legitimacy = (po.legitimacy - rule.obstruct[3] * ind).max(0.0);
            Ok(said("result.people.dropped", args! {"who" => E::Person(who)}))
        }
        _ => Err(format!("unknown action {}", cmd.action)),
    }
}
