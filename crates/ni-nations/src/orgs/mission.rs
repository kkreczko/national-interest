use super::*;

const COST: f64 = 0.0022;
const REFUND: f64 = 0.0014;
fn fighting(w: &World, m: &Mission) -> bool { w.wars.iter().any(|x| x.until.is_none() && match m.other { Some(o) => x.attackers.contains(&o) && x.defenders.contains(&m.host) || x.attackers.contains(&m.host) && x.defenders.contains(&o), None => x.attackers[0] == m.host || x.defenders[0] == m.host }) }
pub fn send(w: &mut World, host: CountryId, other: Option<CountryId>, gravity: f64, cause: CauseId) {
    let id = fresh(w);
    let people = w.country(host).population() / 10_000.0;
    let wanted = ((3000.0 + 14_000.0 * gravity) * people.sqrt().clamp(0.3, 2.0) / 500.0).round() * 500.0;
    let now = w.date;
    let m = Mission { id, host, other, since: now, review: now.plus(12), wanted, cause: Some(cause), ..Default::default() };
    let waits = fighting(w, &m);
    w.orgs.missions.push(m);
    if waits { w.emit(Event::new("mission_waiting", 50.0).country(host).cause(cause).args(args! {"to" => cref(host), "n" => wanted as i64})); } else { deploy(w, w.orgs.missions.len() - 1); }
}
fn deploy(w: &mut World, i: usize) {
    let m = w.orgs.missions[i].clone();
    let mut list: Vec<(f64, CountryId, f64)> = members(w, "un").into_iter().filter(|c| *c != m.host && Some(*c) != m.other && !answers_himself(w, *c) && !w.orgs.permanent.contains(c) && wars_of(w, *c).next().is_none()).filter_map(|c| {
        let s = w.diplomacy.score(c, m.host).min(m.other.map_or(100.0, |o| w.diplomacy.score(c, o)));
        let men = w.country(c).military.personnel;
        if s < -20.0 || men < 6000.0 { return None; }
        let busy = w.orgs.missions.iter().filter(|x| x.ended.is_none() && x.troops.iter().any(|t| t.0 == c)).count() as f64;
        let poor = (12_000.0 - gdp_usd(w, c) * 1000.0 / w.country(c).population().max(1.0)).max(0.0) / 12_000.0;
        Some((0.6 * poor + 0.2 * (men / 1e5).min(1.0) + 0.3 * s / 100.0 - 0.15 * busy - w.orgs.isolated(c), c, (men * 0.03).min(m.wanted / 5.0)))
    }).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut left = m.wanted - m.strength();
    let mut troops = m.troops.clone();
    for (_, c, n) in list.into_iter().take(9) { if left < 100.0 { break; } let n = n.min(left).round(); troops.push((c, n)); left -= n; }
    let mut e = Event::new("mission_sent", 55.0).country(m.host).args(args! {"to" => cref(m.host), "n" => troops.iter().map(|t| t.1).sum::<f64>().round() as i64, "count" => troops.len()});
    if let Some(c) = m.cause { e = e.cause(c); }
    for t in &troops { e = e.country(t.0); }
    w.orgs.missions[i].troops = troops;
    w.emit(e);
}
pub fn power(w: &World, m: &Mission) -> f64 { (m.strength() / m.wanted.max(1.0)).min(1.0) * (0.6 + 0.5 * head_skill(w, "un", Skill::Diplomacy)).min(1.0) * if w.orgs.treasury < 50.0 { 0.6 } else { 1.0 } }

pub fn month(w: &mut World, _ctx: &Ctx) {
    let now = w.date;
    for i in 0..w.orgs.missions.len() {
        let m = w.orgs.missions[i].clone();
        if m.ended.is_some() { continue; }
        let war = fighting(w, &m);
        if m.troops.is_empty() { if !war { deploy(w, i); } else if now.months_since(m.since) > 36 { end(w, i, "never"); } continue; }
        let r = power(w, &m);
        let mood = agenda::unrest(w.country(m.host));
        let host = w.country_mut(m.host);
        let before = host.unrest();
        for x in &mut host.regions { x.unrest *= 1.0 - 0.045 * r; }
        host.blame_unrest("why.unrest.peacekeepers", before, None);
        if let Some(o) = m.other {
            if w.diplomacy.score(m.host, o) < -15.0 && !war { shift(w, m.host, o, 0.5 * r, 0.7); }
            for (a, b) in [(m.host, o), (o, m.host)] { *w.diplomacy.threat_mut(a, b) *= 1.0 - 0.06 * r; }
        }
        for (c, n) in &m.troops {
            let local = w.country(*c).econ.m.fx.max(1e-9);
            transfer(w, *c, m.host, n * COST * local);
            let back = (n * REFUND).min(w.orgs.treasury.max(0.0));
            w.orgs.treasury -= back;
            receive(w, *c, back);
        }
        let dead = m.strength() * 0.000_012 * (1.0 + 10.0 * mood + if war { 30.0 } else { 0.0 });
        let total = m.dead + dead;
        w.orgs.missions[i].dead = total;
        for (c, n) in &m.troops { let k = dead * n / m.strength().max(1.0); let x = &mut w.country_mut(*c).military; x.personnel = (x.personnel - k).max(100.0); }
        if (total / 60.0).floor() > (m.dead / 60.0).floor() {
            let cause = w.cause(None, "cause.mission", args! {"to" => cref(m.host)}, false);
            let mut e = Event::new("mission_losses", 48.0).country(m.host).cause(cause).args(args! {"to" => cref(m.host), "n" => total.round() as i64});
            for (c, _) in &m.troops { e = e.country(*c); w.impact(cref(*c), -0.04, 0.0, cause); }
            w.emit(e);
            let tired: Vec<CountryId> = m.troops.iter().map(|t| t.0).filter(|c| !answers_himself(w, *c) && w.country(*c).politics.regime.democratic() && w.country(*c).politics.approval < 0.4).take(1).collect();
            if war || !tired.is_empty() { w.orgs.missions[i].troops.retain(|t| !tired.contains(&t.0)); }
        }
        let quiet = !war && mood < 0.35 && m.other.is_none_or(|o| w.diplomacy.score(m.host, o) > -35.0) && !w.country(m.host).regions.iter().any(|r| r.occupied_by.is_some());
        w.orgs.missions[i].calm = if quiet { m.calm + 1 } else { 0 };
        if now >= m.review {
            w.orgs.missions[i].review = now.plus(12);
            if m.calm >= 36 { end(w, i, "peace"); } else if m.strength() < 0.5 * m.wanted { deploy(w, i); }
        }
    }
    w.orgs.missions.retain(|m| m.ended.is_none_or(|e| now.months_since(e) < 60));
}
fn end(w: &mut World, i: usize, fate: &str) {
    let now = w.date;
    let m = &mut w.orgs.missions[i];
    m.ended = Some(now);
    m.fate = fate.into();
    let host = m.host;
    let cause = w.cause(None, "cause.mission", args! {"to" => cref(host)}, false);
    if fate == "peace" { standing_loss(w, host, -0.03); }
    w.emit(Event::new("mission_ended", 46.0).country(host).cause(cause).args(args! {"to" => cref(host), "why" => format!("#mission.{fate}")}));
}
pub fn receive(w: &mut World, c: CountryId, usd: f64) {
    let e = &mut w.country_mut(c).econ;
    let (gov, fx, rate) = (e.gov, e.fx_dealer, e.m.fx);
    e.ledger.pay(fx, gov, usd * rate, Flow::ForeignAid);
}

fn find(w: &World, cmd: &Command) -> Result<usize, String> { let id = cmd.num("mission")? as u32; w.orgs.missions.iter().position(|m| m.id == id && m.ended.is_none()).ok_or("this mission has already ended".into()) }
pub fn preview(w: &World, cmd: &Command) -> Result<Preview, String> {
    let m = &w.orgs.missions[find(w, cmd)?];
    let me = cmd.actor;
    if !w.orgs.member("un", me) { return Err("we are not a member of this organisation".into()); }
    if m.host == me || m.other == Some(me) { return Err("a party to the conflict cannot send peacekeepers".into()); }
    let c = w.country(me);
    let n = cmd.num("troops")?.clamp(0.0, 0.1 * c.military.personnel);
    let have = m.troops.iter().find(|t| t.0 == me).map_or(0.0, |t| t.1);
    if n < 1.0 && have == 0.0 { return Err("we have no troops there".into()); }
    let mut p = Preview::default();
    p.cost.capital = if n > have { 3.0 } else { 1.0 };
    p.effects.insert("monthly_cost".into(), n * (COST - REFUND) * c.econ.m.fx);
    p.effects.insert("relations".into(), if n > have { 5.0 } else { -5.0 });
    if agenda::unrest(w.country(m.host)) > 0.4 || fighting(w, m) { p.warnings.push("warn.mission_danger".into()); }
    Ok(p)
}
pub fn apply(w: &mut World, cmd: &Command) -> Result<Outcome, String> {
    let i = find(w, cmd)?;
    let me = cmd.actor;
    let n = cmd.num("troops")?.clamp(0.0, 0.1 * w.country(me).military.personnel).round();
    let host = w.orgs.missions[i].host;
    let t = &mut w.orgs.missions[i].troops;
    let have = t.iter().find(|t| t.0 == me).map_or(0.0, |t| t.1);
    t.retain(|t| t.0 != me);
    if n >= 1.0 { t.push((me, n)); }
    shift(w, me, host, if n > have { 5.0 } else { -5.0 }, 0.5);
    if n > have { isolate(w, me, -0.04); }
    let cause = w.cause(Some(me), "cause.peacekeepers", args! {"from" => cref(me), "to" => cref(host)}, false);
    w.impact(cref(host), if n > have { 0.1 } else { -0.1 }, 0.0, cause);
    w.emit(Event::new(if n >= 1.0 { "peacekeepers_sent" } else { "peacekeepers_home" }, 38.0).country(me).country(host).cause(cause).args(args! {"from" => cref(me), "to" => cref(host), "n" => n as i64}));
    done("result.peacekeepers", cause, args! {"country" => cref(host), "n" => n as i64})
}
