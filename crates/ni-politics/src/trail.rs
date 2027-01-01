use crate::{actions, agenda, elections, government, laws, query::Q, support};
use ni_core::prelude::*;
use EntityRef as E;

pub const IDS: [&str; 3] = ["politics.campaign_promise", "politics.tour", "politics.debate"];
pub fn owns(id: &str) -> bool { IDS.contains(&id) }
pub fn defs() -> Vec<ActionDef> {
    let groups = ParamKind::Choice { options: GroupKind::ALL.iter().map(|g| g.id().to_string()).collect() };
    vec![
        action(IDS[0], "parties", false, vec![param("ops", ParamKind::Law)]),
        action(IDS[1], "parties", false, vec![param("region", ParamKind::Region), optional("group", groups), param("days", ParamKind::Number { min: 1.0, max: 60.0, unit: "days".into() })]),
        action(IDS[2], "parties", false, vec![param("attend", ParamKind::Bool)]),
    ]
}

pub fn next(p: &Politics, date: Date) -> Option<(Date, ElectionKind)> {
    if !p.regime.democratic() { return None; }
    let chief = p.presidency.as_ref().filter(|_| p.regime == Regime::Presidential).map(|x| (x.next, ElectionKind::President));
    let house = p.next_election.map(|d| (d, ElectionKind::Parliament));
    [chief, house].into_iter().flatten().filter(|x| x.0 >= date).min_by_key(|x| x.0)
}
pub fn hand(co: &Country) -> Option<u8> { if co.human() { government::lead(&co.politics) } else { None } }
pub fn credit(co: &Country, r: &TrailRules, i: usize) -> f64 {
    let [kept, broken] = co.politics.parties[i].word;
    let part = (kept + r.word[0] * r.word[1]) / (kept + broken + r.word[1]);
    part * (r.trust[0] + r.trust[1] * co.society.trust)
}
fn broken(q: &Party) -> f64 { let [k, b] = q.word; if k + b > 0.0 { b / (k + b) } else { 0.0 } }
fn gains(w: &World, ctx: &Ctx, c: CountryId, ops: &[LawOp]) -> [f64; 10] {
    let mut out = [0.0; 10];
    for x in ctx.exposure(w, c, ops) { if let E::Group(k, g) = x.target { if k == c { out[g as usize % 10] += x.magnitude; } } }
    out.map(|x| x.clamp(-1.0, 1.0))
}

struct Field<'a> { co: &'a Country, r: &'a TrailRules, crowd: f64, turnout: Vec<[f64; 10]> }
impl<'a> Field<'a> {
    fn new(co: &'a Country, data: &'a GameData) -> Field<'a> {
        let r = trail_rules(data);
        let all: f64 = co.regions.iter().flat_map(|x| &x.groups).map(|g| g.size).sum();
        let n = co.politics.parties.iter().filter(|q| q.live()).count().max(1) as f64;
        let turnout = co.regions.iter().map(|x| std::array::from_fn(|k| x.groups.get(k).map_or(0.0, |g| elections::turnout(co, g, k)))).collect();
        Field { co, r, crowd: r.meet * all / (r.all_days() * n), turnout }
    }
    fn met(&self, at: usize, k: usize, s: &Stop) -> f64 {
        let x = &self.co.regions[at];
        if s.region != x.id || s.group.is_some_and(|g| g as usize != k) { return 0.0; }
        let size = if s.group.is_some() { x.groups[k].size } else { x.groups.iter().map(|g| g.size).sum() };
        if size > 0.0 { (self.crowd * s.days / size).min(1.0) } else { 0.0 }
    }
    fn heard(&self, t: &Hustings, i: usize, at: usize, k: usize, more: Option<&Stop>) -> f64 {
        let seen = t.debate.as_ref().and_then(|d| d.seen.iter().find(|x| x.0 as usize == i)).map_or(0.0, |x| x.1);
        let missed: f64 = t.stops.iter().filter(|s| s.party as usize == i).chain(more).map(|s| 1.0 - self.met(at, k, s)).product();
        1.0 - (1.0 - self.r.follow) * (1.0 - seen) * missed
    }
    fn said(&self, t: &Hustings, i: usize, k: usize) -> f64 { support::MOOD * self.r.news * credit(self.co, self.r, i) * t.stands.iter().filter(|s| s.party as usize == i).map(|s| s.gain[k]).sum::<f64>() }
    fn lifts(&self, t: &Hustings) -> Vec<Vec<[f64; 10]>> {
        self.co.politics.parties.iter().enumerate().map(|(i, q)| {
            if !q.live() || !t.stands.iter().any(|s| s.party as usize == i) { return vec![]; }
            let said: [f64; 10] = std::array::from_fn(|k| self.said(t, i, k));
            (0..self.co.regions.len()).map(|at| std::array::from_fn(|k| if self.co.regions[at].groups.len() > k { said[k] * self.heard(t, i, at, k, None) } else { 0.0 })).collect()
        }).collect()
    }
    fn worth(&self, t: &Hustings, i: usize, s: &Stop) -> f64 {
        let Some(at) = self.co.regions.iter().position(|x| x.id == s.region) else { return 0.0 };
        self.co.regions[at].groups.iter().enumerate().take(10).filter(|(k, _)| s.group.is_none_or(|g| g as usize == *k)).map(|(k, g)| {
            let share = g.party_support.get(i).copied().unwrap_or(0.0);
            let more = self.heard(t, i, at, k, Some(s)) - self.heard(t, i, at, k, None);
            g.size * self.turnout[at][k] * share * (1.0 - share) * self.said(t, i, k) * more
        }).sum()
    }
    fn best(&self, t: &Hustings, i: usize, days: f64) -> Option<Stop> {
        let spots = self.co.regions.iter().flat_map(|x| std::iter::once(None).chain((0..10u8).map(Some)).map(|g| Stop { party: i as u8, region: x.id, group: g, days }));
        spots.map(|s| (self.worth(t, i, &s), s)).filter(|x| x.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.region.0.cmp(&a.1.region.0)).then(b.1.group.cmp(&a.1.group))).map(|x| x.1)
    }
    fn plan(&self, t: &mut Hustings, i: usize, until: f64) {
        while until - t.days(i as u8) > 0.5 {
            let days = (until - t.days(i as u8)).min(self.r.step);
            let Some(s) = self.best(t, i, days) else { return };
            match t.stops.iter_mut().find(|x| x.party == s.party && x.region == s.region && x.group == s.group) { Some(x) => x.days += days, None => t.stops.push(s) }
        }
    }
}

pub fn lifts(co: &Country, data: &GameData) -> Option<Vec<Vec<[f64; 10]>>> {
    let t = co.politics.trail.as_ref().filter(|t| !t.counted && !t.stands.is_empty())?;
    Some(Field::new(co, data).lifts(t))
}
fn shares(co: &Country, data: &GameData, t: Option<&Hustings>) -> Vec<f64> {
    let l = t.map(|t| Field::new(co, data).lifts(t));
    let reg = elections::votes_with(co, l.as_deref()).0;
    let all: f64 = reg.iter().flatten().sum::<f64>().max(1e-12);
    (0..co.politics.parties.len()).map(|i| reg.iter().map(|r| r[i]).sum::<f64>() / all).collect()
}

fn choose(w: &World, ctx: &Ctx, c: CountryId, i: u8) -> Vec<Spoken> {
    let co = w.country(c);
    let r = trail_rules(ctx.data);
    let mut out: Vec<Spoken> = vec![];
    for idea in agenda::wishes(w, ctx.data, c, i) {
        let gain = gains(w, ctx, c, &idea.ops);
        let votes: f64 = co.regions.iter().flat_map(|x| x.groups.iter().enumerate().take(10)).map(|(k, g)| { let s = g.party_support.get(i as usize).copied().unwrap_or(0.0); g.size * elections::turnout(co, g, k) * s * (1.0 - s) * gain[k] }).sum();
        if votes > 0.0 { out.push(Spoken { party: i, ops: idea.ops, made: w.date, gain }); }
        if out.len() >= r.open { break; }
    }
    out
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    settle(w, ctx, c);
    let date = w.date;
    let r = trail_rules(ctx.data);
    let co = w.country(c);
    let Some((vote, _)) = next(&co.politics, date) else { if co.politics.trail.as_ref().is_some_and(|t| !t.counted) { w.country_mut(c).politics.trail = None; } return };
    let left = vote.months_since(date);
    let mut t = match &co.politics.trail { Some(t) if t.counted => return, Some(t) => { let mut t = t.clone(); t.vote = vote; t } None => { if left > r.months { return; } Hustings::new(vote) } };
    if left <= r.months {
        let own = hand(co);
        let live: Vec<u8> = (0..co.politics.parties.len() as u8).filter(|i| co.politics.parties[*i as usize].live() && Some(*i) != own).collect();
        if !t.begun { t.begun = true; for i in &live { t.stands.extend(choose(w, ctx, c, *i)); } }
        let f = Field::new(co, ctx.data);
        let until = f.r.all_days() * ((r.months - left + 1) as f64 / r.months as f64).clamp(0.0, 1.0);
        for i in &live { f.plan(&mut t, *i as usize, until); }
        if left <= 1 && t.debate.is_none() { debate(w, ctx, c, &mut t); }
    }
    w.country_mut(c).politics.trail = Some(t);
}
fn debate(w: &mut World, ctx: &Ctx, c: CountryId, t: &mut Hustings) {
    let r = trail_rules(ctx.data);
    let co = w.country(c);
    let own = hand(co).filter(|_| t.away);
    let who: Vec<(u8, f64, f64)> = co.politics.parties.iter().enumerate().filter(|(i, q)| q.live() && q.seats > 0 && own != Some(*i as u8)).filter_map(|(i, q)| government::valid(w, c, q.leader).map(|h| (i as u8, w.person(h).skill(Skill::Speech), broken(q)))).collect();
    if who.len() < 2 { return; }
    let seen: Vec<(u8, f64)> = who.iter().map(|x| { let rival = who.iter().filter(|y| y.0 != x.0).map(|y| y.1).fold(0.0, f64::max); (x.0, r.view * x.1 * (1.0 - x.2 * rival)) }).collect();
    let was = shares(co, ctx.data, Some(t));
    t.debate = Some(Debate { date: w.date, seen, gain: vec![] });
    let gain: Vec<f64> = shares(co, ctx.data, Some(t)).iter().zip(&was).map(|(a, b)| a - b).collect();
    let best = (0..gain.len()).max_by(|a, b| gain[*a].total_cmp(&gain[*b]).then(b.cmp(a))).unwrap_or(0);
    if let Some(d) = &mut t.debate { d.gain.clone_from(&gain); }
    let k = government::weight(co);
    if gain[best] > 0.0 && co.full() { w.emit(Event::new("politics.debate", 34.0 * k).country(c).entity(E::Party(c, best as u8)).args(args! {"country" => E::Country(c), "party" => E::Party(c, best as u8), "points" => (gain[best] * 10000.0).round() / 100.0, "n" => who.len()})); }
}
pub fn close(w: &mut World, data: &GameData, c: CountryId) {
    let co = w.country(c);
    let Some(mut t) = co.politics.trail.clone().filter(|t| !t.counted && t.vote <= w.date) else { return };
    let f = Field::new(co, data);
    for i in 0..co.politics.parties.len() { if co.politics.parties[i].live() { f.plan(&mut t, i, f.r.all_days()); } }
    w.country_mut(c).politics.trail = Some(t);
}
pub fn counted(p: &mut Politics, date: Date) { if let Some(t) = p.trail.as_mut().filter(|t| t.vote <= date) { t.counted = true; } }
fn settle(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let co = w.country(c);
    let p = &co.politics;
    if p.forming.is_some() { return; }
    let Some(t) = p.trail.as_ref().filter(|t| t.counted) else { return };
    let lead = government::lead(p);
    let said: Vec<Vec<LawOp>> = t.stands.iter().filter(|s| Some(s.party) == lead).map(|s| s.ops.clone()).collect();
    let due = p.next_election.filter(|n| n.months_since(date) > 6).unwrap_or(date.plus(p.term_months.max(24)));
    let room = trail_rules(ctx.data).open.saturating_sub(said.len());
    let since = p.government.since;
    let p = &mut w.country_mut(c).politics;
    p.trail = None;
    let subject = |ops: &[LawOp]| -> Vec<String> { ops.iter().map(|o| match o { LawOp::SetPolicy { policy, .. } => policy.clone(), _ => crate::reform::subject_key(ctx.data, o) }).collect() };
    let taken: Vec<String> = said.iter().flat_map(|o| subject(o)).collect();
    let mut old = 0;
    if !said.is_empty() {
        p.pledges.retain(|x| {
            if x.to.is_some() || x.who.is_some() || x.kept.is_some() || x.made < since { return true; }
            let PledgeKind::Law { ops } = &x.what else { return true };
            if subject(ops).iter().any(|s| taken.contains(s)) { return false; }
            old += 1;
            old <= room
        });
    }
    for ops in said { p.pledges.push(Pledge { to: None, who: None, what: PledgeKind::Law { ops }, made: date, due, kept: None }); }
}

struct Order { party: u8, trail: Hustings }
fn order(w: &World, data: &GameData, c: CountryId) -> Result<Order, String> {
    let co = w.country(c);
    let r = trail_rules(data);
    let party = government::lead(&co.politics).ok_or("the government has no party of its own")?;
    let (vote, _) = next(&co.politics, w.date).ok_or("no free vote is coming")?;
    if vote.months_since(w.date) > r.ahead { return Err("the vote is too far away for a campaign".into()); }
    let trail = match &co.politics.trail { Some(t) if t.counted => return Err("the votes of the last campaign are still turning into a government".into()), Some(t) => t.clone(), None => Hustings::new(vote) };
    Ok(Order { party, trail })
}
fn stand(w: &World, ctx: &Ctx, cmd: &Command, o: &Order) -> Result<Spoken, String> {
    let c = cmd.actor;
    let ops: Vec<LawOp> = actions::parse_ops(w, ctx.data, c, cmd.params.get("ops").unwrap_or(&Value::Null))?.into_iter().filter(|x| !crate::parliament::in_force(w.country(c), ctx.data, x)).collect();
    if ops.is_empty() { return Err("this is the law already".into()); }
    let most = trail_rules(ctx.data).open;
    if o.trail.stands.iter().filter(|s| s.party == o.party).count() >= most { return Err(format!("voters keep apart no more than {most} promises of one party")); }
    Ok(Spoken { party: o.party, gain: gains(w, ctx, c, &ops), ops, made: w.date })
}
fn stop(w: &World, ctx: &Ctx, cmd: &Command, o: &Order) -> Result<Stop, String> {
    let region = match cmd.str("region") { Ok(s) => ctx.data.find_region(s).or(match s.parse() { Ok(E::Region(r)) => Some(r), _ => None }), Err(_) => cmd.num("region").ok().map(|x| RegionId(x as u16)) }.ok_or("unknown region")?;
    if !w.country(cmd.actor).regions.iter().any(|x| x.id == region) { return Err("this region does not belong to the country".into()); }
    let group = match cmd.params.get("group").and_then(Value::as_str).filter(|s| !s.is_empty()) { Some(s) => Some(GroupKind::ALL.iter().position(|g| g.id() == s).ok_or("unknown group")? as u8), None => None };
    let days = cmd.num("days")?.round();
    let free = (trail_rules(ctx.data).all_days() - o.trail.days(o.party)).max(0.0).floor();
    if days < 1.0 { return Err("a visit takes at least a day".into()); }
    if days > free { return Err(format!("the leader has only {free} days left before the vote")); }
    Ok(Stop { party: o.party, region, group, days })
}
fn moved(w: &World, data: &GameData, c: CountryId, i: u8, was: &Hustings, now: &Hustings) -> f64 { let co = w.country(c); shares(co, data, Some(now))[i as usize] - shares(co, data, Some(was))[i as usize] }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let (c, data) = (cmd.actor, ctx.data);
    let o = order(w, data, c)?;
    let mut out = Preview::default();
    let mut t = o.trail.clone();
    match cmd.action.as_str() {
        "politics.campaign_promise" => {
            let s = stand(w, ctx, cmd, &o)?;
            actions::sides(&mut out, &ctx.exposure(w, c, &s.ops));
            t.stands.push(s);
            out.effects.insert("vote_share".into(), moved(w, data, c, o.party, &o.trail, &t));
            out.warnings.push("warn.politics.promise_binds".into());
        }
        "politics.tour" => {
            t.stops.push(stop(w, ctx, cmd, &o)?);
            out.effects.insert("vote_share".into(), moved(w, data, c, o.party, &o.trail, &t));
            if !t.stands.iter().any(|s| s.party == o.party) { out.warnings.push("warn.politics.nothing_to_say".into()); }
        }
        _ => {
            if t.debate.is_some() { return Err("the debate has been held".into()); }
            if t.away != cmd.flag("attend") { return Err("this is settled already".into()); }
        }
    }
    Ok(out)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let c = cmd.actor;
    let o = order(w, ctx.data, c)?;
    preview(w, ctx, cmd)?;
    let (party, mut t) = (o.party, o.trail.clone());
    let cause = w.cause(Some(c), "cause.politics", args! {"country" => E::Country(c)}, false);
    let k = government::weight(w.country(c));
    let mut a = args! {"party" => E::Party(c, party)};
    let key = match cmd.action.as_str() {
        "politics.campaign_promise" => {
            let s = stand(w, ctx, cmd, &o)?;
            let words = laws::describe_ops_for(w, ctx.data, Some(c), &w.settings.lang, &s.ops).join(" ");
            a.insert("what".into(), json!(words));
            w.emit(Event::new("politics.campaign_promise", 30.0 * k).country(c).entity(E::Party(c, party)).args(args! {"country" => E::Country(c), "party" => E::Party(c, party), "what" => words}).cause(cause));
            t.stands.push(s);
            "campaign_promise"
        }
        "politics.tour" => {
            let s = stop(w, ctx, cmd, &o)?;
            a.insert("region".into(), json!(E::Region(s.region)));
            a.insert("days".into(), json!(s.days));
            match t.stops.iter_mut().find(|x| x.party == s.party && x.region == s.region && x.group == s.group) { Some(x) => x.days += s.days, None => t.stops.push(s) }
            "tour"
        }
        _ => { t.away = !cmd.flag("attend"); if t.away { "debate_away" } else { "debate_there" } }
    };
    w.country_mut(c).politics.trail = Some(t);
    Ok(Outcome { cause: Some(cause), key: format!("result.politics.{key}"), args: a, data: Value::Null })
}

pub fn view(q: &Q) -> Value {
    let (w, data, c) = (q.w, q.ctx.data, q.c);
    let co = w.country(c);
    let p = q.pol();
    let r = trail_rules(data);
    let Some((date, kind)) = next(p, w.date) else { return json!({"vote": null}) };
    let months = date.months_since(w.date);
    let kept = p.trail.clone().filter(|t| !t.counted);
    let t = kept.clone().unwrap_or(Hustings::new(date));
    let f = Field::new(co, data);
    let bare = shares(co, data, None);
    let now = shares(co, data, Some(&t));
    let total = r.all_days();
    let own = government::lead(p);
    let group = |k: usize| json!({"id": GroupKind::ALL[k].id(), "name": q.t(&format!("group.{}", GroupKind::ALL[k].id()))});
    let parties: Vec<Value> = p.parties.iter().enumerate().filter(|(i, x)| x.live() && (now[*i] > 0.002 || Some(*i as u8) == own)).map(|(i, x)| {
        let stands: Vec<Value> = t.stands.iter().filter(|s| s.party as usize == i).map(|s| json!({
            "ops": s.ops, "text": laws::sentences(laws::describe_ops_for(w, data, Some(c), q.lang, &s.ops)), "made": s.made,
            "groups": (0..10).filter(|k| s.gain[*k].abs() > 0.004).map(|k| { let mut g = group(k); g["value"] = json!(s.gain[k]); g }).collect::<Vec<_>>(),
        })).collect();
        json!({
            "party": q.party(i as u8), "governs": p.governing(i as u8), "leader": x.leader.and_then(|h| government::valid(w, c, Some(h))).map(|h| json!({"ref": E::Person(h), "name": w.person(h).called(q.lang), "speech": w.person(h).skill(Skill::Speech)})),
            "share": now[i], "moved": now[i] - bare[i], "credit": credit(co, r, i), "word": x.word, "days": t.days(i as u8), "stands": stands,
            "stops": t.stops.iter().filter(|s| s.party as usize == i).map(|s| json!({"region": s.region, "name": w.name(data, E::Region(s.region), q.lang), "group": s.group.map(|k| group(k as usize)), "days": s.days})).collect::<Vec<_>>(),
        })
    }).collect();
    let regions: Vec<Value> = co.regions.iter().enumerate().filter(|(_, x)| x.groups.len() >= 10).map(|(at, x)| {
        let size: f64 = x.groups.iter().map(|g| g.size).sum();
        let mean = |i: usize| x.groups.iter().map(|g| g.size * g.party_support.get(i).copied().unwrap_or(0.0)).sum::<f64>() / size.max(1e-9);
        let mut v = json!({
            "id": x.id, "ref": E::Region(x.id), "name": w.name(data, E::Region(x.id), q.lang), "voters": size,
            "days": p.parties.iter().enumerate().filter_map(|(i, _)| { let d: f64 = t.stops.iter().filter(|s| s.party as usize == i && s.region == x.id).map(|s| s.days).sum(); (d > 0.0).then(|| json!([i, d])) }).collect::<Vec<_>>(),
        });
        if let Some(i) = own.map(|i| i as usize) {
            let known: f64 = (0..p.parties.len()).map(mean).sum();
            v["share"] = json!(mean(i) / known.max(1e-9));
            v["heard"] = json!(x.groups.iter().enumerate().take(10).map(|(k, g)| g.size * f.heard(&t, i, at, k, None)).sum::<f64>() / size.max(1e-9));
            let spot = |g: Option<u8>| f.worth(&t, i, &Stop { party: i as u8, region: x.id, group: g, days: r.step });
            let best = std::iter::once(None).chain((0..10u8).map(Some)).max_by(|a, b| spot(*a).total_cmp(&spot(*b))).flatten();
            v["gain"] = json!(spot(best));
            v["best"] = json!(best.map(|k| group(k as usize)));
        }
        v
    }).collect();
    let debate = t.debate.as_ref().map(|d| json!({"date": d.date, "parties": d.seen.iter().map(|(i, s)| json!({"party": q.party(*i), "seen": s, "gain": d.gain.get(*i as usize)})).collect::<Vec<_>>()}));
    json!({
        "vote": {"date": date, "months": months, "kind": kind, "name": q.t(if kind == ElectionKind::President { "election.president" } else { "election.parliament" })}, "phase": if t.begun { "campaign" } else if months <= r.ahead { "ahead" } else { "far" },
        "months": r.months, "ahead": r.ahead, "open": r.open, "days": total, "left": own.map(|i| (total - t.days(i)).max(0.0).floor()), "step": r.step, "own": own, "away": t.away, "follow": r.follow, "meet": r.meet, "view": r.view,
        "parties": parties, "regions": regions, "debate": debate,
    })
}
