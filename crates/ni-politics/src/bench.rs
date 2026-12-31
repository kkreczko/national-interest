use crate::{government, tenure};
use EntityRef as E;
use ni_core::prelude::*;

const IDS: [&str; 4] = ["politics.opposition", "politics.motion", "politics.accord", "politics.rally"];
pub fn owns(a: &str) -> bool { IDS.contains(&a) }
pub fn defs() -> Vec<ActionDef> {
    vec![
        action(IDS[0], "power", false, vec![param("on", ParamKind::Bool)]),
        action(IDS[1], "power", false, vec![]),
        action(IDS[2], "power", false, vec![param("party", ParamKind::Entity { kinds: vec!["party".into()] })]),
        action(IDS[3], "power", false, vec![]),
    ]
}
fn seat(w: &World, c: CountryId) -> Result<u8, String> { w.country(c).politics.tenure.bench.ok_or("you hold power; only the opposition does this".into()) }
fn spend(p: &Politics, cost: f64) -> Result<(), String> { if p.tenure.voice < cost { Err(format!("not enough weight in opposition: {cost:.0} needed, {:.0} available", p.tenure.voice)) } else { Ok(()) } }
fn target(w: &World, cmd: &Command) -> Result<u8, String> {
    let p = &w.country(cmd.actor).politics;
    let me = seat(w, cmd.actor)?;
    match cmd.entity("party")? {
        E::Party(c, i) if c == cmd.actor && p.parties.get(i as usize).is_some_and(|q| q.live() && q.seats > 0) => if i == me { Err("this is your own party".into()) } else if government::lead(p) == Some(i) { Err("the party that leads the government will not turn against itself".into()) } else { Ok(i) },
        _ => Err("this party has no seats".into()),
    }
}
fn reach(p: &Politics, a: u8, b: u8) -> f64 { let (x, y) = (&p.parties[a as usize], &p.parties[b as usize]); (1.0 - 1.6 * view_distance(&x.views, &y.views) - if p.governing(b) { 0.2 + 0.4 * y.relation.max(0.0) } else { 0.0 } - if x.outcast != y.outcast { 0.3 } else { 0.0 }).clamp(0.05, 1.0) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = cmd.actor;
    let p = &w.country(c).politics;
    let k = &tenure::book(ctx.data).w;
    let mut out = Preview::default();
    match cmd.action.as_str() {
        "politics.opposition" => if cmd.flag("on") {
            if !w.country(c).human() && cmd.source != Source::Editor { return Err("only a leader played by a human sets this".into()); }
            if !p.regime.democratic() { return Err("this system has no legal opposition".into()); }
            if p.tenure.bench.is_some() { return Err("you are in opposition already".into()); }
            let me = p.tenure.mine.filter(|i| p.parties.get(*i as usize).is_some_and(|q| q.live())).ok_or("your party no longer exists")?;
            if p.governing(me) { return Err("your party is in the government".into()); }
        } else { seat(w, c)?; },
        "politics.motion" => {
            let me = seat(w, c)?;
            tenure::barred(w, ctx.data, c)?;
            spend(p, k.motion_voice)?;
            let r = tenure::rules(ctx.data, w.country(c));
            let other = tenure::rival(p, k).map(|x| x.1);
            if tenure::constructive(r) && other.is_none() { return Err("the constitution demands a successor and no other majority is ready".into()); }
            let t = tenure::tally(w, ctx.data, c, MotionKind::Censure, other.as_deref());
            let hands = t.voters.iter().filter(|v| v.side < 0 || v.party == me).map(|v| v.seats).sum::<u32>();
            let need = (r.signatures * p.seats_total as f64).ceil() as u32;
            if hands < need { return Err(format!("not enough signatures under the motion: {need} needed, {hands} ready")); }
            out.success = Some(if t.falls { 1.0 } else { 0.0 });
            out.effects.insert("votes_yes".into(), t.against as f64);
            out.effects.insert("votes_needed".into(), t.needed as f64);
        }
        "politics.accord" => { let (me, i) = (seat(w, c)?, target(w, cmd)?); spend(p, k.accord_voice)?; let g = k.accord_step * reach(p, me, i); out.effects.insert("accord".into(), g); out.winners.push((E::Party(c, i), g, "why.accord".into())); }
        "politics.rally" => { seat(w, c)?; spend(p, k.rally_voice)?; out.effects.insert("support".into(), k.rally * (1.2 - p.approval)); }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(out)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let k = &tenure::book(ctx.data).w;
    let home = E::Country(c);
    preview(w, ctx, cmd)?;
    let cause = w.cause(Some(c), "cause.politics", args! {"country" => home}, false);
    let mut a = args! {"country" => home};
    let key = match cmd.action.as_str() {
        "politics.opposition" => if cmd.flag("on") { sit(w, c); "opposition" } else { let t = &mut w.country_mut(c).politics.tenure; (t.bench, t.say) = (None, None); "resume" },
        "politics.motion" => {
            let me = seat(w, c)?;
            let other = tenure::rival(&w.country(c).politics, k).map(|x| x.1);
            let t = tenure::tally(w, ctx.data, c, MotionKind::Censure, other.as_deref());
            w.country_mut(c).politics.tenure.voice -= k.motion_voice;
            tenure::lay(w, ctx, c, MotionKind::Censure, Some(me), other, &t);
            a.insert("votes".into(), json!(t.against));
            a.insert("needed".into(), json!(t.needed));
            "motion"
        }
        "politics.accord" => {
            let (me, i) = (seat(w, c)?, target(w, cmd)?);
            let p = &mut w.country_mut(c).politics;
            let g = k.accord_step * reach(p, me, i);
            p.tenure.voice -= k.accord_voice;
            let x = p.tenure.accords.entry(i).or_insert(0.0);
            *x = (*x + g).min(1.0);
            a.insert("party".into(), json!(E::Party(c, i)));
            "accord"
        }
        _ => {
            let me = seat(w, c)?;
            let p = &mut w.country_mut(c).politics;
            p.tenure.voice -= k.rally_voice;
            let g = k.rally * (1.2 - p.approval);
            let q = &mut p.parties[me as usize];
            q.buzz = (q.buzz + g).min(0.8);
            q.relation = (q.relation - 0.05).max(-1.0);
            let f = government::weight(w.country(c));
            w.emit(Event::new("politics.opposition_rally", 30.0 * f).country(c).entity(E::Party(c, me)).args(args! {"country" => home, "party" => E::Party(c, me)}));
            "rally"
        }
    };
    Ok(Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null })
}
pub fn sit(w: &mut World, c: CountryId) { let t = &mut w.country_mut(c).politics.tenure; t.bench = t.mine; t.voice = 40.0; t.say = None; }

pub fn back(w: &mut World, c: CountryId) {
    let p = &mut w.country_mut(c).politics;
    let Some(me) = p.tenure.bench.filter(|i| government::lead(p) == Some(*i)) else { return };
    p.tenure.bench = None;
    let f = government::weight(w.country(c));
    w.emit(Event::new("politics.back_in_power", 70.0 * f).country(c).entity(E::Party(c, me)).args(args! {"country" => E::Country(c), "party" => E::Party(c, me)}));
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    if !co.human() { return; }
    let p = &co.politics;
    let k = &tenure::book(ctx.data).w;
    let lead = government::lead(p);
    if let Some(me) = p.tenure.bench {
        if lead == Some(me) && p.forming.is_none() || !p.regime.democratic() || !p.parties[me as usize].live() {
            if lead == Some(me) { back(w, c); } else { w.country_mut(c).politics.tenure.bench = None; }
            return;
        }
        let q = &p.parties[me as usize];
        let skill = government::valid(w, c, q.leader).map_or(0.4, |h| w.person(h).skill(Skill::Organisation));
        let more = k.voice[0] + k.voice[1] * q.polls + k.voice[2] * skill;
        let t = &mut w.country_mut(c).politics.tenure;
        t.voice = (t.voice + more).min(100.0);
        return;
    }
    if p.forming.is_some() || !p.regime.democratic() { return; }
    let Some(l) = lead else { return };
    match p.tenure.mine {
        None => w.country_mut(c).politics.tenure.mine = Some(l),
        Some(m) if m == l => {}
        Some(m) => {
            let me = E::Party(c, m);
            if p.audience.heard("lost", Some(me), p.government.since) { return; }
            if !p.parties[m as usize].live() || p.governing(m) || !co.full() { w.country_mut(c).politics.tenure.mine = Some(l); return; }
            let x = Petition::new("lost", me, government::valid(w, c, p.parties[m as usize].leader), args! {"party" => me, "winner" => E::Party(c, l)}).because("call.why.lost", args! {"n" => p.parties[m as usize].seats});
            crate::audience::call_in(w, c, x);
        }
    }
}
