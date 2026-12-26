use crate::{disaster::*, loss::*, money::*, stat::*};
use ni_core::{model::climate::*, prelude::*};
use ni_people::ops;
use DisasterKind::*;
use EntityRef as E;

pub const FOOD: [&str; 5] = ["cereals", "rice", "processed_food", "meat_dairy", "fruit_veg"];

pub fn actions() -> Vec<ActionDef> {
    let num = |id: &str, min: f64, max: f64, unit: &str| param(id, ParamKind::Number { min, max, unit: unit.into() });
    let which = || num("disaster", 0.0, 1e9, "disaster");
    let choice = |id: &str, o: &[&str]| param(id, ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() });
    let act = |id: &str, p: Vec<ParamDef>| action(&format!("climate.{id}"), "climate", false, p);
    vec![
        act("evacuate", vec![param("region", ParamKind::Region), num("share", 0.05, 1.0, "share")]),
        act("army", vec![which(), num("troops", 0.0, 300.0, "thousand")]),
        act("reserves", vec![which(), num("weeks", 0.25, 8.0, "weeks")]),
        act("relief", vec![which(), num("budget", 0.00001, 0.02, "gdp")]),
        act("rebuild", vec![param("region", ParamKind::Region), num("budget", 0.00005, 0.05, "gdp"), optional("months", ParamKind::Number { min: 3.0, max: 48.0, unit: "months".into() })]),
        act("appeal", vec![which()]),
        act("answer", vec![which(), param("country", ParamKind::Country), param("accept", ParamKind::Bool)]),
        act("aid", vec![which(), num("budget", 0.00001, 0.005, "gdp")]),
        action("climate.message", "climate", true, vec![which(), choice("tone", &["truth", "calm", "silence"])]),
        act("quarantine", vec![which(), num("level", 0.0, 1.0, "level")]),
        act("investigate", vec![which()]),
        act("prepare", vec![choice("kind", &KINDS.map(|k| k.0)), num("level", 0.0, 1.0, "level"), optional("region", ParamKind::Region)]),
    ]
}

fn find(w: &World, cmd: &Command) -> Result<usize, String> {
    let id = cmd.num("disaster").ok().or_else(|| cmd.str("disaster").ok().and_then(|s| s.parse().ok())).ok_or("choose a disaster")?;
    w.climate.disasters.iter().position(|g| g.id as f64 == id).ok_or("there is no such disaster".into())
}
fn ours(w: &World, cmd: &Command) -> Result<usize, String> {
    let i = find(w, cmd)?;
    let g = &w.climate.disasters[i];
    if g.country != cmd.actor { return Err("this disaster struck another country".into()); }
    if !g.active() { return Err("this disaster is already over".into()); }
    Ok(i)
}
fn region(w: &World, d: &GameData, cmd: &Command) -> Result<RegionId, String> {
    let s = cmd.str("region")?;
    let r = d.find_region(s).or_else(|| match s.parse() { Ok(E::Region(r)) if r.i() < w.region_loc.len() => Some(r), _ => None }).ok_or("unknown region")?;
    if w.region_loc[r.i()].0 != cmd.actor { return Err("this region is not ours".into()); }
    if w.region(r).occupied_by.is_some() { return Err("this region is under occupation".into()); }
    Ok(r)
}
fn budget(w: &World, cmd: &Command, max: f64) -> Result<f64, String> {
    let x = cmd.num("budget")?;
    if x <= 0.0 { return Err("the amount must be positive".into()); }
    Ok(x.min(max) * w.country(cmd.actor).econ.m.gdp)
}
fn threat(w: &World, r: RegionId) -> Option<(DisasterKind, f64)> {
    let near = |k: DisasterKind| matches!(k, Flood | Hurricane | Wildfire);
    let on = w.climate.active().filter(|g| near(g.kind)).filter_map(|g| g.site(r).filter(|s| s.force > 0.3).map(|_| (g.kind, 1.0))).next();
    on.or_else(|| w.climate.warnings.iter().filter(|x| x.region == r && near(x.kind)).max_by(|a, b| a.chance.total_cmp(&b.chance)).map(|x| (x.kind, x.chance as f64)))
}
pub fn at_risk(w: &World, d: &GameData, r: RegionId, share: f64) -> (f64, f64) {
    let z = &stat_of(d)[r.i()];
    let warned = w.climate.warnings.iter().find(|x| x.region == r && threat(w, r).is_some_and(|t| t.0 == x.kind));
    let (kind, force) = match (w.climate.active().find(|g| threat(w, r).is_some_and(|t| t.0 == g.kind) && g.site(r).is_some()), warned) { (Some(g), _) => (g.kind, g.site(r).map_or(0.5, |s| s.force)), (None, Some(x)) => (x.kind, x.force as f64), _ => return (0.0, w.region(r).pop.total() * 0.05) };
    let t = |e: f64| toll(kind, force, 1.0, z, &place(w, d, r, e));
    ((t(0.0).dead - t(share * compliance(w, r)).dead).max(0.0), t(0.0).exposed)
}
fn stat_of(d: &GameData) -> &'static [Zone] { &crate::stat(d).zones }
fn stock(w: &World, d: &GameData, c: CountryId) -> Vec<(usize, f64)> { let e = &w.country(c).econ; FOOD.iter().filter_map(|k| d.find_good(k)).map(|g| (g.i(), e.reserves[g.i()])).filter(|x| x.1 > 1e-9 && d.goods[x.0].tonnes > 0.0).collect() }
fn release(w: &World, d: &GameData, i: usize, weeks: f64) -> Vec<(usize, f64)> {
    let g = &w.climate.disasters[i];
    let c = w.country(g.country);
    let share = (g.sites.iter().map(|s| if g.kind == Drought { s.exposed } else { s.exposed.max(s.displaced) }).sum::<f64>() / c.population().max(1e-9)).clamp(0.002, 1.0);
    stock(w, d, g.country).into_iter().map(|(k, have)| (k, have.min(c.econ.x.dem.get(k).copied().unwrap_or(0.0) * weeks * share))).filter(|x| x.1 > 0.0).collect()
}
fn army_cost(c: &Country, troops: f64) -> f64 { troops * 0.012 * c.econ.m.gdp / c.population().max(1e-9) * 1.5 }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    if w.climate.now.is_empty() { return Err("no weather data".into()); }
    let d = ctx.data;
    let me = cmd.actor;
    let c = w.country(me);
    let mut p = Preview::default();
    let mut fx = |k: &str, v: f64| { p.effects.insert(k.into(), v); };
    match cmd.action.as_str() {
        "climate.evacuate" => {
            let r = region(w, d, cmd)?;
            let share = cmd.num("share")?.clamp(0.05, 1.0);
            let (saved, exposed) = at_risk(w, d, r, share);
            let people = exposed * share * compliance(w, r);
            fx("evacuated", people);
            fx("saved", saved);
            fx("obeys", compliance(w, r));
            p.cost = Cost { capital: 1.0 + 2.0 * share, money: people * 0.012 * c.econ.m.gdp / c.population().max(1e-9), covert: 0.0 };
            match threat(w, r) { None => p.warnings.push("warn.climate.no_threat".into()), Some(t) => if t.1 < 0.5 { p.warnings.push("warn.climate.may_miss".into()) } }
        }
        "climate.army" => {
            let i = ours(w, cmd)?;
            let g = &w.climate.disasters[i];
            let most = c.military.personnel / 1000.0 * 0.35;
            let troops = cmd.num("troops")?.clamp(0.0, 300.0);
            if troops > 0.0 && most < 0.05 { return Err("we have no troops able to help".into()); }
            let troops = troops.min(most);
            let mut later = g.clone();
            later.troops = troops;
            fx("troops", troops);
            fx("care_before", care(w, g, d));
            fx("care_after", care(w, &later, d));
            fx("monthly", army_cost(c, troops));
            p.cost = Cost { capital: if troops > 0.0 { 1.5 } else { 0.0 }, money: army_cost(c, troops), covert: 0.0 };
            if troops > 0.2 * c.military.personnel / 1000.0 { p.warnings.push("warn.climate.army_away".into()); }
        }
        "climate.reserves" => {
            let i = ours(w, cmd)?;
            let list = release(w, d, i, cmd.num("weeks")?.clamp(0.25, 8.0));
            if list.is_empty() { return Err("the food reserve stores are empty".into()); }
            let value: f64 = list.iter().map(|(g, q)| q * c.econ.price[*g]).sum();
            fx("value", value);
            fx("weeks_after", stock(w, d, me).iter().map(|(g, q)| (q - list.iter().find(|x| x.0 == *g).map_or(0.0, |x| x.1)) / c.econ.x.dem[*g].max(1e-9)).fold(f64::MAX, f64::min));
            p.cost.capital = 1.0;
        }
        "climate.relief" => {
            let i = ours(w, cmd)?;
            let g = &w.climate.disasters[i];
            let x = budget(w, cmd, 0.02)?;
            let n = need(w, g);
            fx("need", n);
            fx("months_covered", (g.stock + x) / n.max(1e-9));
            fx("met", g.met);
            p.cost = Cost { capital: 1.0, money: x, covert: 0.0 };
            if g.stock + x > 8.0 * n { p.warnings.push("warn.climate.too_much".into()); }
            if handler_risk(c, d) { p.warnings.push("warn.climate.theft".into()); }
        }
        "climate.rebuild" => {
            let r = region(w, d, cmd)?;
            let x = w.region(r);
            if x.damage < 0.002 { return Err("there is nothing to rebuild in this region".into()); }
            let worth = 2.8 * x.econ.gdp_y.max(1e-9);
            let money = budget(w, cmd, 0.05)?;
            let months = cmd.opt_num("months", 12.0).clamp(3.0, 48.0).round();
            let planned: f64 = w.climate.repairs.iter().filter(|y| y.region == r).map(|y| y.left).sum();
            fx("damage", x.damage);
            fx("damage_after", (x.damage - (money + planned) / worth).max(0.0));
            fx("full_cost", x.damage * worth);
            fx("monthly", money / months);
            fx("months", months);
            p.cost = Cost { capital: 1.5, money: money / months, covert: 0.0 };
            if money + planned > x.damage * worth * 1.15 { p.warnings.push("warn.climate.too_much".into()); }
            if handler_risk(c, d) { p.warnings.push("warn.climate.theft".into()); }
            p.winners.push((E::Region(r), 0.35, "why.climate.rebuild".into()));
        }
        "climate.appeal" => {
            let i = ours(w, cmd)?;
            let g = &w.climate.disasters[i];
            if g.appeal.is_some_and(|a| w.date.months_since(a) < 4) { return Err("the request for help has already reached the capitals".into()); }
            if g.dead < 50.0 && g.displaced < 10.0 && g.kind != Drought { return Err("this disaster is too small to ask the world for help".into()); }
            fx("need", need(w, g));
            p.cost.capital = 2.0;
            p.warnings.push("warn.climate.appeal".into());
        }
        "climate.answer" => {
            let i = ours(w, cmd)?;
            let from = cmd.country(d, "country")?;
            let o = w.climate.disasters[i].offers.iter().find(|o| o.from == from && o.accepted.is_none()).ok_or("this country has made no offer")?;
            fx("aid", ops::fx(w, from, me, o.amount));
            if !cmd.flag("accept") { p.warnings.push("warn.climate.refuse".into()); }
        }
        "climate.aid" => {
            let i = find(w, cmd)?;
            let g = &w.climate.disasters[i];
            if g.country == me { return Err("this is our own disaster, choose domestic relief".into()); }
            if !g.active() { return Err("this disaster is already over".into()); }
            if g.offers.iter().any(|o| o.from == me && o.accepted.is_none()) { return Err("we are already waiting for a reply to our offer".into()); }
            let x = budget(w, cmd, 0.005)?;
            fx("covers", (ops::fx(w, me, g.country, x) / (need(w, g) * 3.0).max(1e-9)).min(1.0));
            fx("relation", w.diplomacy.score(me, g.country));
            p.cost = Cost { capital: 0.5, money: x, covert: 0.0 };
            p.winners.push((E::Country(g.country), 0.4, "why.climate.aid".into()));
        }
        "climate.message" => {
            let i = ours(w, cmd)?;
            let g = &w.climate.disasters[i];
            let tone = tone(cmd)?;
            if g.tone == Some(tone) { return Err("that is what we are already telling people".into()); }
            if g.revealed { return Err("the truth about the casualties is already out".into()); }
            if g.tone.is_some() && tone != Tone::Truth { return Err("figures already announced can only be taken back by admitting the truth".into()); }
            fx("dead", g.dead);
            fx("announced", tidy(g.dead * tone.share()));
            p.cost.capital = match tone { Tone::Truth => if g.tone.is_some() { 5.0 } else { 0.5 }, Tone::Calm => 1.5, Tone::Silence => 3.0 };
            if tone != Tone::Truth { fx("insiders", circle(w, me).len() as f64); p.warnings.push("warn.climate.lie".into()); }
        }
        "climate.quarantine" => {
            let i = ours(w, cmd)?;
            let g = &w.climate.disasters[i];
            let Some((_, catch, _)) = g.strain else { return Err("quarantine only makes sense during an epidemic".into()) };
            let level = cmd.num("level")?.clamp(0.0, 1.0);
            let hygiene = hygiene(w, me);
            fx("spread_before", catch * (1.0 - hygiene) * (1.0 - 0.62 * g.measures));
            fx("spread_after", catch * (1.0 - hygiene) * (1.0 - 0.62 * level));
            p.cost.capital = (8.0 * (level - g.measures)).max(0.0);
            if level > 0.0 { for k in [2u8, 6, 9] { p.losers.push((E::Group(me, k), -0.3 * level, "why.climate.quarantine".into())); } }
        }
        "climate.investigate" => {
            let i = find(w, cmd)?;
            let g = &w.climate.disasters[i];
            if g.country != me { return Err("this disaster struck another country".into()); }
            if g.probed.is_some() { return Err("a commission has already looked into this".into()); }
            if g.spent + g.foreign <= 0.0 && g.dead < 20.0 { return Err("there is nothing to investigate here".into()); }
            fx("money_checked", g.spent + g.foreign);
            p.cost.capital = 4.0;
            p.warnings.push("warn.climate.probe".into());
        }
        "climate.prepare" => {
            let k = kind(cmd.str("kind")?).ok_or("unknown kind of preparation")?;
            let goal = cmd.num("level")?.clamp(0.0, 1.0);
            let r = if k.local() && cmd.params.get("region").is_some_and(|v| !v.is_null()) { Some(region(w, d, cmd)?) } else { None };
            let zones = stat_of(d);
            let list: Vec<&Region> = if k.local() { c.regions.iter().filter(|x| r.is_none_or(|r| x.id == r) && x.occupied_by.is_none()).collect() } else { vec![] };
            let (mut now, mut build, mut keep, mut first, mut months, mut worth) = (0.0, 0.0, 0.0, 0.0, 0.0f64, 0.0);
            let mut add = |l: Level, z: Option<&Zone>, y: f64| {
                let up = (goal - l.level).max(0.0);
                now += l.level * y; worth += y;
                build += up * k.build(z) * y;
                keep += (goal - l.base).max(0.0) * k.upkeep() * y;
                first += bill(&Level { goal, ..l }, k, z, y).0;
                months = months.max(if goal > l.level { up / k.pace() } else { (l.level - goal) / 0.004 });
            };
            if k.local() { for x in &list { add(level(w, me, k, Some(x.id)), Some(&zones[x.id.i()]), x.econ.gdp_y); } } else { add(level(w, me, k, None), None, c.econ.m.gdp); }
            if worth <= 0.0 { return Err("there is nowhere to build this".into()); }
            if (now / worth - goal).abs() < 0.005 { return Err("we are already at this level".into()); }
            fx("level", now / worth);
            fx("level_after", goal);
            fx("total_cost", build);
            fx("yearly_after", keep);
            fx("monthly", first);
            fx("months", months.ceil());
            if k == Kind::Insurance { fx("payouts", 0.75 * goal * c.regions.iter().map(|x| farm(w, crate::stat(ctx.data), x.id)).sum::<f64>() * 0.06); }
            p.cost = Cost { capital: 1.0 + 2.0 * (goal - now / worth).abs(), money: first, covert: 0.0 };
            if goal < now / worth { p.warnings.push("warn.climate.neglect".into()); }
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}
fn handler_risk(c: &Country, d: &GameData) -> bool { c.policy(d.policy("anticorruption")) < 0.45 }
fn tone(cmd: &Command) -> Result<Tone, String> { Ok(match cmd.str("tone")? { "truth" => Tone::Truth, "calm" => Tone::Calm, "silence" => Tone::Silence, _ => return Err("unknown message".into()) }) }
fn circle(w: &World, c: CountryId) -> Vec<PersonId> {
    let p = &w.country(c).politics;
    let mut v: Vec<PersonId> = [Office::Interior, Office::Health, Office::HeadOfGovernment, Office::Defense].into_iter().filter_map(|o| p.holder(o)).filter(|x| *x != p.leader() && w.person(*x).active()).collect();
    v.sort();
    v.dedup();
    v
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let p = preview(w, ctx, cmd)?;
    let d = ctx.data;
    let me = cmd.actor;
    let act = cmd.action.strip_prefix("climate.").unwrap_or("").to_string();
    let label = |g: &Disaster| args! {"disaster" => format!("#disaster.{}", g.kind.id()), "region" => worst(g).map_or(E::Country(g.country), |s| E::Region(s.region))};
    let done = |w: &mut World, i: usize| { let now = w.date; let g = &mut w.climate.disasters[i]; g.acted = g.acted.or(Some(now)); };
    let result = format!("result.climate.{act}");
    let key = format!("cause.climate.{act}");
    match act.as_str() {
        "evacuate" => {
            let r = region(w, d, cmd)?;
            let cause = w.cause(Some(me), &key, args! {"region" => E::Region(r)}, false);
            spend(w, d, None, me, r, p.cost.money, Flow::SocialAid);
            let share = cmd.num("share")?.clamp(0.05, 1.0);
            let date = w.date;
            w.climate.evacuations.retain(|e| e.region != r);
            w.climate.evacuations.push(Evacuation { region: r, share, date, cause });
            let real = share * compliance(w, r);
            for g in w.climate.disasters.iter_mut().filter(|g| g.active() && matches!(g.kind, Flood | Hurricane | Wildfire | Accident)) { if let Some(s) = g.sites.iter_mut().find(|s| s.region == r) { s.evacuated = s.evacuated.max(real); s.displaced = s.displaced.max(s.exposed * real * 0.8); g.acted = g.acted.or(Some(date)); } }
            w.emit(Event::new("climate.evacuation", 30.0).country(me).region(r).cause(cause).args(args! {"region" => E::Region(r), "people" => whole(tidy(p.effects["evacuated"] * 1000.0))}));
            Ok(Outcome { args: args! {"region" => E::Region(r)}, ..Outcome::ok(&result, cause) })
        }
        "army" => {
            let i = ours(w, cmd)?;
            let a = label(&w.climate.disasters[i]);
            let troops = p.effects["troops"];
            let cause = w.cause(Some(me), &key, a.clone(), false);
            let r = worst(&w.climate.disasters[i]).map_or(w.country(me).capital, |s| s.region);
            spend(w, d, None, me, r, p.cost.money, Flow::MilitarySpend);
            w.climate.disasters[i].troops = troops;
            if troops > 0.0 { done(w, i); report(w, i, "climate.army", 26.0, args! {"troops" => whole(tidy(troops * 1000.0)), "disaster" => a["disaster"].clone()}); }
            Ok(Outcome { args: a, ..Outcome::ok(if troops > 0.0 { &result } else { "result.climate.army_back" }, cause) })
        }
        "reserves" => {
            let i = ours(w, cmd)?;
            let weeks = cmd.num("weeks")?.clamp(0.25, 8.0);
            let list = release(w, d, i, weeks);
            let a = label(&w.climate.disasters[i]);
            let cause = w.cause(Some(me), &key, a.clone(), false);
            let sites: Vec<(RegionId, f64)> = w.climate.disasters[i].sites.iter().map(|s| (s.region, s.exposed.max(0.01))).collect();
            let sum: f64 = sites.iter().map(|s| s.1).sum();
            let co = w.country_mut(me);
            for (g, q) in list {
                co.econ.reserves[g] = (co.econ.reserves[g] - q).max(0.0);
                if let Some(b) = co.econ.x.book.stock.get_mut(g) { *b += q; }
                for (r, k) in &sites { if let Some(x) = co.regions.iter_mut().find(|x| x.id == *r) { x.econ.stock[g] += q * k / sum; } }
            }
            w.climate.disasters[i].food += weeks / 4.0;
            done(w, i);
            report(w, i, "climate.reserves", 24.0, a.clone());
            Ok(Outcome { args: a, ..Outcome::ok(&result, cause) })
        }
        "relief" => {
            let i = ours(w, cmd)?;
            let a = label(&w.climate.disasters[i]);
            let cause = w.cause(Some(me), &key, a.clone(), false);
            let r = worst(&w.climate.disasters[i]).map_or(w.country(me).capital, |s| s.region);
            let (got, took) = spend(w, d, Some(i), me, r, p.cost.money, Flow::SocialAid);
            let g = &mut w.climate.disasters[i];
            g.stock += got;
            g.spent += got + took;
            done(w, i);
            report(w, i, "climate.relief", 24.0, args! {"amount" => whole(tidy(p.cost.money)), "disaster" => a["disaster"].clone()});
            Ok(Outcome { args: a, ..Outcome::ok(&result, cause) })
        }
        "rebuild" => {
            let r = region(w, d, cmd)?;
            let total = budget(w, cmd, 0.05)?;
            let months = p.effects["months"];
            let cause = w.cause(Some(me), &key, args! {"region" => E::Region(r)}, false);
            let from = w.climate.disasters.iter().filter(|g| g.country == me && g.site(r).is_some_and(|s| s.damage > 0.0)).map(|g| g.id).max();
            w.climate.repairs.push(Repair { region: r, left: total, monthly: total / months, total, cause, disaster: from, stolen: 0.0 });
            if let Some(i) = from.and_then(|id| w.climate.disasters.iter().position(|g| g.id == id)) { w.climate.disasters[i].spent += total; done(w, i); }
            w.emit(Event::new("climate.rebuilding", 24.0).country(me).region(r).cause(cause).args(args! {"region" => E::Region(r), "amount" => whole(tidy(total))}));
            Ok(Outcome { args: args! {"region" => E::Region(r)}, ..Outcome::ok(&result, cause) })
        }
        "appeal" => {
            let i = ours(w, cmd)?;
            let a = label(&w.climate.disasters[i]);
            let cause = w.cause(Some(me), &key, a.clone(), false);
            w.climate.disasters[i].appeal = Some(w.date);
            done(w, i);
            let how = importance(w, &w.climate.disasters[i]).clamp(30.0, 60.0);
            report(w, i, "climate.appeal", how, a.clone());
            Ok(Outcome { args: a, ..Outcome::ok(&result, cause) })
        }
        "answer" => {
            let i = ours(w, cmd)?;
            let from = cmd.country(d, "country")?;
            let yes = cmd.flag("accept");
            let Some(o) = w.climate.disasters[i].offers.iter_mut().find(|o| o.from == from && o.accepted.is_none()) else { return Err("the offer has expired".into()) };
            o.accepted = Some(yes);
            let amount = o.amount;
            Ok(settle(w, d, i, from, amount, yes))
        }
        "aid" => {
            let i = find(w, cmd)?;
            let to = w.climate.disasters[i].country;
            let date = w.date;
            if w.country(to).controller != Controller::Algorithm {
                w.climate.disasters[i].offers.push(AidOffer { from: me, amount: p.cost.money, accepted: None, date });
                let cause = w.cause(Some(me), "cause.climate.aid", args! {"country" => E::Country(to), "from" => E::Country(me)}, false);
                report(w, i, "climate.offers", 32.0, args! {"n" => 1});
                return Ok(Outcome { args: args! {"country" => E::Country(to)}, ..Outcome::ok("result.climate.aid_offered", cause) });
            }
            let yes = w.diplomacy.score(me, to) > -45.0 || w.country(to).politics.regime.democratic();
            w.climate.disasters[i].offers.push(AidOffer { from: me, amount: p.cost.money, accepted: Some(yes), date });
            Ok(settle(w, d, i, me, p.cost.money, yes))
        }
        "message" => {
            let i = ours(w, cmd)?;
            let t = tone(cmd)?;
            let g = &w.climate.disasters[i];
            let (kind, dead, was) = (g.kind, g.dead, g.tone);
            let a = label(g);
            let cause = w.cause(Some(me), &format!("{key}_{}", t.id()), a.clone(), t != Tone::Truth);
            let date = w.date;
            if t == Tone::Truth {
                let g = &mut w.climate.disasters[i];
                g.tone = Some(t);
                let trust = &mut w.climate.care[me.i()].trust;
                if was.is_some() { *trust = (*trust - 0.12).max(0.05); w.climate.disasters[i].revealed = true; for k in 0..10 { w.impact(E::Group(me, k), -0.12, 0.0, cause); } } else { *trust = (*trust + 0.03).min(1.0); }
                report(w, i, if was.is_some() { "climate.confession" } else { "climate.truth" }, if was.is_some() { 50.0 } else { 22.0 }, a.clone());
            } else {
                w.climate.disasters[i].tone = Some(t);
                let gravity = (0.12 + 0.13 * (1.0 + dead).log10() + if t == Tone::Silence { 0.2 } else { 0.0 }).min(0.95);
                let id = OpId(w.ops.len() as u32);
                let insiders = circle(w, me).into_iter().map(|x| Insider { person: x, version: 0, since: date }).collect();
                w.ops.push(Operation { id, kind: "plan".into(), actor: me, target: E::Country(me), params: json!({"title": format!("#climate.cover.title.{}", kind.id()), "text": format!("#climate.cover.{}", t.id()), "gravity": gravity, "disaster": w.climate.disasters[i].id}), insiders, status: OpStatus::Preparing, started: date, progress: 0.0, budget: 0.0, cause, detected_by: vec![], leak: None, versions: vec![format!("#climate.cover.{}", t.id())], published: None, intercepted: None });
                w.climate.disasters[i].op = Some(id);
                if t == Tone::Calm { report(w, i, "climate.calm", 22.0, a.clone()); }
            }
            Ok(Outcome { args: a, ..Outcome::ok(&format!("{result}_{}", t.id()), cause) })
        }
        "quarantine" => {
            let i = ours(w, cmd)?;
            let level = cmd.num("level")?.clamp(0.0, 1.0);
            let a = label(&w.climate.disasters[i]);
            let cause = w.cause(Some(me), &key, a.clone(), false);
            w.climate.disasters[i].measures = level;
            done(w, i);
            report(w, i, if level > 0.05 { "climate.quarantine" } else { "climate.quarantine_end" }, 38.0, a.clone());
            Ok(Outcome { args: a, ..Outcome::ok(if level > 0.05 { &result } else { "result.climate.quarantine_end" }, cause) })
        }
        "investigate" => {
            let i = find(w, cmd)?;
            let a = label(&w.climate.disasters[i]);
            let cause = w.cause(Some(me), &key, a.clone(), false);
            w.climate.disasters[i].probed = Some(w.date);
            report(w, i, "climate.probe", 28.0, a.clone());
            Ok(Outcome { args: a, ..Outcome::ok(&result, cause) })
        }
        _ => {
            let k = kind(cmd.str("kind")?).ok_or("unknown kind of preparation")?;
            let goal = cmd.num("level")?.clamp(0.0, 1.0);
            let r = if k.local() { region(w, d, cmd).ok() } else { None };
            let what = json!(format!("#choice.prepare.kind.{}", cmd.str("kind")?));
            let cause = w.cause(Some(me), &key, args! {"what" => what.clone()}, false);
            let list: Vec<Option<RegionId>> = if k.local() { match r { Some(r) => vec![Some(r)], None => w.country(me).regions.iter().map(|x| Some(x.id)).collect() } } else { vec![None] };
            for x in list { let l = level_mut(w, me, k, x); l.goal = goal; l.cause = Some(cause); }
            let up = p.effects["level_after"] >= p.effects["level"];
            if up && p.effects["total_cost"] > 1.2e-3 * w.country(me).econ.m.gdp { w.emit(Event::new("climate.prepare", 20.0).country(me).cause(cause).args(args! {"country" => E::Country(me), "what" => what.clone(), "amount" => whole(tidy(p.effects["total_cost"]))})); }
            Ok(Outcome { args: args! {"what" => what}, ..Outcome::ok(if up { &result } else { "result.climate.prepare_less" }, cause) })
        }
    }
}
pub fn settle(w: &mut World, d: &GameData, i: usize, from: CountryId, amount: f64, yes: bool) -> Outcome {
    let to = w.climate.disasters[i].country;
    let a = args! {"from" => E::Country(from), "country" => E::Country(to)};
    let cause = w.cause(Some(if yes { from } else { to }), if yes { "cause.climate.aid" } else { "cause.climate.refusal" }, a.clone(), false);
    if yes {
        let sent = abroad(w, d, i, from, amount);
        let y = w.country(from).econ.m.gdp.max(1e-9);
        warm_up(w, from, to, (2.0 + 3000.0 * sent / y).min(6.0));
        w.impact(E::Country(from), 0.03, 0.0, cause);
        let how = (20.0 + 9000.0 * sent / y).min(34.0);
        let first = w.climate.disasters[i].offers.iter().filter(|o| o.accepted == Some(true)).count() <= 1;
        if first || how > 26.0 { report(w, i, "climate.aid_sent", how, args! {"from" => E::Country(from), "amount" => whole(tidy(ops::fx(w, from, to, sent)))}); }
        Outcome { args: a, ..Outcome::ok("result.climate.aid", cause) }
    } else {
        warm_up(w, from, to, -2.5);
        let how = 34.0;
        report(w, i, "climate.aid_refused", how, args! {"from" => E::Country(from)});
        Outcome { args: a, ..Outcome::ok("result.climate.refused", cause) }
    }
}

pub fn upkeep(w: &mut World) {
    for i in 0..w.climate.disasters.len() {
        let g = &w.climate.disasters[i];
        if !g.active() { continue; }
        let (c, troops, measures, started) = (g.country, g.troops, g.measures, g.started);
        let r = worst(g).map_or(w.country(c).capital, |s| s.region);
        if troops > 0.0 && w.climate.disasters[i].acted.is_some_and(|a| w.date > a) {
            let cost = army_cost(w.country(c), troops);
            let co = w.country_mut(c);
            if let Some(acc) = co.regions.iter().find(|x| x.id == r).and_then(|x| x.econ.small_acc) { let paid = co.econ.ledger.pay(co.econ.gov, acc, cost, Flow::MilitarySpend); book(co, -paid); w.climate.disasters[i].spent += paid; }
            let m = &mut w.country_mut(c).military;
            m.readiness = (m.readiness - 0.03 * (troops * 1000.0 / m.personnel.max(1.0)).min(1.0)).max(0.1);
        }
        if measures > 0.05 {
            let cause = w.climate.disasters[i].cause;
            let long = (w.date.months_since(started) as f64 / 12.0).min(1.0);
            for (k, x) in [(2u8, 1.4), (6, 1.5), (9, 1.0), (0, 0.8), (7, 1.0), (3, 0.6)] { w.impact(E::Group(c, k), -0.07 * measures * x * (0.6 + long), 0.0, cause); }
        }
    }
}
