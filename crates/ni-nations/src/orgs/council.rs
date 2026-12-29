use super::*;

pub fn label(d: &Draft) -> String { if d.kind == "sanctions" { format!("#resolution.sanctions_{}", d.scope) } else { format!("#resolution.{}", d.kind) } }
fn draft(w: &World, cmd: &Command) -> Result<usize, String> { let id = cmd.num("draft")? as u32; w.orgs.drafts.iter().position(|d| d.id == id && d.stage == Stage::Tabled).ok_or("this draft is no longer awaiting a vote".into()) }
fn plan(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Draft, String> {
    let me = cmd.actor;
    let t = cmd.country(ctx.data, "country")?;
    let kind = cmd.str("kind")?.to_string();
    if !KINDS.contains(&kind.as_str()) { return Err("unknown type of resolution".into()); }
    if !w.orgs.member("un", me) { return Err("we have no vote in the United Nations".into()); }
    if t == me && !matches!(kind.as_str(), "peacekeeping" | "lift") { return Err("choose another country".into()); }
    let assembly = cmd.str("forum").is_ok_and(|f| f == "assembly");
    if assembly && !matches!(kind.as_str(), "condemn" | "suspend") { return Err("the General Assembly can only condemn or suspend a state".into()); }
    if matches!(kind.as_str(), "suspend" | "expel") && !w.orgs.member("un", t) { return Err("this state is not a member of the organisation".into()); }
    let scope = match kind.as_str() { "arms" => "arms".to_string(), "sanctions" => cmd.str("scope").unwrap_or("everything").to_string(), _ => String::new() };
    let issue = agenda::about(w, t);
    let mut d = Draft { kind: kind.clone(), scope, assembly, target: t, victim: issue.and_then(|x| x.victim), sponsor: Some(me), matter: issue.map_or("none".into(), |x| x.key.clone()), gravity: issue.map_or(0.04, |x| x.gravity), tabled: w.date, vote_on: w.date.plus(1), ..Default::default() };
    if kind == "peacekeeping" && issue.is_none() { return Err("there is no conflict there that needs peacekeepers".into()); }
    if kind == "peacekeeping" { if let Some(v) = d.victim { d.target = v; d.victim = Some(t); } }
    if kind == "lift" { d.lifts = Some(w.orgs.regimes.iter().filter(|r| r.target == t && r.ended.is_none()).max_by_key(|r| (sanctions::breadth(&r.scope), r.id)).ok_or("the Council has imposed no sanctions on this state")?.id); }
    if matches!(kind.as_str(), "arms" | "sanctions") && w.orgs.regimes.iter().any(|r| r.target == t && r.ended.is_none() && (r.scope == d.scope || sanctions::breadth(&r.scope) > sanctions::breadth(&d.scope))) { return Err("such sanctions are already in force".into()); }
    if w.orgs.mandated(d.target, &kind, w.date).is_some() { return Err("such a mandate is already in force".into()); }
    if kind == "peacekeeping" && w.orgs.missions.iter().any(|m| m.host == d.target && m.ended.is_none()) { return Err("a mission is already there".into()); }
    if w.orgs.drafts.iter().any(|x| x.target == d.target && x.kind == d.kind && x.scope == d.scope && x.assembly == assembly && (x.stage == Stage::Tabled || x.closed.is_some_and(|c| w.date.months_since(c) < if x.stage == Stage::Passed { 12 } else { 9 }))) { return Err("this matter was on the agenda recently".into()); }
    if matches!(cmd.source, Source::Algorithm) && w.orgs.drafts.iter().filter(|x| x.stage == Stage::Tabled && x.assembly == assembly).count() >= 2 { return Err("the agenda is full".into()); }
    Ok(d)
}
pub fn voters(w: &World, d: &Draft) -> Vec<CountryId> { if d.assembly { vote::electors(w) } else { w.orgs.council(w.date) } }
pub fn awaited(w: &World, me: CountryId) -> Vec<u32> { w.orgs.drafts.iter().filter(|d| !d.assembly && d.stage == Stage::Tabled && d.vote_on <= w.date && d.cast.iter().all(|x| x.0 != me) && voters(w, d).contains(&me)).map(|d| d.id).collect() }
pub fn passes(d: &Draft, b: &[Ballot]) -> bool {
    let (yes, no, vetoes) = vote::tally(b);
    if d.assembly { let need = if d.kind == "suspend" { 2.0 } else { 1.0 }; yes as f64 > need * no as f64 && yes > 20 } else { yes >= vote::NEEDED && vetoes.is_empty() }
}
pub fn veto_price(w: &World, c: CountryId, d: &Draft) -> (f64, f64) {
    let friends = w.country_ids().filter(|x| *x != c && w.orgs.member("un", *x) && d.victim.is_some_and(|v| w.diplomacy.score(*x, v) > 25.0)).count() as f64 / 190.0;
    (2.0 + 9.0 * d.gravity, (0.5 + friends) * 0.1 * d.gravity)
}
fn push_weight(w: &World, ctx: &Ctx, me: CountryId, on: CountryId, means: &str, share: f64) -> f64 {
    let _ = ctx;
    match means {
        "aid" => 0.42 * (1.0 - (-(share * gdp_usd(w, me)) / (0.0025 * gdp_usd(w, on)).max(1.0)).exp()),
        "pressure" => (0.1 + 1.4 * trade_share(w, on, me)).min(0.35),
        "promise" => 0.2,
        _ => 0.12,
    }
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("nations.") {
        "resolution" => {
            let d = plan(w, ctx, cmd)?;
            let b = vote::poll(w, ctx, &d, &voters(w, &d), true);
            let own: Vec<Ballot> = b.iter().map(|x| if x.country == me && x.vote == 0 { Ballot { vote: 1, veto: false, ..x.clone() } } else { x.clone() }).collect();
            let (yes, no, vetoes) = vote::tally(&own);
            p.cost.capital = if w.orgs.council(w.date).contains(&me) { 5.0 } else { 9.0 };
            p.success = Some(if passes(&d, &own) { 1.0 } else { 0.1 });
            p.effects.insert("votes_yes".into(), yes as f64);
            p.effects.insert("votes_no".into(), no as f64);
            for c in &vetoes { p.losers.push((cref(*c), -1.0, "why.vote.veto".into())); }
            if !vetoes.is_empty() { p.warnings.push("warn.veto_likely".into()); }
            if d.matter == "none" { p.warnings.push("warn.no_grounds".into()); }
            if d.kind != "peacekeeping" && d.kind != "lift" { p.losers.push((cref(d.target), -0.3, "why.relations".into())); }
        }
        "vote" => {
            let d = &w.orgs.drafts[draft(w, cmd)?];
            if !voters(w, d).contains(&me) { return Err("we have no vote on this matter".into()); }
            let v = cmd.str("vote")?;
            if !["yes", "no", "abstain"].contains(&v) { return Err("unknown step".into()); }
            if v == "no" && !d.assembly && w.orgs.permanent.contains(&me) { let (r, l) = veto_price(w, me, d); p.cost.capital = if by_model(w, me) { 0.0 } else { 4.0 + 8.0 * d.gravity }; p.effects.insert("relations".into(), -r); p.effects.insert("isolation".into(), l); p.warnings.push("warn.veto_image".into()); }
        }
        "lobby" => {
            let d = &w.orgs.drafts[draft(w, cmd)?];
            let on = cmd.country(ctx.data, "country")?;
            if on == me || !voters(w, d).contains(&on) { return Err("this state has no vote on this matter".into()); }
            if d.pushes.iter().filter(|x| x.by == me && x.on == on).count() >= 2 { return Err("this state has already heard our arguments".into()); }
            let means = cmd.str("means")?;
            let share = cmd.opt_num("share", 0.0002).clamp(0.0001, 0.005);
            let sign = if cmd.str("side")? == "for" { 1.0 } else { -1.0 };
            p.cost.capital = match means { "promise" => 8.0, "pressure" => 5.0, _ => 3.0 };
            if means == "aid" { p.cost.money = share * w.country(me).econ.m.gdp; }
            let before = vote::ballot(w, ctx, on, d, true);
            let mut e = d.clone();
            e.pushes.push(Push { by: me, on, weight: sign * push_weight(w, ctx, me, on, means, share), means: means.into(), date: w.date });
            let after = vote::ballot(w, ctx, on, &e, true);
            if cmd.source == Source::Player && !vote::readable(w, me, &before) {
                p.effects.insert("swing".into(), after.score - before.score);
                p.warnings.push("warn.unknown_stance".into());
            } else {
                p.effects.insert("vote_before".into(), before.score);
                p.effects.insert("vote_after".into(), after.score);
                p.success = Some(if after.vote as f64 * sign > before.vote as f64 * sign { 1.0 } else { ((after.score - before.score).abs() / 0.35).min(0.6) });
            }
            if vote::openness(w, on, me, d) < 0.15 { p.warnings.push("warn.deaf_ears".into()); }
            if means == "pressure" { p.effects.insert("relations".into(), -8.0); }
        }
        "veto_threat" => {
            let d = &w.orgs.drafts[draft(w, cmd)?];
            if d.assembly || !w.orgs.permanent.contains(&me) { return Err("only permanent members of the Council have a veto".into()); }
            if d.warned.contains(&me) { return Err("we have already announced a veto".into()); }
            p.cost.capital = 4.0;
            p.effects.insert("relations".into(), -0.4 * veto_price(w, me, d).0);
        }
        _ => {
            if !w.orgs.member("un", me) { return Err("we have no vote in the United Nations".into()); }
            if w.orgs.permanent.contains(&me) { return Err("we have a permanent seat on the Council".into()); }
            if w.orgs.seats.iter().any(|s| s.country == me && s.until >= w.date) { return Err("we already have a seat on the Council".into()); }
            if w.orgs.running.contains_key(&me) { return Err("we are already a candidate".into()); }
            p.cost.capital = 8.0;
            p.success = Some(if member::field(w, me).iter().take(2).any(|x| x.0 == me) { 0.9 } else { 0.3 });
        }
    }
    Ok(p)
}

pub fn table(w: &mut World, mut d: Draft) -> u32 {
    d.id = fresh(w);
    let who = d.sponsor;
    let name = label(&d);
    let cause = w.cause(who, "cause.resolution", args! {"kind" => name.clone(), "to" => cref(d.target)}, false);
    d.cause = Some(cause);
    let seats = voters(w, &d);
    let mut e = Event::new(if d.assembly { "un_draft_assembly" } else { "un_draft" }, 45.0 + 14.0 * d.gravity).country(d.target).cause(cause).args(args! {"kind" => name, "to" => cref(d.target), "from" => d.sponsor.map_or(json!("#org.secretariat"), |x| json!(cref(x))), "matter" => format!("#matter.{}", d.matter)});
    if let Some(x) = d.sponsor { e = e.country(x); }
    if let Some(x) = d.victim { e = e.country(x); }
    for p in seats.iter().filter(|x| !d.assembly && answers_himself(w, **x)) { e = e.country(*p); e.importance = e.importance.max(62.0); }
    let id = d.id;
    w.emit(e);
    w.orgs.drafts.push(d);
    id
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    match cmd.action.trim_start_matches("nations.") {
        "resolution" => {
            let mut d = plan(w, ctx, cmd)?;
            if d.kind != "peacekeeping" && d.kind != "lift" { shift(w, me, d.target, -4.0 - 8.0 * vote::weight(&d.kind, &d.scope), 0.4); }
            if voters(w, &d).contains(&me) { d.cast.push((me, 1)); }
            let t = d.target;
            let id = table(w, d);
            let cause = w.orgs.drafts.last().and_then(|d| d.cause).unwrap_or(CauseId(0));
            Ok(Outcome { data: json!({"draft": id}), args: args! {"country" => cref(t)}, ..Outcome::ok("result.un_draft", cause) })
        }
        "vote" => {
            let i = draft(w, cmd)?;
            let v = match cmd.str("vote")? { "yes" => 1, "no" => -1, _ => 0 };
            let d = &mut w.orgs.drafts[i];
            d.cast.retain(|x| x.0 != me);
            d.cast.push((me, v));
            let (t, cause) = (d.target, d.cause.unwrap_or(CauseId(0)));
            done("result.un_vote", cause, args! {"country" => cref(t), "vote" => format!("#vote.{}", ["no", "abstain", "yes"][(v + 1) as usize])})
        }
        "lobby" => {
            let i = draft(w, cmd)?;
            let on = cmd.country(ctx.data, "country")?;
            let means = cmd.str("means")?.to_string();
            let share = cmd.opt_num("share", 0.0002).clamp(0.0001, 0.005);
            let sign = if cmd.str("side")? == "for" { 1.0 } else { -1.0 };
            let weight = sign * push_weight(w, ctx, me, on, &means, share);
            let date = w.date;
            w.orgs.drafts[i].pushes.push(Push { by: me, on, weight, means: means.clone(), date });
            let cause = w.cause(Some(me), "cause.un_lobby", args! {"from" => cref(me), "to" => cref(on)}, means == "aid" || means == "pressure");
            match means.as_str() {
                "aid" => { let sum = share * w.country(me).econ.m.gdp; transfer(w, me, on, sum); shift(w, me, on, 3.0, 0.4); }
                "pressure" => shift(w, me, on, -8.0, 0.4),
                "promise" => { shift(w, me, on, 2.0, 0.4); w.diplomacy.resolve[me.i()] = (w.diplomacy.resolve[me.i()] - 0.01).max(0.02); }
                _ => {}
            }
            done("result.un_lobby", cause, args! {"country" => cref(on)})
        }
        "veto_threat" => {
            let i = draft(w, cmd)?;
            let d = w.orgs.drafts[i].clone();
            w.orgs.drafts[i].warned.push(me);
            let (r, _) = veto_price(w, me, &d);
            if let Some(v) = d.victim { shift(w, me, v, -0.4 * r, 0.5); }
            if let Some(s) = d.sponsor { shift(w, me, s, -0.4 * r, 0.4); }
            let cause = w.cause(Some(me), "cause.veto_threat", args! {"from" => cref(me), "to" => cref(d.target)}, false);
            w.emit(Event::new("un_veto_threat", 47.0).country(me).country(d.target).cause(cause).args(args! {"from" => cref(me), "to" => cref(d.target), "kind" => label(&d)}));
            if let Some(s) = d.sponsor.filter(|s| !answers_himself(w, *s)) {
                if w.diplomacy.resolve[s.i()] < 0.45 + 0.2 * w.diplomacy.threat(s, me) - 0.25 * d.victim.map_or(0.0, |v| w.diplomacy.score(s, v) / 100.0) {
                    w.orgs.drafts[i].stage = Stage::Withdrawn;
                    w.orgs.drafts[i].closed = Some(w.date);
                    w.emit(Event::new("un_withdrawn", 46.0).country(s).country(d.target).cause(cause).args(args! {"from" => cref(s), "to" => cref(d.target), "kind" => label(&d)}));
                }
            }
            done("result.veto_threat", cause, args! {"country" => cref(d.target)})
        }
        _ => {
            let date = w.date;
            w.orgs.running.insert(me, date);
            let cause = w.cause(Some(me), "cause.candidacy", args! {"country" => cref(me)}, false);
            w.emit(Event::new("un_candidate", 34.0).country(me).cause(cause).args(args! {"country" => cref(me)}));
            done("result.candidacy", cause, args! {"country" => cref(me)})
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    let due: Vec<usize> = w.orgs.drafts.iter().enumerate().filter(|(_, d)| d.stage == Stage::Tabled && d.vote_on <= now).map(|x| x.0).collect();
    for i in due { decide(w, ctx, i); }
    w.orgs.drafts.retain(|d| d.stage == Stage::Tabled || d.closed.is_none_or(|c| now.months_since(c) < 72));
    w.orgs.mandates.retain(|m| m.until > now);
    for m in w.orgs.mandates.clone().iter().filter(|m| m.kind == "no_fly") {
        let guard = m.backers.iter().map(|b| w.country(*b).military.projection).fold(0.0, f64::max);
        if guard > 0.3 { let t = &mut w.country_mut(m.target).military; t.projection *= 0.93; t.readiness = (t.readiness - 0.02).max(0.15); }
    }
    for i in 0..w.orgs.isolation.len() {
        let c = CountryId(i as u16);
        let x = w.orgs.isolation[i];
        let held = w.orgs.regimes.iter().filter(|r| r.target == c && r.ended.is_none()).map(|r| if sanctions::breadth(&r.scope) >= 6 { 0.4 } else { 0.12 }).fold(0.0, f64::max);
        w.orgs.isolation[i] = held + (x - held) * 0.975;
        if x < 0.2 { continue; }
        standing_loss(w, c, 0.004 * x);
        for o in w.country_ids().collect::<Vec<_>>() { if o != c && w.orgs.isolated(o) < 0.3 { let s = w.diplomacy.score(c, o); if s > -25.0 && s < 45.0 { shift(w, c, o, -0.35 * x, 0.5); } } }
    }
}

fn decide(w: &mut World, ctx: &Ctx, i: usize) {
    let mut d = w.orgs.drafts[i].clone();
    if let Some(x) = w.orgs.agenda.iter().filter(|x| x.target == d.target || d.kind == "peacekeeping" && x.victim == Some(d.target)).max_by(|a, b| a.gravity.total_cmp(&b.gravity)) { if d.kind != "lift" { d.gravity = 0.5 * d.gravity + 0.5 * x.gravity; } }
    let b = vote::poll(w, ctx, &d, &voters(w, &d), true);
    let (yes, no, vetoes) = vote::tally(&b);
    let ok = passes(&d, &b);
    d.stage = if ok { Stage::Passed } else if !vetoes.is_empty() && yes >= vote::NEEDED { Stage::Vetoed } else { Stage::Failed };
    d.closed = Some(w.date);
    d.yes = yes;
    d.no = no;
    d.ballots = b;
    w.orgs.drafts[i] = d.clone();
    let cause = d.cause.unwrap_or(CauseId(0));
    let yes_side: Vec<CountryId> = d.ballots.iter().filter(|x| x.vote > 0).map(|x| x.country).collect();
    for p in &d.pushes { if p.means == "promise" { let got = d.ballots.iter().any(|x| x.country == p.on && x.vote as f64 * p.weight > 0.0); if got { shift(w, p.by, p.on, 3.0, 0.6); } } }
    let kind = label(&d);
    let named = args! {"kind" => kind, "to" => cref(d.target), "yes" => yes, "no" => no, "matter" => format!("#matter.{}", d.matter)};
    let note = |w: &mut World, key: &str, importance: f64, extra: Args| {
        let mut a = named.clone();
        a.extend(extra);
        let mut e = Event::new(key, importance).country(d.target).cause(cause).args(a);
        if let Some(x) = d.victim { e = e.country(x); }
        if let Some(x) = d.sponsor { e = e.country(x); }
        w.emit(e);
    };
    match d.stage {
        Stage::Passed if d.assembly => {
            note(w, "un_assembly_passed", 48.0 + 16.0 * d.gravity, args! {});
            let share = yes as f64 / d.ballots.len().max(1) as f64;
            isolate(w, d.target, 0.3 * share * (0.4 + d.gravity));
            standing_loss(w, d.target, 0.03 * share);
            for c in &yes_side { shift(w, *c, d.target, -2.0, 0.4); }
            w.impact(cref(d.target), -0.25 * share, 0.0, cause);
            if let Some(v) = d.victim { let p = &mut w.country_mut(v).politics; p.legitimacy = (p.legitimacy + 0.02 * share).min(1.0); }
            if d.kind == "suspend" { member::status(w, "un", d.target, Standing::Suspended, cause); }
        }
        Stage::Passed => { note(w, "un_passed", 54.0 + 24.0 * d.gravity * vote::weight(&d.kind, &d.scope).max(0.4), args! {}); adopt(w, ctx, &d, &yes_side, cause); }
        Stage::Vetoed => {
            let mut order: Vec<(f64, CountryId)> = d.ballots.iter().filter(|b| b.veto).map(|b| (b.score, b.country)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            let first = order[0].1;
            let more = order.get(1).map(|x| x.1);
            note(w, if more.is_some() { "un_vetoed_more" } else { "un_vetoed" }, 56.0 + 14.0 * d.gravity, args! {"country" => cref(first), "also" => cref(more.unwrap_or(first))});
            for v in &vetoes {
                let (r, l) = veto_price(w, *v, &d);
                w.orgs.vetoes[v.i()] += 1;
                isolate(w, *v, l);
                standing_loss(w, *v, 0.01 * d.gravity);
                for c in &yes_side { shift(w, *v, *c, -r * if allied(w, *v, *c) { 0.4 } else { 1.0 }, 0.4); }
                if let Some(x) = d.victim { shift(w, *v, x, -1.5 * r, 0.6); }
                shift(w, *v, d.target, 5.0, 0.5);
                w.impact(cref(*v), -0.1 * d.gravity, 0.0, cause);
            }
            if d.gravity > 0.4 && !matches!(d.kind.as_str(), "peacekeeping" | "inspections" | "lift") && w.orgs.member("un", d.target) && !w.orgs.drafts.iter().any(|x| x.assembly && x.target == d.target && w.date.months_since(x.tabled) < 12) {
                let next = Draft { kind: "condemn".into(), assembly: true, target: d.target, victim: d.victim, sponsor: d.sponsor, matter: d.matter.clone(), gravity: d.gravity, tabled: w.date, vote_on: w.date.plus(1), ..Default::default() };
                table(w, next);
            }
        }
        _ => { note(w, if d.assembly { "un_assembly_failed" } else { "un_failed" }, 46.0, args! {}); if let Some(s) = d.sponsor { w.impact(cref(s), -0.06, 0.0, cause); } }
    }
}

fn adopt(w: &mut World, ctx: &Ctx, d: &Draft, yes: &[CountryId], cause: CauseId) {
    let t = d.target;
    let now = w.date;
    let mandate = |kind: &str, months: i32| Mandate { target: t, kind: kind.into(), since: now, until: now.plus(months), backers: yes.to_vec(), cause };
    if !matches!(d.kind.as_str(), "peacekeeping" | "lift" | "inspections") {
        w.impact(cref(t), -0.4 * vote::weight(&d.kind, &d.scope).max(0.3), 0.0, cause);
        for c in yes { if *c != t { shift(w, *c, t, -3.0, 0.3); } }
    }
    match d.kind.as_str() {
        "condemn" => { isolate(w, t, 0.16 * (0.5 + d.gravity)); standing_loss(w, t, 0.03); }
        "arms" | "sanctions" => { isolate(w, t, 0.15 + 0.3 * vote::weight(&d.kind, &d.scope)); let since = w.date; sanctions::open(w, ctx, t, &d.scope, since, yes, cause, false); }
        "no_fly" | "force" => {
            let m = mandate(&d.kind, if d.kind == "force" { 24 } else { 18 });
            w.orgs.mandates.push(m);
            isolate(w, t, 0.25);
            standing_loss(w, t, 0.05);
            for x in w.wars.iter_mut().filter(|x| x.until.is_none() && x.attackers[0] == t) { x.exhaustion[0] = (x.exhaustion[0] + 0.05).min(1.0); }
        }
        "inspections" => { let meek = !answers_himself(w, t) && w.country(t).ai.goals.get("power").copied().unwrap_or(0.3) < 0.5; let s = &mut w.orgs.safeguards[t.i()]; if s.access == Entry::Barred && meek { s.access = Entry::Limited; } w.orgs.mandates.push(mandate("inspections", 24)); }
        "peacekeeping" => mission::send(w, t, d.victim, d.gravity, cause),
        "referral" => court::refer(w, t, d.victim, cause),
        "suspend" => member::status(w, "un", t, Standing::Suspended, cause),
        "expel" => { member::status(w, "un", t, Standing::Out, cause); isolate(w, t, 0.4); }
        _ => if let Some(id) = d.lifts { sanctions::close(w, id, cause); },
    }
}
