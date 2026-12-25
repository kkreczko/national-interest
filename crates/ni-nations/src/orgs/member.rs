use super::*;

const DUES: f64 = 0.000_08;

pub fn heads(w: &mut World) {
    let now = w.date;
    for b in BODIES {
        let role = match b { "fund" | "trade" => Role::Banker, "court" => Role::Judge, "atom" => Role::Scientist, _ => Role::Diplomat };
        if b == "court" && !w.orgs.bodies["court"].standing.contains(&Standing::Member) { continue; }
        let body = &w.orgs.bodies[b];
        let fit = person(w, body.head).is_some_and(|p| p.active() && now.months_since(body.head_since) < 60);
        if fit { continue; }
        let from = person(w, body.head).map(|p| p.country);
        let busy: Vec<PersonId> = w.orgs.bodies.values().filter_map(|x| x.head).collect();
        let grade = |p: &Person| p.skill(match b { "court" => Skill::Law, "fund" => Skill::Economy, _ => Skill::Diplomacy }) + 0.6 * p.traits.integrity + 0.5 * p.influence - 0.7 * w.orgs.isolated(p.country) - 0.05 * f64::from((p.age(now) - 60).max(0)) + if p.roles.contains(&role) { 0.5 } else { 0.0 };
        let best = w.people.iter().filter(|p| p.active() && p.office.is_none() && !busy.contains(&p.id) && Some(p.country) != from && !(b == "un" && w.orgs.permanent.contains(&p.country)) && p.roles.iter().any(|r| *r == role || matches!(r, Role::Diplomat | Role::Scientist)) && w.orgs.member(b, p.country)).max_by(|x, y| grade(x).total_cmp(&grade(y)).then(y.id.cmp(&x.id))).map(|p| (p.id, p.country));
        let Some((id, c)) = best else { continue };
        let first = body.head.is_none();
        let x = w.orgs.bodies.get_mut(b).expect("body");
        x.head = Some(id);
        x.head_since = if first { now.plus(-(b.len() as i32 * 11 % 48)) } else { now };
        if first { continue; }
        let cause = w.cause(None, "cause.org_head", args! {"person" => EntityRef::Person(id)}, false);
        w.emit(Event::new("org_head", 47.0).country(c).entity(EntityRef::Person(id)).cause(cause).args(args! {"person" => EntityRef::Person(id), "country" => cref(c), "body" => format!("#org.{b}")}));
    }
}
pub fn status(w: &mut World, body: &str, c: CountryId, s: Standing, cause: CauseId) {
    let Some(x) = w.orgs.bodies.get_mut(body).and_then(|b| b.standing.get_mut(c.i())) else { return };
    if *x == s { return; }
    *x = s;
    if body == "un" && s != Standing::Member { let now = w.date; w.orgs.seats.retain(|x| x.country != c || x.until < now); }
    if body == "fund" { fund::weigh(w); }
    let key = match s { Standing::Member => "org_joined", Standing::Suspended => "org_suspended", Standing::Out => "org_left" };
    w.emit(Event::new(key, if s == Standing::Member { 46.0 } else { 64.0 }).country(c).cause(cause).args(args! {"country" => cref(c), "body" => format!("#org.{body}")}));
}
fn find_group(raw: &Value, iso: &str) -> String { raw["groups"].as_object().into_iter().flatten().find(|(_, v)| v.as_array().is_some_and(|v| v.iter().any(|x| x == iso))).map(|x| x.0.clone()).unwrap_or_default() }
fn appeal(w: &World, c: CountryId) -> f64 {
    let all = members(w, "un");
    let liked = all.iter().filter(|x| **x != c).map(|x| w.diplomacy.score(c, *x)).sum::<f64>() / all.len().max(1) as f64 / 100.0;
    let since = w.orgs.served.get(&c).map_or(18.0, |d| w.date.months_since(*d) as f64 / 12.0).clamp(0.0, 18.0);
    let effort = if w.orgs.running.contains_key(&c) { 0.35 } else { 0.0 };
    let gives = w.orgs.missions.iter().filter(|m| m.ended.is_none() && m.troops.iter().any(|t| t.0 == c)).count() as f64;
    1.2 * liked + 0.1 * (gdp_usd(w, c).max(1.0).ln() - 8.0) + 0.05 * since + effort + 0.05 * gives.min(3.0) - 1.2 * w.orgs.isolated(c) - 0.3 * w.orgs.arrears[c.i()]
}
pub fn field(w: &World, me: CountryId) -> Vec<(CountryId, f64)> {
    let mut v: Vec<(CountryId, f64)> = members(w, "un").into_iter().filter(|c| !w.orgs.permanent.contains(c) && !w.orgs.seats.iter().any(|s| s.country == *c && s.until >= w.date)).map(|c| (c, appeal(w, c) + if c == me { 0.35 } else { 0.0 })).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}
fn elect(w: &mut World, ctx: &Ctx) {
    let raw = ctx.data.extra("nations/orgs.json").unwrap_or_default();
    let year = w.date.year() + 1;
    let quota = &raw["seats"][if year % 2 == 0 { "even" } else { "odd" }];
    let mut won: Vec<(CountryId, String)> = vec![];
    let mut rng = ctx.rng("nations.council", year as u64);
    let list: Vec<(CountryId, f64)> = field(w, CountryId(u16::MAX)).into_iter().map(|(c, x)| (c, x + 0.12 * rng.normal())).collect();
    for (g, n) in quota.as_object().into_iter().flatten() {
        let mut inside: Vec<&(CountryId, f64)> = list.iter().filter(|x| find_group(&raw, &w.country(x.0).iso3) == *g).collect();
        inside.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        won.extend(inside.iter().take(n.as_u64().unwrap_or(1) as usize).map(|x| (x.0, g.clone())));
    }
    let now = w.date;
    w.orgs.seats.retain(|s| s.until.plus(12) >= now);
    let cause = w.cause(None, "cause.council_election", args! {"year" => year}, false);
    let names = won.iter().map(|x| w.name(ctx.data, cref(x.0), &w.settings.lang)).collect::<Vec<_>>().join(", ");
    let mut e = Event::new("council_elected", 48.0).cause(cause).args(args! {"list" => names, "year" => year});
    for (c, g) in won {
        e = e.country(c);
        w.orgs.seats.push(Seat { country: c, group: g, from: Date::new(year, 1), until: Date::new(year + 1, 12) });
        w.orgs.served.insert(c, Date::new(year + 1, 12));
        w.impact(cref(c), 0.08, 0.0, cause);
    }
    w.orgs.running.clear();
    w.emit(e);
}
fn dues(w: &mut World) {
    let now = w.date;
    for c in members(w, "un") {
        let due = DUES * w.country(c).econ.m.gdp;
        if !answers_himself(w, c) { let hit = w.orgs.regimes.iter().any(|r| r.target == c && r.ended.is_none() && r.scope != "arms"); w.orgs.withheld[c.i()] = hit || need_cash(w, c); }
        if w.orgs.withheld[c.i()] {
            w.orgs.arrears[c.i()] += 1.0;
            if w.orgs.arrears[c.i()] == 2.0 { let cause = w.cause(Some(c), "cause.dues", args! {"country" => cref(c)}, false); w.emit(Event::new("dues_lost_vote", 46.0).country(c).cause(cause).args(args! {"country" => cref(c)})); }
            continue;
        }
        let owed = due * (1.0 + w.orgs.arrears[c.i()]);
        let k = &mut w.country_mut(c).econ;
        let (gov, fx, rate) = (k.gov, k.fx_dealer, k.m.fx.max(1e-9));
        let paid = k.ledger.pay(gov, fx, owed, Flow::ForeignAid) / rate;
        w.orgs.treasury += paid;
        w.orgs.arrears[c.i()] = 0.0;
    }
    let spare = 0.6 * (w.orgs.treasury - 1500.0).max(0.0);
    let mut poor: Vec<(f64, CountryId)> = members(w, "un").into_iter().filter(|c| w.orgs.isolated(*c) < 0.5).map(|c| (gdp_usd(w, c) / w.country(c).population().max(1.0), c)).collect();
    poor.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    poor.truncate(20);
    let people: f64 = poor.iter().map(|x| w.country(x.1).population()).sum::<f64>().max(1.0);
    for (_, c) in poor { let usd = spare * w.country(c).population() / people; mission::receive(w, c, usd); }
    w.orgs.treasury -= spare;
    let _ = now;
}
fn need_cash(w: &World, c: CountryId) -> bool { let x = &w.country(c).econ.x; x.default_months > 0 || x.funding > 0.0 && x.funding < 0.6 }

pub fn month(w: &mut World, ctx: &Ctx) {
    if w.date.month() == 1 { dues(w); }
    if w.date.month() == 6 { elect(w, ctx); }
    if w.date.month() == 3 { accession(w); }
    observe(w);
    disputes(w, ctx);
}
fn accession(w: &mut World) {
    for body in ["un", "fund", "trade"] {
        for c in w.country_ids().collect::<Vec<_>>() {
            if w.orgs.standing(body, c) != Standing::Suspended || w.orgs.isolated(c) > 0.35 { continue; }
            let cause = w.cause(Some(c), "cause.org_join", args! {"country" => cref(c), "body" => format!("#org.{body}")}, false);
            status(w, body, c, Standing::Member, cause);
        }
    }
}
fn observe(w: &mut World) {
    let now = w.date;
    let free: Vec<CountryId> = w.countries.iter().filter(|c| c.politics.regime.democratic()).map(|c| c.id).collect();
    for c in w.country_ids().collect::<Vec<_>>() {
        let x = w.country(c);
        let Some(e) = x.politics.elections.last().filter(|e| e.date == now) else { continue };
        let (fraud, full, open) = (e.fraud, x.full(), !w.orgs.closed_polls[c.i()]);
        let eye = 0.35 + 0.65 * f64::from(open);
        let cause = w.cause(None, "cause.observers", args! {"country" => cref(c)}, false);
        if fraud * eye > 0.07 {
            let hit = (fraud * eye).min(0.5);
            standing_loss(w, c, 0.3 * hit);
            isolate(w, c, 0.35 * hit);
            for f in &free { if *f != c { shift(w, *f, c, -9.0 * hit, 0.5); } }
            w.impact(cref(c), -0.4 * hit, 0.0, cause);
            w.emit(Event::new("observers_fraud", 52.0 + 20.0 * hit).country(c).cause(cause).args(args! {"country" => cref(c)}));
        } else if open && full { standing_loss(w, c, -0.03); w.emit(Event::new("observers_clean", 34.0).country(c).cause(cause).args(args! {"country" => cref(c)})); }
        else if !open && full { isolate(w, c, 0.03); standing_loss(w, c, 0.015); w.emit(Event::new("observers_barred", 42.0).country(c).cause(cause).args(args! {"country" => cref(c)})); }
    }
}

pub(crate) fn barriers(w: &World, by: CountryId, on: CountryId) -> f64 {
    let k = &w.country(on).iso3;
    w.country(by).measures.iter().filter(|m| !is_bound(w, m)).map(|m| match &m.op {
        LawOp::Tariff { country: Some(x), good, rate } if x == k => rate * if good.is_none() { 2.0 } else { 0.4 },
        LawOp::Embargo { country: x, good, on: true } if x == k => if good.is_none() { 0.8 } else { 0.15 },
        _ => 0.0,
    }).sum::<f64>() + crate::borders::barriers(w, by, on)
}
pub fn dispute_reasons(w: &World, from: CountryId, to: CountryId) -> Why {
    let shield = if at_war(w, from, to) { -0.8 } else { -0.35 * w.diplomacy.threat(to, from) };
    vec![("why.trade_case.barriers".into(), barriers(w, to, from).min(1.0)), ("why.trade_case.own".into(), -0.6 * barriers(w, from, to).min(1.0)), ("why.trade_case.security".into(), shield), ("why.trade_case.burden".into(), -0.12)].into_iter().filter(|x: &(String, f64)| x.1.abs() > 0.01).collect()
}
fn disputes(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for i in 0..w.orgs.disputes.len() {
        let d = w.orgs.disputes[i].clone();
        if d.due > now { continue; }
        let cause = d.cause.unwrap_or(CauseId(0));
        let named = args! {"from" => cref(d.from), "to" => cref(d.to)};
        match d.state {
            Dispute::Heard => {
                let why = dispute_reasons(w, d.from, d.to);
                let win = vote::total(&why) > 0.0;
                w.orgs.disputes[i].why = why;
                w.orgs.disputes[i].state = if win { Dispute::Upheld } else { Dispute::Dismissed };
                w.orgs.disputes[i].due = now.plus(4);
                w.emit(Event::new(if win { "trade_case_won" } else { "trade_case_lost" }, 47.0).country(d.from).country(d.to).cause(cause).args(named));
            }
            Dispute::Upheld => {
                let yields = !answers_himself(w, d.to) && w.diplomacy.score(d.from, d.to) + 120.0 * trade_share(w, d.to, d.from) > -30.0;
                let (a, b) = (w.country(d.from).iso3.clone(), w.country(d.to).iso3.clone());
                if yields {
                    w.country_mut(d.to).measures.retain(|m| !matches!(&m.op, LawOp::Tariff { country: Some(x), .. } if *x == a));
                    crate::borders::yield_case(w, ctx, d.to, d.from);
                    shift(w, d.from, d.to, 3.0, 0.5);
                    w.orgs.disputes[i].state = Dispute::Settled;
                    w.emit(Event::new("trade_case_settled", 45.0).country(d.from).country(d.to).cause(cause).args(named));
                } else if barriers(w, d.to, d.from) > 0.05 {
                    ni_core::laws::enact(w, ctx.data, d.from, &[LawOp::Tariff { country: Some(b), good: None, rate: 0.12 }], cause);
                    shift(w, d.from, d.to, -5.0, 0.4);
                    w.orgs.disputes[i].state = Dispute::Retaliation;
                    w.emit(Event::new("trade_case_retaliation", 48.0).country(d.from).country(d.to).cause(cause).args(named));
                } else { w.orgs.disputes[i].state = Dispute::Settled; }
            }
            _ => {}
        }
    }
    w.orgs.disputes.retain(|d| now.months_since(d.since) < 60);
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("nations.") {
        "org" => {
            let b = cmd.str("body")?;
            if !BODIES.contains(&b) { return Err("unknown organisation".into()); }
            let s = w.orgs.standing(b, me);
            if b == "court" && !w.orgs.bodies["court"].standing.contains(&Standing::Member) { return Err("the Court does not exist yet".into()); }
            match cmd.str("step")? {
                "join" => {
                    if s != Standing::Out { return Err("we already belong to this organisation".into()); }
                    if w.orgs.isolated(me) > 0.5 { return Err("nobody would support our application now".into()); }
                    if b == "atom" && w.country(me).military.nukes > 0 { return Err("the treaty requires giving up nuclear weapons".into()); }
                    p.cost.capital = if b == "trade" { 12.0 } else { 7.0 };
                    if b == "court" { p.warnings.push("warn.court_binds".into()); }
                    p.effects.insert("isolation".into(), -0.05);
                }
                "leave" => {
                    if s == Standing::Out { return Err("we do not belong to this organisation".into()); }
                    let loss = match b { "un" => 0.35, "atom" => 0.3, "court" => 0.12, _ => 0.15 };
                    p.cost.capital = if b == "un" { 25.0 } else { 12.0 };
                    p.effects.insert("isolation".into(), loss);
                    p.warnings.push("warn.org_exit".into());
                }
                _ => return Err("unknown step".into()),
            }
        }
        "dues" => {
            if !w.orgs.member("un", me) { return Err("we are not a member of this organisation".into()); }
            let hold = cmd.str("step")? == "withhold";
            if hold == w.orgs.withheld[me.i()] && (hold || w.orgs.arrears[me.i()] == 0.0) { return Err("this state is already in force".into()); }
            p.cost.capital = if hold { 3.0 } else { 1.0 };
            let due = DUES * w.country(me).econ.m.gdp;
            if hold { p.effects.insert("saved_yearly".into(), due); p.effects.insert("un_budget_share".into(), -gdp_usd(w, me) / members(w, "un").iter().map(|c| gdp_usd(w, *c)).sum::<f64>().max(1.0)); p.warnings.push("warn.dues_vote".into()); } else { p.cost.money = due * w.orgs.arrears[me.i()]; }
        }
        "observers" => {
            let shut = cmd.str("step")? == "refuse";
            if shut == w.orgs.closed_polls[me.i()] { return Err("this state is already in force".into()); }
            p.cost.capital = 2.0;
            p.warnings.push(if shut { "warn.observers_out" } else { "warn.observers_in" }.into());
        }
        _ => {
            let t = cmd.country(ctx.data, "country")?;
            if t == me { return Err("choose another country".into()); }
            if !w.orgs.member("trade", me) || !w.orgs.member("trade", t) { return Err("both states must belong to the World Trade Organization".into()); }
            if w.orgs.disputes.iter().any(|d| d.from == me && d.to == t && w.date.months_since(d.since) < 30) { return Err("such a case is already under way".into()); }
            if barriers(w, t, me) < 0.02 { return Err("this state applies no special tariffs or bans against us".into()); }
            let why = dispute_reasons(w, me, t);
            p.cost.capital = 3.0;
            p.success = Some(if vote::total(&why) > 0.0 { 0.9 } else { 0.1 });
            for (k, x) in why { if x > 0.0 { p.winners.push((cref(t), x, k)); } else { p.losers.push((cref(t), x, k)); } }
        }
    }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    match cmd.action.trim_start_matches("nations.") {
        "org" => {
            let b = cmd.str("body")?.to_string();
            let join = cmd.str("step")? == "join";
            let named = args! {"country" => cref(me), "body" => format!("#org.{b}")};
            let cause = w.cause(Some(me), if join { "cause.org_join" } else { "cause.org_leave" }, named.clone(), false);
            if join { isolate(w, me, -0.05); status(w, &b, me, Standing::Member, cause); return done("result.org_joined", cause, named); }
            let loss = match b.as_str() { "un" => 0.35, "atom" => 0.3, "court" => 0.12, _ => 0.15 };
            isolate(w, me, loss);
            for m in members(w, &b) { if m != me { shift(w, me, m, -14.0 * loss, 0.5); } }
            status(w, &b, me, Standing::Out, cause);
            if b == "un" { sanctions::release(w, me); }
            if b == "atom" { let since = w.date; w.orgs.safeguards[me.i()] = Safeguard { access: Entry::Barred, doubt: w.orgs.safeguards[me.i()].doubt.max(0.5), reported: Some(since), since }; }
            done("result.org_left", cause, named)
        }
        "dues" => {
            let hold = cmd.str("step")? == "withhold";
            w.orgs.withheld[me.i()] = hold;
            let cause = w.cause(Some(me), "cause.dues", args! {"country" => cref(me)}, false);
            if hold { for m in members(w, "un") { if m != me { shift(w, me, m, -0.6, 0.5); } } w.emit(Event::new("dues_withheld", if gdp_usd(w, me) > 2.0e6 { 50.0 } else { 38.0 }).country(me).cause(cause).args(args! {"country" => cref(me)})); }
            else {
                let owed = DUES * w.country(me).econ.m.gdp * w.orgs.arrears[me.i()];
                let k = &mut w.country_mut(me).econ;
                let (gov, fx, rate) = (k.gov, k.fx_dealer, k.m.fx.max(1e-9));
                w.orgs.treasury += k.ledger.pay(gov, fx, owed, Flow::ForeignAid) / rate;
                w.orgs.arrears[me.i()] = 0.0;
            }
            done(if hold { "result.dues_withheld" } else { "result.dues_paid" }, cause, args! {})
        }
        "observers" => {
            let shut = cmd.str("step")? == "refuse";
            w.orgs.closed_polls[me.i()] = shut;
            let cause = w.cause(Some(me), "cause.observers", args! {"country" => cref(me)}, false);
            done(if shut { "result.observers_refused" } else { "result.observers_invited" }, cause, args! {})
        }
        _ => {
            let t = cmd.country(ctx.data, "country")?;
            let named = args! {"from" => cref(me), "to" => cref(t)};
            let cause = w.cause(Some(me), "cause.trade_case", named.clone(), false);
            let id = fresh(w);
            let since = w.date;
            let why = dispute_reasons(w, me, t);
            w.orgs.disputes.push(TradeCase { id, from: me, to: t, since, due: since.plus(9), state: Dispute::Heard, why, cause: Some(cause) });
            shift(w, me, t, -3.0, 0.3);
            w.emit(Event::new("trade_case", 45.0).country(me).country(t).cause(cause).args(named));
            done("result.trade_case", cause, args! {"country" => cref(t)})
        }
    }
}
