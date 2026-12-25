use crate::{act::*, air, arsenal, book::*, nuclear, sea, strategic, upkeep};
use ni_core::prelude::*;

const OWN: [&str; 17] = ["wing", "air_tasks", "fleet", "strait", "campaign", "campaign_stop", "order_planes", "order_ships", "stockpile", "shelters", "dispersal", "doctrine", "alert", "escalate", "warheads", "air_defense", "deescalate"];
pub fn owns(a: &str) -> bool { a.strip_prefix("military.").is_some_and(|k| OWN.contains(&k)) }

pub fn list() -> Vec<ActionDef> {
    let ids = |v: Vec<&'static str>| choice(&v);
    let id = || num(0.0, 4.3e9, "id");
    let d = |k: &str, secret: bool, p| action(&format!("military.{k}"), "defense", secret, p);
    let tasks: Vec<&str> = Sortie::ALL.iter().map(|x| x.id()).chain(["staff"]).collect();
    let share = |most: f64| param("share", num(0.0001, most, "gdp"));
    vec![
        d("wing", true, vec![param("wing", id()), param("task", ids(tasks.clone())), optional("region", ParamKind::Region)]),
        d("air_tasks", true, vec![param("craft", ids(Craft::ALL.iter().map(|x| x.id()).collect())), param("task", ids(tasks))]),
        d("fleet", true, vec![param("fleet", id()), param("mission", ids(SeaTask::ALL.iter().map(|x| x.id()).chain(["staff"]).collect())), optional("sea", num(0.0, 500.0, "id"))]),
        d("strait", false, vec![param("strait", ParamKind::Text), param("mode", ids(Passage::ALL.iter().map(|x| x.id()).collect()))]),
        d("campaign", false, vec![param("country", ParamKind::Country), param("target", ids(Target::ALL.iter().map(|x| x.id()).collect())), param("effort", num(0.05, 1.0, "share")), optional("firm", ParamKind::Entity { kinds: vec!["firm".into()] })]),
        d("campaign_stop", false, vec![param("campaign", id())]),
        d("order_planes", false, vec![param("craft", ids(Craft::ALL.iter().map(|x| x.id()).collect())), param("n", num(1.0, 200.0, "id"))]),
        d("order_ships", false, vec![param("ship", ids(Ship::ALL.iter().map(|x| x.id()).collect())), param("n", num(1.0, 20.0, "id"))]),
        d("stockpile", false, vec![param("store", ids(Store::ALL.iter().map(|x| x.id()).collect())), share(0.01)]),
        d("shelters", false, vec![share(0.01)]),
        d("dispersal", true, vec![param("on", ParamKind::Bool)]),
        d("air_defense", false, vec![share(0.01)]),
        d("doctrine", false, vec![param("doctrine", ids(Doctrine::ALL.iter().map(|x| x.id()).collect()))]),
        d("alert", false, vec![param("level", num(0.0, 3.0, "id"))]),
        d("escalate", false, vec![param("country", ParamKind::Country), param("rung", ids(Rung::ALL[1..].iter().map(|x| x.id()).collect())), optional("region", ParamKind::Region)]),
        d("deescalate", false, vec![param("country", ParamKind::Country)]),
        d("warheads", true, vec![share(0.005)]),
    ]
}

fn wing(c: &Country, cmd: &Command) -> Result<usize, String> { let id = cmd.num("wing")? as u32; c.forces.wings.iter().position(|x| x.id == id).ok_or("there is no such air unit".into()) }
fn fleet(c: &Country, cmd: &Command) -> Result<usize, String> { let id = cmd.num("fleet")? as u32; c.forces.fleets.iter().position(|x| x.id == id).ok_or("there is no such naval group".into()) }
fn craft(cmd: &Command) -> Result<Craft, String> { Craft::parse(cmd.str("craft")?).ok_or("unknown type of aircraft".into()) }
fn task(cmd: &Command) -> Result<Option<Sortie>, String> { let t = cmd.str("task")?; if t == "staff" { Ok(None) } else { Sortie::parse(t).map(Some).ok_or("unknown air task".into()) } }
pub fn fits(c: Craft, t: Sortie) -> bool {
    use {Craft::*, Sortie::*};
    match t { Rest => true, Cover => c == Fighter, Support => matches!(c, Craft::Strike | Bomber | Drone | Helicopter | Fighter), Interdict => matches!(c, Craft::Strike | Bomber | Drone | Fighter), Suppress => matches!(c, Craft::Strike | Bomber | Drone | Fighter), Recon => matches!(c, Scout | Drone), Strategic => matches!(c, Craft::Strike | Bomber), Naval => matches!(c, Craft::Strike | Bomber | Scout | Helicopter | Fighter), Lift => matches!(c, Craft::Transport | Tanker | Helicopter) }
}
fn target(w: &World, ctx: &Ctx, cmd: &Command) -> Result<(usize, CountryId), String> {
    let t = cmd.country(ctx.data, "country")?;
    fights(w, cmd.actor).find(|(_, x)| side_of(x, t).is_some() && side_of(x, t) != side_of(x, cmd.actor)).map(|(i, _)| (i, t)).ok_or("we are not at war with this country".into())
}
fn local(c: &Country, usd_m: f64) -> f64 { usd_m * c.econ.m.fx }
fn round(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
fn munitions(c: &Country, b: &Book, i: usize, money: f64) -> f64 { money / c.econ.m.fx.max(1e-9) * 0.9 / b.kit.stores[i].price }
fn shelter(c: &Country, money: f64) -> f64 { let usd = money / c.econ.m.fx.max(1e-9); c.forces.shelter + (0.95 - c.forces.shelter) * (1.0 - (-usd / (25.0 * c.population().max(100.0) / 1000.0)).exp()) }
fn launchers(c: &Country, money: f64) -> f64 { money / c.econ.m.fx.max(1e-9) / 34.0 }

pub fn preview(w: &World, ctx: &Ctx, b: &Book, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let gdp = c.econ.m.gdp;
    let mut p = Preview::default();
    let mut cost = |capital: f64, money: f64| p.cost = Cost { capital, money, covert: 0.0 };
    match cmd.action.trim_start_matches("military.") {
        "wing" => {
            let i = wing(c, cmd)?;
            let x = &c.forces.wings[i];
            if let Some(t) = task(cmd)? { if !fits(x.craft, t) { return Err("these aircraft are not suited to that task".into()); } }
            if cmd.params.get("region").is_some_and(|v| !v.is_null()) { let r = region(w, ctx, cmd)?; if !air::fields(w, cmd.actor, x.war.map(|i| i as usize)).contains(&r) { return Err("we cannot base there: we need our own territory, an alliance or basing rights".into()); } }
            cost(0.2, 0.0);
        }
        "air_tasks" => { let k = craft(cmd)?; if let Some(t) = task(cmd)? { if !fits(k, t) { return Err("these aircraft are not suited to that task".into()); } } if !c.forces.wings.iter().any(|x| x.craft == k) { return Err("we have no such aircraft".into()); } cost(0.5, 0.0); }
        "fleet" => {
            let i = fleet(c, cmd)?;
            let m = cmd.str("mission")?;
            if m != "staff" && SeaTask::parse(m).is_none() { return Err("unknown naval task".into()); }
            if !matches!(m, "staff" | "port") {
                let z = w.network.regions + cmd.num("sea").map_err(|_| "choose a sea area")? as u16;
                if !sea::ways(w, b, cmd.actor, &c.forces.fleets[i]).contains(&z) { return Err("this group cannot reach those waters: the sea route is closed or the ships are coastal".into()); }
            }
            cost(0.5, 0.0);
        }
        "strait" => {
            let s = b.kit.straits.iter().find(|s| Ok(s.id.as_str()) == cmd.str("strait")).ok_or("unknown strait or canal")?;
            if !s.keys.contains(&cmd.actor) { return Err("we do not border this strait".into()); }
            let m = Passage::parse(cmd.str("mode")?).ok_or("unknown mode")?;
            let now = w.warfare.gates.iter().find(|g| g.id == s.id);
            if now.is_some_and(|g| g.by != cmd.actor && m == Passage::Open) { return Err("another country has closed the strait".into()); }
            if now.map_or(Passage::Open, |g| g.mode) == m { return Err("this state is already in force".into()); }
            if m == Passage::Closed { p.warnings.push("warn.strait_closed".into()); }
            cost(match m { Passage::Closed => 14.0, Passage::Warships => 4.0, Passage::Open => 2.0 }, 0.0);
        }
        "campaign" => {
            let (i, t) = target(w, ctx, cmd)?;
            let k = Target::parse(cmd.str("target")?).ok_or("unknown type of target")?;
            let effort = cmd.num("effort")?.clamp(0.05, 1.0);
            if w.warfare.campaigns.iter().filter(|q| q.by == cmd.actor && q.target != k).count() >= strategic::MOST { return Err("we are already running three strike campaigns: end one of them first".into()); }
            if cmd.params.get("firm").is_some_and(|v| !v.is_null()) && !matches!(cmd.entity("firm"), Ok(EntityRef::Firm(f)) if w.country(t).firms.iter().any(|x| x.id == f && !x.bankrupt)) { return Err("this is not an operating enemy company".into()); }
            let v = strategic::volley(w, b, i, cmd.actor, t, effort);
            let h = strategic::defend(w, b, t, &v);
            let x = strategic::share(w.country(t), k, h.load);
            for (key, y) in [("shots", (v.shots[0] + v.shots[1] + v.shots[2]).round()), ("planes", v.planes.round()), ("stopped", if h.fired > 0.0 { round(h.stopped / h.fired) } else { 0.0 }), ("strike_damage", round(x)), ("civilian", (h.load * b.kit.targets[k.i()].civil * 1.6 * (1.0 - 0.7 * w.country(t).forces.shelter)).round())] { p.effects.insert(key.into(), y); }
            if x < 0.003 { p.warnings.push("warn.out_of_reach".into()); }
            if k == Target::Cities { p.warnings.push("warn.war_crime".into()); }
            if nuclear::fear(w, cmd.actor, t) > 0.4 && matches!(k, Target::Command | Target::Cities) { p.warnings.push("warn.nuclear_risk".into()); }
            cost(match k { Target::Cities => 12.0, Target::Energy | Target::Firms => 5.0, _ => 3.0 }, 0.0);
        }
        "campaign_stop" => { let id = cmd.num("campaign")? as u32; if !w.warfare.campaigns.iter().any(|q| q.id == id && q.by == cmd.actor) { return Err("we are not running such a campaign".into()); } }
        "order_planes" => {
            let k = craft(cmd)?;
            let n = cmd.num("n")?.clamp(1.0, 200.0).round();
            if !c.forces.wings.iter().any(|x| x.craft == k) && k == Craft::Bomber { return Err("we have no industry able to build strategic bombers".into()); }
            p.effects.insert("delivery".into(), 14.0);
            cost(2.0, local(c, n * b.kit.roles[k.i()].price));
        }
        "order_ships" => {
            let k = Ship::parse(cmd.str("ship")?).ok_or("unknown type of ship")?;
            let n = cmd.num("n")?.clamp(1.0, 20.0).round();
            if !c.regions.iter().any(|r| r.coastal && r.occupied_by.is_none()) { return Err("we have no port where the ships could be based".into()); }
            if k == Ship::NuclearSub && !c.tech.has("nuclear_submarine") { return Err("we have not mastered nuclear propulsion for submarines".into()); }
            p.effects.insert("delivery".into(), b.kit.ships[k.i()].build as f64);
            cost(3.0, local(c, n * b.kit.ships[k.i()].price));
        }
        "stockpile" => {
            let k = Store::parse(cmd.str("store")?).ok_or("unknown type of weapon")?;
            let s = &b.kit.stores[k.i()];
            if c.tech.year(&s.field) < s.year - 10.0 { return Err("we do not have the technology to produce this weapon".into()); }
            let money = cmd.num("share")?.clamp(0.0001, 0.01) * gdp;
            p.effects.insert("n".into(), munitions(c, b, k.i(), money).round());
            cost(1.0, money);
        }
        "shelters" => { let money = cmd.num("share")?.clamp(0.0001, 0.01) * gdp; p.effects.insert("shelter".into(), round(shelter(c, money))); cost(1.0, money); }
        "air_defense" => { let money = cmd.num("share")?.clamp(0.0001, 0.01) * gdp; p.effects.insert("launchers".into(), launchers(c, money).round()); cost(1.0, money); }
        "dispersal" => { if cmd.flag("on") == c.forces.dispersed { return Err("this state is already in force".into()); } cost(2.0, 0.0); }
        "doctrine" => {
            let d = Doctrine::parse(cmd.str("doctrine")?).ok_or("unknown doctrine")?;
            if c.military.nukes == 0 { return Err("we have no nuclear weapons".into()); }
            if c.forces.arsenal.doctrine == d { return Err("this doctrine is already in force".into()); }
            if d == Doctrine::Warning { p.warnings.push("warn.launch_on_warning".into()); }
            cost(10.0, 0.0);
        }
        "alert" => {
            if c.military.nukes == 0 { return Err("we have no nuclear weapons".into()); }
            let n = cmd.num("level")?.clamp(0.0, 3.0) as u8;
            if n == c.forces.arsenal.alert { return Err("this alert level is already in force".into()); }
            if n >= 2 { p.warnings.push("warn.nuclear_alert".into()); }
            cost(if n > c.forces.arsenal.alert { 6.0 } else { 1.0 }, 0.00005 * n as f64 * gdp);
        }
        "escalate" => {
            let (i, t) = target(w, ctx, cmd)?;
            if c.military.nukes == 0 { return Err("we have no nuclear weapons".into()); }
            let r = Rung::parse(cmd.str("rung")?).ok_or("unknown rung")?;
            let now = w.warfare.ladders.iter().find(|l| l.war == i as u32 && l.who == cmd.actor).map_or(Rung::Calm, |l| l.rung);
            if r < now { return Err("we are already past this rung: use de-escalation".into()); }
            if r == now && r < Rung::Tactical { return Err("we are already on this rung".into()); }
            if r.i() > now.i() + 2 { return Err("we cannot skip that many rungs at once".into()); }
            p.effects.insert("retaliation".into(), round(nuclear::fear(w, cmd.actor, t)));
            p.effects.insert("warheads_expected".into(), nuclear::survival(w, t, cmd.actor).delivered.round());
            if r >= Rung::Tactical { p.warnings.push("warn.nuclear_war".into()); p.success = Some(c.military.nuke_reliability); } else { p.warnings.push("warn.nuclear_risk".into()); }
            cost([0.0, 5.0, 8.0, 18.0, 40.0, 50.0, 50.0][r.i()], 0.0);
        }
        "deescalate" => { let (i, _) = target(w, ctx, cmd)?; if w.warfare.ladders.iter().find(|l| l.war == i as u32 && l.who == cmd.actor).is_none_or(|l| l.rung == Rung::Calm) { return Err("there is nothing to step down from".into()); } cost(2.0, 0.0); }
        "warheads" => { if c.military.nukes == 0 { return Err("we have no nuclear weapons".into()); } let money = cmd.num("share")?.clamp(0.0001, 0.005) * gdp; p.effects.insert("n".into(), (money / c.econ.m.fx.max(1e-9) / 45.0).round()); p.warnings.push("warn.arms_race".into()); cost(6.0, money); }
        a => return Err(format!("unknown action {a}")),
    }
    Ok(p)
}

pub fn apply(w: &mut World, ctx: &Ctx, b: &Book, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let cost = preview(w, ctx, b, cmd)?.cost;
    let what = cmd.action.trim_start_matches("military.").to_string();
    let open = matches!(what.as_str(), "strait" | "campaign" | "doctrine" | "alert" | "escalate" | "deescalate");
    let cause = match what.as_str() {
        "escalate" => w.cause(Some(me), "cause.military.escalate", args! {"country" => cref(me), "rung" => format!("#rung.{}", cmd.str("rung")?)}, false),
        _ => w.cause(Some(me), &format!("cause.military.{what}"), args! {"country" => cref(me)}, !open),
    };
    let mut out = Outcome::ok(&format!("result.military.{what}"), cause);
    let today = w.date;
    match what.as_str() {
        "wing" => {
            let (i, t) = (wing(w.country(me), cmd)?, task(cmd)?);
            let r = region(w, ctx, cmd).ok();
            let x = &mut w.country_mut(me).forces.wings[i];
            x.manual = t.is_some();
            if let Some(t) = t { x.task = t; }
            if let Some(r) = r { x.base = r; x.manual = true; }
        }
        "air_tasks" => { let (k, t) = (craft(cmd)?, task(cmd)?); let mut n = 0; for x in w.country_mut(me).forces.wings.iter_mut().filter(|x| x.craft == k) { x.manual = t.is_some(); if let Some(t) = t { x.task = t; } n += 1; } out.data = json!({"wings": n}); }
        "fleet" => {
            let i = fleet(w.country(me), cmd)?;
            let m = SeaTask::parse(cmd.str("mission")?);
            let z = cmd.num("sea").ok().map(|x| x as u16 + w.network.regions);
            let f = &mut w.country_mut(me).forces.fleets[i];
            f.manual = m.is_some();
            if let Some(m) = m { f.mission = m; f.sea = if m == SeaTask::Port { None } else { z }; }
        }
        "strait" => {
            let (id, m) = (cmd.str("strait")?.to_string(), Passage::parse(cmd.str("mode")?).unwrap_or_default());
            w.warfare.gates.retain(|g| g.id != id);
            if m != Passage::Open { w.warfare.gates.push(Gate { id: id.clone(), by: me, mode: m, since: today, cause }); }
            if m == Passage::Closed { for x in w.country_ids().collect::<Vec<_>>() { if x != me { w.diplomacy.add_score(x, me, -9.0); } } }
            w.emit(Event::new(match m { Passage::Open => "military.strait_open", Passage::Warships => "military.strait_warships", Passage::Closed => "military.strait_closed" }, match m { Passage::Closed => 80.0, _ => 46.0 }).country(me).cause(cause).args(args! {"country" => cref(me), "strait" => format!("#strait.{id}"), "how" => "#strait.lifted"}));
        }
        "campaign" => {
            let (i, t) = target(w, ctx, cmd)?;
            let k = Target::parse(cmd.str("target")?).ok_or("unknown type of target")?;
            let effort = cmd.num("effort")?.clamp(0.05, 1.0);
            let firm = match cmd.entity("firm") { Ok(EntityRef::Firm(f)) => Some(f), _ => None };
            if let Some(q) = w.warfare.campaigns.iter_mut().find(|q| q.by == me && q.war == i as u32 && q.target == k) { q.effort = effort; q.manual = true; q.firm = firm; q.foe = t; out.data = json!({"campaign": q.id}); }
            else { w.warfare.campaigns.retain(|q| !(q.by == me && !q.manual && q.war == i as u32)); let id = strategic::start(w, i, me, t, k, firm, effort, true, cause); out.data = json!({"campaign": id}); }
        }
        "campaign_stop" => { let id = cmd.num("campaign")? as u32; w.warfare.campaigns.retain(|q| q.id != id); }
        "order_planes" | "order_ships" => {
            let naval = what == "order_ships";
            let (kind, late) = if naval { let k = Ship::parse(cmd.str("ship")?).unwrap_or_default().i(); (k, b.kit.ships[k].build) } else { (craft(cmd)?.i(), 14) };
            let paid = spend(w.country_mut(me), cost.money) / cost.money.max(1e-9);
            let n = cmd.num("n")?.clamp(1.0, 200.0).round() * paid;
            if n >= 0.5 { w.country_mut(me).forces.yard.push(Build { naval, kind: kind as u8, n: n.round().max(1.0), due: today.plus(late) }); }
            out.data = json!({"n": n.round(), "months": late});
        }
        "stockpile" => { let k = Store::parse(cmd.str("store")?).unwrap_or_default().i(); let paid = spend(w.country_mut(me), cost.money); let c = w.country_mut(me); let n = munitions(c, b, k, paid); c.forces.stores[k] += n; out.data = json!({"n": n.round()}); }
        "shelters" => { let paid = spend(w.country_mut(me), cost.money); let c = w.country_mut(me); c.forces.shelter = shelter(c, paid); }
        "air_defense" => {
            let paid = spend(w.country_mut(me), cost.money);
            let c = w.country_mut(me);
            let (n, year) = (launchers(c, paid), c.tech.year("missiles"));
            upkeep::store(&mut c.forces, 4, n, year);
            let need: f64 = c.forces.units.iter().map(|u| (u.need[4] * 1.5 - u.gear[4]).max(0.0)).sum();
            let k = (c.forces.stock[4] / need.max(1e-9)).min(1.0);
            let from = c.forces.stock_year[4];
            for u in &mut c.forces.units { let q = (u.need[4] * 1.5 - u.gear[4]).max(0.0) * k; if q > 0.0 { u.year[4] = (u.year[4] * u.gear[4] + from * q) / (u.gear[4] + q); u.gear[4] += q; } }
            c.forces.stock[4] -= need * k;
            out.data = json!({"n": n.round()});
        }
        "dispersal" => w.country_mut(me).forces.dispersed = cmd.flag("on"),
        "doctrine" => {
            let d = Doctrine::parse(cmd.str("doctrine")?).unwrap_or_default();
            let a = &mut w.country_mut(me).forces.arsenal;
            a.doctrine = d;
            a.chosen = true;
            for x in w.country_ids().collect::<Vec<_>>() { if x != me { w.diplomacy.add_score(x, me, match d { Doctrine::NoFirstUse => 3.0, Doctrine::Retaliation => 0.0, _ => -4.0 }); } }
            w.emit(Event::new("military.doctrine", 62.0).country(me).cause(cause).args(args! {"country" => cref(me), "doctrine" => format!("#doctrine.{}", d.id())}));
        }
        "alert" => {
            let n = cmd.num("level")?.clamp(0.0, 3.0) as u8;
            let was = w.country(me).forces.arsenal.alert;
            spend(w.country_mut(me), cost.money);
            w.country_mut(me).forces.arsenal.alert = n;
            if n >= 2 && n > was { for x in w.country_ids().collect::<Vec<_>>() { if x != me { w.diplomacy.add_score(x, me, -4.0); } } }
            if n >= 2 || was >= 2 { w.emit(Event::new("military.nuclear_alert", if n > was { 72.0 } else { 44.0 }).country(me).cause(cause).args(args! {"country" => cref(me), "level" => n})); }
        }
        "escalate" => {
            let (i, t) = target(w, ctx, cmd)?;
            let rung = Rung::parse(cmd.str("rung")?).ok_or("unknown rung")?;
            let at = if cmd.params.get("region").is_some_and(|v| !v.is_null()) { let r = region(w, ctx, cmd)?; if w.region_loc[r.i()].0 != t { return Err("choose an enemy region".into()); } Some(r) } else { None };
            let k = match w.warfare.ladders.iter().position(|l| l.war == i as u32 && l.who == me) { Some(k) => k, None => { w.warfare.ladders.push(Ladder { war: i as u32, who: me, foe: t, since: today, ..Default::default() }); w.warfare.ladders.len() - 1 } };
            w.warfare.ladders[k].foe = t;
            let ok = nuclear::climb(w, ctx, b, k, rung, at, Some(cause));
            out.data = json!({"accepted": ok});
        }
        "deescalate" => {
            let (i, t) = target(w, ctx, cmd)?;
            if let Some(l) = w.warfare.ladders.iter_mut().find(|l| l.war == i as u32 && l.who == me) { l.rung = Rung::ALL[l.rung.i().saturating_sub(2)]; l.since = today; l.steps.push((today, l.rung)); }
            let a = &mut w.country_mut(me).forces.arsenal;
            a.alert = a.alert.saturating_sub(1);
            w.diplomacy.add_score(me, t, 4.0);
            w.emit(Event::new("military.deescalation", 58.0).country(me).country(t).cause(cause).args(args! {"country" => cref(me), "foe" => cref(t)}));
        }
        _ => { let paid = spend(w.country_mut(me), cost.money); let c = w.country_mut(me); let usd = paid / c.econ.m.fx.max(1e-9); c.forces.arsenal.work += usd / 45.0; }
    }
    Ok(out)
}

pub fn candidates(w: &World, ctx: &Ctx, b: &Book, me: CountryId) -> Vec<Candidate> {
    let c = w.country(me);
    if !c.forces.armed { return vec![]; }
    let mut out = vec![];
    let mut add = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("military.{action}"), params, key: format!("option.military.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let f = &c.forces;
    let fear = w.country_ids().map(|x| w.diplomacy.threat(me, x)).fold(0.0, f64::max);
    let hawk = nuclear::temper(w, me);
    let war: Vec<(usize, CountryId, usize)> = fights(w, me).map(|(i, x)| { let s = side_of(x, me).unwrap_or(0); (i, members(x, 1 - s)[0], s) }).collect();
    let aim = arsenal::aim(b, c);
    if let Some((i, foe, s)) = war.first().copied() {
        if f.stores[4] < 0.45 * aim[4] { add("stockpile", json!({"store": "interceptors", "share": 0.001}), "interceptors", args! {}, &[("security", 0.5)]); }
        if f.stores[0] + f.stores[1] < 0.3 * (aim[0] + aim[1]) { add("stockpile", json!({"store": "cruise", "share": 0.0008}), "missiles", args! {}, &[("security", 0.35), ("power", 0.1)]); }
        let hit = w.warfare.campaigns.iter().filter(|q| q.foe == me).map(|q| q.damage).fold(0.0, f64::max);
        if hit > 0.01 && f.shelter < 0.6 { add("shelters", json!({"share": 0.0006}), "shelters", args! {}, &[("stability", 0.3), ("survival", 0.25)]); }
        if hit > 0.015 { add("air_defense", json!({"share": 0.001}), "air_defense", args! {}, &[("security", 0.3 + 4.0 * hit.min(0.1)), ("survival", 0.1)]); }
        if hit > 0.01 && !f.dispersed { add("dispersal", json!({"on": true}), "dispersal", args! {}, &[("security", 0.4)]); }
        let losing = (if s == 0 { -w.wars[i].score } else { w.wars[i].score }) / 100.0;
        for q in b.kit.straits.iter().filter(|q| q.keys.contains(&me)) {
            if w.warfare.gates.iter().any(|g| g.id == q.id) { continue; }
            let weak = w.country(foe).military.strength() > 1.5 * c.military.strength();
            let held = w.warfare.waters.iter().find(|z| z.war == i as u32 && q.seas.contains(&z.sea)).map_or(0.5, |z| z.control[s]);
            if weak && hawk > 0.45 && held > 0.3 { add("strait", json!({"strait": q.id, "mode": "closed"}), "strait_closed", args! {"strait" => format!("#strait.{}", q.id)}, &[("security", 0.35 + 0.3 * losing), ("power", 0.3 * hawk), ("growth", -0.5)]); }
        }
        if c.controller != Controller::Algorithm {
            if let Some(l) = w.warfare.ladders.iter().find(|l| l.war == i as u32 && l.who == me) {
                if l.want > l.rung { let r = Rung::ALL[l.rung.i() + 1]; add("escalate", json!({"country": w.country(foe).iso3, "rung": r.id()}), "escalate", args! {"rung" => format!("#rung.{}", r.id())}, &[("survival", 0.3 + 0.5 * l.pressure), ("security", 0.2)]); }
                if l.rung > Rung::Calm { add("deescalate", json!({"country": w.country(foe).iso3}), "deescalate", args! {}, &[("security", 0.2), ("survival", 0.2)]); }
            }
        }
    } else {
        if f.dispersed { add("dispersal", json!({"on": false}), "concentrate", args! {}, &[("growth", 0.1)]); }
        for g in w.warfare.gates.iter().filter(|g| g.by == me && g.mode == Passage::Closed) { add("strait", json!({"strait": g.id, "mode": "open"}), "strait_open", args! {"strait" => format!("#strait.{}", g.id)}, &[("growth", 0.07 * f64::from(w.date.months_since(g.since))), ("security", -0.25 * fear.min(1.0))]); }
        if fear > 0.4 && f.yard.len() < 3 && c.econ.x.funding > 0.95 {
            let n = |k: Craft| f.wings.iter().filter(|x| x.craft == k).map(|x| x.full).sum::<f64>();
            let price = |k: Craft| b.kit.roles[k.i()].price * c.econ.m.fx;
            let most = 0.0012 * c.econ.m.gdp;
            let k = if n(Craft::Drone) < 0.4 * n(Craft::Fighter) && c.tech.has("combat_drone") { Craft::Drone } else { Craft::Fighter };
            let q = (most / price(k)).floor().min(40.0);
            if q >= 1.0 { add("order_planes", json!({"craft": k.id(), "n": q}), "order_planes", args! {"craft" => format!("#craft.{}", k.id())}, &[("security", 0.35 * fear), ("power", 0.12)]); }
            if f.fleets.iter().any(|x| x.ships[3] > 0.5) { let q = (0.0016 * c.econ.m.gdp / (b.kit.ships[3].price * c.econ.m.fx)).floor().min(4.0); if q >= 1.0 { add("order_ships", json!({"ship": "escort", "n": q}), "order_ships", args! {}, &[("security", 0.25 * fear), ("power", 0.14)]); } }
        }
    }
    let _ = ctx;
    out
}
